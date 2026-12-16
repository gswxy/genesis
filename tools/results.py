#!/usr/bin/env python3
"""Recompute tables from the public records. Fails closed on incomplete groups."""
import argparse
import collections
import itertools
import json
from pathlib import Path
from statistics import median

def need(ok,what):
    if not ok:
        raise ValueError(what)

root = Path(__file__).resolve().parents[1] / "validation"
def read(label):
    return [json.loads(line) for line in (root / (label+".jsonl")).read_text().splitlines()]

def key(row):
    return row["arm"],row["seed"]

def analyze():
    pi=[int(s,16) for s in ("243f6a88 85a308d3 13198a2e 03707344 a4093822 299f31d0 "
                           "082efa98 ec4e6c89 452821e6 38d01377 be5466cf 34e90c6c").split()]
    groups={}
    for version in (1,2):
        for kind in ("unseeded","controlled"):
            table=read(f"{kind}-v{version}")
            if kind=="controlled":
                expected=set(itertools.product(("controlled","permuted","disconnected","empty"),range(1,33)))
            else:
                expected={("unseeded",seed) for seed in pi[:6*version]}
            need(len(table)==len(expected) and {key(v) for v in table}==expected,"registered inputs")
            for v in table:
                b=v["ledger"]
                need(v["finished"] and v["balance"]==[0,0] and v["tick"]==(4096 if kind=="unseeded" else 384)
                     and v["rules"]=="finite-ports-"+str(version),"incomplete trial")
                need(sum(b["stock"]["pool"])==b["mass"] and
                     b["initial_energy"]+b["absorbed"]-b["heat"]==b["stock"]["energy"],"budget failure")
            windows={}
            if version==2:
                windows={key(r):r for r in read(kind+"-windows")}
                need(windows.keys()==expected, "window coverage")
                edits={key(r):r for r in read(kind+"-variation")}
                need(edits.keys()==expected,"variation controls")
                for v in table:
                    w=windows[key(v)]
                    need(w["hash"]==v["end"]==edits[key(v)]["end"] and w["replay"] and w["balance"]==[0,0]
                        and w["witnesses"]==v["chains"] and w["inherited"]==v["inherited"]
                        and 0<=w["corroboratedInherited"]<=w["inherited"] and w["corroborated"]<=w["witnesses"],
                        f"window mismatch {key(v)}")
            for arm in sorted({v["arm"] for v in table}):
                sub=[v for v in table if v["arm"]==arm]
                record={"runs":len(sub),"runsWithChain":sum(v["chains"]>0 for v in sub),
                        "runsWithInherited":sum(v["inherited"]>0 for v in sub),
                        "copies":sum(v["fullCopies"] for v in sub),"chains":sum(v["chains"] for v in sub),
                        "inherited":sum(v["inherited"] for v in sub)}
                if windows:
                    for name in ("corroborated","corroboratedInherited","distinctFirstTransfers"):
                        record[name]=sum(windows[key(v)][name] for v in sub)
                    record["runsWithCorroboratedEdit"]=sum(windows[key(v)]["corroboratedInherited"]>0 for v in sub)
                groups[f"v{version}/{arm}"]=record
    return groups

def performance(label="performance-with-readings"):
    records=read(label)
    conditions=set(itertools.product((8,16), ("local","mixed"), (256,512),
                                       ("silent","active","complex","dense","simple","contention")))
    need(len(records)==48 and {(r["threads"],r["placement"],r["side"],r["case"]) for r in records}==conditions,"incomplete performance grid")
    end=collections.defaultdict(set)
    for r in records:
        need(r["steps"]==256 and r["requests"]==128 and r["balance"]==[0,0],"benchmark record")
        end[r["side"],r["case"]].add(r["hash"])
    need(all(len(s)==1 for s in end.values()),"thread/placement mismatch")
    expected={(v["side"],v["case"]):v["hash"] for v in read("performance-with-readings")}
    need({k:next(iter(v)) for k,v in end.items()}==expected,"binary or placement mismatch")
    stats={}
    for workers,label in itertools.product((8,16),("local","mixed")):
        sub=[v for v in records if v["threads"]==workers and v["placement"]==label]
        stats[f"{workers}-{label}"]={"minimumHz":min(v["hz"] for v in sub),
            "medianHz":median(v["hz"] for v in sub),"maxPeakKiB":max(v["peak_kib"] for v in sub),
            "worstInclusiveUs":{k:max(v["inclusive_us"][k] for v in sub) for k in ("median","p95","p99","max")}}
    return stats

def raw(folder,kind):
    """Independently rescan the optional release windows without trusting the totals."""
    seen=set()
    audit=collections.defaultdict(collections.Counter)
    source_words=collections.defaultdict(set)
    fixture_seeds=collections.defaultdict(set)
    fixture_edits=collections.defaultdict(set)
    for row in read(kind+"-windows"):
        f=folder / f'{row["arm"]}-{row["seed"]}.jsonl'
        n=passed=changes=verified=0
        edges=set()
        for line in f.open(encoding="utf-8"):
            data=json.loads(line)
            w=data["witness"]
            a,b=w["first"],w["second"]
            ident=(data["arm"],data["seed"],b["id"])
            need(ident not in seen and key(data)==key(row),"repeated or foreign witness")
            seen.add(ident)
            edges.add(a["id"])
            need(a["id"]==b["source"] and a["source"]!=b["id"] and a["released"]<b["first"]
                 and a["child"]==b["word"] and a["first"]==data["from"]+1
                 and b["released"]==data["to"],"broken provenance")
            for transfer in (a,b):
                writes=transfer["writes"]
                need(4<=len(writes)<=16 and len({m["original"] for m in writes})>=3 and
                     sum(m["original"]!=m["written"] for m in writes)<=1,"insufficient transfer")
                for i,m in enumerate(writes):
                    need(m["index"]==m["position"]==i and m["id"]==transfer["id"]
                         and m["source"]==transfer["source"] and m["length"]==len(writes)
                         and m["original"]==(transfer["word"]>>(4*i))&15
                         and m["written"]==(transfer["child"]>>(4*i))&15
                         and m["source_power"]-m["source_after"]==2
                         and m["field_before"]-m["field_after"]==3
                         and m["loose_before"]-m["loose_after"]==1,"missing address or payment")
            inherited=any(x["original"]!=x["written"]==y["original"]==y["written"]
                          for x,y in zip(a["writes"],b["writes"]))
            need(w["inherited_change"]==inherited,"edit mismatch")
            controls=data["controls"]
            need(controls["replay"]["first"] and controls["replay"]["second"]
                 and controls["blocked"]["emitted"]==0,"replay or blocked source")
            if data["corroborated"]:
                need(controls["post_detachment"]["first"] and controls["post_detachment"]["second"]
                    and not controls["blocked"]["first"] and not controls["permuted"]["first"],"unsupported")
            # Additional, explicitly post-hoc sensitivity analysis. The stricter
            # test rejects even an isolated second leg matched by another source.
            survives = controls["blocked"]["second"] or controls["permuted"]["second"]
            strict = data["corroborated"] and not survives
            arm=row["arm"]
            source_words[arm].add((len(a["writes"]),a["word"]))
            direct = kind=="controlled" and a["source"]==1 and strict
            if direct:
                fixture_seeds[arm].add(row["seed"])
                if inherited:
                    fixture_edits[arm].add(row["seed"])
            audit[arm].update(windows=1, matchedSecond=int(survives),strict=int(strict),
                              strictInherited=int(strict and inherited),
                              length16=int(len(a["writes"])==16), direct=int(direct),
                              directInherited=int(direct and inherited))
            n+=1
            passed+=data["corroborated"]
            changes+=inherited
            verified+=inherited and data["corroborated"]
        need([n,passed,changes,verified,len(edges)]==[row[k] for k in
             ("witnesses","corroborated","inherited","corroboratedInherited","distinctFirstTransfers")],"wrong totals")
    for arm,counts in audit.items():
        counts.update(sourceWords=len(source_words[arm]), directSeeds=len(fixture_seeds[arm]),
                      directInheritedSeeds=len(fixture_edits[arm]))
    return {"count":len(seen),"sensitivity":dict(audit)}

if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--windows",type=Path,help="optional extracted all-window JSONL directory")
    args=parser.parse_args()
    report={"trials":analyze(),"performance":performance(),
            "releasePerformance":performance("release-performance")}
    if args.windows:
        report["rescanned"]={k:raw(args.windows,k) for k in ("unseeded","controlled")}
    print(json.dumps(report,sort_keys=True,indent=2))
