use super::*;
use evidence::{Change, Detector};
use persistence::{restore, seal};
fn place(c: &mut Core) -> usize {
    let p = c.cells.len() / 2 + c.side / 2;
    c.fixture(p, &FIXTURE, 1).unwrap();
    p
}
#[test]
fn isolation_writes_and_controls() -> Result<()> {
    let exec = Execution::new(2)?;
    let mut c = Core::new(8, 64);
    place(&mut c);
    c.reconcile()?;
    let mut cut = exec_control()?;
    cut.intervention = Intervention::Disconnect;
    let mut interrupted = c.clone();
    let mut d = Detector::default();
    for _ in 0..144 {
        let r = c.step(&exec)?;
        d.observe(&c, &r)?;
        interrupted.step(&cut)?;
    }
    println!(
        "valid transfers {} chains {} raw writes {} funding {:?}",
        d.completed,
        d.chains,
        d.writes,
        c.ledger.residuals()
    );
    assert!(d.chains > 0);
    assert_eq!(interrupted.ledger.transcribed, 0);
    assert!(d.records.iter().all(|v| v.first.released < v.second.first));
    Ok(())
}
fn exec_control() -> Result<Execution> {
    Execution::new(1)
}
#[test]
fn observation_order_threads_and_recovery() -> Result<()> {
    let mut s = Core::new(112, 64);
    place(&mut s);
    let initial = s.clone();
    let mut obs = Detector::default();
    let one = Execution::new(1)?;
    let mut recovered = None;
    for i in 1..=161 {
        let r = s.step(&one)?;
        obs.observe(&s, &r)?;
        if i == 8 {
            assert!(!s.flight.is_empty());
            assert!(s.pages.values().any(Page::anchor));
            let mut b = seal(&s, &obs)?;
            let (c, d) = restore(&b)?;
            assert!(c == s);
            recovered = Some((c, d));
            b[8] ^= 1;
            assert!(restore(&b).is_err());
        }
        assert_eq!(s.ledger.residuals(), [0, 0]);
        if i == 161 {
            assert!(obs.observe(&s, &r).is_err())
        }
    }
    let (mut c, mut d) = recovered.unwrap();
    for _ in 8..161 {
        let r = c.step(&one)?;
        d.observe(&c, &r)?;
    }
    assert!(s == c);
    assert_eq!(seal(&c, &d)?, seal(&s, &obs)?);
    for (threads, reverse) in [(8, true), (16, false), (1, true)] {
        let mut e = Execution::new(threads)?;
        e.reverse = reverse;
        let mut b = initial.clone();
        for _ in 0..161 {
            b.step(&e)?;
        }
        assert!(b == s);
        println!(
            "workers={threads} reverse={reverse} observer=off SHA256 {}",
            b.hash()
        );
    }
    Ok(())
}
#[test]
fn budget_failure_preserves_last_consistent_tick() -> Result<()> {
    let execution = Execution::new(1)?;
    let mut s = Core::new(100, 32);
    place(&mut s);
    s.ledger.absorbed += 1;
    let prior = s.hash();
    let failure = s.step(&execution).err().unwrap();
    assert!(failure.to_string().contains("ledger"));
    assert_eq!(s.hash(), prior);
    let path =
        std::env::temp_dir().join(format!("genesis-{}-ledger-test.json", std::process::id()));
    persistence::fault(&path, &s, &failure.to_string())?;
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    assert!(v["halt"] == true && v["committed"] == 0);
    std::fs::remove_file(path)?;
    Ok(())
}
#[test]
fn sparse_world_runs_without_structures() -> Result<()> {
    let mut c = Core::new(567, 32);
    let start = c.clone();
    let exec = exec_control()?;
    assert!(c.pages.is_empty());
    assert_eq!(c.ledger.stock.pool[5], 0);
    for _ in 0..512 {
        c.step(&exec)?;
        c.reconcile()?;
    }
    assert_ne!(c.cells, start.cells);
    assert!(c.ledger.absorbed > 0 && c.ledger.heat > 0);
    assert_eq!(c.ledger.residuals(), [0, 0]);
    Ok(())
}
#[test]
fn wear_dormancy_reactivation_and_return() -> Result<()> {
    let mut c = Core::new(10, 16);
    let e = exec_control()?;
    let p = 0;
    c.fixture(p, &[11], 1)?;
    c.fixture(16, &[0], 1)?;
    // An isolated resource-depletion setup transfers charge to a second
    // reservoir, without changing total energy or the standard transitions.
    let z = c.cells[p].power;
    c.cells[p].power = 0;
    c.cells[p + 1].power += z;
    c.reconcile()?;
    let r = c.step(&e)?;
    assert!(r.changes.iter().any(|v| matches!(v, Change::Sleep(1))));
    assert!(c.pages[&p].dormant);
    assert!(!c.pages[&16].dormant);
    let identity = c.pages[&p].id;
    let mut awakened = false;
    let mut expired = false;
    for _ in 0..2048 {
        let r = c.step(&e)?;
        if r.changes.iter().any(|v| matches!(v, Change::Wake(1))) {
            awakened = true;
            assert_eq!(c.pages[&p].id, identity);
        }
        if r.changes
            .iter()
            .any(|v| matches!(v, Change::Terminated { id: 2, .. }))
        {
            expired = true;
        }
    }
    assert!(awakened && expired);
    assert!(c.ledger.returned > 0);
    assert!(c.pages.values().all(|a| a.id != 2));
    c.reconcile()?;
    Ok(())
}
