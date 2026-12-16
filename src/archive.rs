//! Single-writer, indexed histories. No user-provided SQL, dynamic ORDER BY,
//! unbounded search or remote mutations. Public readers open a read-only DB.
use crate::{
    chain::{Link, Payload, ZERO},
    manifest::{Manifest, STEP_MS},
    view,
};
use anyhow::{ensure, Context, Result};
use genesis_lattice::{
    evidence::{Change, Detector},
    Core, Run,
};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, Transaction};
use serde_json::{json, Value};
use std::{path::Path, time::Duration};
pub const SCHEMA: i64 = 4;
pub fn connect(dir: &Path, create: bool) -> Result<Connection> {
    let path = dir.join("timeline.sqlite");
    ensure!(
        create != path.exists(),
        "history already present or missing"
    );
    let mut db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(3))?;
    db.execute_batch(
        "PRAGMA journal_mode=WAL;PRAGMA synchronous=FULL; PRAGMA wal_autocheckpoint=1024;
        PRAGMA foreign_keys=ON;PRAGMA cache_size=-12288;PRAGMA temp_store=MEMORY;",
    )?;
    let mut version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if create {
        let tx = db.transaction()?;
        tx.execute_batch("CREATE TABLE meta (k TEXT PRIMARY KEY, v TEXT NOT NULL);
            CREATE TABLE links(tick INTEGER PRIMARY KEY, record TEXT NOT NULL);
            CREATE TABLE trend(tick INTEGER PRIMARY KEY, frame BLOB NOT NULL);
            CREATE TABLE entries(tick INTEGER PRIMARY KEY,events TEXT NOT NULL);
            CREATE TABLE windows(tick INTEGER PRIMARY KEY, before BLOB, at BLOB, after BLOB, terrain BLOB);
            CREATE TABLE structure(id INTEGER PRIMARY KEY, born INTEGER NOT NULL, at INTEGER NOT NULL, glyph INTEGER NOT NULL,
                source INTEGER, family INTEGER NOT NULL, depth INTEGER NOT NULL, end INTEGER, terminal BLOB);
            CREATE INDEX child ON structure(source,id);
            CREATE INDEX pedigree ON structure(family,id);
            CREATE TABLE families(id INTEGER PRIMARY KEY,born INTEGER NOT NULL,seen INTEGER NOT NULL,total INTEGER NOT NULL,current INTEGER NOT NULL);
            CREATE INDEX retired ON families(seen DESC) WHERE current=0;
            CREATE INDEX oldest ON families(id) WHERE current>0;
            CREATE TABLE traces(id INTEGER,tick INTEGER,action INTEGER,pos INTEGER,PRIMARY KEY(id,tick,action)) WITHOUT ROWID;
            CREATE TABLE witnesses(id INTEGER PRIMARY KEY,tick INTEGER NOT NULL, evidence BLOB NOT NULL);
            CREATE INDEX witness_time ON witnesses(tick);
            CREATE TABLE snapshots(tick INTEGER PRIMARY KEY,hash TEXT NOT NULL,stamp INTEGER NOT NULL,permanent INTEGER NOT NULL);
            PRAGMA user_version=1;")?;
        tx.commit()?;
        version = 1;
    }
    if version == 1 {
        // Additive archive migration only. No change to clocks, random
        // streams, lattice elements, programs or past statements.
        let tx = db.transaction()?;
        tx.execute_batch("CREATE TABLE maintenance(seq INTEGER PRIMARY KEY,stamp INTEGER,tick INTEGER,action TEXT,description TEXT);
            PRAGMA user_version=2;")?;
        tx.commit()?;
        version = 2;
    }
    if version == 2 {
        let tx = db.transaction()?;
        tx.execute_batch(
            "CREATE TABLE samples(id INTEGER PRIMARY KEY,record BLOB NOT NULL);
            PRAGMA user_version=3;",
        )?;
        tx.commit()?;
        version = 3;
    }
    if version == 3 {
        let tx = db.transaction()?;
        tx.execute_batch(
            "CREATE INDEX IF NOT EXISTS extant_depth ON structure(depth) WHERE end IS NULL;
                         PRAGMA user_version=4;",
        )?;
        tx.commit()?;
        version = 4;
    }
    ensure!(version == SCHEMA, "incompatible archive schema");
    Ok(db)
}
pub fn reader(dir: &Path) -> Result<Connection> {
    let c = Connection::open_with_flags(
        dir.join("timeline.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    c.busy_timeout(Duration::from_millis(400))?;
    c.execute_batch("PRAGMA query_only=ON;PRAGMA cache_size=-1024;")?;
    Ok(c)
}
pub fn encode(v: &impl serde::Serialize) -> Result<Vec<u8>> {
    Ok(zstd::encode_all(serde_json::to_vec(v)?.as_slice(), 2)?)
}
pub fn unpack(blob: &[u8]) -> Result<Value> {
    Ok(serde_json::from_slice(&zstd::decode_all(blob)?)?)
}
// The latest paid scan per active structure is cached and checkpointed
// together. Only its last scan is written once at retirement. More detail
// can be reconstructed with the trace command.
pub type Samples = std::collections::BTreeMap<u64, genesis_lattice::evidence::Reading>;
pub fn sample(samples: &mut Samples, step: &Run, db: Option<&Connection>) -> Result<()> {
    for datum in &step.readings {
        samples.insert(datum.id, *datum);
    }
    for (_, p) in &step.retired {
        if let (Some(reading), Some(db)) = (samples.remove(&p.id), db) {
            db.execute(
                "INSERT INTO samples VALUES(?,?)",
                params![p.id, bincode::serialize(&reading)?],
            )?;
        }
    }
    Ok(())
}
pub fn store_samples(db: &Connection, samples: &Samples, t: u64) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO samples VALUES(0,?)",
        [encode(&(t, samples))?],
    )?;
    Ok(())
}
pub fn load_samples(db: &Connection, t: u64) -> Result<Samples> {
    let blob: Option<Vec<u8>> = db
        .query_row("SELECT record FROM samples WHERE id=0", [], |r| r.get(0))
        .optional()?;
    if let Some(blob) = blob {
        let (tick, samples): (u64, Samples) = serde_json::from_value(unpack(&blob)?)?;
        ensure!(t == tick, "wrong sensor checkpoint");
        Ok(samples)
    } else {
        Ok(Samples::new())
    }
}
pub fn record(tx: &Transaction<'_>, c: &Core, d: &Detector, step: &Run) -> Result<()> {
    let t = c.tick;
    let mut insert = tx.prepare_cached(
        "INSERT INTO structure(id,born,at,glyph,source,family,depth) VALUES(?,?,?,?,?,?,?)",
    )?;
    let mut source = tx.prepare_cached("SELECT family,depth FROM structure WHERE id=?")?;
    let mut parents=tx.prepare_cached("INSERT INTO families VALUES(?,?,?,1,1) ON CONFLICT(id) DO UPDATE SET seen=excluded.seen,total=total+1,current=current+1")?;
    let mut sql = tx.prepare_cached("INSERT OR IGNORE INTO traces VALUES(?,?,?,?)")?;
    for change in &step.changes {
        match *change {
            Change::Write(m) if m.position == 0 => {
                let (root, depth) = if m.source == 0 {
                    (m.id, 0)
                } else {
                    source.query_row([m.source], |r| {
                        Ok((r.get::<_, u64>(0)?, 1 + r.get::<_, u64>(1)?))
                    })?
                };
                insert.execute(params![
                    m.id,
                    t,
                    m.to as u64,
                    m.written,
                    (m.source > 0).then_some(m.source),
                    root,
                    depth
                ])?;
                parents.execute(params![root, t, t])?;
                if m.source != 0 && m.original != m.written {
                    sql.execute(params![m.id, t, 7, m.written])?;
                }
            }
            // Local additions and transcription errors can change what
            // the first transfer left behind. Do not invent another parent.
            Change::Write(m) if m.source == 0 => {
                sql.execute(params![m.id, t, 5, m.written])?;
            }
            Change::Write(m) if m.original != m.written => {
                sql.execute(params![m.id, t, 7, m.written])?;
            }
            Change::Damage(id) => {
                sql.execute(params![id, t, 6, 0])?;
            }
            Change::Release { source, id } => {
                sql.execute(params![id, t, 8, source])?;
            }
            Change::Sleep(id) => {
                sql.execute(params![id, t, 1, 0])?;
            }
            Change::Wake(id) => {
                sql.execute(params![id, t, 2, 0])?;
            }
            Change::Move { id, to, .. } if t.is_multiple_of(16) => {
                sql.execute(params![id, t, 3, to as u64])?;
            }
            Change::Trace(id, to) => {
                sql.execute(params![id, t, 4, to as u64])?;
            }
            _ => {}
        }
    }
    if !step.retired.is_empty() {
        let mut end = tx.prepare_cached(
            "UPDATE structure SET end=?,terminal=? WHERE id=? AND end IS NULL RETURNING family",
        )?;
        let mut release = tx.prepare_cached(
            "UPDATE families SET seen=?,current=current-1 WHERE id=? AND current>0",
        )?;
        for &(cell, p) in &step.retired {
            // Small fixed record, not a full mutable snapshot per structure.
            let terminal = bincode::serialize(&(
                cell,
                p.word,
                p.len,
                p.power,
                p.cargo,
                p.wear,
                p.facing,
                p.operations,
                p.memory,
                p.coupling,
                p.dormant,
                p.pc,
                p.cursor,
                p.sensor,
                p.earlier,
            ))?;
            let root = end.query_row(params![t, terminal, p.id], |r| r.get::<_, u64>(0))?;
            ensure!(
                release.execute(params![t, root])? == 1,
                "branch count underflow"
            );
        }
    }
    for w in &d.recent {
        tx.execute(
            "INSERT INTO witnesses VALUES(?,?,?)",
            params![w.second.id, t, encode(w)?],
        )?;
    }
    Ok(())
}
pub struct Window<'a> {
    pub core: &'a Core,
    pub m: &'a Manifest,
    pub events: &'a [Value],
    pub before: Option<&'a Value>,
    pub current: &'a Value,
    pub ms: u64,
    pub running: u64,
    pub state: &'a str,
    pub prev: Option<&'a Link>,
    pub after_due: bool,
}
impl Window<'_> {
    pub fn save(&self, tx: &Transaction<'_>) -> Result<Option<Link>> {
        let c = self.core;
        let t = c.tick;
        let key = !self.events.is_empty();
        if !self.after_due && !key && !t.is_multiple_of(64) {
            return Ok(None);
        }
        let mut current = self.current.clone();
        let link = if key || t.is_multiple_of(64) {
            let names = self
                .events
                .iter()
                .map(|v| v["kind"].as_str().unwrap_or("unknown").to_owned())
                .collect::<Vec<_>>();
            let payload = Payload {
                previous: self
                    .prev
                    .map_or_else(|| ZERO.to_string(), |l| l.hash.clone()),
                state: self.state.into(),
                world_id: self.m.id.clone(),
                tick: t,
                world_ms: t * STEP_MS,
                real_ms: self.ms,
                running_ms: self.running,
                rules: self.m.rules.clone(),
                fingerprint: self.m.rule_fingerprint.clone(),
                events: names,
                event_digest: crate::beacon::hex_sha(serde_json::to_vec(self.events)?),
                inventory: [c.ledger.stock.mass(), c.ledger.stock.energy],
                structure_count: c.pages.len() as u64,
            };
            let l = Link::make(payload)?;
            l.check(self.m, self.prev)?;
            l.insert(tx)?;
            current["chain"] = l.hash.clone().into();
            current["chainStep"] = t.into();
            Some(l)
        } else {
            None
        };
        if self.after_due && t > 0 {
            ensure!(
                tx.execute(
                    "UPDATE windows SET after=? WHERE tick=? AND after IS NULL",
                    params![encode(&current)?, t - 1]
                )? == 1,
                "missing preceding marker"
            );
        }
        if key {
            let compact = &current;
            tx.execute(
                "INSERT INTO windows VALUES(?,?,?,NULL,?)",
                params![
                    t,
                    self.before.map(encode).transpose()?,
                    encode(&compact)?,
                    encode(&view::terrain(c))?
                ],
            )?;
            tx.execute(
                "INSERT INTO entries VALUES(?,?)",
                params![t, serde_json::to_string(self.events)?],
            )?;
        }
        if link.is_none() {
            return Ok(None);
        }
        let mut summary = current;
        if let Some(obj) = summary.as_object_mut() {
            obj.remove("points");
        }
        tx.execute(
            "INSERT INTO trend VALUES(?,?)",
            params![t, encode(&summary)?],
        )?;
        Ok(link)
    }
}
pub fn history(db: &Connection, t: u64) -> Result<Value> {
    let decode = |b: Option<Vec<u8>>| b.map(|bytes| unpack(&bytes)).transpose();
    let (before, at, after, terrain) = db.query_row(
        "SELECT before,at,after,terrain FROM windows WHERE tick=?",
        [t],
        |r| {
            Ok((
                r.get::<_, Option<Vec<u8>>>(0)?,
                r.get::<_, Vec<u8>>(1)?,
                r.get::<_, Option<Vec<u8>>>(2)?,
                r.get::<_, Vec<u8>>(3)?,
            ))
        },
    )?;
    Ok(
        json!({"before":decode(before)?,"at":unpack(&at)?,"after":decode(after)?,"terrain":unpack(&terrain)?}),
    )
}
pub fn journal(db: &Connection, before: u64) -> Result<Value> {
    let mut q =
        db.prepare("SELECT events FROM entries WHERE tick<? ORDER BY tick DESC LIMIT 128")?;
    let mut v = vec![];
    for row in q.query_map([before], |r| r.get::<_, String>(0))? {
        v.extend(serde_json::from_str::<Vec<Value>>(&row?)?)
    }
    Ok(Value::Array(v))
}
pub fn trend(db: &Connection, before: u64) -> Result<Value> {
    let mut q = db.prepare("SELECT frame FROM trend WHERE tick<? ORDER BY tick DESC LIMIT 128")?;
    let mut v = vec![];
    for row in q.query_map([before], |r| r.get::<_, Vec<u8>>(0))? {
        v.push(unpack(&row?)?)
    }
    v.reverse();
    Ok(Value::Array(v))
}
pub fn chain_page(db: &Connection, from: u64) -> Result<Vec<u8>> {
    let mut q = db.prepare("SELECT record FROM links WHERE tick>=? ORDER BY tick LIMIT 512")?;
    let mut payload = String::new();
    for row in q.query_map([from], |r| r.get::<_, String>(0))? {
        payload += &row?;
        payload.push('\n')
    }
    Ok(payload.into_bytes())
}
pub fn csv(db: &Connection, before: u64) -> Result<Vec<u8>> {
    let mut q = db.prepare("SELECT frame FROM trend WHERE tick<? ORDER BY tick DESC LIMIT 2048")?;
    let mut lines = vec![];
    for row in q.query_map([before], |r| r.get::<_, Vec<u8>>(0))? {
        let v = unpack(&row?)?;
        let z = &v["census"];
        let b = &v["ledger"];
        lines.push(
            [
                &v["tick"],
                &v["simSeconds"],
                &v["updatedMs"],
                &v["elapsedMs"],
                &v["structures"],
                &z["active"],
                &z["low"],
                &z["dormant"],
                &b["ended"],
                &v["chains"],
                &v["inherited"],
                &b["mass"],
                &b["stock"]["energy"],
                &b["absorbed"],
                &b["heat"],
            ]
            .into_iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join(","),
        )
    }
    lines.reverse();
    Ok(format!("step,world_seconds,utc_ms,running_ms,structures,active,low,dormant,ended,candidate_chains,inherited_edits,mass,energy,absorbed,heat\n{}\n",lines.join("\n")).into_bytes())
}
fn descriptor(row: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    Ok(
        json!({"id":row.get::<_,u64>(0)?,"born":row.get::<_,u64>(1)?,"initialCell":row.get::<_,u64>(2)?,
        "firstSymbol":row.get::<_,u8>(3)?,"parent":row.get::<_,Option<u64>>(4)?,"family":row.get::<_,u64>(5)?,
        "depth":row.get::<_,u64>(6)?,"end":row.get::<_,Option<u64>>(7)?}),
    )
}
const FIELDS: &str = "id,born,at,glyph,source,family,depth,end";
type TerminalRecord = (
    usize,
    u64,
    u8,
    u16,
    u8,
    u16,
    u8,
    u64,
    i16,
    i16,
    bool,
    u8,
    u8,
    u8,
    u8,
);
pub fn structure(db: &Connection, id: u64) -> Result<Value> {
    let mut v = db.query_row(
        &format!("SELECT {FIELDS} FROM structure WHERE id=?"),
        [id],
        descriptor,
    )?;
    if v["end"].is_number() {
        let raw: Vec<u8> =
            db.query_row("SELECT terminal FROM structure WHERE id=?", [id], |r| {
                r.get(0)
            })?;
        let (
            cell,
            word,
            n,
            power,
            cargo,
            wear,
            facing,
            operations,
            memory,
            coupling,
            dormant,
            pc,
            cursor,
            sensor,
            earlier,
        ): TerminalRecord = bincode::deserialize(&raw)?;
        let a = genesis_lattice::Page {
            id,
            word,
            len: n,
            power,
            cargo,
            wear,
            facing,
            operations,
            memory,
            coupling,
            dormant,
            pc,
            cursor,
            sensor,
            earlier,
            start: v["born"].as_u64().unwrap(),
            ..Default::default()
        };
        let mut terminal = view::record_page(
            cell,
            &a,
            v["end"].as_u64().unwrap(),
            crate::manifest::SIDE,
            true,
        );
        terminal["returnedMass"] = json!(n as u64 + cargo as u64);
        terminal["reason"] = if wear >= 960 { "wear" } else { "severed" }.into();
        v["terminal"] = terminal;
        let sample: Option<Vec<u8>> = db
            .query_row("SELECT record FROM samples WHERE id=?", [id], |r| r.get(0))
            .optional()?;
        if let Some(bytes) = sample {
            let scan: genesis_lattice::evidence::Reading = bincode::deserialize(&bytes)?;
            ensure!(scan.id == id);
            v["reading"] = json!(scan);
        }
    }
    let mut q = db.prepare(&format!(
        "SELECT {FIELDS} FROM structure WHERE source=? ORDER BY id LIMIT 128"
    ))?;
    v["children"] = Value::Array(
        q.query_map([id], descriptor)?
            .collect::<Result<Vec<_>, _>>()?,
    );
    let mut q =
        db.prepare("SELECT tick,action,pos FROM traces WHERE id=? ORDER BY tick DESC LIMIT 512")?;
    v["traces"] = json!(q
        .query_map([id], |r| Ok((
            r.get::<_, u64>(0)?,
            r.get::<_, u8>(1)?,
            r.get::<_, u64>(2)?
        )))?
        .collect::<Result<Vec<_>, _>>()?);
    let mut q=db.prepare(&format!("WITH RECURSIVE path(i,parent,d) AS (
        SELECT id,source,0 FROM structure WHERE id=? UNION ALL SELECT s.id,s.source,d+1 FROM structure s JOIN path ON s.id=path.parent WHERE d<64)
        SELECT {FIELDS} FROM structure JOIN path ON id=i WHERE d>0 ORDER BY d"))?;
    v["ancestors"] = Value::Array(
        q.query_map([id], descriptor)?
            .collect::<Result<Vec<_>, _>>()?,
    );
    if let Some(b) = db
        .query_row("SELECT evidence FROM witnesses WHERE id=?", [id], |r| {
            r.get::<_, Vec<u8>>(0)
        })
        .optional()?
    {
        v["evidence"] = unpack(&b)?;
    }
    Ok(v)
}
fn root(r: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    Ok(
        json!({"id":r.get::<_,u64>(0)?,"born":r.get::<_,u64>(1)?,"last":r.get::<_,u64>(2)?,"total":r.get::<_,u64>(3)?,"current":r.get::<_,u64>(4)?}),
    )
}
pub fn families(db: &Connection) -> Result<Value> {
    let list = |query: &str| -> Result<Value> {
        let mut q = db.prepare(query)?;
        let v = q.query_map([], root)?.collect::<Result<Vec<_>, _>>()?;
        Ok(Value::Array(v))
    };
    // This index only includes extant structures. A transfer depth counts
    // first-symbol edges, including incomplete writes, never biological generations.
    let mut q=db.prepare("SELECT depth,count(*) FROM structure INDEXED BY extant_depth WHERE end IS NULL GROUP BY depth ORDER BY depth")?;
    let counts = q
        .query_map([], |r| Ok((r.get::<_, u64>(0)?, r.get::<_, u64>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    let tick = crate::runtime::load_cursor(db)?.tick;
    Ok(
        json!({"tick":tick,"depths":counts,"oldest":list("SELECT * FROM families WHERE current>0 ORDER BY id LIMIT 64")?,
        "ended":list("SELECT * FROM families WHERE current=0 ORDER BY seen DESC LIMIT 64")?}),
    )
}
pub fn family(db: &Connection, id: u64, before: u64) -> Result<Value> {
    let mut v = db.query_row("SELECT * FROM families WHERE id=?", [id], root)?;
    let mut q = db.prepare(&format!(
        "SELECT {FIELDS} FROM structure WHERE family=? AND id<? ORDER BY id DESC LIMIT 128"
    ))?;
    v["members"] = Value::Array(
        q.query_map([id, before], descriptor)?
            .collect::<Result<Vec<_>, _>>()?,
    );
    Ok(v)
}
pub fn interventions(db: &Connection, before: u64) -> Result<Value> {
    let mut q=db.prepare("SELECT seq,stamp,tick,action,description FROM maintenance WHERE seq<? ORDER BY seq DESC LIMIT 128")?;
    let v=q.query_map([before],|r|Ok(json!({"seq":r.get::<_,u64>(0)?,"realMs":r.get::<_,u64>(1)?,"tick":r.get::<_,u64>(2)?,
        "kind":r.get::<_,String>(3)?,"description":r.get::<_,String>(4)?})))?.collect::<Result<Vec<_>,_>>()?;
    Ok(Value::Array(v))
}
pub fn log(db: &Connection, ms: u64, t: u64, code: &str, text: &str) -> Result<()> {
    db.execute(
        "INSERT INTO maintenance(stamp,tick,action,description) VALUES(?,?,?,?)",
        params![ms, t, code, text],
    )?;
    Ok(())
}
pub fn inspect(db: &Connection, full: bool, c: &Core) -> Result<()> {
    if full {
        ensure!(
            db.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0))? == "ok",
            "history integrity error"
        );
        let (all, remaining) = db.query_row(
            "SELECT COUNT(*),COALESCE(SUM(end IS NULL),0) FROM structure",
            [],
            |r| Ok((r.get::<_, u64>(0)?, r.get::<_, usize>(1)?)),
        )?;
        ensure!(
            all == c.serial && remaining == c.pages.len(),
            "register mismatch"
        );
    }
    let tip = db
        .query_row("SELECT max(id) FROM structure", [], |r| {
            r.get::<_, Option<u64>>(0)
        })
        .context("missing register")?;
    ensure!(tip.unwrap_or(0) == c.serial, "archive tip mismatch");
    Ok(())
}
