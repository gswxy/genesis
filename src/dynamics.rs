use super::*;
use rayon::prelude::*;
/// Interruptions exist only in the offline harness and are recorded in its
/// manifest. No user input or browser state can select a physics instruction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Intervention {
    #[default]
    Normal,
    Disconnect,
    BlockSource(u64),
}
pub struct Execution {
    pub pool: rayon::ThreadPool,
    pub reverse: bool,
    pub intervention: Intervention,
}
impl Execution {
    pub fn new(threads: usize) -> Result<Self> {
        ensure!((1..=16).contains(&threads));
        Ok(Self {
            pool: rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()?,
            reverse: false,
            intervention: Intervention::Normal,
        })
    }
}
#[derive(Clone, Copy, Debug)]
pub(super) enum Task {
    Drift,
    Bind(u8),
    Append,
    Rotate,
    Step,
    Relay,
    Pull,
    Deposit,
    Sever,
    Cut,
    Send,
    Die,
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Request {
    pub at: usize,
    pub to: usize,
    pub id: u64,
    pub rank: u64,
    pub task: Task,
}
#[derive(Clone, Copy)]
pub(super) struct Plan {
    pub at: usize,
    pub state: Page,
    pub heat: u16,
    pub intake: u16,
    pub order: Option<Request>,
    pub decoded: Option<u8>,
    pub reading: Option<evidence::Reading>,
}
#[derive(Default)]
pub struct Run {
    pub retired: Vec<(usize, Page)>,
    pub readings: Vec<evidence::Reading>,
    pub changes: Vec<evidence::Change>,
    pub issued: usize,
    pub spent: u64,
    pub absorbed: u64,
}
impl Core {
    fn request(&self, at: usize, to: usize, id: u64, task: Task) -> Request {
        let rank = noise(self.seed, self.tick + 1, at, id.wrapping_add(777));
        Request {
            at,
            to,
            id,
            rank,
            task,
        }
    }
    /// One bounded instruction per structure. The decoder only reads the
    /// local symbol, registers, contact port and immediate neighbors.
    fn plan(&self, p: usize, a: &Page) -> Plan {
        let tick = self.tick + 1;
        let mut b = *a;
        let field = &self.cells[p];
        let reach = self.neighbor(p, b.facing);
        let mut heat = 0u16;
        let mut task = None;
        let mut decoded = None;
        let mut reading = None;
        // Surface contact is driven by aperture geometry and stored power.
        let aperture = 3 + b.has(7) as u16 * 2 + b.has(11) as u16;
        let intake = (128 - b.power).min(aperture).min(field.power);
        b.power += intake;
        let seal = b.has(11);
        if b.dormant && b.power >= 12 {
            b.dormant = false;
            b.power -= 3;
            heat += 3;
        } else if !b.dormant && seal && b.power <= 3 {
            b.dormant = true
        }
        let holding = b.source.is_some();
        let basal = if b.dormant {
            (tick % 8 == b.id % 8) as u16
        } else {
            1 + u16::from(b.len > 8 && tick.is_multiple_of(2))
                + u16::from(b.anchor() && tick.is_multiple_of(3))
        };
        let fee = basal.min(b.power);
        b.power -= fee;
        heat += fee;
        // Desiccation damages bonds. Without current, the remaining capacity
        // for reversible dormant storage is finite, including sealed pages.
        if b.power == 0 {
            b.wear = b.wear.saturating_add(if b.dormant { 3 } else { 7 })
        } else if tick.wrapping_add(b.id).is_multiple_of(8) {
            b.wear = b.wear.saturating_add(1)
        }
        b.quiescent = holding || b.power <= 1;
        if b.wear >= 960 || b.len == 0 {
            task = Some(self.request(p, p, b.id, Task::Die));
        } else if !b.dormant && !holding && b.power >= 1 {
            let instruction = b.symbol(b.pc);
            b.operations += 1;
            b.power -= 1;
            heat += 1;
            decoded = Some(instruction);
            b.pc = (b.pc + 1) % b.len;
            let mut issue = |what| {
                if let Some(to) = reach {
                    task = Some(self.request(p, to, b.id, what))
                }
            };
            match instruction {
                0 => {}
                1 => issue(Task::Append), // a single selected symbol, never a whole page
                2 => b.cursor = (b.cursor + 1) % b.len,
                3 => {
                    if b.cursor != 0 {
                        b.pc = 0
                    }
                }
                4 => task = Some(self.request(p, p, b.id, Task::Cut)),
                5 => task = Some(self.request(p, p, b.id, Task::Rotate)),
                6 => issue(Task::Step),
                7 => issue(Task::Relay),
                8 => issue(Task::Send),
                9 => {
                    // An oriented receptor pays separately for every sample.
                    // Occlusion and range are physical, never semantic labels.
                    let mut range = 1u8;
                    while range < 4 && range < b.len && b.symbol((a.pc + range) % b.len) == 9 {
                        range += 1
                    }
                    if b.power > 0 {
                        let mut sample = evidence::Reading {
                            tick,
                            id: b.id,
                            start: p,
                            facing: b.facing,
                            range,
                            ..Default::default()
                        };
                        b.earlier = b.sensor;
                        let mut value = 0u32;
                        let mut pos = p;
                        for r in 1..=range {
                            if b.power == 0 {
                                sample.stop = 1;
                                break;
                            }
                            b.power -= 1;
                            heat += 1;
                            sample.cost += 1;
                            let Some(q) = self.neighbor(pos, b.facing) else {
                                sample.stop = 2;
                                break;
                            };
                            let c = &self.cells[q];
                            if c.height.abs_diff(field.height) > 108 || c.fixed >= 8 {
                                sample.stop = 3;
                                break;
                            }
                            let contribution = (c.signal as u32
                                + c.trail as u32
                                + c.loose.min(32)
                                + c.power as u32 / 4)
                                / (r as u32).pow(2);
                            value += contribution;
                            let occupied = self.pages.contains_key(&q);
                            sample.cells[(r - 1) as usize] = Some(evidence::Ray {
                                cell: q,
                                signal: c.signal,
                                trail: c.trail,
                                loose: c.loose.min(32) as u8,
                                charge: c.power / 4,
                                value: contribution as u16,
                                occupied,
                            });
                            if occupied {
                                sample.stop = 4;
                                break;
                            }
                            pos = q;
                        }
                        b.sensor = value.min(255) as u8;
                        sample.value = b.sensor;
                        reading = Some(sample);
                    }
                }
                10 => {
                    if (b.sensor as i16 - 64) * b.coupling.signum() + b.memory < 0 && !b.anchor() {
                        b.facing = (b.facing + 3) % 4
                    }
                }
                11 => {} // insulating contact acts passively even during low power
                12 => issue(Task::Pull),
                13 => issue(Task::Deposit),
                14 => task = Some(self.request(p, p, b.id, Task::Sever)),
                15 => {
                    if b.power >= 2 {
                        // Leaky trace and a clipped local adaptation rule. Neither
                        // state nor coupling is part of a transmitted symbol.
                        b.power -= 2;
                        heat += 2;
                        let change = b.sensor as i16 - b.earlier as i16;
                        b.coupling =
                            (b.coupling + change.signum() * b.memory.signum()).clamp(-96, 96);
                        b.memory = ((b.memory * 3 + (b.sensor as i16 - 64)) / 4).clamp(-128, 127);
                    }
                }
                _ => unreachable!(),
            }
        }
        Plan {
            at: p,
            state: b,
            heat,
            intake,
            order: task,
            decoded,
            reading,
        }
    }
    pub(super) fn collect(&self, execution: &Execution) -> (Vec<Plan>, Vec<Request>) {
        let t = self.tick + 1;
        let mut indices = self.pages.keys().copied().collect::<Vec<_>>();
        if execution.reverse {
            indices.reverse()
        }
        let n = self.cells.len() / 16;
        let (mut plans, mut orders) = execution.pool.install(|| {
            rayon::join(
                || {
                    indices
                        .par_iter()
                        .with_min_len(32)
                        .map(|&p| self.plan(p, &self.pages[&p]))
                        .collect::<Vec<_>>()
                },
                || {
                    (0..n)
                        .into_par_iter()
                        .with_min_len(128)
                        .filter_map(|j| {
                            let i = if execution.reverse { n - 1 - j } else { j };
                            let p = self.visiting(t, i);
                            let c = &self.cells[p];
                            let hash = noise(self.seed, t, p, 1);
                            // Material can bind in the absence of an emitter. Random
                            // input is one uniformly distributed nibble per contact.
                            let surface = (hash & 7) == 0 && self.pages.contains_key(&p);
                            if ((hash & 4095) == 0 || surface)
                                && c.loose > 0
                                && c.power >= 8
                                && c.fluid > 1
                            {
                                return Some(self.request(
                                    p,
                                    p,
                                    0,
                                    Task::Bind(((hash >> 32) & 15) as u8),
                                ));
                            }
                            let q = self.neighbor(p, ((hash >> 16) & 3) as u8)?;
                            let receiver = &self.cells[q];
                            let head = c.height as u32 + c.fluid * 4;
                            let other = receiver.height as u32 + receiver.fluid * 4;
                            (c.fluid > 0
                                && head > other + 4
                                && c.power >= 2
                                && c.height.abs_diff(receiver.height) < 100)
                                .then(|| self.request(p, q, 0, Task::Drift))
                        })
                        .collect::<Vec<_>>()
                },
            )
        });
        plans.sort_unstable_by_key(|p| p.at);
        orders.extend(plans.iter().filter_map(|p| p.order));
        // Independent rank per actor and tick, with a total deterministic
        // tie-break. No iteration-order priority and no retry lottery.
        orders.sort_unstable_by_key(|r| (r.rank, r.at, r.id));
        (plans, orders)
    }
}
