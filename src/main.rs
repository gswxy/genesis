//! CLI for offline verification and single-owner publication.
use anyhow::{bail, ensure, Result};
use genesis_lattice::{
    evidence::{Detector, CLASSIFIER},
    persistence, Core, Execution, Intervention, FIXTURE, RULES, SEEDS,
};
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::Instant,
};
mod api;
mod archive;
mod beacon;
mod bench;
mod chain;
mod cli;
mod controls;
mod manifest;
mod receipts;
mod runtime;
mod service;
mod view;
mod windows;
fn main() -> Result<()> {
    let mut a = std::env::args().skip(1);
    let cmd = a.next().unwrap_or_default();
    if cmd == "all-windows" {
        return windows::audit(a.collect());
    }
    if cmd == "challenge" || cmd == "verify-variation" {
        return controls::check(a.collect(), cmd == "verify-variation");
    }
    if !matches!(cmd.as_str(), "controlled" | "unseeded" | "bench") {
        return cli::command(&cmd, a.collect());
    }
    let root = PathBuf::from(
        a.next()
            .ok_or_else(|| anyhow::anyhow!("use controlled|unseeded|bench OUTPUT"))?,
    );
    ensure!(!root.exists(), "create a new output directory");
    fs::create_dir_all(&root)?;
    match cmd.as_str() {
        "controlled" => qualify(&root, false),
        "unseeded" => qualify(&root, true),
        "bench" => bench::run(&root, a.collect()),
        _ => bail!("unknown diagnostic"),
    }
}
fn shuffle(seed: u64) -> [u8; 8] {
    let mut state = seed;
    let mut a = FIXTURE;
    for i in (1..a.len()).rev() {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        a.swap(i, ((state >> 32) as usize) % (i + 1))
    }
    a
}
fn qualify(root: &Path, unseeded: bool) -> Result<()> {
    let mut e = Execution::new(if unseeded { 8 } else { 2 })?;
    let cases: Vec<(&str, u64)> = if unseeded {
        SEEDS.iter().map(|&s| ("unseeded", s)).collect()
    } else {
        ["controlled", "permuted", "disconnected", "empty"]
            .iter()
            .flat_map(|&arm| (1..=32).map(move |s| (arm, s)))
            .collect()
    };
    let mut log = fs::File::create(root.join("runs.jsonl"))?;
    let mut errors = 0;
    for (arm, seed) in cases {
        let row = match single(root, arm, seed, &mut e) {
            Ok(v) => v,
            Err(err) => {
                errors += 1;
                json!({"arm":arm,"seed":seed,"error":err.to_string()})
            }
        };
        println!(
            "{} {} steps={} chains={} errors={}",
            arm, seed, row["tick"], row["chains"], errors
        );
        writeln!(log, "{row}")?;
        log.sync_data()?;
    }
    ensure!(errors == 0, "one or more diagnostic failures");
    Ok(())
}
fn single(root: &Path, arm: &str, seed: u64, e: &mut Execution) -> Result<Value> {
    let start = Instant::now();
    let unseeded = arm == "unseeded";
    let side = if unseeded { 256 } else { 64 };
    let steps = if unseeded { 4096 } else { 384 };
    e.intervention = if arm == "disconnected" {
        Intervention::Disconnect
    } else {
        Intervention::Normal
    };
    let mut core = Core::new(seed, side);
    let mut det = Detector::default();
    let pos = side * side / 2 + side / 2;
    if !unseeded && arm != "empty" {
        let g = if arm == "permuted" {
            shuffle(seed)
        } else {
            FIXTURE
        };
        core.fixture(pos, &g, 1)?;
    }
    core.reconcile()?;
    let initial = core.hash();
    let prefix = format!("{arm}-{seed}");
    let path = |name: &str| root.join(format!("{prefix}-{name}"));
    let mut out = zstd::Encoder::new(fs::File::create(path("trace.zst"))?, 2)?;
    let mut audits = Vec::new();
    let mut peak = 0;
    let mut window = false;
    persistence::commit(&path("start.bin"), &core, &det)?;
    for _ in 0..steps {
        if start.elapsed().as_secs() >= 720 {
            break;
        }
        let run = match core.step(e) {
            Ok(r) => r,
            Err(error) => {
                persistence::fault(&path("fault.json"), &core, &error.to_string())?;
                return Err(error);
            }
        };
        det.observe(&core, &run)?;
        peak = peak.max(core.pages.len());
        if !run.changes.is_empty() {
            serde_json::to_writer(&mut out, &(core.tick, &run.changes))?;
            out.write_all(b"\n")?;
        }
        if core.tick.is_multiple_of(64) {
            audits.push((
                core.tick,
                core.pages.len(),
                core.ledger.residuals(),
                core.ledger.stock,
                core.ledger.absorbed,
                core.ledger.heat,
            ))
        }
        if det.chains > 0 && !window {
            persistence::commit(&path("hit.bin"), &core, &det)?;
            window = true;
        }
    }
    out.finish()?.sync_all()?;
    core.reconcile()?;
    let snapshot = persistence::commit(&path("end.bin"), &core, &det)?;
    let (check, obs) = persistence::restore(&fs::read(path("end.bin"))?)?;
    ensure!(check == core && obs.chains == det.chains);
    fs::write(
        path("evidence.json"),
        serde_json::to_vec_pretty(
            &json!({"classifier":CLASSIFIER,"ledger":core.ledger,"witnesses":det.records,"audits":audits}),
        )?,
    )?;
    let mut replayed = false;
    if window {
        let (mut replay, mut classifier) = persistence::restore(&fs::read(path("start.bin"))?)?;
        let mut alt = Execution::new(1)?;
        alt.reverse = true;
        alt.intervention = e.intervention;
        let from = det.records[0].first.first.saturating_sub(1);
        if from == 0 {
            persistence::commit(&path("before.bin"), &replay, &classifier)?;
        }
        for _ in 0..core.tick {
            let r = replay.step(&alt)?;
            classifier.observe(&replay, &r)?;
            if replay.tick == from {
                persistence::commit(&path("before.bin"), &replay, &classifier)?;
            }
        }
        ensure!(
            replay == core && bincode::serialize(&classifier)? == bincode::serialize(&det)?,
            "replay mismatch"
        );
        replayed = true;
    }
    Ok(
        json!({"arm":arm,"rules":RULES,"classifier":CLASSIFIER,"seed":seed,"side":side,"seconds":start.elapsed().as_secs_f64(),
        "initial":initial,"tick":core.tick,"finished":steps==core.tick,"peak":peak,"current":core.pages.len(),"snapshotBytes":snapshot,
        "initialStructures":if unseeded||arm=="empty"{0}else{1},"thermal":det.thermal,"writes":det.writes,"fullCopies":det.completed,
        "chains":det.chains,"inherited":det.inherited,"incomplete":det.gaps,"replayed":replayed,
        "end":core.hash(),"balance":core.ledger.residuals(),"ledger":core.ledger}),
    )
}
