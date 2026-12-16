#!/usr/bin/env python3
"""Check extracted, trusted v1.0.0 experiment artifacts. Run results.py first."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
import subprocess

from results import analyze, need, raw, read


def check(directory, binary, jobs, skip_pre):
    expected = {}
    analyze()
    for arm in ("controlled", "unseeded"):
        runs = directory / (arm + "-2")
        table = [json.loads(line) for line in (runs / "runs.jsonl").read_text().splitlines()]
        need(table == read(arm + "-v2"), "wrong trial file")
        for row in table:
            for kind, tag in (("start", "initial"), ("end", "end")):
                name = f'{row["arm"]}-{row["seed"]}-{kind}.bin'
                expected[runs / name] = row[tag]
        raw(directory / "windows", arm)
        if skip_pre:
            continue
        for row in table:
            records = directory / "windows" / f'{row["arm"]}-{row["seed"]}.jsonl'
            for line in records.open(encoding="utf-8"):
                obj = json.loads(line)
                name = obj["file"]
                prefix = f'{row["arm"]}-{row["seed"]}-pre-{obj["from"]}-'
                need(re.fullmatch(re.escape(prefix) + r"[0-9]+\.bin", name), "unexpected witness file")
                path = directory / "pre" / name
                need(expected.setdefault(path, obj["pre"]) == obj["pre"], "conflicting witness digests")

    def check_one(item):
        f, digest = item
        value = subprocess.check_output([binary, "hash", str(f)], text=True).strip()
        need(value == digest, f"state mismatch at {f}")
        return 1

    with ThreadPoolExecutor(max_workers=jobs) as pool:
        total = sum(pool.map(check_one, expected.items()))
    print(json.dumps({"verifiedCoreDigests":total, "includesPreStates":not skip_pre}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("directory", type=Path)
    parser.add_argument("--bin", default="target/release/genesis")
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument("--skip-pre", action="store_true")
    args = parser.parse_args()
    check(args.directory, args.bin, args.jobs, args.skip_pre)
