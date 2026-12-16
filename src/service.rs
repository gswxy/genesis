//! Wall clock scheduling and bounded observation. The paused process never
//! catches up missed work. No HTTP request can enqueue an extra transition.
use crate::{
    archive,
    manifest::{self, now_ms, Manifest},
    runtime::{self, Session},
    view,
};
use anyhow::{ensure, Result};
use axum::body::Bytes;
use genesis_lattice::Core;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
        Arc, RwLock,
    },
    time::{Duration, Instant},
};
use tokio::sync::{oneshot, Semaphore};

pub type ResponseChannel = oneshot::Sender<Value>;
pub enum Request {
    Checkpoint(ResponseChannel),
    Stop,
}
pub struct Page {
    pub core: Core,
    pub samples: archive::Samples,
    pub public: Bytes,
    pub summary: Value,
    pub terrain: (u64, Bytes),
    pub health: Value,
    pub admin: Value,
}
#[derive(Clone)]
pub struct Observer {
    pub page: Arc<RwLock<Arc<Page>>>,
    pub dir: Arc<PathBuf>,
    pub manifest: Arc<Manifest>,
    pub key: Option<[u8; 32]>,
    pub commands: SyncSender<Request>,
    pub readers: Arc<Semaphore>,
}
impl Observer {
    pub fn read(&self) -> Arc<Page> {
        self.page.read().unwrap().clone()
    }
}
pub fn disk_free(path: &Path) -> Result<u64> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let name = CString::new(path.as_os_str().as_bytes())?;
    let mut info = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: name is nul terminated and the kernel initializes the
    // output struct on success. No value is read on failure.
    let result = unsafe { libc::statvfs(name.as_ptr(), info.as_mut_ptr()) };
    if result != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let info = unsafe { info.assume_init() };
    Ok((info.f_bavail as u128 * info.f_frsize as u128).min(u64::MAX as u128) as u64)
}
fn memory_mib() -> u64 {
    fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|x| x.starts_with("VmRSS:"))
                .and_then(|line| line.split_whitespace().nth(1)?.parse::<u64>().ok())
        })
        .unwrap_or(0)
        / 1024
}
fn limit(name: &str, default: u64) -> Result<u64> {
    let value = std::env::var(name).map_or(Ok(default), |v| v.parse::<u64>())?;
    ensure!((32..=16_777_216).contains(&value), "invalid resource limit");
    Ok(value)
}
// Reports are mounted read-only. Never relay arbitrary text, local paths
// or identifiers from an operator's environment over the admin bridge.
fn receipt(s: &Session) -> Option<Value> {
    let path = PathBuf::from(std::env::var_os("GENESIS_BACKUP_STATUS")?);
    if fs::metadata(&path).ok()?.len() > 4096 {
        return None;
    }
    let r: Value = manifest::read(&path).ok()?;
    let at = r["tick"].as_u64()?;
    let verified = r["verifiedMs"].as_u64()?;
    let state = r["hash"].as_str()?;
    (r["id"] == s.m.id
        && at <= s.head.tick
        && verified >= s.m.created_ms
        && verified <= now_ms()
        && state.len() == 64
        && hex::decode(state).is_ok()
        && (at != s.head.tick || state == s.head.hash))
        .then(|| json!({"tick":at,"verifiedMs":verified,"hash":state}))
}
fn publish(s: &Session, old: Option<&Page>, cost: u64) -> Result<Arc<Page>> {
    let t = s.c.tick;
    let ttl = if cost.saturating_mul(10) > s.m.step_real_ms * 7 {
        16
    } else {
        4
    };
    let terrain = if let Some(q) = old.filter(|x| t - x.terrain.0 < ttl) {
        q.terrain.clone()
    } else {
        (t, Bytes::from(serde_json::to_vec(&view::terrain(&s.c))?))
    };
    let mut summary = s.frame.clone();
    summary.as_object_mut().unwrap().remove("points");
    let mut admin = s.report();
    let health = json!({"status":"ok","worldId":s.m.id,"tick":t,"updatedMs":s.head.stamp,"public":s.m.public_origin,
        "checkpoint":s.head.snapshot,"residual":s.c.ledger.residuals()});
    admin["stepCostMs"] = cost.into();
    admin["rssMiB"] = memory_mib().into();
    admin["diskFreeMiB"] = (disk_free(&s.dir)? >> 20).into();
    admin["journalBytes"] = fs::metadata(s.dir.join("timeline.sqlite"))?.len().into();
    admin["snapshotMs"] = s.head.last_saved.into();
    admin["clock"] = summary.clone();
    admin["backup"] = receipt(s).into();
    Ok(Arc::new(Page {
        core: s.c.clone(),
        samples: s.samples.clone(),
        public: serde_json::to_vec(&s.frame)?.into(),
        summary,
        terrain,
        admin,
        health,
    }))
}
pub fn start(
    dir: PathBuf,
    workers: usize,
) -> Result<(Observer, std::thread::JoinHandle<Result<()>>)> {
    use sha2::{Digest, Sha256};
    let mut s = Session::open(dir.clone(), workers, true, false)?;
    let key = if let Some(p) = std::env::var_os("GENESIS_KEY_FILE") {
        let value = fs::read_to_string(p)?;
        let k = value.trim();
        ensure!(
            (32..=256).contains(&k.len()),
            "invalid maintenance key length"
        );
        Some(Sha256::digest(k.as_bytes()).into())
    } else {
        None
    };
    let free = limit("GENESIS_DISK_RESERVE_MIB", 1024)?;
    let rss = limit("GENESIS_RSS_LIMIT_MIB", 1400)?;
    ensure!(rss <= 16384, "RSS limit must not exceed 16 GiB");
    let initial = publish(&s, None, 0)?;
    let page = Arc::new(RwLock::new(initial));
    let (tx, rx) = mpsc::sync_channel(4);
    let app = Observer {
        page: page.clone(),
        dir: Arc::new(dir),
        manifest: Arc::new(s.m.clone()),
        key,
        commands: tx,
        readers: Arc::new(Semaphore::new(4)),
    };
    let handle=std::thread::Builder::new().name("world-owner".into()).spawn(move||{
        let run=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||drive(&mut s,rx,page,free,rss)))
            .unwrap_or_else(|_|Err(anyhow::anyhow!("writer panic")));
        if let Err(e)=&run {
            let last=runtime::load_cursor(&s.db).unwrap_or_else(|_|s.head.clone());
            eprintln!("HALT at committed step {}: {e:#}",last.tick);
            manifest::json_file(&s.dir.join("halt.json"),&json!({"error":e.to_string(),"halt":true,"utc":manifest::utc(now_ms()),
                "committed":last.tick,"hash":last.hash,"tip":last.tip,"checkpoint":last.snapshot,
                "attempted":s.c.tick,"attemptedState":s.c.hash(),"ledger":s.c.ledger,"rules":s.m.rules}))?;
        }
        run
    })?;
    Ok((app, handle))
}
fn drive(
    s: &mut Session,
    rx: Receiver<Request>,
    page: Arc<RwLock<Arc<Page>>>,
    free: u64,
    rss: u64,
) -> Result<()> {
    let start = Instant::now();
    let interval = Duration::from_millis(s.m.step_real_ms);
    let mut next = start + interval;
    let start_elapsed = s.head.elapsed;
    let resume = now_ms();
    ensure!(resume >= s.head.stamp, "wall clock rollback");
    archive::log(
        &s.db,
        resume,
        s.c.tick,
        "start",
        "从已提交的位置开始运行，不补算中断时段。",
    )?;
    let mut last_manual = None;
    let mirror = std::env::var_os("GENESIS_RECEIPTS").map(PathBuf::from);
    loop {
        let secondary = mirror
            .as_deref()
            .map(disk_free)
            .transpose()?
            .unwrap_or(u64::MAX);
        if (disk_free(&s.dir)?.min(secondary) >> 20) < free || memory_mib() >= rss {
            s.backup("资源达到安全线，保存后停止。")?;
            anyhow::bail!("resource reserve reached")
        }
        match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
            Ok(Request::Checkpoint(reply)) => {
                let result = if last_manual
                    .is_some_and(|t: Instant| t.elapsed() < Duration::from_secs(30))
                {
                    json!({"ok":false,"error":"rate_limited"})
                } else {
                    let n = s.backup("管理员请求的一致快照。")?;
                    last_manual = Some(Instant::now());
                    let updated = publish(s, Some(&page.read().unwrap()), 0)?;
                    *page.write().unwrap() = updated;
                    json!({"ok":true,"tick":s.c.tick,"bytes":n,"state":s.head.hash})
                };
                let _ = reply.send(result);
            }
            Ok(Request::Stop) | Err(RecvTimeoutError::Disconnected) => {
                s.backup("正常退出前保存。")?;
                archive::log(&s.db, now_ms(), s.c.tick, "stop", "计算服务正常退出。")?;
                return Ok(());
            }
            Err(RecvTimeoutError::Timeout) => {
                let began = Instant::now();
                let elapsed = start_elapsed
                    .checked_add(start.elapsed().as_millis() as u64)
                    .ok_or_else(|| anyhow::anyhow!("clock range"))?;
                s.advance(now_ms(), elapsed)?;
                let cost = began.elapsed().as_millis() as u64;
                // Keep the last consistent view under pressure. Single-writer
                // transactions and all structures continue without sampling.
                if cost * 10 <= s.m.step_real_ms * 7 || s.c.tick.is_multiple_of(4) {
                    let updated = publish(s, Some(&page.read().unwrap()), cost)?;
                    *page.write().unwrap() = updated;
                }
                next = began + interval;
                if next < Instant::now() {
                    next = Instant::now() + interval
                }
            }
        }
    }
}
