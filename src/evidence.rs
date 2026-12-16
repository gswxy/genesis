//! Classifier revision is independent of the dynamics version. Only completed
//! transactions are visible here. Neither evidence nor status is state input.
use super::*;
/// A record of contact at sample time, never an input to future dynamics.
/// Obstructions and out-of-bounds probes consume charge but give no value.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Ray {
    pub cell: usize,
    pub signal: u8,
    pub trail: u8,
    pub loose: u8,
    pub charge: u16,
    pub value: u16,
    pub occupied: bool,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Reading {
    pub tick: u64,
    pub id: u64,
    pub start: usize,
    pub facing: u8,
    pub range: u8,
    pub cost: u8,
    pub stop: u8,
    pub cells: [Option<Ray>; 4],
    pub value: u8,
}
pub const CLASSIFIER: &str = "chain-1";
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Mark {
    pub tick: u64,
    pub from: usize,
    pub to: usize,
    pub source: u64,
    pub id: u64,
    pub index: u8,
    pub position: u8,
    pub original: u8,
    pub written: u8,
    pub length: u8,
    pub word: u64,
    pub loose_before: u32,
    pub loose_after: u32,
    pub source_power: u16,
    pub source_after: u16,
    pub field_before: u16,
    pub field_after: u16,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Change {
    Write(Mark),
    Release {
        source: u64,
        id: u64,
    },
    Terminated {
        id: u64,
        at: usize,
        mass: u32,
        power: u16,
    },
    Sleep(u64),
    Wake(u64),
    Damage(u64),
    Move {
        id: u64,
        from: usize,
        to: usize,
    },
    Signal(u64, usize),
    Hold(u64, u64),
    Transfer(u64, u16),
    Trace(u64, usize),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CopyRecord {
    pub source: u64,
    pub id: u64,
    pub first: u64,
    pub released: u64,
    pub word: u64,
    pub child: u64,
    pub edits: u8,
    pub writes: Vec<Mark>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Witness {
    pub first: CopyRecord,
    pub second: CopyRecord,
    pub inherited_change: bool,
}
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Detector {
    pub tick: u64,
    pub writes: u64,
    pub thermal: u64,
    pub completed: u64,
    pub chains: u64,
    pub inherited: u64,
    pub gaps: u64,
    pub records: Vec<Witness>,
    #[serde(skip)]
    pub recent: Vec<Witness>,
    pending: BTreeMap<u64, Vec<Mark>>,
    parent: BTreeMap<u64, CopyRecord>,
}
impl Detector {
    pub fn observe(&mut self, c: &Core, run: &Run) -> Result<()> {
        ensure!(
            self.tick + 1 == c.tick,
            "out of order or duplicate observation"
        );
        self.tick = c.tick;
        self.recent.clear();
        for change in &run.changes {
            match *change {
                Change::Write(m) if m.source == 0 => {
                    self.thermal += 1;
                    self.pending.remove(&m.id);
                    self.parent.remove(&m.id);
                }
                Change::Write(m) => {
                    self.writes += 1;
                    ensure!(
                        m.tick == c.tick
                            && m.source != m.id
                            && m.index < m.length
                            && m.index < SLOTS
                            && m.written < 16
                            && m.loose_before == m.loose_after + 1
                            && m.source_power == m.source_after + 2
                            && m.field_before == m.field_after + 3
                            && (0..4).any(|dir| c.neighbor(m.from, dir) == Some(m.to)),
                        "unbacked write"
                    );
                    self.pending.entry(m.id).or_default().push(m);
                }
                Change::Release { source, id } => {
                    let Some(marks) = self.pending.remove(&id) else {
                        continue;
                    };
                    if let Some(rec) = verify(c, source, id, marks) {
                        self.completed += 1;
                        if let Some(first) = self.parent.get(&source).filter(|first| {
                            first.id == source
                                && first.source != id
                                && first.released < rec.first
                                && first.child == rec.word
                                && first.writes.len() == rec.writes.len()
                        }) {
                            let inherited = first.writes.iter().zip(&rec.writes).any(|(a, b)| {
                                a.original != a.written
                                    && b.original == a.written
                                    && b.written == a.written
                            });
                            self.recent.push(Witness {
                                first: first.clone(),
                                second: rec.clone(),
                                inherited_change: inherited,
                            });
                            self.chains += 1;
                            self.inherited += inherited as u64;
                            if self.records.len() < 12
                                || inherited && !self.records.iter().any(|w| w.inherited_change)
                            {
                                self.records.push(Witness {
                                    first: first.clone(),
                                    second: rec.clone(),
                                    inherited_change: inherited,
                                });
                            }
                        }
                        self.parent.insert(id, rec);
                    } else {
                        self.gaps += 1;
                    }
                }
                Change::Terminated { id, .. } => {
                    self.parent.remove(&id);
                    self.pending.remove(&id);
                }
                Change::Damage(id)
                    if c.pages.values().find(|a| a.id == id).is_some_and(|a| {
                        self.parent
                            .get(&id)
                            .is_some_and(|p| p.child != a.word || p.writes.len() != a.len as usize)
                    }) =>
                {
                    self.parent.remove(&id);
                }
                _ => {}
            }
        }
        Ok(())
    }
}
fn verify(c: &Core, source: u64, id: u64, marks: Vec<Mark>) -> Option<CopyRecord> {
    let a = *marks.first()?;
    if a.length < 4 || marks.len() != a.length as usize || source == id || source == 0 {
        return None;
    }
    let mut variants = 0u8;
    let mut alphabet = 0u16;
    let mut child = 0u64;
    let mut previous = 0;
    for (i, m) in marks.iter().enumerate() {
        if m.source != source
            || m.id != id
            || m.word != a.word
            || m.length != a.length
            || m.from != a.from
            || m.to != a.to
            || m.index as usize != i
            || m.position as usize != i
            || m.tick <= previous
            || m.original != ((m.word >> (i * 4)) & 15) as u8
        {
            return None;
        }
        previous = m.tick;
        alphabet |= 1u16 << m.original;
        child |= (m.written as u64) << (i * 4);
        variants += (m.written != m.original) as u8;
    }
    let b = c.pages.get(&a.to)?;
    if variants > 1
        || alphabet.count_ones() < 3
        || b.id != id
        || b.len != a.length
        || b.word != child
        || b.source.is_some()
    {
        return None;
    }
    Some(CopyRecord {
        source,
        id,
        first: a.tick,
        released: c.tick,
        word: a.word,
        child,
        edits: variants,
        writes: marks,
    })
}
