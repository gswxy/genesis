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
use serde_json::Value;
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
    fn check_payload(&self, m: &Manifest) -> Result<()> {
        let p = &self.payload;
        ensure!(
            self.hash == hex_sha(serde_json::to_vec(p)?),
            "wrong link digest"
        );
        ensure!(
            p.world_id == m.id
                && p.fingerprint == m.rule_fingerprint
                && p.rules == m.rules
                && Some(p.world_ms) == p.tick.checked_mul(STEP_MS)
                && p.inventory[0] == m.initial_mass
                && p.inventory[1] >= 0
                && p.real_ms >= m.created_ms
                && p.structure_count <= (m.side * m.side) as u64
                && p.state.len() == 64
                && hex::decode(&p.state).is_ok()
                && (p.tick.is_multiple_of(64) || !p.events.is_empty()),
            "wrong world or time"
        );
        Ok(())
    }
    pub fn check(&self, m: &Manifest, previous: Option<&Link>) -> Result<()> {
        self.check_payload(m)?;
        let p = &self.payload;
        if let Some(old) = previous {
            ensure!(
                p.previous == old.hash
                    && p.tick > old.payload.tick
                    && p.tick <= (old.payload.tick / 64 + 1) * 64
                    && p.running_ms >= old.payload.running_ms
                    && p.real_ms >= old.payload.real_ms,
                "discontinuous chain"
            );
        } else {
            ensure!(
                p.previous == ZERO
                    && p.tick == 0
                    && p.state == m.initial_hash
                    && p.running_ms == 0
                    && p.real_ms == m.created_ms
                    && p.inventory[1] == m.initial_energy
                    && p.structure_count == 0,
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
        "SELECT tick,record FROM links ORDER BY tick"
    } else {
        "SELECT tick,record FROM (SELECT tick,record FROM links ORDER BY tick DESC LIMIT 2) ORDER BY tick"
    };
    let mut q = db.prepare(sql)?;
    let mut source = db.prepare("SELECT t.frame,COALESCE(e.events,'[]') FROM trend t LEFT JOIN entries e USING(tick) WHERE t.tick=?")?;
    let mut last = None;
    for row in q.query_map([], |r| Ok((r.get::<_, u64>(0)?, r.get::<_, String>(1)?)))? {
        let (at, raw) = row?;
        let next: Link = serde_json::from_str(&raw)?;
        let p = &next.payload;
        ensure!(at == p.tick, "record stored under wrong step");
        if full || next.payload.tick == 0 || last.is_some() {
            next.check(m, last.as_ref())?;
        } else {
            next.check_payload(m)?;
        }
        let (compressed, text): (Vec<u8>, String) =
            source.query_row([at], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let events: Vec<Value> = serde_json::from_str(&text)?;
        ensure!(
            events.len() == p.events.len()
                && events
                    .iter()
                    .zip(&p.events)
                    .all(|(e, name)| e["tick"] == at && e["kind"] == name.as_str())
                && hex_sha(serde_json::to_vec(&events)?) == p.event_digest,
            "event digest mismatch at {at}"
        );
        let v = crate::archive::unpack(&compressed)?;
        ensure!(
            v["tick"] == at
                && v["worldId"] == m.id
                && v["chain"] == next.hash
                && v["chainStep"] == at
                && v["stateHash"] == p.state
                && v["elapsedMs"] == p.running_ms
                && v["updatedMs"] == p.real_ms
                && v["structures"] == p.structure_count
                && v["ledger"]["mass"] == p.inventory[0]
                && v["ledger"]["stock"]["energy"] == p.inventory[1]
                && v["residual"] == serde_json::json!([0, 0]),
            "trend mismatch at {at}"
        );
        last = Some(next)
    }
    if full {
        ensure!(!db.query_row("SELECT EXISTS(SELECT 1 FROM entries e LEFT JOIN links l USING(tick) WHERE l.tick IS NULL)
            OR EXISTS(SELECT 1 FROM trend t LEFT JOIN links l USING(tick) WHERE l.tick IS NULL)",[],|r|r.get::<_,bool>(0))?,
            "orphan history record");
    }
    last.ok_or_else(|| anyhow::anyhow!("empty chain"))
}
