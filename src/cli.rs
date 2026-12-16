use super::*;
use crate::runtime::{self, Session};
use anyhow::Context;
use genesis_lattice::evidence::Change;
const HELP: &str = r#"GENESIS · reproducible digital matter
  genesis init DIR SEED [interval-ms]        create an independent local instance
  genesis serve DIR                          advance continuously and serve observation data
  genesis health                             check the local observer
  genesis verify DIR                         check the database, snapshots and hash links
  genesis audit-tip DIR                      verify the current checkpoint, replay and two latest links
  genesis recover-copy COPY RECEIPTS         isolated recovery to the last witnessed commit
  genesis check-archive ORIGIN               reconstruct the initial state and verify the beacon
  genesis check-snapshot FILE                check a snapshot and both inventories
  genesis check-chain ORIGIN FILE.ndjson     verify links against the initial archive
  genesis replay ORIGIN_OR_BIN STEPS [OUTPUT.bin] [EVENTS.jsonl]
  genesis compare A.bin B.bin                compare core and detector separately
  genesis hash ORIGIN_OR_BIN                 print the core digest
  genesis trace ORIGIN_OR_BIN STEPS ID       show events involving a structure
  genesis exercise DIR STEPS                 durable local stress test, rejects public data
  genesis export-chain DIR OUTPUT.ndjson     export committed links from a local database
  genesis controlled NEW_DIR                 run 4 × 32 controlled trials
  genesis unseeded NEW_DIR                   run 12 pre-registered trials
  genesis challenge RUNS NEW_DIR             replay first witnesses with causal controls
  genesis verify-variation RUNS NEW_DIR      reproduce all outcomes and test first inherited edit
  genesis all-windows RUNS NEW_DIR [SEED]    reconstruct all two-transfer windows and run controls
  genesis review START.bin END.bin NEW_DIR  replay and challenge a sealed interval offline
  genesis bench NEW_DIR CASE SIDE WORKERS PLACEMENT
  genesis fingerprint                        print the rule and configuration digests
  genesis plan COMMIT SOURCE_SHA256 ROUND NEW_FILE
  genesis beacon BEACON.json ROUND           verify a signed quicknet round
  genesis launch EMPTY_VOLUME PLAN BEACON    single launch with an external identity anchor"#;
fn load(p: &Path) -> Result<(Core, Detector)> {
    if p.is_dir() {
        let (_, c, d) = manifest::verify(p)?;
        Ok((c, d))
    } else {
        persistence::restore(&fs::read(p)?)
    }
}
fn print_state(c: &Core, d: &Detector) -> Result<()> {
    c.reconcile()?;
    println!(
        "{}",
        json!({"rules":RULES,"classifier":CLASSIFIER,"tick":c.tick,
        "state":c.hash(),"seed":c.seed.to_string(),"ledger":c.ledger,"residuals":c.ledger.residuals(),"structures":c.pages.len(),
        "observer":beacon::hex_sha(bincode::serialize(d)?),"candidates":d.chains})
    );
    Ok(())
}
pub fn command(cmd: &str, a: Vec<String>) -> Result<()> {
    let arg = |i| {
        a.get(i)
            .map(String::as_str)
            .context("missing argument, see help")
    };
    let file = |i| arg(i).map(Path::new);
    let n = |i| Ok::<u64, anyhow::Error>(arg(i)?.parse()?);
    let workers = std::env::var("GENESIS_WORKERS")
        .as_deref()
        .unwrap_or("8")
        .parse::<usize>()?;
    ensure!((1..=16).contains(&workers), "worker bound");
    match cmd {
        "" | "--help" | "help" | "-h" => println!("{HELP}"),
        "fingerprint" => println!(
            "{}",
            json!({"version":manifest::VERSION,"rules":RULES,"fingerprint":manifest::fingerprint(),"configSha256":beacon::hex_sha(manifest::CONFIG)})
        ),
        "serve" => {
            ensure!(a.len() == 1);
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()?
                .block_on(api::serve(file(0)?.into(), workers))?;
        }
        "health" => {
            use std::{io::Read, net::TcpStream, time::Duration};
            let mut probe =
                TcpStream::connect_timeout(&"127.0.0.1:19541".parse()?, Duration::from_secs(3))?;
            probe.set_read_timeout(Some(Duration::from_secs(4)))?;
            probe.write_all(
                b"GET /api/genesis/health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
            )?;
            let mut buf = String::new();
            probe.take(16384).read_to_string(&mut buf)?;
            ensure!(buf.starts_with("HTTP/1.1 200 "), "engine unavailable");
            println!("{}", buf.rsplit("\r\n\r\n").next().unwrap_or_default());
        }
        "plan" => {
            let plan = manifest::Plan::make(arg(0)?.into(), arg(1)?.into(), n(2)?)?;
            let bytes = serde_json::to_vec_pretty(&plan)?;
            let mut out = fs::File::create_new(file(3)?)?;
            out.write_all(&bytes)?;
            out.sync_all()?;
            println!("{}", beacon::hex_sha(&bytes));
        }
        "beacon" => {
            let b: beacon::Beacon = manifest::read(file(0)?)?;
            println!("{}", b.verify(n(1)?)?);
        }
        "init" => {
            let dir = file(0)?;
            let seed = n(1)?;
            let dt = if a.len() == 3 {
                n(2)?
            } else {
                manifest::PERIOD_MS
            };
            ensure!(a.len() == 2 || a.len() == 3);
            if !dir.exists() {
                fs::create_dir_all(dir)?;
            }
            let m = runtime::initial(dir, Some((seed, dt)), None)?;
            println!("{}", serde_json::to_string(&m)?);
        }
        "launch" => {
            ensure!(a.len() == 3);
            let m = runtime::initial(file(0)?, None, Some((file(1)?, file(2)?)))?;
            println!("{}", serde_json::to_string(&m)?);
        }
        "recover-copy" => {
            ensure!(a.len() == 2);
            println!("{}", crate::receipts::recover(file(0)?, file(1)?, workers)?)
        }
        "audit-tip" => {
            ensure!(a.len() == 1);
            let w = Session::open(file(0)?.into(), workers, false, false)?;
            println!("{}", w.report())
        }
        "verify" => {
            let w = Session::open(file(0)?.into(), workers, false, true)?;
            let mut q =
                w.db.prepare("SELECT tick,hash FROM snapshots ORDER BY tick")?;
            let mut count = 0;
            for row in q.query_map([], |r| Ok((r.get::<_, u64>(0)?, r.get::<_, String>(1)?)))? {
                let (t, h) = row?;
                let path = runtime::checkpoint(&w.dir, t);
                let raw = fs::read(path)?;
                ensure!(
                    beacon::hex_sha(&raw) == h && persistence::restore(&raw)?.0.tick == t,
                    "invalid snapshot at {t}"
                );
                count += 1;
            }
            let mut report = w.report();
            report["verifiedSnapshots"] = count.into();
            println!("{report}")
        }
        "exercise" => {
            let root = file(0)?;
            let m: manifest::Manifest = manifest::read(&root.join("origin/world.json"))?;
            ensure!(
                !m.public_origin,
                "offline acceleration is forbidden for the published world"
            );
            let mut s = Session::open(root.into(), workers, false, false)?;
            ensure!(!s.m.public_origin);
            let start = Instant::now();
            let mut durations = vec![];
            for _ in 0..n(1)? {
                let began = Instant::now();
                let dt = s.m.step_real_ms;
                if let Err(err) = s.advance(s.head.stamp + dt, s.head.elapsed + dt) {
                    persistence::fault(&root.join("halt.json"), &s.c, &err.to_string())?;
                    return Err(err);
                }
                durations.push(began.elapsed().as_micros() as u64);
                if s.c.tick.is_multiple_of(256) {
                    let mut r = s.report();
                    r["testSeconds"] = start.elapsed().as_secs_f64().into();
                    r["dbBytes"] = fs::metadata(s.dir.join("timeline.sqlite"))?.len().into();
                    println!("{r}");
                }
            }
            let mut r = s.report();
            r["testSeconds"] = start.elapsed().as_secs_f64().into();
            durations.sort_unstable();
            if !durations.is_empty() {
                r["computeUs"] = json!([50usize, 95, 99, 100]
                    .map(|q| durations[(q * durations.len()).div_ceil(100) - 1]));
            }
            println!("{r}");
        }
        "review" => {
            ensure!(a.len() == 3);
            crate::windows::review(file(2)?, load(file(0)?)?, load(file(1)?)?)?;
        }
        "compare" => {
            let (a, x) = load(file(0)?)?;
            let (b, y) = load(file(1)?)?;
            println!(
                "{}",
                json!({"coreEqual":a==b,"a":a.hash(),"b":b.hash(),"observerEqual":bincode::serialize(&x)?==bincode::serialize(&y)?,
                "differentSites":a.cells.iter().zip(&b.cells).filter(|(l,r)|l!=r).count(),"ticks":[a.tick,b.tick],"mass":[a.ledger.mass,b.ledger.mass]})
            );
            ensure!(a == b, "different states")
        }
        "hash" | "check-snapshot" | "check-archive" => {
            if cmd == "check-archive" {
                ensure!(file(0)?.is_dir())
            }
            let (c, d) = load(file(0)?)?;
            if cmd == "hash" {
                println!("{}", c.hash())
            } else {
                print_state(&c, &d)?;
            }
        }
        "check-chain" => {
            let (m, _, _) = manifest::verify(file(0)?)?;
            println!(
                "{}",
                serde_json::to_string(&chain::check_file(file(1)?, &m)?)?
            );
        }
        "export-chain" => {
            let db = archive::reader(file(0)?)?;
            let mut f = fs::File::create_new(file(1)?)?;
            let mut q = db.prepare("SELECT record FROM links ORDER BY tick")?;
            for row in q.query_map([], |r| r.get::<_, String>(0))? {
                writeln!(f, "{}", row?)?;
            }
            f.sync_all()?;
        }
        "replay" | "trace" => {
            let (mut c, mut d) = load(file(0)?)?;
            let steps = n(1)?;
            let id = if cmd == "trace" { Some(n(2)?) } else { None };
            let mut events = if cmd == "replay" && a.len() > 3 {
                Some(std::io::BufWriter::new(fs::File::create_new(file(3)?)?))
            } else {
                None
            };
            if cmd == "replay" && a.len() > 2 {
                ensure!(!file(2)?.exists(), "output already exists")
            }
            let exec = Execution::new(workers)?;
            for _ in 0..steps {
                let r = c.step(&exec)?;
                d.observe(&c, &r)?;
                for sample in &r.readings {
                    if id == Some(sample.id) {
                        println!("{}", json!({"tick":c.tick,"reading":sample}));
                    }
                    if let Some(out) = &mut events {
                        writeln!(out, "{}", json!({"tick":c.tick,"reading":sample}))?;
                    }
                }
                for event in &r.changes {
                    if let Some(id) = id {
                        let take = match *event {
                            Change::Write(m) => m.id == id || m.source == id,
                            Change::Release { source, id: k } => source == id || k == id,
                            Change::Terminated { id: k, .. }
                            | Change::Move { id: k, .. }
                            | Change::Sleep(k)
                            | Change::Wake(k)
                            | Change::Damage(k)
                            | Change::Signal(k, _)
                            | Change::Hold(k, _)
                            | Change::Transfer(k, _)
                            | Change::Trace(k, _) => k == id,
                        };
                        if take {
                            println!("{}", json!({"tick":c.tick,"change":event}))
                        }
                    }
                    if let Some(out) = &mut events {
                        writeln!(out, "{}", json!({"tick":c.tick,"change":event}))?
                    }
                }
            }
            if let Some(out) = &mut events {
                out.flush()?;
            }
            if cmd == "replay" && a.len() > 2 {
                let data = persistence::seal(&c, &d)?;
                let mut f = fs::File::create_new(file(2)?)?;
                f.write_all(&data)?;
                f.sync_all()?
            }
            print_state(&c, &d)?;
        }
        _ => bail!("unknown command\n{HELP}"),
    }
    Ok(())
}
