//! Single-owner world. SQLite commits the journal, time cursor and digest
//! together. Replay from a sealed checkpoint may only reach that exact cursor.
use crate::{
    archive::{self, Window},
    beacon::{hex_sha, Beacon},
    chain::{self, Link, Payload, ZERO},
    manifest::{self, atomic, now_ms, Manifest, Plan},
    view::{self, Census, Observations},
};
use anyhow::{ensure, Context, Result};
use genesis_lattice::{evidence::Detector, persistence, Core, Execution, Run};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};
#[derive(Clone, Serialize, Deserialize)]
pub struct Cursor {
    pub tick: u64,
    pub stamp: u64,
    pub elapsed: u64,
    pub hash: String,
    pub observation_hash: String,
    pub tip: String,
    pub snapshot: u64,
    pub last_saved: u64,
    pub after_due: bool,
    pub obs: Observations,
}
pub struct Session {
    pub dir: PathBuf,
    pub db: Connection,
    pub m: Manifest,
    pub c: Core,
    pub d: Detector,
    pub exec: Execution,
    pub head: Cursor,
    pub link: Link,
    pub frame: Value,
    pub samples: archive::Samples,
    pub watermark: Option<PathBuf>,
    pub mirror: Option<crate::receipts::Mirror>,
    _lock: File,
}
pub fn lock(root: &Path) -> Result<File> {
    ensure!(root.is_dir(), "data volume unavailable");
    let f = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join("writer.lock"))?;
    f.try_lock().context("world already has a writer")?;
    Ok(f)
}
fn save_cursor(db: &Connection, head: &Cursor) -> Result<()> {
    let payload = serde_json::to_string(head)?;
    db.execute("INSERT OR REPLACE INTO meta VALUES('commit',?)", [&payload])?;
    db.execute(
        "INSERT OR REPLACE INTO meta VALUES('checksum',?)",
        [hex_sha(&payload)],
    )?;
    Ok(())
}
pub fn load_cursor(db: &Connection) -> Result<Cursor> {
    let read = |key: &str| {
        db.query_row("SELECT v FROM meta WHERE k=?", [key], |r| {
            r.get::<_, String>(0)
        })
    };
    let body = read("commit")?;
    ensure!(
        hex_sha(&body) == read("checksum")?,
        "cursor checksum mismatch"
    );
    Ok(serde_json::from_str(&body)?)
}
pub fn checkpoint(root: &Path, tick: u64) -> PathBuf {
    root.join("checkpoints").join(format!("{tick:020}.bin"))
}
fn save(
    root: &Path,
    db: &Connection,
    c: &Core,
    d: &Detector,
    stamp: u64,
    permanent: bool,
) -> Result<u64> {
    let blob = persistence::seal(c, d)?;
    let (rc, rd) = persistence::restore(&blob)?;
    ensure!(
        rc == *c && bincode::serialize(&rd)? == bincode::serialize(d)?,
        "readback mismatch"
    );
    let path = checkpoint(root, c.tick);
    let checksum = hex_sha(&blob);
    if path.exists() {
        ensure!(
            hex_sha(fs::read(&path)?) == checksum,
            "existing checkpoint conflicts"
        )
    } else {
        atomic(&path, &blob)?;
    }
    db.execute("INSERT INTO snapshots VALUES(?,?,?,?) ON CONFLICT(tick) DO UPDATE SET permanent=max(permanent,excluded.permanent) WHERE hash=excluded.hash",
        params![c.tick,checksum,stamp,permanent])?;
    Ok(blob.len() as u64)
}
fn empty_link(m: &Manifest) -> Link {
    Link {
        hash: ZERO.into(),
        payload: Payload {
            previous: ZERO.into(),
            state: m.initial_hash.clone(),
            world_id: m.id.clone(),
            tick: 0,
            world_ms: 0,
            real_ms: m.created_ms,
            running_ms: 0,
            rules: m.rules.clone(),
            fingerprint: m.rule_fingerprint.clone(),
            events: vec![],
            event_digest: String::new(),
            inventory: [m.initial_mass, m.initial_energy],
            structure_count: 0,
        },
    }
}
fn blank(root: &Path) -> Result<File> {
    let lock = lock(root)?;
    for entry in fs::read_dir(root)? {
        ensure!(
            entry?.file_name() == "writer.lock",
            "nonempty volume: refusing creation"
        )
    }
    Ok(lock)
}
fn require_binding(dir: &Path, m: &Manifest) -> Result<()> {
    if m.public_origin {
        let expected =
            std::env::var("GENESIS_PLAN_SHA256").context("missing published plan pin")?;
        let anchor = PathBuf::from(
            std::env::var("GENESIS_ANCHOR").context("missing external identity anchor")?,
        );
        ensure!(
            m.plan_sha256 == expected && fs::read_to_string(anchor.join("commitment"))? == expected,
            "wrong release"
        );
        ensure!(
            fs::read_to_string(anchor.join("world-id"))? == m.id
                && fs::read_to_string(dir.join("world-id"))? == m.id,
            "volume binding mismatch"
        );
    } else {
        ensure!(
            std::env::var_os("GENESIS_PLAN_SHA256").is_none(),
            "release refuses local data"
        )
    }
    Ok(())
}
// Separate from the data mount. A stale copy of an otherwise valid volume
// must not silently undo history. The journal may lead this mark by exactly
// one committed step after a crash between the two fsyncs.
#[derive(Serialize, Deserialize)]
struct Watermark {
    world: String,
    tick: u64,
    state: String,
    link: String,
}
fn mark(path: &Path, m: &Manifest, h: &Cursor) -> Result<()> {
    manifest::json_file(
        path,
        &Watermark {
            world: m.id.clone(),
            tick: h.tick,
            state: h.hash.clone(),
            link: h.tip.clone(),
        },
    )
}
fn check_mark(path: &Path, m: &Manifest, h: &Cursor) -> Result<()> {
    let w: Watermark = manifest::read(path)?;
    ensure!(
        w.world == m.id
            && (w.tick == h.tick && w.state == h.hash && w.link == h.tip
                || w.tick.checked_add(1) == Some(h.tick)),
        "external journal position mismatch"
    );
    Ok(())
}
pub fn initial(
    root: &Path,
    local: Option<(u64, u64)>,
    launch: Option<(&Path, &Path)>,
) -> Result<Manifest> {
    let _lock = blank(root)?;
    let receipts = std::env::var_os("GENESIS_RECEIPTS").map(PathBuf::from);
    if let Some(path) = &receipts {
        ensure!(
            path.is_dir() && fs::read_dir(path)?.next().is_none(),
            "secondary volume must be empty at creation"
        );
    }
    let (plan, b, seed, interval, external) = if let Some((p, file)) = launch {
        ensure!(local.is_none());
        let p: Plan = manifest::read(p)?;
        let b: Beacon = manifest::read(file)?;
        let expected = std::env::var("GENESIS_PLAN_SHA256")?;
        ensure!(
            hex_sha(serde_json::to_vec_pretty(&p)?) == expected,
            "unexpected plan"
        );
        p.validate(&b, now_ms())?;
        let anchor = PathBuf::from(std::env::var("GENESIS_ANCHOR")?);
        ensure!(
            anchor.is_dir() && !anchor.join("world-id").exists(),
            "launch anchor already committed"
        );
        let mut pin = File::create_new(anchor.join("commitment"))?;
        pin.write_all(expected.as_bytes())?;
        pin.sync_all()?;
        File::open(&anchor)?.sync_all()?;
        (p, Some(b), None, manifest::PERIOD_MS, Some(anchor))
    } else {
        ensure!(
            std::env::var_os("GENESIS_PLAN_SHA256").is_none(),
            "pinned releases cannot initialize local trials"
        );
        let (s, dt) = local.context("missing seed")?;
        (Plan::independent(), None, Some(s), dt, None)
    };
    let (m, c, d) = manifest::create(&root.join("origin"), plan, b, seed, interval)?;
    fs::create_dir(root.join("checkpoints"))?;
    let mut db = archive::connect(root, true)?;
    let tx = db.transaction()?;
    let t = m.created_ms;
    let census = Census::count(&c);
    let mut obs = Observations::default();
    let events = obs.events(&c, &d, &census, &Run::default());
    let mut f = view::stamp(
        view::summary(&c, &d, &census, &obs),
        &m,
        t,
        0,
        &empty_link(&m),
    );
    f["stateHash"] = m.initial_hash.clone().into();
    f["points"] = json!([]);
    let link = Window {
        core: &c,
        m: &m,
        events: &events,
        before: None,
        current: &f,
        ms: t,
        running: 0,
        state: &m.initial_hash,
        prev: None,
        after_due: false,
    }
    .save(&tx)?
    .unwrap();
    save(root, &tx, &c, &d, t, true)?;
    archive::store_samples(&tx, &archive::Samples::new(), 0)?;
    let head = Cursor {
        tick: 0,
        stamp: t,
        elapsed: 0,
        hash: m.initial_hash.clone(),
        observation_hash: hex_sha(bincode::serialize(&d)?),
        tip: link.hash.clone(),
        snapshot: 0,
        last_saved: t,
        after_due: true,
        obs,
    };
    save_cursor(&tx, &head)?;
    archive::log(&tx, t, 0, "genesis", "首次创建，无预植符号或个体。")?;
    tx.commit()?;
    atomic(&root.join("world-id"), m.id.as_bytes())?;
    if let Some(path) = receipts {
        crate::receipts::Mirror::create(&path, &m, &head)?;
        atomic(&root.join("requires-receipts"), m.id.as_bytes())?;
    }
    if let Some(anchor) = external {
        atomic(&anchor.join("world-id"), m.id.as_bytes())?;
        mark(&anchor.join("position.json"), &m, &head)?;
    }
    require_binding(root, &m)?;
    Ok(m)
}
impl Session {
    pub fn open(dir: PathBuf, workers: usize, serve: bool, full: bool) -> Result<Self> {
        ensure!(
            dir.join("world-id").is_file() && dir.join("timeline.sqlite").is_file(),
            "missing volume, identity or history"
        );
        let guard = lock(&dir)?;
        let (m, _, _) = manifest::verify(&dir.join("origin"))?;
        ensure!(
            fs::read_to_string(dir.join("world-id"))? == m.id,
            "wrong volume identity"
        );
        if serve {
            require_binding(&dir, &m)?;
            ensure!(
                !dir.join("halt.json").exists()
                    && !dir.join("isolated-reconstruction.json").exists(),
                "halt evidence present, investigate before resuming"
            );
        }
        let db = archive::connect(&dir, false)?;
        let head = load_cursor(&db)?;
        let watermark = if serve && m.public_origin {
            let path = PathBuf::from(std::env::var("GENESIS_ANCHOR")?).join("position.json");
            check_mark(&path, &m, &head)?;
            Some(path)
        } else {
            None
        };
        let link = chain::check_db(&db, &m, full)?;
        ensure!(
            link.hash == head.tip
                && link.payload.tick <= head.tick
                && head.tick - link.payload.tick < 64
                && (head.tick != link.payload.tick || head.hash == link.payload.state)
                && head.snapshot <= head.tick
                && head.tick - head.snapshot <= 160,
            "history tip mismatch"
        );
        let hash: String = db.query_row(
            "SELECT hash FROM snapshots WHERE tick=?",
            [head.snapshot],
            |r| r.get(0),
        )?;
        let blob = fs::read(checkpoint(&dir, head.snapshot))?;
        ensure!(hash == hex_sha(&blob), "checkpoint file mismatch");
        let (mut c, mut d) = persistence::restore(&blob)?;
        ensure!(
            c.tick == head.snapshot
                && c.tick <= head.tick
                && c.seed.to_string() == m.seed
                && c.side == m.side,
            "checkpoint mismatch"
        );
        let mut samples = archive::load_samples(&db, head.snapshot)?;
        let exec = Execution::new(workers)?;
        while c.tick < head.tick {
            let run = c.step(&exec)?;
            d.observe(&c, &run)?;
            archive::sample(&mut samples, &run, None)?;
        }
        c.reconcile()?;
        ensure!(
            c.hash() == head.hash && hex_sha(bincode::serialize(&d)?) == head.observation_hash,
            "replay mismatch"
        );
        archive::inspect(&db, full, &c)?;
        let mut frame = view::stamp(
            view::summary(&c, &d, &Census::count(&c), &head.obs),
            &m,
            head.stamp,
            head.elapsed,
            &link,
        );
        frame["points"] = json!(view::points(&c));
        frame["stateHash"] = head.hash.clone().into();
        let mirror = if serve {
            let path = std::env::var_os("GENESIS_RECEIPTS").map(PathBuf::from);
            ensure!(
                path.is_some() == dir.join("requires-receipts").is_file(),
                "secondary volume configuration mismatch"
            );
            path.map(|p| crate::receipts::Mirror::resume(&p, &m, &head))
                .transpose()?
        } else {
            None
        };
        if let Some(path) = &watermark {
            mark(path, &m, &head)?;
        }
        Ok(Self {
            samples,
            mirror,
            watermark,
            dir,
            db,
            m,
            c,
            d,
            exec,
            head,
            link,
            frame,
            _lock: guard,
        })
    }
    pub fn advance(&mut self, stamp: u64, elapsed: u64) -> Result<()> {
        ensure!(
            stamp >= self.head.stamp && elapsed >= self.head.elapsed,
            "clock regression"
        );
        ensure!(
            self.c.tick <= (i64::MAX as u64 / manifest::STEP_MS) - 2
                && self.c.serial < i64::MAX as u64 - 1_000_000,
            "storage counter limit"
        );
        let r = self.c.step(&self.exec)?;
        self.d.observe(&self.c, &r)?;
        let t = self.c.tick;
        let z = Census::count(&self.c);
        let mut obs = self.head.obs.clone();
        let events = obs.events(&self.c, &self.d, &z, &r);
        let mut frame = view::stamp(
            view::summary(&self.c, &self.d, &z, &obs),
            &self.m,
            stamp,
            elapsed,
            &self.link,
        );
        frame["points"] = json!(view::points(&self.c));
        let hash = self.c.hash();
        frame["stateHash"] = hash.clone().into();
        let tx = self.db.transaction()?;
        archive::record(&tx, &self.c, &self.d, &r)?;
        archive::sample(&mut self.samples, &r, Some(&tx))?;
        let new = Window {
            core: &self.c,
            m: &self.m,
            events: &events,
            before: Some(&self.frame),
            current: &frame,
            ms: stamp,
            running: elapsed,
            state: &hash,
            prev: Some(&self.link),
            after_due: self.head.after_due,
        }
        .save(&tx)?;
        let mut next = Cursor {
            tick: t,
            stamp,
            elapsed,
            hash,
            observation_hash: hex_sha(bincode::serialize(&self.d)?),
            tip: self.link.hash.clone(),
            snapshot: self.head.snapshot,
            last_saved: self.head.last_saved,
            after_due: !events.is_empty(),
            obs,
        };
        if let Some(ref link) = new {
            next.tip = link.hash.clone();
            frame["chain"] = link.hash.clone().into();
            frame["chainStep"] = t.into();
        }
        // Keep origin, early witnesses, and one anchor every 32 world days.
        let keep = t.is_multiple_of(8192)
            || events.iter().any(|e| {
                !matches!(
                    e["kind"].as_str(),
                    Some("period" | "extent" | "local_absence")
                )
            });
        let save_due =
            keep || stamp.saturating_sub(next.last_saved) >= 900000 || t - next.snapshot >= 160;
        if save_due {
            save(&self.dir, &tx, &self.c, &self.d, stamp, keep)?;
            archive::store_samples(&tx, &self.samples, t)?;
            next.snapshot = t;
            next.last_saved = stamp;
        }
        save_cursor(&tx, &next)?;
        tx.commit()?;
        if let Some(link) = new {
            self.link = link
        }
        self.head = next;
        if let Some(book) = &mut self.mirror {
            book.append(&self.m, &self.head)?;
        }
        if let Some(path) = &self.watermark {
            mark(path, &self.m, &self.head)?;
        }
        self.frame = frame;
        if save_due {
            self.prune()?;
        }
        Ok(())
    }
    pub fn backup(&mut self, reason: &str) -> Result<u64> {
        let now = now_ms();
        let mut head = self.head.clone();
        head.snapshot = self.c.tick;
        head.last_saved = now;
        let tx = self.db.transaction()?;
        let n = save(&self.dir, &tx, &self.c, &self.d, now, false)?;
        archive::store_samples(&tx, &self.samples, self.c.tick)?;
        save_cursor(&tx, &head)?;
        archive::log(&tx, now, self.c.tick, "checkpoint", reason)?;
        tx.commit()?;
        self.head = head;
        Ok(n)
    }
    fn prune(&mut self) -> Result<()> {
        let mut remove = vec![];
        let mut days = std::collections::BTreeSet::new();
        {
            let mut q = self
                .db
                .prepare("SELECT tick,stamp FROM snapshots WHERE permanent=0 ORDER BY tick DESC")?;
            for (i, row) in q
                .query_map([], |r| Ok((r.get::<_, u64>(0)?, r.get::<_, u64>(1)?)))?
                .enumerate()
            {
                let (t, stamp) = row?;
                let age = self.head.stamp.saturating_sub(stamp) / 1000;
                if t == self.head.snapshot || i < 4 || age < 86400 {
                    continue;
                }
                let width = if age <= 604800 { 3600 } else { 86400 };
                if age > 90 * 86400 || !days.insert((width, stamp / 1000 / width)) {
                    remove.push(t)
                }
            }
        }
        for t in remove {
            ensure!(t != 0 && t < self.head.tick);
            if self
                .db
                .execute("DELETE FROM snapshots WHERE tick=? AND permanent=0", [t])?
                == 1
            {
                fs::remove_file(checkpoint(&self.dir, t))?;
            }
        }
        Ok(())
    }
    pub fn report(&self) -> Value {
        json!({"id":self.m.id,"public":self.m.public_origin,"tick":self.head.tick,"hash":self.head.hash,"chain":self.link.hash,
            "checkpoint":self.head.snapshot,"created":self.m.created_utc,"worldSeconds":self.frame["simSeconds"],"elapsedMs":self.head.elapsed,
            "structures":self.c.pages.len(),"ledger":self.c.ledger,"residuals":self.c.ledger.residuals(),"chains":self.d.chains})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Temporary(PathBuf);
    impl Temporary {
        fn new(name: &str) -> Result<Self> {
            let dir = std::env::temp_dir().join(format!(
                "genesis-test-{name}-{}-{}",
                std::process::id(),
                now_ms()
            ));
            fs::create_dir(&dir)?;
            Ok(Self(dir))
        }
    }
    impl Drop for Temporary {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn position_rejects_substitution_or_reverse_motion() -> Result<()> {
        let root = Temporary::new("watermark")?;
        let m = initial(&root.0, Some((177, 100)), None)?;
        let db = archive::reader(&root.0)?;
        let mut h = load_cursor(&db)?;
        let file = root.0.join("position.json");
        assert!(check_mark(&file, &m, &h).is_err());
        mark(&file, &m, &h)?;
        check_mark(&file, &m, &h)?;
        let mut other = m.clone();
        other.id = "different".into();
        assert!(check_mark(&file, &other, &h).is_err());
        let hash = h.hash.clone();
        h.hash = ZERO.into();
        assert!(check_mark(&file, &m, &h).is_err());
        h.hash = hash;
        h.tick = 1;
        check_mark(&file, &m, &h)?;
        h.tick = 2;
        assert!(check_mark(&file, &m, &h).is_err());
        mark(&file, &m, &h)?;
        h.tick = 1;
        assert!(check_mark(&file, &m, &h).is_err());
        Ok(())
    }
    #[test]
    fn crash_between_primary_and_secondary_can_leave_one_commit() -> Result<()> {
        let root = Temporary::new("commit")?;
        let book = Temporary::new("mirror")?;
        let m = initial(&root.0, Some((545, 100)), None)?;
        let mut s = Session::open(root.0.clone(), 1, false, true)?;
        crate::receipts::Mirror::create(&book.0, &m, &s.head)?;
        s.advance(m.created_ms + 100, 100)?;
        drop(crate::receipts::Mirror::resume(&book.0, &m, &s.head)?);
        drop(crate::receipts::Mirror::resume(&book.0, &m, &s.head)?);
        s.advance(m.created_ms + 200, 200)?;
        s.advance(m.created_ms + 300, 300)?;
        assert!(crate::receipts::Mirror::resume(&book.0, &m, &s.head).is_err());
        Ok(())
    }
    #[test]
    fn maintenance_cannot_erase_early_history_or_permanent_anchors() -> Result<()> {
        let root = Temporary::new("retention")?;
        initial(&root.0, Some((777, 100)), None)?;
        let mut s = Session::open(root.0.clone(), 2, false, true)?;
        for i in 1..=12 {
            s.advance(s.m.created_ms + i * 86400000, i * 100)?;
            s.backup("retention test")?;
        }
        let count = |s: &Session| {
            s.db.query_row(
                "SELECT count(*) FROM snapshots WHERE permanent=1",
                [],
                |r| r.get::<_, u64>(0),
            )
        };
        let first = count(&s)?;
        s.head.stamp += 100 * 86400000;
        s.prune()?;
        assert_eq!(count(&s)?, first);
        assert!(checkpoint(&s.dir, 0).exists());
        assert!(checkpoint(&s.dir, s.head.snapshot).exists());
        assert_eq!(
            s.db.query_row(
                "SELECT count(*) FROM snapshots WHERE permanent=0",
                [],
                |r| r.get::<_, u64>(0)
            )?,
            4
        );
        Ok(())
    }
}
