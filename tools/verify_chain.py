#!/usr/bin/env python3
"""Independent GENESIS history verifier. Python stdlib, no database or Rust imports."""
import argparse
import collections
import csv
import hashlib
import io
import json
from pathlib import Path
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request

FIELDS = ("previous state worldId tick worldMs realMs runningMs rules fingerprint events "
          "eventDigest inventory structureCount").split()
ZERO = "0" * 64
API = "https://gswxy.com/api/genesis/"

def require(ok, message):
    if not ok:
        raise ValueError(message)

def unique(pairs):
    item = dict(pairs)
    require(len(item) == len(pairs), "duplicate key")
    return item

def parse(data):
    return json.loads(data, object_pairs_hook=unique)

def encode(value, sorted_keys=False):
    return json.dumps(value, separators=(",", ":"), ensure_ascii=False, allow_nan=False,
                      sort_keys=sorted_keys).encode("utf-8")

def digest(data):
    return hashlib.sha256(data).hexdigest()

def payload_hash(p):
    require(set(p) == set(FIELDS), "unknown or missing payload field")
    return digest(encode({k: p[k] for k in FIELDS}))

def check_link(m, link, previous, events=None):
    require(set(link) == {"payload", "hash"}, "malformed link")
    p = link["payload"]
    require(link["hash"] == payload_hash(p), "payload digest mismatch")
    t = p["tick"]
    require(all(type(p[k]) is int and p[k] >= 0 for k in
                ("tick", "realMs", "runningMs", "worldMs", "structureCount")), "invalid unsigned integer")
    require(all(re.fullmatch("[0-9a-f]{64}", p[k]) for k in
                ("previous", "state", "fingerprint", "eventDigest")), "bad digest format")
    require(p["worldId"] == m["id"] and p["rules"] == m["rules"]
            and p["fingerprint"] == m["ruleFingerprint"], "wrong identity or rules")
    require(p["worldMs"] == t*m["stepWorldMs"] and p["realMs"] >= m["createdMs"], "clock mismatch")
    require(p["structureCount"] <= m["side"]**2 and
            (t % 64 == 0 or p["events"]), "unexpected record")
    mass, energy = p["inventory"]
    require(mass == m["initialMass"] and type(energy) is int and energy >= 0, "bad inventory")
    if previous:
        before = previous["payload"]
        require(p["previous"] == previous["hash"] and before["tick"] < t <= (before["tick"]//64+1)*64
                and before["realMs"] <= p["realMs"] and before["runningMs"] <= p["runningMs"],
                f"link or time discontinuity at {t}")
    else:
        require(t == 0 and p["state"] == m["initialHash"] and p["previous"] == ZERO
                and p["realMs"] == m["createdMs"] and p["runningMs"] == 0
                and energy == m["initialEnergy"] and p["structureCount"] == 0, "wrong genesis")
    if events is not None:
        require([e["kind"] for e in events] == p["events"]
                and all(e["tick"] == t for e in events)
                and digest(encode(events, True)) == p["eventDigest"], f"event mismatch at {t}")
    return link

def verify(m, data, previous=None, event_log=None, table=None):
    groups = collections.defaultdict(list)
    if event_log is not None:
        for row in event_log:
            groups[row["tick"]].append(row)
    by_step = {}
    if table is not None:
        for r in csv.DictReader(io.StringIO(table.decode("utf-8"))):
            t = int(r["step"])
            require(t not in by_step, "duplicate statistics")
            by_step[t] = r
    if previous:
        p = previous["payload"]
        require(previous["hash"] == payload_hash(p) and p["worldId"] == m["id"], "bad prior anchor")
    checked = {}
    for line in data.splitlines():
        link = parse(line)
        p = link["payload"]
        t = p["tick"]
        previous = check_link(m, link, previous, groups.pop(t, []) if event_log is not None else None)
        if table is not None:
            row = by_step.pop(t)
            mass, energy = p["inventory"]
            require(int(row["structures"]) == p["structureCount"] and int(row["utc_ms"]) == p["realMs"]
                    and int(row["running_ms"]) == p["runningMs"] and int(row["mass"]) == mass
                    and int(row["energy"]) == energy
                    and energy == m["initialEnergy"] + int(row["absorbed"]) - int(row["heat"]),
                    f"statistics or budget mismatch at {t}")
        checked[t] = p["state"]
    require(checked and not groups and not by_step, "empty range or unattached evidence")
    return previous, checked

def download(base, path):
    # Do not follow redirects to a different host or forward credentials.
    class Direct(urllib.request.HTTPRedirectHandler):
        def redirect_request(self, *args, **kwargs):
            return None
    client = urllib.request.build_opener(Direct)
    for delay in (0, 2, 6, 12):
        time.sleep(delay)
        try:
            req = urllib.request.Request(base + path, headers={"User-Agent": "genesis-history-verifier/1"})
            with client.open(req, timeout=35) as res:
                require(res.status == 200, str(res.status))
                raw = res.read((64 << 20)+1)
                require(len(raw) <= 64 << 20, "oversized response")
                return raw
        except (urllib.error.URLError, TimeoutError) as exc:
            if delay == 12:
                raise exc

def capture(m, base, folder, previous):
    require(base.startswith(("https://", "http://127.0.0.1:", "http://localhost:")) and base.endswith("/"),
            "use HTTPS or a loopback test service, with trailing /")
    get = lambda path: download(base, path)
    world = parse(get("world"))
    require(world["manifest"] == m, "manifest does not match the independently obtained copy")
    end = world["current"]["chainStep"]
    lower = previous["payload"]["tick"]+1 if previous else 0
    require(end >= lower-1, "server behind previous independent anchor")
    if end < lower:
        require(previous["hash"] == world["current"]["chain"], "same step, different anchor")
        print("No new key record", file=sys.stderr)
        return False
    # Bounded catch-up. An offline collector need not hold years of history.
    first = lower
    lines = []
    for _ in range(4):
        links = get("chain.ndjson?from=" + str(first)).splitlines()
        require(links, "truncated chain")
        batch = [line for line in links if parse(line)["payload"]["tick"] <= end]
        require(batch, "gap at the tip")
        lines.extend(batch)
        first = parse(lines[-1])["payload"]["tick"] + 1
        if first > end:
            break
    through = first-1
    data = b"\n".join(lines)+b"\n"
    if through == end:
        require(parse(lines[-1])["hash"] == world["current"]["chain"], "live anchor changed")
    def descending(path):
        before = through+1
        values = []
        for _ in range(20):
            batch = parse(get(path + "?before=" + str(before)))
            if not batch:
                return values
            values.extend(r for r in batch if r["tick"] >= lower)
            next_step = min(r["tick"] for r in batch)
            require(next_step < before, "pagination stalled")
            if next_step <= lower:
                return values
            before = next_step
        raise ValueError("evidence page limit")
    events = descending("events")
    table = get("data.csv?before=" + str(through+1)).decode("utf-8").splitlines()
    csv_bytes = ("\n".join([table[0]] + [r for r in table[1:] if int(r.split(",")[0]) >= lower])+"\n").encode()
    tip, states = verify(m, data, previous, events, csv_bytes)
    folder.mkdir()
    docs = {"world.json": encode(m), "tip.json": encode(tip), "events.json": encode(events),
            "chain.ndjson": data, "data.csv": csv_bytes}
    if previous:
        docs["prior.json"] = encode(previous)
    for name, content in docs.items():
        (folder / name).write_bytes(content)
    snapshots = descending("snapshots")
    for entry in snapshots:
        tick = entry["tick"]
        require(type(tick) is int and tick in states and tick >= 0, "unlinked checkpoint")
        raw = get("snapshot/" + str(tick))
        require(digest(raw) == entry["sha256"], "snapshot hash mismatch")
        (folder / f"snapshot-{tick}.bin").write_bytes(raw)
        time.sleep(.55)
    (folder / "snapshots.json").write_bytes(encode(snapshots))
    (folder / "SHA256SUMS").write_text("".join(
        f"{digest(f.read_bytes())}  {f.name}\n" for f in sorted(folder.iterdir())), encoding="utf-8")
    return True

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path, help="world.json from an independent source")
    parser.add_argument("location", type=Path, help="NDJSON file or observation bundle directory")
    parser.add_argument("--capture", metavar="BASE_URL", help="save and validate a new bundle under location")
    parser.add_argument("--prior", type=Path, help="independent tip.json immediately before this range")
    parser.add_argument("--expected", help="externally recorded last hash")
    parser.add_argument("--bin", type=Path, help="optional trusted genesis binary to check snapshot contents")
    args = parser.parse_args()
    m = parse(args.manifest.read_bytes())
    previous = parse(args.prior.read_bytes()) if args.prior else None
    root = args.location
    if args.capture and not capture(m,args.capture,root,previous):
        return
    if root.is_dir():
        require(parse((root / "world.json").read_bytes()) == m, "world mismatch")
        if (root / "prior.json").exists():
            require(previous == parse((root / "prior.json").read_bytes()), "provide the independently published --prior")
        last, states = verify(m,(root / "chain.ndjson").read_bytes(),previous,
                             parse((root / "events.json").read_bytes()),(root / "data.csv").read_bytes())
        require(last == parse((root / "tip.json").read_bytes()), "tip mismatch")
        for item in parse((root / "snapshots.json").read_bytes()):
            t = item["tick"]
            require(t in states and type(t) is int, "unlinked snapshot")
            path = root / f"snapshot-{t}.bin"
            require(digest(path.read_bytes()) == item["sha256"], "checkpoint mismatch")
            if args.bin:
                result = subprocess.run([str(args.bin.resolve()),"check-snapshot",str(path)],
                                        capture_output=True, timeout=45, check=True)
                snap = parse(result.stdout)
                require(snap["state"] == states[t] and snap["tick"] == t and snap["residuals"] == [0,0],
                        "checkpoint does not reproduce the anchored state")
        sums = "".join(f"{digest(f.read_bytes())}  {f.name}\n" for f in sorted(root.iterdir())
                       if f.name!="SHA256SUMS")
        require(sums == (root / "SHA256SUMS").read_text(encoding="utf-8"), "bundle checksum mismatch")
    else:
        last, states = verify(m,root.read_bytes(),previous)
    if args.expected:
        require(last["hash"] == args.expected, "external tip mismatch")
    print(json.dumps({"count":len(states),"first":min(states),"through":max(states),
                      "world":m["id"],"hash":last["hash"]}))

if __name__ == "__main__":
    main()
