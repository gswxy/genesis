//! The public genesis package is immutable. Changes to the runtime, browser
//! or evidence detector do not rewrite the first recorded world.
use crate::beacon::{self, hex_sha, Beacon};
use anyhow::{ensure, Context, Result};
use chrono::{DateTime, FixedOffset, SecondsFormat, Utc};
use genesis_lattice::{
    evidence::{Detector, CLASSIFIER},
    persistence, Core, RULES,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
pub const CONFIG: &[u8] = include_bytes!("../config/rules.json");
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const STEP_MS: u64 = 337500;
pub const PERIOD_MS: u64 = 11250;
pub const SIDE: usize = 256;
pub const TOOLS: &str = "https://github.com/gswxy/genesis";
pub const ARCHIVE: &[&str] = &[
    "world.json",
    "rules.json",
    "plan.json",
    "beacon.json",
    "initial.bin",
    "terrain.csv",
    "SHA256SUMS",
];
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
pub fn utc(ms: u64) -> String {
    DateTime::<Utc>::from_timestamp_millis(ms as i64)
        .unwrap()
        .to_rfc3339_opts(SecondsFormat::Millis, true)
}
pub fn beijing(ms: u64) -> String {
    DateTime::<Utc>::from_timestamp_millis(ms as i64)
        .unwrap()
        .with_timezone(&FixedOffset::east_opt(8 * 3600).unwrap())
        .to_rfc3339_opts(SecondsFormat::Millis, false)
}
pub fn atomic(path: &Path, raw: &[u8]) -> Result<()> {
    let p = path.with_extension("pending");
    let mut file = fs::File::create(&p)?;
    file.write_all(raw)?;
    file.sync_all()?;
    fs::rename(p, path)?;
    fs::File::open(path.parent().context("missing parent")?)?.sync_all()?;
    Ok(())
}
pub fn json_file(path: &Path, value: &impl Serialize) -> Result<()> {
    atomic(path, &serde_json::to_vec_pretty(value)?)
}
pub fn read<T: DeserializeOwned>(path: &Path) -> Result<T> {
    serde_json::from_slice(&fs::read(path).with_context(|| format!("reading {}", path.display()))?)
        .context("invalid document")
}
pub fn fingerprint() -> String {
    let mut h = Sha256::new();
    for data in [
        CONFIG,
        include_bytes!("lib.rs").as_slice(),
        include_bytes!("dynamics.rs").as_slice(),
        include_bytes!("settlement.rs").as_slice(),
        include_bytes!("../Cargo.lock").as_slice(),
    ] {
        h.update((data.len() as u64).to_be_bytes());
        h.update(data);
    }
    hex::encode(h.finalize())
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Plan {
    pub version: String,
    pub commit: String,
    pub source_sha256: String,
    pub rules: String,
    pub fingerprint: String,
    pub config_sha256: String,
    pub round: u64,
    pub scheduled_utc: String,
    pub chain: String,
    pub beacon_key: String,
    pub derivation: String,
    pub announced_ms: u64,
}
impl Plan {
    pub fn make(commit: String, source_sha256: String, round: u64) -> Result<Self> {
        ensure!(
            commit.len() == 40
                && hex::decode(&commit).is_ok()
                && source_sha256.len() == 64
                && hex::decode(&source_sha256).is_ok(),
            "invalid release identifiers"
        );
        let mut p = Self::independent();
        p.commit = commit;
        p.source_sha256 = source_sha256;
        p.round = round;
        p.announced_ms = now_ms();
        let scheduled = p.schedule()?;
        ensure!(
            scheduled > p.announced_ms + 90000,
            "the public commitment requires a future round"
        );
        p.scheduled_utc = utc(scheduled);
        Ok(p)
    }
    pub fn independent() -> Self {
        Self{version:VERSION.into(),commit:"local".into(),source_sha256:String::new(),rules:RULES.into(),fingerprint:fingerprint(),config_sha256:hex_sha(CONFIG),round:0,
            scheduled_utc:String::new(),chain:beacon::CHAIN.into(),beacon_key:beacon::KEY.into(),announced_ms:0,
            derivation:"first 8 bytes, big-endian, of SHA256(ASCII(GENESIS/v1/quicknet) || 00 || BE64(round) || SHA256(decoded signature))".into()}
    }
    fn schedule(&self) -> Result<u64> {
        ensure!((1..1_000_000_000).contains(&self.round));
        Ok((beacon::FIRST + beacon::PERIOD * (self.round - 1)) * 1000)
    }
    pub fn validate(&self, b: &Beacon, when: u64) -> Result<u64> {
        let expected = Self::independent();
        ensure!(
            self.fingerprint == expected.fingerprint
                && self.version == expected.version
                && self.config_sha256 == expected.config_sha256
                && self.rules == RULES,
            "plan/rules mismatch"
        );
        ensure!(
            self.beacon_key == beacon::KEY
                && self.chain == beacon::CHAIN
                && self.derivation == expected.derivation,
            "wrong beacon"
        );
        ensure!(
            self.commit.len() == 40
                && hex::decode(&self.commit).is_ok()
                && self.source_sha256.len() == 64
                && hex::decode(&self.source_sha256).is_ok(),
            "plan identifiers"
        );
        let scheduled = self.schedule()?;
        ensure!(
            self.announced_ms < scheduled
                && scheduled - self.announced_ms > 90000
                && self.scheduled_utc == utc(scheduled)
                && scheduled <= when,
            "beacon timing mismatch"
        );
        b.verify(self.round)
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub id: String,
    pub created_ms: u64,
    pub created_utc: String,
    pub created_beijing: String,
    pub public_origin: bool,
    pub release: String,
    pub commit: String,
    pub source_sha256: String,
    pub rules: String,
    pub rule_fingerprint: String,
    pub config_sha256: String,
    pub plan_sha256: String,
    pub classifier: String,
    pub seed: String,
    pub rng: String,
    pub round: u64,
    pub initial_hash: String,
    pub snapshot_sha256: String,
    pub terrain_sha256: String,
    pub side: usize,
    pub step_world_ms: u64,
    pub step_real_ms: u64,
    pub initial_mass: i64,
    pub initial_energy: i64,
    pub initial_structures: u64,
    pub initial_life: u64,
    pub origin_status: String,
    pub source: String,
}
fn terrain_csv(c: &Core) -> Vec<u8> {
    let mut buf =
        b"x,y,height,subsurface,surface,mobile,free,debris,external,available_energy,local_light\n"
            .to_vec();
    for (i, b) in c.cells.iter().enumerate() {
        writeln!(
            &mut buf,
            "{},{},{},{},{},{},{},{},{},{},{}",
            i % c.side,
            i / c.side,
            b.height,
            b.bed,
            b.soil,
            b.fluid,
            b.loose,
            b.waste,
            b.fixed,
            b.power,
            c.sun(0, i)
        )
        .unwrap()
    }
    buf
}
fn identity(when: u64, plan: &str, state: &str) -> String {
    hex_sha(format!("GENESIS/1/{when}/{plan}/{state}"))[..32].to_owned()
}
fn checksums(folder: &Path) -> Result<String> {
    let mut out = String::new();
    for name in ARCHIVE.iter().filter(|&&n| n != "SHA256SUMS") {
        out.push_str(&format!(
            "{}  {name}\n",
            hex_sha(fs::read(folder.join(name))?)
        ));
    }
    Ok(out)
}
pub fn create(
    folder: &Path,
    plan: Plan,
    b: Option<Beacon>,
    local_seed: Option<u64>,
    local_period_ms: u64,
) -> Result<(Manifest, Core, Detector)> {
    let ms = now_ms();
    let (seed, period, public) = match (&b, local_seed) {
        (Some(beacon), None) => (plan.validate(beacon, ms)?, PERIOD_MS, true),
        (None, Some(s)) if plan.round == 0 && (50..=3600000).contains(&local_period_ms) => {
            (s, local_period_ms, false)
        }
        _ => anyhow::bail!("invalid start mode"),
    };
    fs::create_dir(folder)?;
    let c = Core::new(seed, SIDE);
    c.reconcile()?;
    ensure!(c.pages.is_empty() && c.flight.is_empty() && c.serial == 0);
    let d = Detector::default();
    let hash = c.hash();
    let snapshot = persistence::seal(&c, &d)?;
    let terrain = terrain_csv(&c);
    json_file(&folder.join("plan.json"), &plan)?;
    json_file(&folder.join("beacon.json"), &b)?;
    atomic(&folder.join("rules.json"), CONFIG)?;
    atomic(&folder.join("initial.bin"), &snapshot)?;
    atomic(&folder.join("terrain.csv"), &terrain)?;
    let plan_sha256 = hex_sha(serde_json::to_vec_pretty(&plan)?);
    let m = Manifest {
        id: identity(ms, &plan_sha256, &hash),
        created_ms: ms,
        created_utc: utc(ms),
        created_beijing: beijing(ms),
        public_origin: public,
        release: VERSION.into(),
        commit: plan.commit,
        source_sha256: plan.source_sha256,
        rules: RULES.into(),
        rule_fingerprint: fingerprint(),
        config_sha256: hex_sha(CONFIG),
        plan_sha256,
        classifier: CLASSIFIER.into(),
        seed: seed.to_string(),
        rng: "counter-addressed SplitMix64 mixer v1".into(),
        round: plan.round,
        initial_hash: hash,
        snapshot_sha256: hex_sha(&snapshot),
        terrain_sha256: hex_sha(&terrain),
        side: SIDE,
        step_world_ms: STEP_MS,
        step_real_ms: period,
        initial_mass: c.ledger.mass,
        initial_energy: c.ledger.initial_energy,
        initial_structures: 0,
        initial_life: 0,
        origin_status: "unverified".into(),
        source: TOOLS.into(),
    };
    json_file(&folder.join("world.json"), &m)?;
    atomic(&folder.join("SHA256SUMS"), checksums(folder)?.as_bytes())?;
    Ok((m, c, d))
}
pub fn verify(folder: &Path) -> Result<(Manifest, Core, Detector)> {
    ensure!(
        checksums(folder)? == fs::read_to_string(folder.join("SHA256SUMS"))?,
        "archive checksum mismatch"
    );
    let m: Manifest = read(&folder.join("world.json"))?;
    let p: Plan = read(&folder.join("plan.json"))?;
    let b: Option<Beacon> = read(&folder.join("beacon.json"))?;
    let seed = m.seed.parse::<u64>()?;
    ensure!(
        m.rule_fingerprint == fingerprint()
            && m.rules == RULES
            && m.side == SIDE
            && m.step_world_ms == STEP_MS
            && m.config_sha256 == hex_sha(CONFIG)
            && fs::read(folder.join("rules.json"))? == CONFIG,
        "wrong frozen rules"
    );
    ensure!(
        m.plan_sha256 == hex_sha(fs::read(folder.join("plan.json"))?)
            && m.commit == p.commit
            && m.source_sha256 == p.source_sha256
            && m.release == p.version
            && m.round == p.round
            && m.classifier == CLASSIFIER
            && m.source == TOOLS
            && m.rng == "counter-addressed SplitMix64 mixer v1"
    );
    ensure!(
        m.id == identity(m.created_ms, &m.plan_sha256, &m.initial_hash)
            && m.created_utc == utc(m.created_ms)
            && m.created_beijing == beijing(m.created_ms)
    );
    if m.public_origin {
        ensure!(
            p.validate(&b.context("missing proof")?, m.created_ms)? == seed
                && m.step_real_ms == PERIOD_MS,
            "seed mismatch"
        );
    } else {
        ensure!(
            b.is_none()
                && m.round == 0
                && (50..=3600000).contains(&m.step_real_ms)
                && serde_json::to_vec(&p)? == serde_json::to_vec(&Plan::independent())?
        )
    }
    let raw = fs::read(folder.join("initial.bin"))?;
    let (c, d) = persistence::restore(&raw)?;
    ensure!(
        c == Core::new(seed, SIDE)
            && c.hash() == m.initial_hash
            && m.snapshot_sha256 == hex_sha(raw),
        "initial state mismatch"
    );
    ensure!(
        m.terrain_sha256 == hex_sha(terrain_csv(&c))
            && hex_sha(fs::read(folder.join("terrain.csv"))?) == m.terrain_sha256
    );
    ensure!(
        m.initial_mass == c.ledger.mass
            && m.initial_energy == c.ledger.initial_energy
            && m.initial_structures == 0
            && m.initial_life == 0
            && m.origin_status == "unverified"
    );
    ensure!(bincode::serialize(&d)? == bincode::serialize(&Detector::default())?);
    Ok((m, c, d))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plan_rejects_historical_draws_and_changed_declarations() -> Result<()> {
        let mut p = Plan::independent();
        p.round = 30000000;
        p.commit = "01".repeat(20);
        p.source_sha256 = "ab".repeat(32);
        let scheduled = p.schedule()?;
        p.scheduled_utc = utc(scheduled);
        p.announced_ms = scheduled - 91000;
        let beacon=Beacon{round:p.round,signature:"81d2fc112b91932d9e4074a46b88c4dc78149b859660e0673c0bb9bd0caefdc9cc194e83de980441355b8ef44cc7a355".into()};
        assert!(Plan::make(p.commit.clone(), p.source_sha256.clone(), p.round).is_err());
        assert!(p.validate(&beacon, scheduled - 1).is_err());
        assert_eq!(p.validate(&beacon, scheduled)?, 9247007668549679191);
        let mut changed = p.clone();
        changed.config_sha256 = "a".repeat(64);
        assert!(changed.validate(&beacon, scheduled).is_err());
        p.announced_ms = scheduled - 90000;
        assert!(p.validate(&beacon, scheduled).is_err());
        Ok(())
    }
}
