//! Bounded, read-only projections. A structure is an occupied page. Its
//! energetic condition and its biological interpretation are different axes.
use crate::{
    chain::Link,
    manifest::{Manifest, STEP_MS},
};
use genesis_lattice::{evidence::Detector, Core, Page, Run, POOLS};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Census {
    pub active: usize,
    pub low: usize,
    pub dormant: usize,
    pub unclassified: usize,
    pub connected: usize,
    pub largest: u8,
    pub distinct: usize,
    pub lengths: [u32; 17],
    pub symbols: [u32; 16],
    pub regions: [u32; 16],
    pub oldest: Option<u64>,
    pub oldest_step: Option<u64>,
    pub phase: String,
}
pub fn phase(p: &Page) -> u8 {
    if p.dormant {
        2
    } else if p.quiescent || p.source.is_some() {
        1
    } else {
        0
    }
}
impl Census {
    pub fn count(c: &Core) -> Self {
        let mut v = Self::default();
        let mut words = BTreeSet::new();
        for (&i, p) in &c.pages {
            match phase(p) {
                2 => v.dormant += 1,
                1 => v.low += 1,
                _ => v.active += 1,
            }
            if v.oldest.is_none_or(|id| id > p.id) {
                v.oldest = Some(p.id);
                v.oldest_step = Some(p.start);
            }
            v.connected += p.latch.is_some() as usize;
            v.lengths[p.len as usize] += 1;
            v.largest = v.largest.max(p.len);
            v.regions[(i / c.side * 4 / c.side) * 4 + i % c.side * 4 / c.side] += 1;
            for j in 0..p.len {
                v.symbols[p.symbol(j) as usize] += 1;
            }
            words.insert((p.len, p.word));
        }
        v.distinct = words.len();
        v.unclassified = c.pages.len();
        v.phase = if c.pages.is_empty() {
            if c.serial == 0 {
                "matter"
            } else {
                "no_detection"
            }
        } else if v.dormant == c.pages.len() {
            "dormant_only"
        } else if v.active == 0 {
            "low_only"
        } else {
            "structures"
        }
        .into();
        v
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Observations {
    pub seen: BTreeSet<String>,
    pub peak: u64,
    pub era: u64,
    pub since: u64,
    pub state: String,
    pub first: BTreeMap<String, u64>,
    pub last: BTreeMap<String, u64>,
    pub region_seen: [u64; 16],
    pub region_since: [u64; 16],
    pub populated: [bool; 16],
}
impl Observations {
    pub fn events(&mut self, c: &Core, d: &Detector, counts: &Census, run: &Run) -> Vec<Value> {
        use genesis_lattice::evidence::Change;
        let t = c.tick;
        let mut events = vec![];
        let mut first = |key: &str, id: u64, condition: bool, label: &str, candidate: bool| {
            if condition && self.seen.insert(key.to_owned()) {
                self.first.insert(key.into(), t);
                events.push(json!({"kind":key,"tick":t,"id":id,"text":label,"status":if candidate{"candidate"}else{"observed"}}));
            }
        };
        first(
            "genesis",
            0,
            t == 0,
            "创世。地表、矿物与能量场开始运行，初始绑定符号为零。",
            false,
        );
        first(
            "transport",
            0,
            !c.flight.is_empty(),
            "首次记录到局部转移，已从来源扣除在途物质或能量。",
            false,
        );
        let mut write = 0;
        let mut wake = 0;
        let mut sleep = 0;
        let mut loss = 0;
        let mut motion = 0;
        let mut trace = 0;
        let mut link = 0;
        for change in &run.changes {
            match *change {
                Change::Write(m) if m.source == 0 && write == 0 => write = m.id,
                Change::Write(m) if m.source > 0 && link == 0 => link = m.id,
                Change::Wake(id) if wake == 0 => wake = id,
                Change::Sleep(id) if sleep == 0 => sleep = id,
                Change::Terminated { id, .. } if loss == 0 => loss = id,
                Change::Move { id, .. } if motion == 0 => motion = id,
                Change::Trace(id, _) if trace == 0 => trace = id,
                _ => {}
            }
        }
        first(
            "binding",
            write,
            write != 0,
            "首次观测到自由物质结合成一个带符号的结构。",
            false,
        );
        first(
            "termination",
            loss,
            loss != 0,
            "首次记录结构终止，剩余物质进入当地遗留物池。",
            false,
        );
        first(
            "writing",
            link,
            link != 0,
            "首次记录相邻结构之间的一次付费写入。",
            false,
        );
        first(
            "motion",
            motion,
            motion != 0,
            "首次记录结构在地表改变位置。",
            false,
        );
        first(
            "return",
            0,
            c.ledger.returned > 0,
            "首次有遗留物经耗能转化回到地表物质池。",
            false,
        );
        first(
            "sleep",
            sleep,
            sleep != 0,
            "首次有结构进入低消耗保存状态。",
            false,
        );
        first(
            "wake",
            wake,
            wake != 0,
            "首次有休眠结构恢复活动，身份延续。",
            false,
        );
        first(
            "trace",
            trace,
            trace != 0,
            "首次有搬运的物质成为地表构造，并留下可衰减的痕迹。",
            false,
        );
        first(
            "copy",
            0,
            d.completed > 0,
            "首次记录有逐位来源的完整传递，能否独立延续仍需核查。",
            true,
        );
        let witness = d.recent.first().map_or(0, |w| w.second.id);
        first(
            "chain",
            witness,
            d.chains > 0,
            "观察到接收方断开连接后向第三个结构进行完整写入，待独立复核。",
            true,
        );
        first(
            "variation",
            d.recent
                .iter()
                .find(|v| v.inherited_change)
                .map_or(0, |v| v.second.id),
            d.inherited > 0,
            "发现写入差异继续传递的候选记录。",
            true,
        );
        if self.state != counts.phase {
            self.state = counts.phase.clone();
            self.era += 1;
            self.since = t;
            if t > 0 {
                let text = match self.state.as_str() {
                    "no_detection" => "当前已无绑定结构，尚未检出可延续结构。",
                    "dormant_only" => "观测到的结构均处于休眠状态。",
                    "low_only" => "当前仅检出低活动或休眠结构。",
                    _ => "地表检出活动结构。来源由逐次写入记录追踪。",
                };
                events.push(json!({"tick":t,"kind":"period","id":0,"text":text,"period":self.era,"status":"observed"}))
            }
        }
        let n = c.pages.len() as u64;
        if n > self.peak {
            if n >= 16 && n.ilog2() > self.peak.max(1).ilog2() {
                events.push(json!({"tick":t,"kind":"extent","id":0,"text":format!("同时存在的结构达到 {n} 个。"),"status":"observed"}));
            }
            self.peak = n;
        }
        for (i, x) in counts.symbols.iter().enumerate() {
            if *x > 0 {
                let key = format!("glyph-{i}");
                self.first.entry(key.clone()).or_insert(t);
                self.last.insert(key, t);
            }
        }
        for (i, &n) in counts.regions.iter().enumerate() {
            if n > 0 {
                if self.region_seen[i] + 1 < t {
                    self.region_since[i] = t
                }
                self.region_seen[i] = t;
                if t - self.region_since[i] >= 31 {
                    self.populated[i] = true
                }
            } else if self.populated[i] && t - self.region_seen[i] >= 32 {
                self.populated[i] = false;
                events.push(json!({"tick":t,"kind":"local_absence","region":i,"id":0,"status":"observed","text":format!("区域 {} 连续 32 步未检出结构，原因未确定。",i+1)}));
            }
        }
        events
    }
}
pub fn summary(c: &Core, d: &Detector, z: &Census, observer: &Observations) -> Value {
    json!({"tick":c.tick,"side":c.side,"simSeconds":c.tick as f64*(STEP_MS as f64/1000.),
        "day":c.tick/256,"dayStep":c.tick%256,"structures":c.pages.len(),"totalStructures":c.serial,
        "confirmedLife":0,"originStatus":"unverified","census":z,"ledger":c.ledger,"pools":POOLS,
        "residual":c.ledger.residuals(),"copies":d.completed,"chains":d.chains,"inherited":d.inherited,"incomplete":d.gaps,
        "peak":observer.peak,"period":observer.era,"periodSince":observer.since,"first":observer.first,"last":observer.last})
}
pub fn stamp(mut f: Value, m: &Manifest, ms: u64, running: u64, link: &Link) -> Value {
    let real = ms.saturating_sub(m.created_ms);
    let sim = f["tick"].as_u64().unwrap() * STEP_MS;
    let ratio = |d: u64| (d > 0).then(|| sim as f64 / d.max(1) as f64);
    let fields = json!({"created":m.created_ms/1000,"createdMs":m.created_ms,"updated":ms/1000,"updatedMs":ms,"worldId":m.id,
        "elapsedMs":running,"calendarMs":real,"offlineMs":real.saturating_sub(running),"actualRate":ratio(running),"calendarRate":ratio(real),
        "stepMs":m.step_real_ms,"public":m.public_origin,"release":m.release,"rules":m.rules,"chain":link.hash,"chainStep":link.payload.tick});
    f.as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    f
}
pub fn points(c: &Core) -> Vec<(u64, usize, u8, u16, u8)> {
    c.pages
        .iter()
        .map(|(&p, a)| (a.id, p, a.len, a.power, phase(a)))
        .collect()
}
pub fn terrain(c: &Core) -> Value {
    let bytes = |get: fn(&genesis_lattice::Cell) -> u8| c.cells.iter().map(get).collect::<Vec<_>>();
    json!({"tick":c.tick,"side":c.side,"height":bytes(|b|b.height),"free":bytes(|b|b.loose.min(255)as u8),
        "fluid":bytes(|b|b.fluid.min(255)as u8),"power":bytes(|b|(b.power/2).min(255)as u8),"fixed":bytes(|b|b.fixed.min(255)as u8),
        "trace":bytes(|b|b.trail)})
}
pub fn record_page(p: usize, v: &Page, t: u64, side: usize, dead: bool) -> Value {
    json!({"id":v.id,"tick":t,"cell":p,"x":p%side,"y":p/side,"born":v.start,"age":t.saturating_sub(v.start),
        "sequence":v.code(),"cursor":v.cursor,"pc":v.pc,"power":v.power,"cargo":v.cargo,"wear":v.wear,"heading":v.facing,
        "sleeping":v.dormant,"phase":if dead {3}else{phase(v)},"sourceLink":v.source,"targetLink":v.latch,"operations":v.operations,
        "responsive":v.has(9),"adaptive":v.has(15),"sensor":v.sensor,"previous":v.earlier,"memory":v.memory,"coupling":v.coupling,"dead":dead})
}
