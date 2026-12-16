//! Canonical compact JSON hash links. UTC time and event prose live outside
//! the simulation. An externally witnessed digest is necessary to detect a
//! substituted chain. Hashes alone cannot rule out all operator actions.
use crate::{
    beacon::hex_sha,
    manifest::{Manifest, STEP_MS},
};
use anyhow::{ensure, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::{
    io::{BufRead, BufReader},
    path::Path,
};
pub const ZERO: &str = "0000000000000000000000000000000000000000000000000000000000000000";
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Payload {
    pub previous: String,
    pub state: String,
    pub world_id: String,
    pub tick: u64,
    pub world_ms: u64,
    pub real_ms: u64,
    pub running_ms: u64,
    pub rules: String,
    pub fingerprint: String,
    pub events: Vec<String>,
    pub event_digest: String,
    pub inventory: [i64; 2],
    pub structure_count: u64,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub payload: Payload,
    pub hash: String,
}
impl Link {
    pub fn make(payload: Payload) -> Result<Self> {
        let hash = hex_sha(serde_json::to_vec(&payload)?);
        Ok(Self { payload, hash })
    }
    pub fn check(&self, m: &Manifest, previous: Option<&Link>) -> Result<()> {
        let p = &self.payload;
        ensure!(
            self.hash == hex_sha(serde_json::to_vec(p)?),
            "wrong link digest"
        );
        ensure!(
            p.world_id == m.id
                && p.fingerprint == m.rule_fingerprint
                && p.rules == m.rules
                && p.world_ms == p.tick.checked_mul(STEP_MS).unwrap_or(0),
            "wrong world or time"
        );
        if let Some(old) = previous {
            ensure!(
                p.previous == old.hash
                    && p.tick > old.payload.tick
                    && p.running_ms >= old.payload.running_ms
                    && p.real_ms >= old.payload.real_ms,
                "discontinuous chain"
            );
        } else {
            ensure!(
                p.previous == ZERO && p.tick == 0 && p.state == m.initial_hash,
                "wrong first record"
            );
        }
        Ok(())
    }
    pub fn insert(&self, db: &Connection) -> Result<()> {
        db.execute(
            "INSERT INTO links(tick,record) VALUES(?,?)",
            params![self.payload.tick, serde_json::to_string(self)?],
        )?;
        Ok(())
    }
}
pub fn check_file(path: &Path, m: &Manifest) -> Result<Link> {
    let mut last = None;
    for s in BufReader::new(std::fs::File::open(path)?).lines() {
        let next: Link = serde_json::from_str(&s?)?;
        next.check(m, last.as_ref())?;
        last = Some(next)
    }
    last.ok_or_else(|| anyhow::anyhow!("empty chain"))
}
pub fn check_db(db: &Connection, m: &Manifest, full: bool) -> Result<Link> {
    let sql = if full {
        "SELECT record FROM links ORDER BY tick"
    } else {
        "SELECT record FROM (SELECT tick,record FROM links ORDER BY tick DESC LIMIT 2) ORDER BY tick"
    };
    let mut q = db.prepare(sql)?;
    let mut last = None;
    for row in q.query_map([], |r| r.get::<_, String>(0))? {
        let next: Link = serde_json::from_str(&row?)?;
        if full || next.payload.tick == 0 || last.is_some() {
            next.check(m, last.as_ref())?;
        }
        last = Some(next)
    }
    last.ok_or_else(|| anyhow::anyhow!("empty chain"))
}
