#!/usr/bin/env python3
"""Read-only readiness monitor. Run with no network egress except loopback."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
import time
from http.client import HTTPConnection

def need(ok, what):
    if not ok:
        raise ValueError(what)

def load(file, limit=1 << 16):
    need(0 < file.stat().st_size <= limit, "invalid report size")
    return json.loads(file.read_bytes())

def check():
    base = Path(os.environ["GENESIS_BASE"])
    other = Path(os.environ["GENESIS_SECONDARY"])
    root = base / "vault"
    identity = (base / "anchor/world-id").read_text()
    need(identity == (root / "world-id").read_text(), "unbound volume")
    need(not (root / "halt.json").exists(), "halt recorded")
    need(not (root / "isolated-reconstruction.json").exists(), "recovery clone")
    manifest = load(root / "origin/world.json")
    need(manifest["publicOrigin"] and manifest["id"] == identity, "foreign manifest")
    pin = (base / "anchor/commitment").read_text()
    need(manifest["planSha256"] == pin and
         hashlib.sha256((root / "origin/plan.json").read_bytes()).hexdigest() == pin,
         "commitment mismatch")
    path = base / "services/genesis"
    need(path.stat().st_size < 100 << 20 and
         hashlib.sha256(path.read_bytes()).hexdigest() == os.environ["GENESIS_BINARY_SHA256"],
         "unexpected executable")
    free = min(shutil.disk_usage(p).free for p in (root, other)) >> 20
    need(free > int(os.environ.get("GENESIS_WARN_FREE_MIB", "81920")), "disk reserve warning")
    need((other / "receipts/receipts.sqlite").stat().st_size > 0, "secondary receipt book missing")
    client = HTTPConnection("127.0.0.1", 19541, timeout=8)
    try:
        client.request("GET", "/api/genesis/health")
        rep = client.getresponse()
        need(rep.status == 200, "world unavailable")
        health = json.loads(rep.read(4096))
    finally:
        client.close()
    now = time.time_ns() // 1000000
    need(health["worldId"] == identity and health["public"] and health["status"] == "ok",
         "wrong world or release")
    need(health["residual"] == [0, 0], "budget mismatch")
    need(0 <= now-health["updatedMs"] < 135000, "stale step or clock error")
    tick = health["tick"]
    need(0 <= tick-health["checkpoint"] <= 160, "late checkpoint")
    anchor = load(base / "anchor/position.json")
    need(anchor["world"] == identity and 0 <= anchor["tick"]-tick <= 8, "position divergence")
    backup = load(base / "reports/backup.json")
    need(backup["id"] == identity and backup["versionSha256"] == os.environ["GENESIS_BINARY_SHA256"],
         "backup identity")
    need(0 <= now-backup["verifiedMs"] < 9000000, "verified backup overdue")
    need(0 <= backup["tick"] <= anchor["tick"], "backup ahead of owner")
    print(json.dumps({"tick":tick, "checkpoint":health["checkpoint"],
                      "backup":backup["tick"], "freeMiB":free}))

if __name__ == "__main__":
    try:
        check()
    except Exception as exc:
        # Keep filesystem paths and other local details out of the alert.
        print("<2>GENESIS health alert", str(exc) if type(exc) is ValueError else type(exc).__name__,
              file=sys.stderr)
        sys.exit(1)
