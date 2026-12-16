#!/usr/bin/env python3
"""Recompute ledger and storage scenarios from both isolated durability runs."""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1] / "validation"


def need(test, reason):
    if not test:
        raise ValueError(reason)


def validate(stem, restored, steps):
    rows = [json.loads(r) for r in (ROOT / (stem+".jsonl")).read_text().splitlines()]
    need([r["tick"] for r in rows] == list(range(256, steps+1, 256))+[steps],
         "missing durability sample")
    tip = json.loads((ROOT / (restored+".json")).read_bytes())
    last = rows[-1]
    need(all(last[k] == v for k, v in tip.items() if k != "verifiedSnapshots"),
         "durability recovery mismatch")
    for r in rows:
        b = r["ledger"]
        need(not r["public"] and r["residuals"] == [0,0] and b["full_audits"] == r["tick"]//64,
             "unexpected identity or reconciliation")
        need(b["mass"] == 7772962 == sum(b["stock"]["pool"]), "matter")
        need(b["initial_energy"] == 12582912 and
             b["stock"]["energy"] == b["initial_energy"]+b["absorbed"]-b["heat"], "energy")
        need(r["worldSeconds"]*1000 == r["tick"]*337500 and r["elapsedMs"] == r["tick"]*11250,
             "exercise clock mismatch")
    return {r["tick"]:r for r in rows[:-1]}, tip


def analyze():
    short, first = validate("release-durability","release-restore",8192)
    long, last = validate("endurance","endurance-restore",65536)
    size = json.loads((ROOT/"endurance-storage.json").read_bytes())
    for t, row in short.items():
        need(all(row[k] == long[t][k] for k in ("ledger", "hash", "structures", "chains")),
             "machine disagreement")
    total = size["databaseBytes"]
    need(long[last["tick"]]["dbBytes"] == total and last["verifiedSnapshots"] == size["snapshotsChecked"],
         "inconsistent storage report")
    result = {"snapshots":[first["verifiedSnapshots"],last["verifiedSnapshots"]],
              "agreedThrough":max(short),"comparedSamples":len(short),
              "targetStepsPerDay":7680,"databaseScenarios":[]}
    for start in (0,32768,49152,57344):
        delta = total - (long[start]["dbBytes"] if start else 0)
        rate = delta / (65536 - start)
        result["databaseScenarios"].append({
            "from":start, "to":65536, "bytesPerStep":round(rate,1),
            "MiBPerDay":round(rate*7680/(1<<20),1),
            "GiBByYear":{str(y):round(rate*7680*365*y/(1<<30),2) for y in (1,3,5,10)}})
    return result


if __name__ == "__main__":
    print(json.dumps(analyze(),indent=2))
