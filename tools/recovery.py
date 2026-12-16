#!/usr/bin/env python3
"""Black-box exercise of the release executable, always in a fresh temporary directory."""
import argparse
import concurrent.futures as futures
import json
import os
from pathlib import Path
import secrets
import shutil
import socket
import sqlite3
import subprocess
import tempfile
import time
import urllib.error
import urllib.request

parser = argparse.ArgumentParser()
parser.add_argument("--bin", type=Path, default=Path("target/release/genesis"))
args = parser.parse_args()
binary = str(args.bin.resolve())
env = {k: v for k, v in os.environ.items() if not k.startswith("GENESIS_")}
env["GENESIS_WORKERS"] = "4"

def cli(*args, ok=True, **opts):
    r = subprocess.run([binary, *map(str, args)], stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                       text=True, timeout=90, env=env | opts)
    assert (r.returncode == 0) == ok, (args, r.returncode, r.stderr[-256:])
    return r.stdout

def request(path, post=None, key=None, code=200, raw=False):
    headers = {"Content-Type": "application/json"}
    if key is not None:
        headers["x-genesis-key"] = key
    data = json.dumps(post).encode() if post is not None else None
    req = urllib.request.Request(base + path, data=data, headers=headers)
    try:
        response = urllib.request.urlopen(req, timeout=12)
    except urllib.error.HTTPError as err:
        response = err
    with response:
        assert response.status == code, (path, response.status, code)
        if code != 200:
            return None
        body = response.read()
        return body if raw else json.loads(body)

def start():
    p = subprocess.Popen([binary, "serve", str(vault)], env=env, stdout=subprocess.DEVNULL)
    try:
        for _ in range(200):
            if p.poll() is not None:
                raise RuntimeError("server exited")
            try:
                request(api + "health")
                return p
            except (OSError, urllib.error.URLError):
                time.sleep(.03)
        raise RuntimeError("timeout starting the observer")
    except Exception:
        p.kill()
        p.wait()
        raise

def wait_step(minimum):
    for _ in range(400):
        f = request(api + "frame")
        if f["tick"] >= minimum:
            return f
        time.sleep(.05)
    raise RuntimeError("no progress")

with tempfile.TemporaryDirectory(prefix="genesis-recovery-") as root:
    root = Path(root)
    vault = root / "local"
    with socket.socket() as port:
        port.bind(("127.0.0.1", 0))
        address = "127.0.0.1:" + str(port.getsockname()[1])
    env["GENESIS_BIND"] = address
    base = "http://" + address
    api = "/api/genesis/"
    admin = "/internal/control"
    key = secrets.token_hex(32)
    secret = root / "ops.key"
    secret.write_text(key)
    env["GENESIS_KEY_FILE"] = str(secret)
    report = root / "backup.json"
    env["GENESIS_BACKUP_STATUS"] = str(report)
    book = root / "receipts"
    book.mkdir()
    env["GENESIS_RECEIPTS"] = str(book)
    cli("serve", vault, ok=False)
    assert not vault.exists()
    source = json.loads(cli("init", vault, 331, 90))
    report.write_text(json.dumps(dict(id=source["id"], tick=0, verifiedMs=source["createdMs"],
                                      hash=source["initialHash"], note="must-not-be-forwarded")))
    assert source["initialStructures"] == 0 and not source["publicOrigin"]
    before = root / "at-origin"
    shutil.copytree(vault, before)
    cli("serve", vault, GENESIS_RECEIPTS=str(root / "absent"), ok=False)
    cli("init", vault, 332, 90, ok=False)
    cli("serve", vault, ok=False, GENESIS_PLAN_SHA256="0" * 64)
    p = start()
    try:
        cli("verify", vault, ok=False)
        request(admin, {"action": "status"}, code=403)
        request(admin, {"action": "checkpoint"}, "wrong", code=403)
        request(admin, {"action": "speed"}, key, code=403)
        request(api + "frame", {"action": "reset"}, code=405)
        request(api + "origin/writer.lock", code=404)
        request(api + "snapshot/87123", code=404)
        request(api + "patch/65536", code=404)
        request(api + "structure/999999", code=404)
        assert request(api + "world")["manifest"] == source
        assert request(api + "origin/initial.bin", raw=True) == (vault / "origin/initial.bin").read_bytes()
        assert request(api + "snapshot/0", raw=True) == (vault / "origin/initial.bin").read_bytes()
        first = wait_step(5)
        assert first["residual"] == [0, 0]
        with futures.ThreadPoolExecutor(max_workers=4) as pool:
            pages = list(pool.map(lambda n: request(api + n), ["terrain", "patch/0", "replay/0", "events"]))
        assert len(pages[0]["free"]) == 65536 and len(pages[1]["cells"]) == 81
        assert pages[2]["at"]["stateHash"] == source["initialHash"]
        assert pages[2]["after"]["tick"] == 1 and pages[3][-1]["kind"] == "genesis"
        assert request(api + "trend")[0]["chain"] == pages[2]["at"]["chain"]
        assert request(api + "data.csv", raw=True).startswith(b"step,world_seconds")
        assert request(api + "chain.ndjson", raw=True)
        assert request(admin, {"action": "verify"}, key)["ok"]
        assert request(admin, {"action": "checkpoint"}, key)["ok"]
        assert not request(admin, {"action": "checkpoint"}, key)["ok"]
        assert request(admin, {"action": "status"}, key)["residuals"] == [0, 0]
        receipt = request(admin, {"action": "status"}, key)["backup"]
        assert receipt["hash"] == source["initialHash"] and "note" not in receipt
        report.write_text(json.dumps(dict(id="another-world")))
        frame = wait_step(39)
        target = frame["points"][0][0]
        assert request(admin, {"action": "status"}, key)["backup"] is None
        desc = request(api + "structure/" + str(target))
        assert desc["id"] == target
        assert request(api + "family/" + str(desc["family"]))["members"]
        for name in ["families", "snapshots", "maintenance", "witnesses"]:
            request(api + name)
        roots=request(api+"families")
        assert sum(n for depth,n in roots["depths"]) > 0
        assert all(depth>=0 and n>0 for depth,n in roots["depths"])
        # Kill between regular checkpoints. WAL recovery must restore only
        # transactions that actually committed.
    finally:
        p.kill()
        p.wait()
    killed = json.loads(cli("verify", vault))
    assert killed["tick"] >= frame["tick"] and killed["id"] == source["id"]
    replay = json.loads(cli("replay", vault / "origin", killed["tick"]))
    assert replay["state"] == killed["hash"]
    backup = root / "backup"
    shutil.copytree(vault, backup)
    restored = json.loads(cli("verify", backup, GENESIS_WORKERS="1"))
    assert restored == killed
    # The current schema has additive maintenance and sampling tables.
    # Dropping those tables only on a disposable copy recreates schema 1.
    with sqlite3.connect(backup / "timeline.sqlite") as db:
        db.executescript("DROP INDEX extant_depth;DROP TABLE samples;DROP TABLE maintenance;PRAGMA user_version=1;")
    migrated = json.loads(cli("verify", backup, GENESIS_WORKERS="8"))
    assert migrated == killed
    assert json.loads(cli("audit-tip", backup))["hash"] == killed["hash"]
    with sqlite3.connect(backup / "timeline.sqlite") as db:
        entry = db.execute("SELECT events FROM entries WHERE tick=0").fetchone()[0]
        db.execute("UPDATE entries SET events='[]' WHERE tick=0")
    cli("verify", backup, ok=False)
    with sqlite3.connect(backup / "timeline.sqlite") as db:
        db.execute("UPDATE entries SET events=? WHERE tick=0", [entry])
        trend = db.execute("SELECT frame FROM trend WHERE tick=0").fetchone()[0]
        db.execute("UPDATE trend SET frame=x'FF' WHERE tick=0")
    cli("verify", backup, ok=False)
    with sqlite3.connect(backup / "timeline.sqlite") as db:
        db.execute("UPDATE trend SET frame=? WHERE tick=0", [trend])
    assert json.loads(cli("verify", backup)) == killed
    time.sleep(.36)
    p = start()
    try:
        after = wait_step(killed["tick"] + 3)
        assert after["worldId"] == source["id"] and after["offlineMs"] >= 300
        assert after["tick"] <= killed["tick"] + 7
    finally:
        p.terminate()
        p.wait(timeout=20)
        assert p.returncode == 0
    resumed = json.loads(cli("verify", vault))
    assert resumed["hash"] == json.loads(cli("replay", vault / "origin", resumed["tick"]))["state"]
    cli("serve", before, ok=False)  # Valid primary data, stale against a second volume.
    damaged = root / "bad-book"
    shutil.copytree(book, damaged)
    with sqlite3.connect(damaged / "receipts.sqlite") as db:
        db.execute("UPDATE positions SET stamp=stamp+1 WHERE tick=2")
    corrupted = root / "no-promotion"
    shutil.copytree(before, corrupted)
    del env["GENESIS_RECEIPTS"]
    cli("recover-copy", corrupted, damaged, ok=False)
    repair = json.loads(cli("recover-copy", before, book))
    assert repair["verified"] and repair["tick"] == resumed["tick"]
    assert repair["hash"] == resumed["hash"] and repair["chain"] == resumed["chain"]
    assert json.loads(cli("verify", before))["hash"] == resumed["hash"]
    env["GENESIS_RECEIPTS"] = str(book)
    cli("serve", before, ok=False)
    path = root / "chain.ndjson"
    cli("export-chain", vault, path)
    assert json.loads(cli("check-chain", vault / "origin", path))["hash"] == resumed["chain"]
    path.write_bytes(path.read_bytes().replace(b'"structureCount":0', b'"structureCount":17', 1))
    cli("check-chain", vault / "origin", path, ok=False)
    # Every destructive fault is confined to the restored test copy.
    snap = backup / "checkpoints" / ("%020d.bin" % killed["checkpoint"])
    raw = snap.read_bytes()
    snap.write_bytes(raw[:100])
    cli("verify", backup, ok=False)
    snap.write_bytes(raw)
    old = backup / "world-id"
    old.write_text("bad")
    cli("verify", backup, ok=False)
    old.write_text(killed["id"])
    with sqlite3.connect(backup / "timeline.sqlite") as db:
        db.execute("UPDATE meta SET v='0' WHERE k='checksum'")
    cli("verify", backup, ok=False)
    cli("serve", vault, ok=False, GENESIS_DISK_RESERVE_MIB="16777216")
    evidence = json.loads((vault / "halt.json").read_text())
    assert evidence["committed"] == resumed["tick"] and evidence["hash"] == resumed["hash"]
    cli("serve", vault, ok=False)
    print(json.dumps({
        "suite": "durability-and-access", "seed": 331,
        "killedTick": killed["tick"], "recoveredFrom": killed["checkpoint"],
        "recoveredHash": killed["hash"], "continuedTo": resumed["tick"],
        "finalState": resumed["hash"], "balance": resumed["residuals"],
        "checks": ["reader-only", "authentication", "wrong-volume", "missing-volume",
                   "one-writer", "no-reinitialization", "damaged-snapshot", "altered-checksum",
                   "tampered-chain", "SIGKILL", "SIGTERM", "no-catch-up", "restart",
                   "backup", "schema-1-to-4", "transfer-depths", "low-disk-halt", "replay", "refuses-halted-data",
                   "receipt-scope", "altered-events", "damaged-trend", "tip-audit",
                   "missing-receipts","stale-primary","receipt-corruption","second-volume-recovery","isolated-copy-lock"]
    }, sort_keys=True))
