//! Integer lattice shared by validation, replay and publication. No network
//! client, production credential, server or reference to the origin database.
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
mod dynamics;
pub mod evidence;
pub mod persistence;
mod settlement;
#[cfg(test)]
mod tests;
pub use dynamics::{Execution, Intervention, Run};
pub const RULES: &str = "finite-ports-2";
pub const SLOTS: u8 = 16;
pub const FIXTURE: [u8; 8] = [1, 2, 3, 4, 5, 7, 11, 9];
pub const SEEDS: [u64; 12] = [
    0x243f6a88, 0x85a308d3, 0x13198a2e, 0x03707344, 0xa4093822, 0x299f31d0, 0x082efa98, 0xec4e6c89,
    0x452821e6, 0x38d01377, 0xbe5466cf, 0x34e90c6c,
];

/// Stateless per-address streams. No observation can draw from a later decision.
fn noise(seed: u64, tick: u64, p: usize, lane: u64) -> u64 {
    let mut x = seed
        ^ tick.wrapping_mul(0x9e3779b97f4a7c15)
        ^ (p as u64).wrapping_mul(0xe7037ed1a0b428db)
        ^ lane.wrapping_mul(0x8ebc6af09c88c6e3);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell {
    pub height: u8,
    pub bed: u32,
    pub soil: u32,
    pub fluid: u32,
    pub loose: u32,
    pub waste: u32,
    pub fixed: u32,
    pub power: u16,
    pub signal: u8,
    pub trail: u8,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Port {
    pub target: usize,
    pub id: u64,
    pub expires: u64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page {
    pub id: u64,
    pub word: u64,
    pub len: u8,
    pub power: u16,
    pub cargo: u8,
    pub facing: u8,
    pub start: u64,
    pub pc: u8,
    pub cursor: u8,
    pub wear: u16,
    pub latch: Option<Port>,
    pub source: Option<Port>,
    pub dormant: bool,
    pub sensor: u8,
    pub memory: i16,
    pub coupling: i16,
    pub earlier: u8,
    pub quiescent: bool,
    pub operations: u64,
}
impl Page {
    pub fn symbol(&self, k: u8) -> u8 {
        ((self.word >> (4 * k)) & 15) as u8
    }
    pub fn has(&self, s: u8) -> bool {
        (0..self.len).any(|i| self.symbol(i) == s)
    }
    pub fn code(&self) -> Vec<u8> {
        (0..self.len).map(|i| self.symbol(i)).collect()
    }
    pub fn anchor(&self) -> bool {
        self.source.is_some() || self.latch.is_some()
    }
    fn push(&mut self, s: u8) {
        assert!(self.len < SLOTS && s < 16);
        self.word |= (s as u64) << (self.len * 4);
        self.len += 1;
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Packet {
    pub from: usize,
    pub to: usize,
    pub fluid: u32,
    pub charge: u16,
    pub issuer: u64,
}
pub const POOLS: [&str; 9] = [
    "subsurface",
    "surface",
    "mobile",
    "free",
    "inTransit",
    "assembled",
    "dormant",
    "debris",
    "external",
];
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stock {
    pub pool: [i64; 9],
    pub energy: i64,
}
impl Stock {
    pub fn mass(&self) -> i64 {
        self.pool.iter().sum()
    }
    fn add_cell(&mut self, c: &Cell, d: i64) {
        for (i, n) in [
            (0, c.bed),
            (1, c.soil),
            (2, c.fluid),
            (3, c.loose),
            (7, c.waste),
            (8, c.fixed),
        ] {
            self.pool[i] += n as i64 * d;
        }
        self.energy += d * c.power as i64;
    }
    fn add_moving(&mut self, pages: &BTreeMap<usize, Page>, flight: &[Packet], d: i64) {
        for p in pages.values() {
            self.pool[if p.dormant { 6 } else { 5 }] += d * (p.len as i64 + p.cargo as i64);
            self.energy += d * p.power as i64;
        }
        for p in flight {
            self.pool[4] += d * p.fluid as i64;
            self.energy += d * p.charge as i64;
        }
    }
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    pub mass: i64,
    pub initial_energy: i64,
    pub absorbed: u64,
    pub heat: u64,
    pub stock: Stock,
    pub operations: u64,
    pub conflicts: u64,
    pub transcribed: u64,
    pub thermal: u64,
    pub returned: u64,
    pub wakes: u64,
    pub sleeps: u64,
    pub ended: u64,
    pub moves: u64,
    pub full_audits: u64,
}
impl Ledger {
    pub fn residuals(&self) -> [i128; 2] {
        [
            self.stock.mass() as i128 - self.mass as i128,
            self.stock.energy as i128 - self.initial_energy as i128 - self.absorbed as i128
                + self.heat as i128,
        ]
    }
    fn burn(&mut self, x: &mut u16, n: u16) -> bool {
        if *x < n {
            return false;
        }
        *x -= n;
        self.heat += n as u64;
        true
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Core {
    pub seed: u64,
    pub side: usize,
    pub tick: u64,
    pub serial: u64,
    pub cells: Vec<Cell>,
    pub pages: BTreeMap<usize, Page>,
    pub flight: Vec<Packet>,
    pub ledger: Ledger,
}
impl Core {
    pub fn new(seed: u64, side: usize) -> Self {
        assert!((8..=512).contains(&side) && side.is_power_of_two());
        let mut cells = Vec::with_capacity(side * side);
        for p in 0..side * side {
            let (x, y) = (p % side, p / side);
            let noise_at = |scale: usize| {
                (noise(seed, 0, x / scale + side * (y / scale), scale as u64) & 255) as u32
            };
            let height = ((noise_at(16) * 3 + noise_at(4) * 2 + noise_at(1)) / 6) as u8;
            // Quantities, elevations and sunlight phases only. No information
            // tape or trace exists until local assembly actually occurs.
            cells.push(Cell {
                height,
                bed: 48 + height as u32 / 8,
                soil: 12 + noise_at(8) / 16,
                fluid: 6 + (255 - height) as u32 / 12,
                loose: 16 + noise_at(2) / 32,
                power: 192,
                ..Cell::default()
            });
        }
        let mut s = Self {
            seed,
            side,
            tick: 0,
            serial: 0,
            cells,
            pages: BTreeMap::new(),
            flight: vec![],
            ledger: Ledger::default(),
        };
        let stock = s.recount();
        s.ledger.stock = stock;
        s.ledger.mass = stock.mass();
        s.ledger.initial_energy = stock.energy;
        s
    }
    pub fn hash(&self) -> String {
        let mut sha = Sha256::new();
        sha.update(RULES.as_bytes());
        bincode::serialize_into(&mut sha, self).unwrap();
        format!("{:x}", sha.finalize())
    }
    pub fn recount(&self) -> Stock {
        let mut s = Stock::default();
        for c in &self.cells {
            s.add_cell(c, 1)
        }
        s.add_moving(&self.pages, &self.flight, 1);
        s
    }
    pub fn reconcile(&self) -> Result<()> {
        ensure!(self.ledger.residuals() == [0, 0], "unbalanced inventory");
        ensure!(
            self.recount() == self.ledger.stock,
            "physical inventory differs from ledger"
        );
        ensure!(
            self.side * self.side == self.cells.len() && self.pages.len() <= self.cells.len(),
            "invalid extent"
        );
        let mut ids = std::collections::BTreeSet::new();
        for (&p, a) in &self.pages {
            ensure!(
                p < self.cells.len()
                    && a.len > 0
                    && a.len <= SLOTS
                    && a.pc < a.len
                    && a.cursor < a.len
                    && a.facing < 4
                    && a.id <= self.serial
                    && ids.insert(a.id),
                "invalid structure"
            );
            for (port, incoming) in [(a.source, true), (a.latch, false)] {
                if let Some(link) = port {
                    let b = self
                        .pages
                        .get(&link.target)
                        .ok_or_else(|| anyhow::anyhow!("dangling connection"))?;
                    let reverse = if incoming { b.latch } else { b.source };
                    ensure!(
                        link.id == b.id
                            && reverse
                                == Some(Port {
                                    target: p,
                                    id: a.id,
                                    expires: link.expires
                                })
                            && (0..4).any(|d| self.neighbor(p, d) == Some(link.target)),
                        "invalid connection"
                    );
                }
            }
        }
        for parcel in &self.flight {
            ensure!(
                parcel.to < self.cells.len() && parcel.from < self.cells.len(),
                "invalid destination"
            )
        }
        Ok(())
    }
    pub fn neighbor(&self, p: usize, d: u8) -> Option<usize> {
        let (x, y) = (p % self.side, p / self.side);
        match d % 4 {
            0 if y > 0 => Some(p - self.side),
            1 if x + 1 < self.side => Some(p + 1),
            2 if y + 1 < self.side => Some(p + self.side),
            3 if x > 0 => Some(p - 1),
            _ => None,
        }
    }
    /// One visit in each 16-step cycle. Offset neighboring rows instead of
    /// coupling all environmental visits to the same longitude.
    fn visiting(&self, t: u64, block: usize) -> usize {
        let row = block * 16 / self.side;
        block * 16 + ((t as usize + row * 5) & 15)
    }
    pub fn sun(&self, t: u64, p: usize) -> u16 {
        let phase = ((t + (256 * (p % self.side) / self.side) as u64) & 255) as u16;
        let elevation = self.cells[p].height as u16;
        let light = 96u16.saturating_sub(phase.abs_diff(128));
        (light * (12 + elevation / 24)) / 96
    }
}
