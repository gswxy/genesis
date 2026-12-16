#!/usr/bin/env python3
"""Rebuild the initial terrain and core hash independently using Python 3.11+."""
import argparse
import csv
import datetime
import hashlib
import io
from pathlib import Path
import struct
import subprocess
import tarfile
import json

from verify_chain import parse, require, digest

RULES = b"finite-ports-2"
CLASSIFIER = b"chain-1"
SIDE = 256
CHAIN = "52db9ba70e0cc0f6eaf7803dd07447a1f5477735fd3f661792ba94600c84e971"
FIRST = 1692803367
MASK = (1 << 64) - 1
FILES = ["world.json","rules.json","plan.json","beacon.json","initial.bin","terrain.csv"]

def low(seed,index,scale):
    # Only tick zero is needed. Arithmetic explicitly wraps modulo 2^64.
    x = (seed ^ (index * 0xe7037ed1a0b428db) ^ (scale * 0x8ebc6af09c88c6e3)) & MASK
    x = ((x ^ (x >> 30)) * 0xbf58476d1ce4e5b9) & MASK
    x = ((x ^ (x >> 27)) * 0x94d049bb133111eb) & MASK
    return (x ^ (x >> 31)) & 255

def rebuild(seed):
    inventory = [0] * 9
    energy = SIDE * SIDE * 192
    core = bytearray(struct.pack("<5Q",seed,SIDE,0,0,SIDE*SIDE))
    output = io.StringIO(newline="")
    writer = csv.writer(output,lineterminator="\n")
    writer.writerow("x y height subsurface surface mobile free debris external available_energy local_light".split())
    for y in range(SIDE):
        for x in range(SIDE):
            def sample(scale):
                return low(seed,x//scale + SIDE*(y//scale),scale)
            h = (3*sample(16) + 2*sample(4) + sample(1))//6
            stocks = [48+h//8,12+sample(8)//16,6+(255-h)//12,16+sample(2)//32]
            light = max(0,96-abs(x-128)) * (12+h//24)//96
            writer.writerow([x,y,h,*stocks,0,0,192,light])
            core.extend(struct.pack("<B6IH2B",h,*stocks,0,0,192,0,0))
            for index,number in enumerate(stocks):
                inventory[index] += number
    # Empty ordered map and packet vector. The remaining fields are the ledger.
    core.extend(struct.pack("<2Q2q2Q10q10Q",0,0,sum(inventory),energy,0,0,*inventory,energy,*([0]*10)))
    def bstring(data):
        return struct.pack("<Q",len(data)) + data
    body = bstring(RULES) + bstring(CLASSIFIER) + core + bytes(80)
    return sum(inventory),energy,digest(RULES+core),digest(output.getvalue().encode()),digest(body)

def source_check(file, meta):
    raw = file.read_bytes()
    if raw.startswith(b"\x1f\x8b"):
        import gzip
        raw = gzip.decompress(raw)
    require(digest(raw)==meta["sourceSha256"],"source archive digest")
    fingerprint = hashlib.sha256()
    with tarfile.open(fileobj=io.BytesIO(raw),mode="r:") as tar:
        require(tar.pax_headers.get("comment")==meta["commit"],"source commit")
        for path in ("config/rules.json","src/lib.rs","src/dynamics.rs","src/settlement.rs","Cargo.lock"):
            found = [x for x in tar if x.name==path or x.name.endswith("/"+path)]
            require(len(found)==1 and found[0].isfile() and found[0].size<8<<20,"unexpected source layout")
            data=tar.extractfile(found[0]).read()
            if path=="config/rules.json":
                require(digest(data)==meta["configSha256"],"source configuration")
            fingerprint.update(len(data).to_bytes(8,"big"))
            fingerprint.update(data)
    require(fingerprint.hexdigest()==meta["ruleFingerprint"],"source rule fingerprint")

def check(root, source=None, binary=None, expected=None):
    docs={k:(root/k).read_bytes() for k in FILES}
    require((root/"SHA256SUMS").read_bytes()=="".join(f"{digest(docs[k])}  {k}\n" for k in FILES).encode(),
            "archive checksum list")
    m=parse(docs["world.json"])
    if expected:
        require(m==parse(expected.read_bytes()),"external identity mismatch")
    plan=parse(docs["plan.json"])
    rules=parse(docs["rules.json"])
    b=parse(docs["beacon.json"])
    require(m["rules"]==plan["rules"]==rules["ruleVersion"]==RULES.decode()
            and m["classifier"]==CLASSIFIER.decode() and m["side"]==rules["side"]==SIDE
            and m["initialStructures"]==m["initialLife"]==0
            and m["stepWorldMs"]==337500 and m["originStatus"]=="unverified","model")
    require(m["planSha256"]==digest(docs["plan.json"])
            and m["configSha256"]==plan["configSha256"]==digest(docs["rules.json"])
            and m["ruleFingerprint"]==plan["fingerprint"]
            and m["sourceSha256"]==plan["sourceSha256"] and m["commit"]==plan["commit"]
            and m["release"]==plan["version"],"plan")
    utc=datetime.datetime(1970,1,1,tzinfo=datetime.timezone.utc)+datetime.timedelta(milliseconds=m["createdMs"])
    local=utc.astimezone(datetime.timezone(datetime.timedelta(hours=8)))
    require(utc.isoformat(timespec="milliseconds").replace("+00:00","Z")==m["createdUtc"]
            and local.isoformat(timespec="milliseconds")==m["createdBeijing"],"calendar identity")
    seed=int(m["seed"])
    if m["publicOrigin"]:
        r=m["round"]
        scheduled=(FIRST+(r-1)*3)*1000
        require(r==b["round"]==plan["round"] and r>0 and plan["chain"]==CHAIN
                and plan["announcedMs"]+90000 < scheduled <= m["createdMs"]
                and m["stepRealMs"]==11250,"beacon scheduling")
        signature=bytes.fromhex(b["signature"])
        preimage=b"GENESIS/v1/quicknet\0"+r.to_bytes(8,"big")+hashlib.sha256(signature).digest()
        require(len(signature)==48 and int.from_bytes(hashlib.sha256(preimage).digest()[:8],"big")==seed,
                "seed derivation")
    else:
        require(b is None and m["round"]==0 and plan["commit"]=="local","independent origin")
    mass,energy,state,terrain,body = rebuild(seed)
    require((mass,energy,state,terrain)==(m["initialMass"],m["initialEnergy"],m["initialHash"],m["terrainSha256"]),
            "independent reconstruction")
    require(digest(docs["terrain.csv"])==terrain and digest(docs["initial.bin"])==m["snapshotSha256"]
            and docs["initial.bin"][:40]==b"LATTICE\x01"+bytes.fromhex(body),"initial files")
    require(digest(f'GENESIS/1/{m["createdMs"]}/{m["planSha256"]}/{state}'.encode())[:32]==m["id"],"world id")
    if source:
        source_check(source,m)
    if binary:
        result=parse(subprocess.check_output([str(binary.resolve()),"check-archive",str(root)],timeout=45))
        require(result["state"]==state and result["tick"]==0 and result["residuals"]==[0,0],"Rust reconstruction")
    return {"world":m["id"],"public":m["publicOrigin"],"state":state,"matter":mass,"usableEnergy":energy,
            "sourceChecked":bool(source),"signatureCheckedByRust":bool(binary and m["publicOrigin"]),
            "snapshotDecodedByRust":bool(binary)}

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("origin",type=Path)
    p.add_argument("--source",type=Path,help="exact release source tar or tar.gz")
    p.add_argument("--expected",type=Path,help="independently obtained world.json")
    p.add_argument("--bin",type=Path,help="trusted Rust build for BLS and complete snapshot validation")
    args=p.parse_args()
    print(json.dumps(check(args.origin,args.source,args.bin,args.expected)))
