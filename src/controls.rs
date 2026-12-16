//! Causal controls on an isolated copy of the earliest registered window.
//! Match physical addresses and glyphs, not new IDs, after an intervention.
use super::*;
use anyhow::Context;
use genesis_lattice::evidence::{Change, Mark};
fn same_write(a: &Mark, b: &Mark) -> bool {
    (
        a.tick, a.from, a.to, a.index, a.position, a.original, a.written,
    ) == (
        b.tick, b.from, b.to, b.index, b.position, b.original, b.written,
    )
}
pub fn check(args: Vec<String>, variations: bool) -> Result<()> {
    ensure!(args.len() == 2, "challenge RUNS NEW-RESULTS");
    let source = Path::new(&args[0]);
    let dest = Path::new(&args[1]);
    fs::create_dir(dest)?;
    let mut out = fs::File::create(dest.join("challenges.jsonl"))?;
    let mut exec = Execution::new(4)?;
    exec.reverse = true;
    for line in fs::read_to_string(source.join("runs.jsonl"))?.lines() {
        let meta: Value = serde_json::from_str(line)?;
        ensure!(meta["finished"] == true && meta["rules"] == RULES);
        let seed = meta["seed"].as_u64().unwrap();
        let arm = meta["arm"].as_str().unwrap();
        ensure!(matches!(
            arm,
            "unseeded" | "controlled" | "permuted" | "empty" | "disconnected"
        ));
        let read = |k: &str| {
            persistence::restore(&fs::read(source.join(format!("{arm}-{seed}-{k}.bin")))?)
        };
        let (pre, ob, post, ev, selected) = if variations {
            let (mut core, mut detector) = read("start")?;
            let (end, finished) = read("end")?;
            ensure!(
                core.hash() == meta["initial"]
                    && end.hash() == meta["end"]
                    && core.seed == seed
                    && core.tick == 0
            );
            let wanted = finished.records.iter().find(|w| w.inherited_change);
            ensure!(wanted.is_some() == (meta["inherited"].as_u64().unwrap() > 0));
            let mut at = None;
            let mut before = None;
            exec.intervention = if arm == "disconnected" {
                Intervention::Disconnect
            } else {
                Intervention::Normal
            };
            for _ in 0..end.tick {
                if wanted.is_some_and(|w| w.first.first == core.tick + 1) {
                    before = Some((core.clone(), detector.clone()));
                }
                let r = core.step(&exec)?;
                detector.observe(&core, &r)?;
                if wanted.is_some_and(|w| w.second.released == core.tick) {
                    at = Some((core.clone(), detector.clone()));
                }
            }
            ensure!(
                core == end && bincode::serialize(&detector)? == bincode::serialize(&finished)?,
                "original or observer changed"
            );
            let Some(w) = wanted else {
                writeln!(
                    out,
                    "{}",
                    json!({"arm":arm,"seed":seed,"status":"no-inherited-edit","replayed":true,"end":core.hash()})
                )?;
                continue;
            };
            let (pre, ob) = before.context("missing variation start")?;
            let (post, ev) = at.context("missing variation end")?;
            for (label, c, d) in [("before", &pre, &ob), ("hit", &post, &ev)] {
                persistence::commit(&dest.join(format!("{arm}-{seed}-{label}.bin")), c, d)?;
            }
            fs::write(
                dest.join(format!("{arm}-{seed}-variation.json")),
                serde_json::to_vec_pretty(w)?,
            )?;
            (pre, ob, post, ev, w.clone())
        } else {
            if meta["chains"] == 0 {
                writeln!(out, "{}", json!({"seed":seed,"arm":arm,"status":"no-hit"}))?;
                continue;
            }
            let (pre, ob) = read("before")?;
            let (post, ev) = read("hit")?;
            let selected = ev.records.first().context("missing witness")?.clone();
            (pre, ob, post, ev, selected)
        };
        let w = &selected;
        let a = &w.first;
        let b = &w.second;
        ensure!(
            a.first == pre.tick + 1
                && a.released < b.first
                && b.released == post.tick
                && a.id == b.source
                && a.source != b.id
        );
        let pos = a.writes[0].from;
        let origin = pre.pages[&pos];
        ensure!(
            origin.word == a.word && origin.id == a.source && a.writes.len() == origin.len as usize
        );
        let mut results = serde_json::Map::new();
        for arm in ["replay", "blocked", "permuted", "post_detachment"] {
            let mut c = pre.clone();
            let mut d = ob.clone();
            if arm == "permuted" {
                // Rotate one symbol, preserving inventory and composition.
                let p = c.pages.get_mut(&pos).unwrap();
                let k = p.len - 1;
                p.word = (origin.word >> 4) | ((origin.word & 15) << (4 * k));
                ensure!(origin.word != p.word);
                c.reconcile()?;
            }
            let mut match_a = 0;
            let mut match_b = 0;
            let mut raw_a = 0;
            for _ in pre.tick..post.tick {
                exec.intervention =
                    if arm == "blocked" || arm == "post_detachment" && c.tick >= a.released {
                        Intervention::BlockSource(a.source)
                    } else {
                        Intervention::Normal
                    };
                let run = c.step(&exec)?;
                for change in &run.changes {
                    if let Change::Write(m) = change {
                        raw_a += usize::from(m.source == a.source);
                        match_a += usize::from(a.writes.iter().any(|s| same_write(m, s)));
                        match_b += usize::from(b.writes.iter().any(|s| same_write(m, s)));
                    }
                }
                d.observe(&c, &run)?;
            }
            let complete = match_a == a.writes.len() && match_b == b.writes.len();
            if arm == "replay" {
                ensure!(
                    complete && c == post && bincode::serialize(&d)? == bincode::serialize(&ev)?,
                    "historical replay failed"
                )
            }
            if arm == "blocked" {
                ensure!(!complete && raw_a == 0, "channel cut failed")
            }
            c.reconcile()?;
            results.insert(arm.into(),json!({"sourceWrites":raw_a,"firstMatched":match_a,"secondMatched":match_b,"complete":complete,
                "balance":c.ledger.residuals(),"hash":c.hash()}));
        }
        let strong = results["post_detachment"]["complete"] == true
            && results["permuted"]["complete"] == false;
        let row = json!({"seed":seed,"arm":arm,"status":if strong{"corroborated-transmission"}else{"inconclusive"},"from":pre.tick,"to":post.tick,
            "pre":pre.hash(),"post":post.hash(),"end":meta["end"],"replayed":true,"source":a.source,"child":a.id,"next":b.id,"word":origin.code(),"inherited":w.inherited_change,"tests":results});
        println!("{arm} {seed} {}", row["status"]);
        writeln!(out, "{row}")?;
        out.sync_data()?;
    }
    Ok(())
}
