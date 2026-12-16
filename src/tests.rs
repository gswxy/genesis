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

fn experienced(adaptive: bool, bright: bool) -> Result<Core> {
    let mut c = Core::new(207, 32);
    let here = 10 * 32 + 10;
    let there = here + 1;
    let op = if adaptive { 15 } else { 0 };
    c.fixture(here, &[9, op, 9, op, 10, 6, 11], 1)?;
    c.cells[there].height = c.cells[here].height;
    c.cells[here - 32].height = c.cells[here].height;
    c.cells[0].power += c.cells[there].power;
    c.cells[there].power = 0;
    c.cells[there].signal = if bright { 200 } else { 0 };
    c.reconcile()?;
    let exec = Execution::new(1)?;
    for _ in 0..2 {
        c.step(&exec)?;
    }
    c.cells[there].signal = 64 - c.cells[there].loose as u8;
    for _ in 0..2 {
        c.step(&exec)?;
    }
    c.reconcile()?;
    Ok(c)
}
#[test]
fn distinct_experiences_change_a_later_action_under_equal_current_input() -> Result<()> {
    let exec = Execution::new(1)?;
    let i = 10 * 32 + 10;
    for on in [true, false] {
        let mut a = experienced(on, true)?;
        let mut b = experienced(on, false)?;
        assert_eq!(a.cells, b.cells);
        assert_eq!(a.pages[&i].sensor, 64);
        assert_eq!(a.pages[&i].sensor, b.pages[&i].sensor);
        assert_eq!(a.pages[&i].facing, b.pages[&i].facing);
        let (x, y) = (a.pages[&i].memory, b.pages[&i].memory);
        if on {
            assert!(x > 0 && y < 0);
            assert_ne!(a.pages[&i].coupling, 0);
        } else {
            assert_eq!((x, y), (0, 0));
        }
        let mut observer = Detector::default();
        observer.tick = a.tick;
        let mut resumed = restore(&seal(&a, &observer)?)?.0;
        for _ in 0..2 {
            a.step(&exec)?;
            b.step(&exec)?;
            resumed.step(&exec)?;
        }
        assert!(a == resumed);
        assert_eq!(a.pages[&(i + 1)].id, 1);
        assert_eq!(b.pages[&if on { i - 32 } else { i + 1 }].id, 1);
        println!(
            "adaptation={on} last=64 memory=[{x},{y}] end=[{},{}]",
            i + 1,
            if on { i - 32 } else { i + 1 }
        );
    }
    Ok(())
}
#[test]
fn paid_input_occlusion_and_local_coupling_only() -> Result<()> {
    let e = Execution::new(2)?;
    let p = 10 * 32 + 10;
    let mut base = Core::new(42, 32);
    base.fixture(p, &[9, 9, 9, 11], 1)?;
    base.fixture(p + 32, &[9, 9, 9, 11], 1)?;
    for q in p + 1..=p + 5 {
        base.cells[q].height = base.cells[p].height;
    }
    let mut near = base.clone();
    let mut far = base.clone();
    let mut wall = base.clone();
    near.cells[p + 2].signal = 200;
    far.cells[p + 4].signal = 200;
    wall.cells[p + 1].height = if wall.cells[p].height > 127 { 0 } else { 255 };
    for c in [&mut base, &mut near, &mut wall, &mut far] {
        c.step(&e)?;
        c.reconcile()?;
    }
    assert_eq!(base.pages[&p].sensor, far.pages[&p].sensor);
    assert!(near.pages[&p].sensor > base.pages[&p].sensor);
    assert_eq!(near.pages[&(p + 32)], base.pages[&(p + 32)]);
    assert_eq!(wall.pages[&p].sensor, 0);
    assert!(wall.pages[&p].power > base.pages[&p].power);
    Ok(())
}
#[test]
fn symbols_do_not_transfer_personal_memory() -> Result<()> {
    let mut c = Core::new(8, 64);
    let i = place(&mut c);
    c.pages.get_mut(&i).unwrap().memory = 85;
    c.pages.get_mut(&i).unwrap().coupling = 37;
    let run = c.step(&exec_control()?)?;
    assert!(run
        .changes
        .iter()
        .any(|ev| matches!(ev,Change::Write(m) if m.source==1)));
    let child = &c.pages[&(i + 1)];
    assert_eq!(
        (child.memory, child.sensor, child.coupling, child.operations),
        (0, 0, 0, 0)
    );
    assert_eq!(c.pages[&i].memory, 85);
    c.reconcile()
}
#[test]
fn environmental_legacy_outlasts_source_and_returns_matter() -> Result<()> {
    let mut c = Core::new(542, 32);
    let i = 10 * 32 + 10;
    c.cells[i + 1].height = c.cells[i].height;
    c.fixture(i, &[14, 12, 13, 11], 1)?;
    let exec = exec_control()?;
    let before = c.cells[i + 1].loose;
    c.step(&exec)?;
    assert_eq!(c.pages[&i].len, 3);
    c.step(&exec)?;
    assert_eq!(c.pages[&i].cargo, 1);
    assert_eq!(c.cells[i + 1].loose, before - 1);
    c.step(&exec)?;
    assert_eq!((c.cells[i + 1].fixed, c.cells[i + 1].trail), (1, 255));
    assert_eq!(c.pages[&i].cargo, 0);
    c.step(&exec)?;
    assert_eq!(c.pages[&i].len, 2);
    // Repeated paid cuts eventually dismantle the writer.
    for _ in 0..3 {
        c.step(&exec)?;
    }
    assert!(!c.pages.contains_key(&i));
    assert_eq!(c.cells[i + 1].trail, 255);
    for _ in 0..600 {
        c.step(&exec)?;
    }
    assert!(c.cells[i + 1].trail < 255);
    assert!(c.ledger.returned > 0);
    c.reconcile()
}
#[test]
fn collision_contention_and_finite_edges() -> Result<()> {
    let mut c = Core::new(71, 32);
    let p = 10 * 32 + 10;
    let mut e = Execution::new(8)?;
    for d in 0..4 {
        let q = c.neighbor(p, d).unwrap();
        c.fixture(q, &[6, 11], (d + 2) % 4)?;
        c.cells[q].height = c.cells[p].height;
    }
    assert!(c.neighbor(0, 0).is_none() && c.neighbor(0, 3).is_none());
    let mut other = c.clone();
    c.step(&e)?;
    e.reverse = true;
    other.step(&e)?;
    assert!(c == other);
    assert_eq!(c.ledger.moves, 1);
    assert!(c.ledger.conflicts >= 3);
    assert_eq!(c.pages.values().filter(|b| b.wear >= 3).count(), 3);
    c.reconcile()
}
