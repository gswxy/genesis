//! Optional second-device commit receipts. A receipt is written only AFTER
//! the primary transaction. No external input enters the transition rules.
use crate::{
    archive,
    beacon::hex_sha,
    chain::ZERO,
    manifest::{self, Manifest},
    runtime::{Cursor, Session},
};
use anyhow::{ensure, Result};
use rusqlite::{params, Connection, OpenFlags};
use serde::Serialize;
use std::{fs, path::Path, time::Duration};

pub struct Mirror {
    db: Connection,
    last: String,
}
#[derive(Serialize)]
struct Receipt {
    tick: u64,
    stamp: u64,
    elapsed: u64,
    state: String,
    detector: String,
    tip: String,
}
impl From<&Cursor> for Receipt {
    fn from(h: &Cursor) -> Self {
        Self {
            tick: h.tick,
            stamp: h.stamp,
            elapsed: h.elapsed,
            state: h.hash.clone(),
            detector: h.observation_hash.clone(),
            tip: h.tip.clone(),
        }
    }
}
impl Receipt {
    fn digest(&self, id: &str, prev: &str) -> Result<String> {
        Ok(hex_sha(serde_json::to_vec(&(id, prev, self))?))
    }
}
fn open(path: &Path, new: bool, writable: bool) -> Result<Connection> {
    ensure!(path.is_dir(), "missing secondary volume");
    let file = path.join("receipts.sqlite");
    if new {
        ensure!(
            fs::read_dir(path)?.next().is_none(),
            "secondary volume already used"
        );
        fs::File::create_new(&file)?.sync_all()?;
        fs::File::open(path)?.sync_all()?;
    }
    let db = Connection::open_with_flags(
        file,
        if writable {
            OpenFlags::SQLITE_OPEN_READ_WRITE
        } else {
            OpenFlags::SQLITE_OPEN_READ_ONLY
        },
    )?;
    db.busy_timeout(Duration::from_secs(3))?;
    if writable {
        db.execute_batch("PRAGMA journal_mode=WAL;PRAGMA synchronous=FULL;PRAGMA wal_autocheckpoint=1024;PRAGMA cache_size=-2048;")?;
    } else {
        db.execute_batch("PRAGMA query_only=ON; BEGIN DEFERRED;")?;
    }
    Ok(db)
}
fn at(db: &Connection, t: u64) -> Result<(Receipt, String)> {
    Ok(db.query_row(
        "SELECT stamp,elapsed,state,detector,tip,digest FROM positions WHERE tick=?",
        [t],
        |r| {
            let get = |i| r.get::<_, Vec<u8>>(i).map(hex::encode);
            Ok((
                Receipt {
                    tick: t,
                    stamp: r.get(0)?,
                    elapsed: r.get(1)?,
                    state: get(2)?,
                    detector: get(3)?,
                    tip: get(4)?,
                },
                get(5)?,
            ))
        },
    )?)
}
fn last(db: &Connection, m: &Manifest) -> Result<u64> {
    let (id, fingerprint): (String, String) =
        db.query_row("SELECT id,rules FROM identity", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    ensure!(
        id == m.id && fingerprint == m.rule_fingerprint,
        "foreign receipt book"
    );
    Ok(db.query_row("SELECT MAX(tick) FROM positions", [], |r| r.get(0))?)
}
fn match_cursor(db: &Connection, id: &str, h: &Cursor) -> Result<String> {
    let prev = if h.tick > 0 {
        at(db, h.tick - 1)?.1
    } else {
        ZERO.into()
    };
    let (current, digest) = at(db, h.tick)?;
    ensure!(
        current.digest(id, &prev)? == digest && Receipt::from(h).digest(id, &prev)? == digest,
        "secondary commit mismatch at {}",
        h.tick
    );
    Ok(digest)
}

impl Mirror {
    pub fn create(path: &Path, m: &Manifest, h: &Cursor) -> Result<()> {
        ensure!(h.tick == 0);
        let db = open(path, true, true)?;
        db.execute_batch("CREATE TABLE identity(id TEXT PRIMARY KEY,rules TEXT NOT NULL);
          CREATE TABLE positions(tick INTEGER PRIMARY KEY,stamp INTEGER NOT NULL,elapsed INTEGER NOT NULL,
          state BLOB NOT NULL,detector BLOB NOT NULL,tip BLOB NOT NULL,digest BLOB NOT NULL);PRAGMA user_version=1;")?;
        db.execute(
            "INSERT INTO identity VALUES(?,?)",
            params![m.id, m.rule_fingerprint],
        )?;
        let mut book = Self {
            db,
            last: ZERO.into(),
        };
        book.append(m, h)?;
        Ok(())
    }
    pub fn resume(path: &Path, m: &Manifest, h: &Cursor) -> Result<Self> {
        let db = open(path, false, true)?;
        let n = last(&db, m)?;
        ensure!(
            n == h.tick || n.checked_add(1) == Some(h.tick),
            "stale primary or missing secondary commits"
        );
        if n == h.tick {
            let last = match_cursor(&db, &m.id, h)?;
            return Ok(Self { db, last });
        }
        // Recovery of the single possible gap between two fsyncs, only
        // after the full primary cursor has been independently replayed.
        let prev = if n == 0 {
            ZERO.into()
        } else {
            at(&db, n - 1)?.1
        };
        let (r, digest) = at(&db, n)?;
        ensure!(r.digest(&m.id, &prev)? == digest && r.stamp <= h.stamp && r.elapsed <= h.elapsed);
        let mut book = Self { db, last: digest };
        book.append(m, h)?;
        Ok(book)
    }
    pub fn append(&mut self, m: &Manifest, h: &Cursor) -> Result<()> {
        let r = Receipt::from(h);
        let digest = r.digest(&m.id, &self.last)?;
        self.db.execute(
            "INSERT INTO positions VALUES(?,?,?,?,?,?,?)",
            params![
                r.tick,
                r.stamp,
                r.elapsed,
                hex::decode(&r.state)?,
                hex::decode(&r.detector)?,
                hex::decode(&r.tip)?,
                hex::decode(&digest)?
            ],
        )?;
        self.last = digest;
        Ok(())
    }
}
/// Only on a disposable, already verified, non-serving clone. Stop at
/// the last durable receipt, never at an operator-selected future date.
pub fn recover(copy: &Path, secondary: &Path, workers: usize) -> Result<serde_json::Value> {
    ensure!(
        std::env::var_os("GENESIS_ANCHOR").is_none()
            && std::env::var_os("GENESIS_PLAN_SHA256").is_none()
            && std::env::var_os("GENESIS_RECEIPTS").is_none(),
        "use an isolated copy without live bindings"
    );
    let mut s = Session::open(copy.into(), workers, false, false)?;
    let db = open(secondary, false, false)?;
    let target = last(&db, &s.m)?;
    let start = s.head.tick;
    ensure!(target >= start, "receipt book is older than the copy");
    let mut digest = match_cursor(&db, &s.m.id, &s.head)?;
    let flag = copy.join("isolated-reconstruction.json");
    fs::File::create_new(&flag)?;
    manifest::json_file(
        &flag,
        &serde_json::json!({"from":start,"through":target,"verified":false}),
    )?;
    for t in start + 1..=target {
        let (r, expected) = at(&db, t)?;
        ensure!(
            r.digest(&s.m.id, &digest)? == expected,
            "damaged secondary receipt at {t}"
        );
        s.advance(r.stamp, r.elapsed)?;
        ensure!(
            Receipt::from(&s.head).digest(&s.m.id, &digest)? == expected,
            "state divergence at {t}"
        );
        digest = expected;
    }
    s.backup("隔离副本仅按异卷已提交记录复核。")?;
    archive::log(
        &s.db,
        manifest::now_ms(),
        target,
        "reconstruction",
        "隔离恢复副本，未连接正式计算服务。",
    )?;
    let mut report = s.report();
    report["from"] = start.into();
    report["verified"] = true.into();
    manifest::json_file(&flag, &report)?;
    Ok(report)
}
