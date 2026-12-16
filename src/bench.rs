//! One case per process to keep allocator peaks comparable. HTTP replicas
//! consume actual compact observation frames via an ephemeral loopback socket.
use super::*;
use std::{
    io::Read,
    net::{TcpListener, TcpStream},
    sync::{Arc, RwLock},
    thread,
    time::Duration,
};
type Published = Arc<RwLock<Arc<Vec<u8>>>>;
fn memory() -> Result<(u64, u64)> {
    let status = fs::read_to_string("/proc/self/status")?;
    let rate = |key: &str| {
        status
            .lines()
            .find(|line| line.starts_with(key))
            .and_then(|s| s.split_whitespace().nth(1))
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    };
    Ok((rate("VmRSS:"), rate("VmHWM:")))
}
fn percentile(v: &[u128], q: usize) -> u128 {
    v[(v.len() * q).div_ceil(100).saturating_sub(1)]
}
fn serve(
    listener: TcpListener,
    frames: Published,
    requests: usize,
) -> thread::JoinHandle<Result<()>> {
    thread::spawn(move || {
        for _ in 0..requests {
            let (mut conn, _) = listener.accept()?;
            conn.set_read_timeout(Some(Duration::from_secs(3)))?;
            let mut req = [0; 1024];
            let n = conn.read(&mut req)?;
            ensure!(req[..n].starts_with(b"GET /frame "));
            let data = frames.read().unwrap().clone();
            write!(conn,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",data.len())?;
            conn.write_all(&data)?;
        }
        Ok(())
    })
}
fn get(addr: std::net::SocketAddr, expect: u64) -> Result<usize> {
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3))?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.write_all(b"GET /frame HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    let mut b = Vec::new();
    stream.read_to_end(&mut b)?;
    let start = b.windows(4).position(|s| s == b"\r\n\r\n").unwrap();
    let v: Value = serde_json::from_slice(&b[start + 4..])?;
    ensure!(v["tick"] == expect);
    Ok(b.len())
}
fn arrange(s: &mut Core, case: &str) -> Result<()> {
    let side = s.side;
    match case {
        "silent" => {
            // Inert dry fixture. Move all mobile or loose units to the
            // subsurface without modifying the material total.
            for c in &mut s.cells {
                c.bed += c.loose + c.fluid;
                c.loose = 0;
                c.fluid = 0
            }
            s.ledger.stock = s.recount();
        }
        "active" => {}
        "simple" | "dense" | "complex" => {
            let count = match case {
                "simple" => 512,
                "dense" => 2048,
                _ => 64,
            };
            for k in 0..count {
                let p = (k * 31 + side + 3) % (side * side);
                let word = if case == "complex" {
                    &[9, 15, 10, 7, 8, 6, 12, 13, 11, 5, 9, 15, 10, 4, 7, 5][..]
                } else {
                    &[7, 0][..]
                };
                s.fixture(p, word, (k % 4) as u8)?;
            }
        }
        "contention" => {
            // Four adjacent actuators target one vacant centre, including
            // collisions, failed withdrawals, wear and pile movement.
            for k in 0..512 {
                let p = (k / (side / 4) * 4 + 2) * side + k % (side / 4) * 4 + 2;
                for d in 0..4 {
                    let q = s.neighbor(p, d).unwrap();
                    s.fixture(q, &[6, 12, 13, 7, 6, 11], (d + 2) % 4)?;
                }
            }
        }
        _ => bail!("unknown fixture"),
    }
    s.reconcile()
}
pub fn run(root: &Path, a: Vec<String>) -> Result<()> {
    ensure!(
        a.len() == 4,
        "provide case, side, threads, NUMA placement label"
    );
    let case = &a[0];
    let side = a[1].parse()?;
    let threads = a[2].parse()?;
    ensure!([256, 512].contains(&side));
    let e = Execution::new(threads)?;
    let mut s = Core::new(20261216, side);
    arrange(&mut s, case)?;
    let mut d = Detector::default();
    let initial_count = s.pages.len();
    let count = 256;
    let frequency = 8;
    let copies = 4;
    let published: Published = Arc::new(RwLock::new(Arc::new(vec![])));
    let socket = TcpListener::bind("127.0.0.1:0")?;
    let endpoint = socket.local_addr()?;
    let server = serve(socket, published.clone(), count / frequency * copies);
    let mut history = zstd::Encoder::new(fs::File::create(root.join("observations.zst"))?, 2)?;
    let mut log = fs::File::create(root.join("cursor.log"))?;
    let mut queries = 0;
    let mut bytes = 0;
    let mut micros = vec![];
    let mut inclusive = vec![];
    let mut peak = initial_count;
    let mut snapshot = 0;
    let mut pause = 0;
    let start = Instant::now();
    for i in 1..=count {
        let step = Instant::now();
        let r = s.step(&e)?;
        micros.push(step.elapsed().as_micros());
        d.observe(&s, &r)?;
        peak = peak.max(s.pages.len());
        bincode::serialize_into(&mut history, &(s.tick, &r.changes, s.ledger))?;
        if i % frequency == 0 {
            let points = s
                .pages
                .iter()
                .map(|(k, p)| (*k, p.id, p.len, p.power, p.dormant, p.facing, p.wear))
                .collect::<Vec<_>>();
            let field = s
                .cells
                .iter()
                .step_by(side / 4 + 1)
                .map(|c| (c.height, c.fluid, c.power, c.loose, c.fixed))
                .collect::<Vec<_>>();
            let data = serde_json::to_vec(
                &json!({"tick":s.tick,"side":side,"points":points,"field":field,"ledger":s.ledger}),
            )?;
            *published.write().unwrap() = Arc::new(data);
            // Independent readers verify the response and exact committed tick.
            let payloads = thread::scope(|scope| {
                let mut handles = Vec::new();
                for _ in 0..copies {
                    let tick = s.tick;
                    handles.push(scope.spawn(move || get(endpoint, tick)))
                }
                handles
                    .into_iter()
                    .map(|h| h.join().unwrap())
                    .collect::<Result<Vec<_>>>()
            })?;
            bytes += payloads.iter().sum::<usize>();
            queries += payloads.len();
        }
        if i == 160 {
            let began = Instant::now();
            snapshot = persistence::commit(&root.join("roundtrip.bin"), &s, &d)?;
            pause = began.elapsed().as_micros();
        }
        writeln!(
            log,
            "{} {} {} {}",
            s.tick, s.ledger.stock.energy, s.ledger.absorbed, s.ledger.heat
        )?;
        log.sync_data()?;
        inclusive.push(step.elapsed().as_micros());
    }
    history.finish()?.sync_all()?;
    server.join().unwrap()?;
    let wall = start.elapsed().as_secs_f64();
    s.reconcile()?;
    micros.sort_unstable();
    inclusive.sort_unstable();
    let history_size = fs::metadata(root.join("observations.zst"))?.len();
    let (rss, peak_kib) = memory()?;
    let percentile_row = |v: &[u128]| json!({"median":percentile(v,50),"p95":percentile(v,95),"p99":percentile(v,99),"max":v.last()});
    let v = json!({"case":case,"side":side,"threads":threads,"placement":a[3],"seed":s.seed,"steps":s.tick,"initial":initial_count,"peak":peak,"end":s.pages.len(),
    "wall":wall,"hz":s.tick as f64/wall,"compute_us":percentile_row(&micros),"inclusive_us":percentile_row(&inclusive),
    "snapshot_us":pause,"snapshot_bytes":snapshot,"history_bytes":history_size,"cursor_bytes":log.metadata()?.len(),
    "network_bytes":bytes,"requests":queries,"rss_kib":rss,"peak_kib":peak_kib,"conflicts":s.ledger.conflicts,
    "operations":s.ledger.operations,"balance":s.ledger.residuals(),"hash":s.hash()});
    fs::write(root.join("summary.json"), serde_json::to_vec_pretty(&v)?)?;
    println!("{v}");
    Ok(())
}
