#!/usr/bin/env python3
"""Resumable, offline verification of sealed start/end pairs. No server or experiment writes."""
import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import resource
import shutil
import subprocess
import tempfile
import time

MAX_FILE = 64 << 20
MAX_INPUT = 256 << 20


def need(ok, reason):
    if not ok:
        raise ValueError(reason)


def digest(path):
    need(path.is_file() and not path.is_symlink(), "regular file required")
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def durable(path, data):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as out:
        out.write(data)
        out.flush()
        os.fsync(out.fileno())
    os.replace(out.name, path)
    fd = os.open(path.parent, os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def save(path, value):
    durable(path, (json.dumps(value, sort_keys=True, indent=2) + "\n").encode())


def launch_limit():
    os.nice(10)
    for key, cap in [(resource.RLIMIT_AS, 2 << 30), (resource.RLIMIT_FSIZE, MAX_FILE),
                     (resource.RLIMIT_CORE, 0)]:
        upper = resource.getrlimit(key)[1]
        size = min(cap, upper) if upper != resource.RLIM_INFINITY else cap
        resource.setrlimit(key, (size, size))


def cli(args, *operation):
    # Only the offline checker and replay commands are reachable.
    need(operation[0] in ("check-snapshot", "replay", "compare"), "unexpected command")
    result = subprocess.run([str(args.bin), *map(str, operation)], env={"GENESIS_WORKERS": "2"},
                            capture_output=True, check=True, timeout=args.timeout, preexec_fn=launch_limit)
    return json.loads(result.stdout)


def checked(args, path):
    need(path.stat().st_size <= MAX_FILE and path.is_file() and not path.is_symlink(),
         "invalid snapshot length or type")
    report = cli(args, "check-snapshot", path)
    need(report["residuals"] == [0, 0], "ledger divergence")
    return {k: report[k] for k in ("rules", "seed", "tick", "state", "observer", "residuals")} | {
        "sha256": digest(path)}


def initialize(args):
    files = args.files
    need(2 <= len(files) <= 64 and len(files) % 2 == 0, "supply 1–32 snapshot pairs")
    need(sum(f.stat().st_size for f in files) <= MAX_INPUT, "input budget exceeded")
    args.root.mkdir(mode=0o700)
    need(shutil.disk_usage(args.root).free >= 1 << 30, "reserve at least 1 GiB")
    jobs = []
    for i in range(0, len(files), 2):
        job = args.root / str(i // 2)
        job.mkdir()
        for src, leaf in zip(files[i:i+2], ("start.bin", "end.bin")):
            need(src.is_file() and not src.is_symlink(), "expected a snapshot file")
            durable(job / leaf, src.read_bytes())
        left, right = [checked(args, job / f) for f in ("start.bin", "end.bin")]
        need((left["seed"], left["rules"]) == (right["seed"], right["rules"]),
             "seed or rule mismatch")
        need(0 < right["tick"] - left["tick"] <= 16384, "range outside 1–16384 steps")
        jobs.append({"start": left, "end": right})
    spec = {"jobs": jobs, "binary": digest(args.bin), "step": args.chunk, "version": 1}
    save(args.root / "plan.json", spec)
    state = {"plan": digest(args.root / "plan.json"), "completed": 0, "cursor": None,
             "reports": [], "status": "ready"}
    save(args.root / "progress.json", state)
    return state


def advance(args, spec, state):
    i = state["completed"]
    item = spec["jobs"][i]
    job = args.root / str(i)
    cursor = state["cursor"]
    left, right = cursor or item["start"], item["end"]
    old = job / (f'{left["tick"]}.bin' if cursor else "start.bin")
    need(left == checked(args, old), "checkpoint changed")
    need(digest(job / "end.bin") == right["sha256"], "target changed")
    n = min(spec["step"], right["tick"] - left["tick"])
    need(1 <= n <= 512, "invalid interval")
    need(shutil.disk_usage(job).free >= 256 << 20, "insufficient scratch space")
    with tempfile.TemporaryDirectory(dir=job) as scratch:
        result = Path(scratch) / "next.bin"
        step = cli(args, "replay", old, n, result)
        verified = checked(args, result)
        need(verified["tick"] == left["tick"]+n and verified["state"] == step["state"]
             and verified["observer"] == step["observer"], "new checkpoint failed verification")
        if verified["tick"] == right["tick"]:
            comparison = cli(args, "compare", result, job / "end.bin")
            need(comparison["coreEqual"] and comparison["observerEqual"]
                 and verified["state"] == right["state"] and verified["observer"] == right["observer"],
                 "terminal mismatch")
            state["reports"].append({"from": item["start"]["tick"], "through": verified["tick"],
                                     "state": verified["state"], "observer": verified["observer"],
                                     "balance": verified["residuals"]})
            state["completed"] += 1
            state["cursor"] = None
        else:
            durable(job / f'{verified["tick"]}.bin', result.read_bytes())
            state["cursor"] = verified
    state["status"] = "complete" if state["completed"] == len(spec["jobs"]) else "resumable"
    save(args.root / "progress.json", state)
    if cursor:
        old.unlink()


def run(args):
    root = args.root
    progress = root / "progress.json"
    with (root / "owner.lock").open("a") as handle:
        fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
        state = json.loads(progress.read_bytes())
        spec = json.loads((root / "plan.json").read_bytes())
        need(state["plan"] == digest(root / "plan.json") and spec["binary"] == digest(args.bin),
             "immutable plan or executable changed")
        if args.action == "resume":
            (root / "pause").unlink(missing_ok=True)
        for _ in range(args.chunks):
            if state["completed"] == len(spec["jobs"]):
                break
            if (root / "pause").exists():
                state["status"] = "paused"
                save(progress, state)
                break
            # Failed processes cannot advance the durable cursor.
            try:
                advance(args, spec, state)
            except Exception as e:
                saved = json.loads(progress.read_bytes())
                saved["status"] = "interrupted"
                saved["lastFailure"] = {"kind": type(e).__name__, "at": int(time.time())}
                save(progress, saved)
                raise
        return state


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("action", choices=["init", "run", "pause", "resume", "status"])
    p.add_argument("root", type=Path)
    p.add_argument("files", type=Path, nargs="*")
    p.add_argument("--bin", type=Path, default=Path("target/release/genesis"))
    p.add_argument("--chunk", type=int, default=256, help="steps per checkpoint at init")
    p.add_argument("--chunks", type=int, default=64, help="maximum checkpoints per invocation")
    p.add_argument("--timeout", type=int, default=180, help="seconds per subprocess")
    args = p.parse_args()
    args.bin = args.bin.resolve()
    need(1 <= args.chunk <= 512 and 1 <= args.chunks <= 256 and 1 <= args.timeout <= 900,
         "limits out of range")
    if args.action == "init":
        result = initialize(args)
    else:
        need(not args.files and (args.root / "progress.json").is_file(), "use a prepared queue")
        if args.action == "pause":
            (args.root / "pause").touch()
        if args.action in ("status", "pause"):
            result = json.loads((args.root / "progress.json").read_bytes())
            result["pauseRequested"] = (args.root / "pause").exists()
        else:
            result = run(args)
    print(json.dumps(result))


if __name__ == "__main__":
    main()
