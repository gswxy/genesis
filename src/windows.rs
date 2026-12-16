//! Reconstruct every registered transmission window. One source may have
//! multiple grandchildren. Counterfactuals share a prefix only when their
//! first transfer is identical. All runs have independent, bounded endings.
use super::*;
use anyhow::Context;
use genesis_lattice::evidence::{Change, Mark, Witness};
use std::collections::{BTreeMap, BTreeSet};
type When = BTreeMap<u64, Vec<Witness>>;

pub fn audit(args: Vec<String>) -> Result<()> {
    ensure!(
        args.len() == 2 || args.len() == 3,
        "all-windows RUNS NEW_DIR [SEED]"
    );
    let source = Path::new(&args[0]);
    let dest = Path::new(&args[1]);
    let filter = args.get(2).map(|s| s.parse::<u64>()).transpose()?;
    fs::create_dir(dest)?;
    let mut log = fs::File::create_new(dest.join("summary.jsonl"))?;
    let mut exec = Execution::new(1)?;
    exec.reverse = true;
    let mut checked = 0;
    for row in fs::read_to_string(source.join("runs.jsonl"))?.lines() {
        let meta: Value = serde_json::from_str(row)?;
        let seed = meta["seed"].as_u64().context("seed")?;
        if filter.is_some_and(|s| s != seed) {
            continue;
        }
        let arm = meta["arm"].as_str().context("arm")?;
        ensure!(matches!(
            arm,
            "controlled" | "empty" | "permuted" | "disconnected" | "unseeded"
        ));
        ensure!(meta["finished"] == true && meta["rules"] == RULES);
        let stem = format!("{arm}-{seed}");
        let read = |suffix: &str| {
            persistence::restore(&fs::read(source.join(format!("{stem}-{suffix}.bin")))?)
        };
        let (start, initial) = read("start")?;
        let (end, last) = read("end")?;
        ensure!(
            start.tick == 0
                && start.seed == seed
                && start.hash() == meta["initial"]
                && end.hash() == meta["end"]
        );
        ensure!(end.tick == if arm == "unseeded" { 4096 } else { 384 });
        let row = review_pair(dest, arm, (start, initial), (end, last), &mut exec)?;
        ensure!(row["witnesses"] == meta["chains"] && row["skippedPrefix"] == 0);
        writeln!(log, "{row}")?;
        log.sync_all()?;
        println!("{row}");
        checked += 1;
    }
    ensure!(checked > 0, "empty selection");
    Ok(())
}

/// Control an independently obtained pair of snapshots. No write access
/// to the running service is required. Prefix-overlapping witnesses are
/// reported separately so a reviewer can fetch an earlier checkpoint.
pub fn review(dest: &Path, start: (Core, Detector), end: (Core, Detector)) -> Result<()> {
    ensure!(
        start.0.tick < end.0.tick && end.0.tick - start.0.tick <= 16384,
        "expected 1 to 16384 steps"
    );
    ensure!(
        start.0.seed == end.0.seed && start.0.side == end.0.side,
        "incompatible snapshots"
    );
    let mut exec = Execution::new(1)?;
    exec.reverse = true;
    fs::create_dir(dest)?;
    let from = start.0.tick;
    let to = end.0.tick;
    let mut row = review_pair(dest, "review", start, end, &mut exec)?;
    row["from"] = from.into();
    row["to"] = to.into();
    let mut log = fs::File::create_new(dest.join("summary.jsonl"))?;
    writeln!(log, "{row}")?;
    log.sync_all()?;
    println!("{row}");
    Ok(())
}

fn review_pair(
    dest: &Path,
    arm: &str,
    (start, initial): (Core, Detector),
    (end, last): (Core, Detector),
    exec: &mut Execution,
) -> Result<Value> {
    let seed = start.seed;
    let stem = format!("{arm}-{seed}");
    let mut c = start.clone();
    let mut detector = initial.clone();
    let mut groups: BTreeMap<(u64, u64), When> = BTreeMap::new();
    let mut expected = BTreeMap::new();
    let mut skipped = 0u64;
    let mut changes = 0u64;
    let initial_chains = initial.chains;
    exec.intervention = if arm == "disconnected" {
        Intervention::Disconnect
    } else {
        Intervention::Normal
    };
    for _ in start.tick..end.tick {
        let r = c.step(exec)?;
        detector.observe(&c, &r)?;
        if !detector.recent.is_empty() {
            expected.insert(c.tick, c.hash());
            for w in detector.recent.drain(..) {
                ensure!(
                    w.first.first <= w.first.released
                        && w.first.released < w.second.first
                        && w.second.released == c.tick
                );
                if w.first.first <= start.tick {
                    // A prefix is missing. Never change the first available
                    // state to manufacture an earlier control.
                    skipped += 1;
                    continue;
                }
                changes += u64::from(w.inherited_change);
                groups
                    .entry((w.first.first - 1, w.first.id))
                    .or_default()
                    .entry(c.tick)
                    .or_default()
                    .push(w);
            }
        }
    }
    ensure!(
        c == end && bincode::serialize(&detector)? == bincode::serialize(&last)?,
        "archived trajectory mismatch {stem}"
    );
    let mut report = fs::File::create_new(dest.join(format!("{stem}.jsonl")))?;
    let mut valid = 0u64;
    let mut verified_edits = 0u64;
    let mut total = 0u64;
    let mut c = start;
    let mut d = initial;
    for (&(t, id), outcomes) in &groups {
        exec.intervention = Intervention::Normal;
        while c.tick < t {
            let r = c.step(exec)?;
            d.observe(&c, &r)?;
        }
        ensure!(t == c.tick);
        let file = format!("{stem}-pre-{t}-{id}.bin");
        persistence::commit(&dest.join(&file), &c, &d)?;
        let pre = c.hash();
        let first = &outcomes.first_key_value().unwrap().1[0].first;
        let pos = first.writes[0].from;
        let original = c.pages[&pos];
        ensure!(first.source == original.id && first.id == id);
        let limit = *outcomes.last_key_value().unwrap().0;
        let mut tests: BTreeMap<u64, serde_json::Map<String, Value>> = BTreeMap::new();
        for mode in ["replay", "blocked", "permuted", "post_detachment"] {
            let mut alter = c.clone();
            let mut observer = d.clone();
            if mode == "permuted" {
                let p = alter.pages.get_mut(&pos).unwrap();
                p.word = (original.word >> 4) | ((original.word & 15) << (4 * (original.len - 1)));
                alter.reconcile()?;
            }
            let mut seen = BTreeSet::new();
            let mut emitted = 0u64;
            let address = |a: &Mark| {
                (
                    a.tick, a.from, a.to, a.index, a.position, a.original, a.written,
                )
            };
            for _ in t..limit {
                exec.intervention = if mode == "blocked"
                    || (mode == "post_detachment" && alter.tick >= first.released)
                {
                    Intervention::BlockSource(first.source)
                } else {
                    Intervention::Normal
                };
                let run = alter.step(exec)?;
                if mode == "replay" {
                    observer.observe(&alter, &run)?;
                }
                for op in &run.changes {
                    if let Change::Write(m) = op {
                        if m.source == first.source {
                            emitted += 1
                        }
                        if m.from == pos || (m.source != 0 && m.tick > first.released) {
                            seen.insert(address(m));
                        }
                    }
                }
                if let Some(list) = outcomes.get(&alter.tick) {
                    alter.reconcile()?;
                    let digest = alter.hash();
                    for w in list {
                        ensure!(serde_json::to_vec(first)? == serde_json::to_vec(&w.first)?);
                        let matches = |ms: &[Mark]| ms.iter().all(|m| seen.contains(&address(m)));
                        let a = matches(&w.first.writes);
                        let b = matches(&w.second.writes);
                        if mode == "replay" {
                            ensure!(
                                a && b
                                    && expected[&alter.tick] == digest
                                    && observer.recent.iter().any(|x| x.second.id == w.second.id
                                        && x.first.id == w.first.id
                                        && x.inherited_change == w.inherited_change),
                                "replay failed {stem} {t} {id}"
                            );
                        }
                        if mode == "blocked" {
                            ensure!(emitted == 0);
                        }
                        tests.entry(w.second.id).or_default().insert(
                            mode.into(),
                            json!({"first":a,"second":b,"state":digest,"emitted":emitted}),
                        );
                    }
                }
            }
        }
        for list in outcomes.values() {
            for w in list {
                let v = tests.remove(&w.second.id).context("missing control")?;
                let ok = original.word == first.word
                    && original.len as usize == first.writes.len()
                    && v["post_detachment"]["first"] == true
                    && v["post_detachment"]["second"] == true
                    && v["blocked"]["first"] == false
                    && v["permuted"]["first"] == false;
                valid += u64::from(ok);
                verified_edits += u64::from(ok && w.inherited_change);
                total += 1;
                writeln!(
                    report,
                    "{}",
                    json!({"arm":arm,"seed":seed,"file":file,"pre":pre,
                       "from":t,"to":w.second.released,"witness":w,"controls":v,"corroborated":ok})
                )?;
            }
        }
    }
    report.sync_all()?;
    ensure!(total + skipped + initial_chains == last.chains);
    let row = json!({"arm":arm,"seed":seed,"hash":end.hash(),"replay":true,"balance":end.ledger.residuals(),
            "witnesses":total,"distinctFirstTransfers":groups.len(),"corroborated":valid,
            "inherited":changes,"skippedPrefix":skipped,"corroboratedInherited":verified_edits});
    Ok(row)
}
