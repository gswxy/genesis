//! drand quicknet, unchained BLS signatures in G1. The public key, round
//! convention and domain are fixed. No contact with any relay at run time.
use anyhow::{ensure, Result};
use blst::{
    min_sig::{PublicKey, Signature},
    BLST_ERROR,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
pub const CHAIN: &str = "52db9ba70e0cc0f6eaf7803dd07447a1f5477735fd3f661792ba94600c84e971";
pub const KEY:&str="83cf0f2896adee7eb8b5f01fcad3912212c437e0073e911fb90022d3e760183c8c4b450b6a0a6c3ac6a5776a2d1064510d1fec758c921cc22b0e17e63aaf4bcb5ed66304de9cf809bd274ca73bab4af5a6e9c76a4bc09e76eae8991ef5ece45a";
const DST: &[u8] = b"BLS_SIG_BLS12381G1_XMD:SHA-256_SSWU_RO_NUL_";
pub const FIRST: u64 = 1692803367;
pub const PERIOD: u64 = 3;
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Beacon {
    pub round: u64,
    pub signature: String,
}
pub fn hex_sha(bytes: impl AsRef<[u8]>) -> String {
    hex::encode(Sha256::digest(bytes))
}
impl Beacon {
    pub fn verify(&self, round: u64) -> Result<u64> {
        ensure!(round > 0 && self.round == round, "unexpected round");
        let raw = hex::decode(&self.signature)?;
        ensure!(raw.len() == 48, "quicknet signature size");
        let key = PublicKey::key_validate(&hex::decode(KEY)?)
            .map_err(|_| anyhow::anyhow!("invalid group public key"))?;
        let s = Signature::sig_validate(&raw, true)
            .map_err(|_| anyhow::anyhow!("invalid signature encoding"))?;
        let message = Sha256::digest(round.to_be_bytes());
        ensure!(
            s.verify(true, &message, DST, &[], &key, true) == BLST_ERROR::BLST_SUCCESS,
            "BLS verification failed"
        );
        let mut hash = Sha256::new();
        hash.update(b"GENESIS/v1/quicknet\0");
        hash.update(round.to_be_bytes());
        hash.update(Sha256::digest(raw));
        Ok(u64::from_be_bytes(hash.finalize()[..8].try_into()?))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_test_vector_and_invalid_round() {
        let mut b=Beacon{round:30000000,signature:"81d2fc112b91932d9e4074a46b88c4dc78149b859660e0673c0bb9bd0caefdc9cc194e83de980441355b8ef44cc7a355".into()};
        println!("quicknet test vector seed {}", b.verify(30000000).unwrap());
        assert!(b.verify(30000001).is_err());
        b.round += 1;
        assert!(b.verify(b.round).is_err());
        b.signature = "00".repeat(48);
        assert!(b.verify(b.round).is_err());
    }
}
