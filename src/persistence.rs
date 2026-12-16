//! The isolated format has a separate signature and can never be opened
//! as a server record. Snapshot boundaries contain no outstanding decisions.
use super::*;
use crate::evidence::{Detector, CLASSIFIER};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};
const SIGNATURE: &[u8] = b"LATTICE\x01";
#[derive(Serialize, Deserialize)]
struct Snapshot {
    model: String,
    classifier: String,
    state: Core,
    observation: Detector,
}
fn atomic(path: &Path, raw: &[u8]) -> Result<()> {
    let temp = path.with_extension("pending");
    let mut file = fs::File::create(&temp)?;
    file.write_all(raw)?;
    file.sync_all()?;
    fs::rename(temp, path)?;
    fs::File::open(path.parent().unwrap())?.sync_all()?;
    Ok(())
}
pub fn seal(c: &Core, d: &Detector) -> Result<Vec<u8>> {
    c.reconcile()?;
    ensure!(d.tick == c.tick);
    let mut raw = Vec::new();
    bincode::serialize_into(&mut raw, &(RULES, CLASSIFIER, c, d))?;
    let mut blob = SIGNATURE.to_vec();
    blob.extend(Sha256::digest(&raw));
    zstd::stream::copy_encode(raw.as_slice(), &mut blob, 1)?;
    Ok(blob)
}
pub fn restore(blob: &[u8]) -> Result<(Core, Detector)> {
    ensure!(
        blob.len() > 40 && blob.starts_with(SIGNATURE),
        "unknown lattice snapshot"
    );
    let mut raw = vec![];
    zstd::Decoder::new(&blob[40..])?
        .take(256 << 20)
        .read_to_end(&mut raw)?;
    ensure!(
        Sha256::digest(&raw)[..] == blob[8..40],
        "snapshot checksum failed"
    );
    let saved: Snapshot = bincode::deserialize(&raw)?;
    ensure!(
        saved.model == RULES
            && saved.classifier == CLASSIFIER
            && saved.state.tick == saved.observation.tick
    );
    saved.state.reconcile()?;
    Ok((saved.state, saved.observation))
}
pub fn commit(path: &Path, c: &Core, d: &Detector) -> Result<usize> {
    let b = seal(c, d)?;
    let (loaded, _) = restore(&b)?;
    ensure!(loaded == *c, "round-trip changed state");
    atomic(path, &b)?;
    Ok(b.len())
}
pub fn fault(path: &Path, c: &Core, detail: &str) -> Result<()> {
    atomic(
        path,
        &serde_json::to_vec_pretty(
            &serde_json::json!({"state":c.hash(),"committed":c.tick,"ledger":c.ledger,
        "halt":true,"error":detail,"rules":RULES}),
        )?,
    )
}
