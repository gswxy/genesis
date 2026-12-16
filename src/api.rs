//! Public read-only API, independently runnable viewer and protected
//! operational checks. No API input is visible to the dynamics.
use crate::{
    archive, beacon, manifest, runtime,
    service::{self, Observer, Request},
    view,
};
use anyhow::{ensure, Result};
use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use genesis_lattice::{persistence, Core, Execution};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{fs, net::SocketAddr, path::PathBuf, time::Duration};
use tokio::sync::oneshot;
use tower_http::{compression::CompressionLayer, timeout::TimeoutLayer};

#[derive(Deserialize, Default)]
pub struct Range {
    pub since: Option<u64>,
    pub before: Option<u64>,
    pub from: Option<u64>,
}
impl Range {
    fn before(&self) -> u64 {
        self.before.unwrap_or(i64::MAX as u64).min(i64::MAX as u64)
    }
}
fn bytes(v: impl Into<Bytes>, mime: &'static str) -> Response {
    (
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "no-store"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        v.into(),
    )
        .into_response()
}
fn error(status: StatusCode) -> Response {
    (status, Json(json!({"status":status.as_u16()}))).into_response()
}
fn ok(v: Value) -> Response {
    Json(v).into_response()
}
async fn frame(State(app): State<Observer>, Query(range): Query<Range>) -> Response {
    let p = app.read();
    if range.since == Some(p.core.tick) {
        return StatusCode::NO_CONTENT.into_response();
    }
    bytes(p.public.clone(), "application/json")
}
async fn terrain(State(app): State<Observer>, Query(range): Query<Range>) -> Response {
    let p = app.read();
    if range.since == Some(p.terrain.0) {
        return StatusCode::NO_CONTENT.into_response();
    }
    bytes(p.terrain.1.clone(), "application/json")
}
async fn world(State(app): State<Observer>) -> Response {
    ok(
        json!({"manifest":*app.manifest,"current":app.read().summary,"files":manifest::ARCHIVE,
        "rulesHistory":[{"tick":0,"rules":app.manifest.rules,"commit":app.manifest.commit,"fingerprint":app.manifest.rule_fingerprint}],
        "classifier":app.manifest.classifier,"source":manifest::TOOLS}),
    )
}
async fn health(State(app): State<Observer>) -> Response {
    let p = app.read();
    let age = manifest::now_ms().saturating_sub(p.health["updatedMs"].as_u64().unwrap());
    if age > app.manifest.step_real_ms.saturating_mul(12).max(60000) {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"status":"stale","tick":p.core.tick})),
        )
            .into_response();
    }
    ok(p.health.clone())
}
fn sample(c: &Core, i: usize) -> Value {
    let s = c.side;
    let (x, y) = (i % s, i / s);
    let mut cells = vec![];
    let inside = |at: usize| (at % s).abs_diff(x) <= 8 && (at / s).abs_diff(y) <= 8;
    for yy in y.saturating_sub(8)..=(y + 8).min(s - 1) {
        for xx in x.saturating_sub(8)..=(x + 8).min(s - 1) {
            let j = yy * s + xx;
            let p = c
                .pages
                .get(&j)
                .map(|v| view::record_page(j, v, c.tick, s, false));
            cells.push(json!({"index":j,"light":c.sun(c.tick,j),"matter":c.cells[j],"page":p}));
        }
    }
    let flight = c
        .flight
        .iter()
        .filter(|p| inside(p.to) || inside(p.from))
        .collect::<Vec<_>>();
    json!({"tick":c.tick,"center":i,"side":c.side,"cells":cells,"flight":flight})
}
async fn patch(State(app): State<Observer>, Path(i): Path<usize>) -> Response {
    let p = app.read();
    if i >= p.core.cells.len() {
        return error(StatusCode::NOT_FOUND);
    }
    ok(sample(&p.core, i))
}
async fn read<F>(app: Observer, f: F) -> Response
where
    F: FnOnce(&Observer, &Connection) -> Result<Response> + Send + 'static,
{
    let Ok(permit) = app.readers.clone().try_acquire_owned() else {
        return error(StatusCode::TOO_MANY_REQUESTS);
    };
    match tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let db = archive::reader(&app.dir)?;
        db.execute_batch("BEGIN DEFERRED")?;
        f(&app, &db)
    })
    .await
    {
        Ok(Ok(r)) => r,
        Ok(Err(e))
            if matches!(
                e.downcast_ref::<rusqlite::Error>(),
                Some(rusqlite::Error::QueryReturnedNoRows)
            ) =>
        {
            error(StatusCode::NOT_FOUND)
        }
        Ok(Err(e)) => {
            eprintln!("reader unavailable: {e}");
            error(StatusCode::SERVICE_UNAVAILABLE)
        }
        Err(_) => error(StatusCode::SERVICE_UNAVAILABLE),
    }
}
async fn origin(State(app): State<Observer>, Path(name): Path<String>) -> Response {
    if !manifest::ARCHIVE.contains(&name.as_str()) {
        return error(StatusCode::NOT_FOUND);
    }
    read(app, move |a, _| {
        let mime = match name.as_str() {
            "terrain.csv" => "text/csv; charset=utf-8",
            "initial.bin" => "application/octet-stream",
            "SHA256SUMS" => "text/plain; charset=utf-8",
            _ => "application/json",
        };
        Ok(bytes(fs::read(a.dir.join("origin").join(name))?, mime))
    })
    .await
}
async fn one(
    State(app): State<Observer>,
    Path((kind, id)): Path<(String, u64)>,
    Query(range): Query<Range>,
) -> Response {
    if id > i64::MAX as u64 {
        return error(StatusCode::NOT_FOUND);
    }
    read(app, move |a, db| match kind.as_str() {
        "structure" => {
            let mut v = archive::structure(db, id)?;
            if !v["end"].is_number() {
                let p = a.read();
                if let Some((i, b)) = p.core.pages.iter().find(|(_, b)| b.id == id) {
                    v["live"] = view::record_page(*i, b, p.core.tick, p.core.side, false);
                    v["reading"] = json!(p.samples.get(&id));
                } else {
                    v["refresh"] = true.into();
                }
            }
            Ok(ok(v))
        }
        "family" => Ok(ok(archive::family(db, id, range.before())?)),
        "replay" => Ok(ok(archive::history(db, id)?)),
        "snapshot" => {
            let h: String = db.query_row(
                "SELECT hash FROM snapshots WHERE tick=? AND permanent=1",
                [id],
                |r| r.get(0),
            )?;
            let raw = fs::read(runtime::checkpoint(&a.dir, id))?;
            ensure!(beacon::hex_sha(&raw) == h);
            Ok(bytes(raw, "application/octet-stream"))
        }
        _ => Ok(error(StatusCode::NOT_FOUND)),
    })
    .await
}
async fn many(
    State(app): State<Observer>,
    Path(kind): Path<String>,
    Query(range): Query<Range>,
) -> Response {
    let before = range.before();
    read(app,move|_,db| match kind.as_str() {
        "events"=>Ok(ok(archive::journal(db,before)?)),
        "trend"=>Ok(ok(archive::trend(db,before)?)),
        "families"=>Ok(ok(archive::families(db)?)),
        "maintenance"=>Ok(ok(archive::interventions(db,before)?)),
        "chain.ndjson"=>Ok(bytes(archive::chain_page(db,range.from.unwrap_or_default().min(i64::MAX as u64))?,"application/x-ndjson")),
        "data.csv"=>Ok(bytes(archive::csv(db,before)?,"text/csv; charset=utf-8")),
        "snapshots"=>{
            let mut q=db.prepare("SELECT tick,hash,stamp FROM snapshots WHERE permanent=1 AND tick<? ORDER BY tick DESC LIMIT 128")?;
            let rows=q.query_map([before],|r| Ok(json!({"tick":r.get::<_,u64>(0)?,"sha256":r.get::<_,String>(1)?,"realMs":r.get::<_,u64>(2)?})))?.collect::<Result<Vec<_>,_>>()?;
            Ok(ok(Value::Array(rows)))
        }
        "witnesses"=>{
            let mut q=db.prepare("SELECT evidence FROM witnesses WHERE id<? ORDER BY id DESC LIMIT 32")?;
            let mut out=vec![];
            for row in q.query_map(params![before],|r|r.get::<_,Vec<u8>>(0))?{out.push(archive::unpack(&row?)?)}
            Ok(ok(Value::Array(out)))
        }
        _=>Ok(error(StatusCode::NOT_FOUND))
    }).await
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Action {
    action: String,
}
fn credentials(key: Option<[u8; 32]>, headers: &HeaderMap) -> bool {
    use sha2::{Digest, Sha256};
    let Some(k) = key else { return false };
    let Some(provided) = headers.get("x-genesis-key") else {
        return false;
    };
    let digest = Sha256::digest(provided.as_bytes());
    k.iter().zip(digest).fold(0, |diff, (a, b)| diff | (a ^ b)) == 0
}
// Bounded replay on a private copy up to a committed point, never ahead.
fn verify_committed(a: &Observer, db: &Connection) -> Result<Response> {
    let head = runtime::load_cursor(db)?;
    let sum: String = db.query_row(
        "SELECT hash FROM snapshots WHERE tick=?",
        [head.snapshot],
        |r| r.get(0),
    )?;
    let data = fs::read(runtime::checkpoint(&a.dir, head.snapshot))?;
    ensure!(beacon::hex_sha(&data) == sum);
    let (mut c, mut d) = persistence::restore(&data)?;
    ensure!(c.tick == head.snapshot && c.tick <= head.tick && head.tick - c.tick <= 160);
    let engine = Execution::new(1)?;
    while c.tick < head.tick {
        let r = c.step(&engine)?;
        d.observe(&c, &r)?
    }
    c.reconcile()?;
    ensure!(
        c.hash() == head.hash && beacon::hex_sha(bincode::serialize(&d)?) == head.observation_hash
    );
    Ok(ok(
        json!({"ok":true,"from":head.snapshot,"tick":c.tick,"state":head.hash,"residuals":c.ledger.residuals()}),
    ))
}
async fn control(
    State(app): State<Observer>,
    headers: HeaderMap,
    Json(action): Json<Action>,
) -> Response {
    if !credentials(app.key, &headers) {
        return error(StatusCode::FORBIDDEN);
    }
    match action.action.as_str() {
        "status" => ok(app.read().admin.clone()),
        "verify" => read(app, verify_committed).await,
        "checkpoint" => {
            let (tx, rx) = oneshot::channel();
            if app.commands.try_send(Request::Checkpoint(tx)).is_err() {
                return error(StatusCode::TOO_MANY_REQUESTS);
            }
            match tokio::time::timeout(Duration::from_secs(10), rx).await {
                Ok(Ok(v)) => ok(v),
                _ => error(StatusCode::SERVICE_UNAVAILABLE),
            }
        }
        _ => error(StatusCode::FORBIDDEN),
    }
}
async fn shutdown() {
    let mut term =
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).unwrap();
    tokio::select! {_=term.recv()=>(),_=tokio::signal::ctrl_c()=>()}
}
pub async fn serve(dir: PathBuf, workers: usize) -> Result<()> {
    let bind = std::env::var("GENESIS_BIND")
        .unwrap_or_else(|_| "127.0.0.1:19541".into())
        .parse::<SocketAddr>()?;
    let listener = tokio::net::TcpListener::bind(bind).await?;
    let (app, owner) = service::start(dir, workers)?;
    let stop = app.commands.clone();
    let public = Router::new()
        .route("/world", get(world))
        .route("/frame", get(frame))
        .route("/terrain", get(terrain))
        .route("/health", get(health))
        .route("/patch/{index}", get(patch))
        .route("/origin/{name}", get(origin))
        .route("/{kind}/{id}", get(one))
        .route("/{kind}", get(many));
    let api = Router::new()
        .route(
            "/",
            get(|| async { Html(include_str!("../examples/observer.html")) }),
        )
        .route("/internal/control", post(control))
        .nest("/api/genesis", public)
        .layer(DefaultBodyLimit::max(4096))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(20),
        ))
        .layer(CompressionLayer::new())
        .with_state(app);
    let (done, rx) = oneshot::channel();
    let mut http = tokio::spawn(async move {
        axum::serve(listener, api)
            .with_graceful_shutdown(async {
                let _ = rx.await;
            })
            .await
    });
    let mut result = tokio::task::spawn_blocking(move || {
        owner
            .join()
            .unwrap_or_else(|_| Err(anyhow::anyhow!("world owner failed")))
    });
    let finish = tokio::select! {
        stopped=&mut http=>{
            let _=stop.send(Request::Stop);
            result.await??;
            stopped??;
            anyhow::bail!("observer ended unexpectedly")
        }
        r=&mut result=>r?,
        _=shutdown()=>{
            let _=stop.send(Request::Stop);
            result.await?
        }
    };
    let _ = done.send(());
    tokio::time::timeout(Duration::from_secs(10), http).await???;
    finish
}
