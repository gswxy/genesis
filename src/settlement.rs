use super::*;
use crate::{
    dynamics::{Request, Task},
    evidence::{Change, Mark},
};

/// Write set for undo on first failed reconciliation. Histories are emitted
/// only after a successful commit. In-flight resources are counted exactly
/// once between source debit and destination credit at the next step.
struct Undo {
    pages: BTreeMap<usize, Page>,
    flight: Vec<Packet>,
    old: Ledger,
    serial: u64,
    seen: Vec<bool>,
    original: Vec<(usize, Cell)>,
}
impl Undo {
    fn begin(c: &Core) -> Self {
        Self {
            pages: c.pages.clone(),
            flight: c.flight.clone(),
            old: c.ledger,
            serial: c.serial,
            seen: vec![false; c.cells.len()],
            original: Vec::with_capacity(c.cells.len() / 12),
        }
    }
    fn mark(&mut self, c: &Core, p: usize) {
        if !self.seen[p] {
            self.seen[p] = true;
            self.original.push((p, c.cells[p]))
        }
    }
    fn check(&self, c: &mut Core) -> Result<()> {
        let mut s = self.old.stock;
        s.add_moving(&self.pages, &self.flight, -1);
        s.add_moving(&c.pages, &c.flight, 1);
        for (p, old) in &self.original {
            s.add_cell(old, -1);
            s.add_cell(&c.cells[*p], 1)
        }
        c.ledger.stock = s;
        ensure!(
            s.pool.iter().all(|&v| v >= 0) && s.energy >= 0 && c.ledger.residuals() == [0, 0],
            "ledger violation on step {}: {:?}",
            c.tick + 1,
            c.ledger.residuals()
        );
        if (c.tick + 1).is_multiple_of(64) {
            c.reconcile()?;
            c.ledger.full_audits += 1;
        }
        Ok(())
    }
    fn rollback(self, c: &mut Core) {
        for (p, cell) in self.original {
            c.cells[p] = cell
        }
        c.pages = self.pages;
        c.flight = self.flight;
        c.ledger = self.old;
        c.serial = self.serial;
    }
}
impl Core {
    pub fn step(&mut self, exec: &Execution) -> Result<Run> {
        ensure!(
            self.tick < u64::MAX - 128 && self.serial < u64::MAX - self.cells.len() as u64,
            "counter limit"
        );
        ensure!(
            self.ledger.absorbed < u64::MAX - (1 << 40) && self.ledger.heat < u64::MAX - (1 << 40),
            "ledger capacity"
        );
        let (plans, orders) = self.collect(exec);
        let mut undo = Undo::begin(self);
        let t = self.tick + 1;
        let mut run = Run {
            issued: orders.len(),
            ..Run::default()
        };
        for order in plans {
            if let Some(v) = order.reading {
                run.readings.push(v)
            }
            let p = order.at;
            undo.mark(self, p);
            let a = self.pages.get_mut(&p).unwrap();
            if a.dormant != order.state.dormant {
                if a.dormant {
                    run.changes.push(Change::Wake(a.id));
                    self.ledger.wakes += 1
                } else {
                    run.changes.push(Change::Sleep(a.id));
                    self.ledger.sleeps += 1
                }
            }
            self.cells[p].power -= order.intake;
            self.ledger.heat += order.heat as u64;
            self.ledger.operations += order.decoded.is_some() as u64;
            *a = order.state;
        }
        for v in std::mem::take(&mut self.flight) {
            undo.mark(self, v.to);
            let c = &mut self.cells[v.to];
            c.fluid += v.fluid;
            let accepted = v.charge.min(512 - c.power);
            c.power += accepted;
            self.ledger.heat += (v.charge - accepted) as u64;
        }
        for block in 0..self.cells.len() / 16 {
            let i = self.visiting(t, block);
            undo.mark(self, i);
            self.weather(i, t);
        }
        for r in orders {
            undo.mark(self, r.at);
            undo.mark(self, r.to);
            if !self.settle(r, &mut run, exec.intervention) {
                self.ledger.conflicts += 1
            }
        }
        let expired = self
            .pages
            .iter()
            .filter_map(|(&p, b)| b.latch.filter(|l| l.expires <= t).map(|_| p))
            .collect::<Vec<_>>();
        for i in expired {
            self.unlink(i, &mut run);
        }
        run.spent = self.ledger.heat - undo.old.heat;
        run.absorbed = self.ledger.absorbed - undo.old.absorbed;
        if let Err(err) = undo.check(self) {
            undo.rollback(self);
            return Err(err);
        }
        self.tick = t;
        Ok(run)
    }
    fn weather(&mut self, i: usize, t: u64) {
        let incoming = self.sun(t, i);
        let c = &mut self.cells[i];
        let absorbed = incoming.min(512 - c.power);
        c.power += absorbed;
        self.ledger.absorbed += absorbed as u64;
        self.ledger.burn(&mut c.power, 1);
        // Local transport and conversions use equal integer quantities.
        // Every conversion needs an existing input and pays dissipative work.
        let hash = noise(self.seed, t, i, 4);
        if c.fluid > 0 && c.waste > 0 && self.ledger.burn(&mut c.power, 2) {
            c.waste -= 1;
            c.soil += 1;
            self.ledger.returned += 1;
        }
        if c.fixed > 0 && hash & 7 == 0 && self.ledger.burn(&mut c.power, 1) {
            c.fixed -= 1;
            c.waste += 1;
        }
        if c.fluid >= 2 && c.bed > 0 && hash % 32 == 1 && self.ledger.burn(&mut c.power, 2) {
            c.bed -= 1;
            c.soil += 1;
        }
        if c.fluid >= 1
            && c.soil > 0
            && c.loose < 24
            && incoming > 2
            && self.ledger.burn(&mut c.power, 1)
        {
            c.soil -= 1;
            c.loose += 1;
        }
        if c.loose > 0 && hash % 16 == 2 && incoming == 0 {
            c.loose -= 1;
            c.bed += 1;
        }
        c.signal /= 2;
        c.trail = c.trail.saturating_sub(1);
    }
    fn unlink(&mut self, at: usize, run: &mut Run) {
        let Some(b) = self.pages.get_mut(&at) else {
            return;
        };
        let Some(link) = b.latch.take() else { return };
        let source = b.id;
        if let Some(dest) = self.pages.get_mut(&link.target).filter(|d| d.id == link.id) {
            dest.source = None;
            run.changes.push(Change::Release {
                source,
                id: link.id,
            });
        }
    }
    fn die(&mut self, at: usize, run: &mut Run) {
        self.unlink(at, run);
        if let Some(link) = self.pages[&at].source {
            self.unlink(link.target, run)
        }
        let a = self.pages.remove(&at).unwrap();
        run.retired.push((at, a));
        let cell = &mut self.cells[at];
        let mass = a.len as u32 + a.cargo as u32;
        cell.waste += mass;
        let stored = a.power.min(512 - cell.power);
        cell.power += stored;
        self.ledger.heat += (a.power - stored) as u64;
        self.ledger.ended += 1;
        run.changes.push(Change::Terminated {
            id: a.id,
            at,
            mass,
            power: a.power,
        });
    }
    // This is the only path to a new information-bearing location, including
    // fixture construction. The receiver always starts with one paid symbol.
    fn deposit_symbol(&mut self, at: usize, glyph: u8, facing: u8) -> u64 {
        let c = &mut self.cells[at];
        assert!(c.loose > 0 && c.power >= 3 && glyph < 16);
        c.loose -= 1;
        c.power -= 3;
        self.ledger.heat += 2;
        let b = self.pages.entry(at).or_insert_with(|| {
            self.serial += 1;
            Page {
                id: self.serial,
                facing,
                start: self.tick + 1,
                ..Page::default()
            }
        });
        b.push(glyph);
        if b.power < 128 {
            b.power += 1
        } else {
            self.ledger.heat += 1
        }
        b.id
    }
    /// Explicit test preparation. The same write budget, slots and initial
    /// stock apply. It cannot load a saved server world or run after step 0.
    pub fn fixture(&mut self, p: usize, word: &[u8], facing: u8) -> Result<u64> {
        ensure!(
            self.tick == 0 && p < self.cells.len() && !self.pages.contains_key(&p) && facing < 4
        );
        ensure!(!word.is_empty() && word.len() <= SLOTS as usize && word.iter().all(|&s| s < 16));
        ensure!(
            self.cells[p].power as usize >= 3 * word.len()
                && self.cells[p].loose as usize >= word.len()
        );
        let mut id = 0;
        for &symbol in word {
            id = self.deposit_symbol(p, symbol, facing)
        }
        self.pages.get_mut(&p).unwrap().start = 0;
        self.ledger.stock.pool[3] -= word.len() as i64;
        self.ledger.stock.pool[5] += word.len() as i64;
        self.ledger.stock.energy -= 2 * word.len() as i64;
        Ok(id)
    }
    fn settle(&mut self, r: Request, run: &mut Run, test: Intervention) -> bool {
        let (p, q) = (r.at, r.to);
        let t = self.tick + 1;
        if r.id == 0 {
            match r.task {
                Task::Drift => {
                    let c = &mut self.cells[p];
                    if c.fluid == 0 || c.power < 2 {
                        return false;
                    }
                    c.fluid -= 1;
                    c.power -= 2;
                    self.ledger.heat += 1;
                    self.flight.push(Packet {
                        from: p,
                        to: q,
                        fluid: 1,
                        charge: 1,
                        issuer: 0,
                    });
                }
                Task::Bind(value) => {
                    if self.cells[p].loose == 0
                        || self.cells[p].power < 3
                        || self
                            .pages
                            .get(&p)
                            .is_some_and(|a| a.len >= SLOTS || a.anchor())
                    {
                        return false;
                    }
                    let before = self.cells[p];
                    let i = self.pages.get(&p).map_or(0, |a| a.len);
                    let id = self.deposit_symbol(p, value, (noise(self.seed, t, p, 77) % 4) as u8);
                    self.ledger.thermal += 1;
                    run.changes.push(Change::Write(Mark {
                        tick: t,
                        from: p,
                        to: p,
                        source: 0,
                        id,
                        index: 0,
                        position: i,
                        original: value,
                        written: value,
                        length: 0,
                        word: 0,
                        loose_before: before.loose,
                        loose_after: self.cells[p].loose,
                        source_power: 0,
                        source_after: 0,
                        field_before: before.power,
                        field_after: self.cells[p].power,
                    }));
                }
                _ => return false,
            }
            return true;
        }
        let Some(a) = self.pages.get(&p).copied().filter(|a| a.id == r.id) else {
            return false;
        };
        let obstacle =
            self.cells[p].height.abs_diff(self.cells[q].height) > 108 || self.cells[q].fixed >= 8;
        match r.task {
            Task::Die => self.die(p, run),
            Task::Cut => self.unlink(p, run),
            Task::Rotate => {
                if a.anchor() {
                    return false;
                }
                self.pages.get_mut(&p).unwrap().facing = (a.facing + 1) % 4;
            }
            Task::Append => {
                if test == Intervention::Disconnect
                    || test == Intervention::BlockSource(a.id)
                    || obstacle
                    || a.source.is_some()
                    || a.power < 2
                    || self.cells[q].power < 3
                    || self.cells[q].loose == 0
                {
                    return false;
                }
                let position = match self.pages.get(&q) {
                    Some(d)
                        if d.len < SLOTS
                            && d.source.is_some_and(|v| v.id == a.id && v.target == p)
                            && a.latch.is_some_and(|l| l.target == q && l.id == d.id) =>
                    {
                        d.len
                    }
                    None if a.latch.is_none() => 0,
                    _ => return false,
                };
                let before = self.cells[q];
                let hash = noise(self.seed, t, p, 67);
                let original = a.symbol(a.cursor);
                let written = if hash & 127 == 0 {
                    original ^ (1 << ((hash >> 8) & 3))
                } else {
                    original
                };
                let id = self.deposit_symbol(q, written, a.facing);
                let expires = t + 9;
                let target = self.pages.get_mut(&q).unwrap();
                target.source = Some(Port {
                    target: p,
                    id: a.id,
                    expires,
                });
                let actor = self.pages.get_mut(&p).unwrap();
                actor.latch = Some(Port {
                    target: q,
                    id,
                    expires,
                });
                self.ledger.burn(&mut actor.power, 2);
                self.ledger.transcribed += 1;
                run.changes.push(Change::Write(Mark {
                    tick: t,
                    from: p,
                    to: q,
                    source: a.id,
                    id,
                    index: a.cursor,
                    position,
                    original,
                    written,
                    length: a.len,
                    word: a.word,
                    loose_before: before.loose,
                    loose_after: self.cells[q].loose,
                    source_power: a.power,
                    source_after: actor.power,
                    field_before: before.power,
                    field_after: self.cells[q].power,
                }));
            }
            Task::Step => {
                if a.anchor() || self.pages.contains_key(&q) || obstacle || self.cells[q].fluid < 1
                {
                    let b = self.pages.get_mut(&p).unwrap();
                    b.wear = b.wear.saturating_add(3);
                    run.changes.push(Change::Damage(b.id));
                    return false;
                }
                let price = 1
                    + u16::from((a.len + a.cargo) / 4)
                    + self.cells[p].height.abs_diff(self.cells[q].height) as u16 / 40;
                if !self
                    .ledger
                    .burn(&mut self.pages.get_mut(&p).unwrap().power, price)
                {
                    return false;
                }
                let b = self.pages.remove(&p).unwrap();
                self.pages.insert(q, b);
                self.ledger.moves += 1;
                run.changes.push(Change::Move {
                    id: a.id,
                    from: p,
                    to: q,
                });
            }
            Task::Relay => {
                if obstacle || a.power < 5 {
                    return false;
                }
                self.pages.get_mut(&p).unwrap().power -= 5;
                self.ledger.heat += 1;
                self.flight.push(Packet {
                    from: p,
                    to: q,
                    fluid: 0,
                    charge: 4,
                    issuer: a.id,
                });
                run.changes.push(Change::Transfer(a.id, 4));
            }
            Task::Send => {
                if obstacle
                    || !self
                        .ledger
                        .burn(&mut self.pages.get_mut(&p).unwrap().power, 2)
                {
                    return false;
                }
                let gain = (32 + i16::from(a.sensor) / 4 + a.memory).clamp(1, 127) as u8;
                self.cells[q].signal = self.cells[q].signal.saturating_add(gain);
                run.changes.push(Change::Signal(a.id, q));
            }
            Task::Pull => {
                if obstacle || a.cargo >= 4 || self.cells[q].loose == 0 || a.power < 2 {
                    return false;
                }
                let b = self.pages.get_mut(&p).unwrap();
                self.ledger.burn(&mut b.power, 2);
                self.cells[q].loose -= 1;
                b.cargo += 1;
            }
            Task::Deposit => {
                if a.cargo == 0 || a.power < 1 {
                    return false;
                }
                let b = self.pages.get_mut(&p).unwrap();
                self.ledger.burn(&mut b.power, 1);
                b.cargo -= 1;
                self.cells[q].fixed += 1;
                self.cells[q].trail = 255;
                run.changes.push(Change::Trace(a.id, q));
            }
            Task::Sever => {
                if a.anchor() {
                    return false;
                }
                if a.len <= 1 {
                    self.die(p, run)
                } else {
                    let b = self.pages.get_mut(&p).unwrap();
                    b.len -= 1;
                    b.word &= (1u64 << (4 * b.len)) - 1;
                    b.pc %= b.len;
                    b.cursor %= b.len;
                    self.cells[p].waste += 1;
                    run.changes.push(Change::Damage(a.id));
                }
            }
            _ => return false,
        }
        true
    }
}
