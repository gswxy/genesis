#!/usr/bin/env python3
"""External witness. Run by the repository, never by the world owner process."""
import argparse
import base64
import datetime
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import zipfile
from verify_chain import API, encode, parse, require, payload_hash

REPO = "gswxy/genesis"
ENDPOINT = f"repos/{REPO}"
TRACK = f"{ENDPOINT}/contents/evidence/latest.json"
BRANCH = "observations"
BUNDLES = Path("bundle")

def gh(*args, data=None):
    return subprocess.run(["gh", *args], input=data, stdout=subprocess.PIPE,
                          timeout=240, check=True).stdout

def latest():
    r = parse(gh("api", TRACK+"?ref="+BRANCH))
    return r["sha"],parse(base64.b64decode(r["content"]))

def stage():
    sha, previous = latest()
    tip = previous["tip"]
    require(tip["hash"] == payload_hash(tip["payload"]), "independent tip damaged")
    require(parse(Path("publication/world.json").read_bytes())["id"] == tip["payload"]["worldId"],
            "cannot switch published worlds")
    Path("witness-before.json").write_bytes(encode({"sha":sha,"previous":previous}))
    Path("previous-tip.json").write_bytes(encode(tip))

def collect(binary):
    before = parse(Path("witness-before.json").read_bytes())["previous"]
    prior = [] if before.get("originOnly") else ["--prior","previous-tip.json"]
    command = [sys.executable,"tools/verify_chain.py","publication/world.json",str(BUNDLES),
               "--bin",binary,"--capture",API,*prior]
    subprocess.run(command, check=True)
    if BUNDLES.exists() and not prior:
        first = parse((BUNDLES / "chain.ndjson").read_bytes().splitlines()[0])
        require(first == before["tip"], "initial published record changed")

def package(folder):
    # Use the UTC month of the key record. Retries use exactly the same name
    # and deterministic ZIP bytes. Never replace previously published assets.
    tip = parse((folder / "tip.json").read_bytes())
    tick = tip["payload"]["tick"]
    date = datetime.datetime.fromtimestamp(tip["payload"]["realMs"]/1000,datetime.timezone.utc)
    require(tip["hash"] == payload_hash(tip["payload"]) and type(tick) is int, "tip mismatch")
    tag = date.strftime("evidence-%Y-%m")
    name = f'genesis-{tick:020d}-{tip["hash"][:12]}.zip'
    with zipfile.ZipFile(name,"x") as archive:
        for f in sorted(folder.iterdir()):
            require(f.is_file() and not f.is_symlink() and re.fullmatch("[a-zA-Z0-9.-]+",f.name),
                    "unexpected contents")
            archive.writestr(zipfile.ZipInfo(f.name), f.read_bytes(),compress_type=zipfile.ZIP_STORED)
    return tag,name,tip,hashlib.sha256(Path(name).read_bytes()).hexdigest()

def publish():
    if not BUNDLES.exists():
        return
    before = parse(Path("witness-before.json").read_bytes())
    sha,old = latest()
    require(sha == before["sha"] and old == before["previous"],"another collector advanced the anchor")
    tag,name,tip,digest = package(BUNDLES)
    m = parse(Path("publication/world.json").read_bytes())
    require(m["publicOrigin"] and m["id"] == tip["payload"]["worldId"]
            and re.fullmatch("[a-f0-9]{40}",m["commit"]), "not the public release")
    require(tip["payload"]["tick"] >= old["tip"]["payload"]["tick"],"rewind refused")
    tags = parse(gh("api", ENDPOINT+"/releases?per_page=32"))
    if tag not in [row["tag_name"] for row in tags]:
        gh("release","create",tag,"--repo",REPO,"--target",m["commit"],"--prerelease",
           "--title","GENESIS observations · "+tag[9:],
           "--notes","Verified chain segments, event records, budgets and permanent checkpoints. "
           "Use tools/verify_chain.py with the independently published preceding tip. "
           "The stable source release and launch archive remain at v1.0.0.")
    def checksum():
        row = parse(gh("api",ENDPOINT+"/releases/tags/"+tag))
        return next((item["digest"] for item in row["assets"] if item["name"]==name), None)
    if checksum() is None:
        gh("release","upload",tag,name,"--repo",REPO)
    require(checksum()=="sha256:"+digest,"asset digest differs, refusing substitution")
    content = {"tip":tip,"archive":f"https://github.com/{REPO}/releases/download/{tag}/{name}",
               "sha256":digest,"priorHash":old["tip"]["hash"]}
    body = {"branch":BRANCH,"message":"Witness the published history through step "+str(tip["payload"]["tick"]),
            "sha":sha,"content":base64.b64encode(encode(content)+b"\n").decode()}
    gh("api","--method","PUT",TRACK,"--input","-",data=encode(body))
    require(latest()[1]==content, "failed to read back the external witness")
    print(encode(content).decode())

if __name__ == "__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("operation",choices=["stage","collect","publish","package"])
    parser.add_argument("--bin",default="target/release/genesis")
    args=parser.parse_args()
    if args.operation=="package":
        print(package(BUNDLES)[1])
    else:
        require(os.environ.get("GITHUB_REPOSITORY")==REPO and os.environ.get("GITHUB_REF")=="refs/heads/main",
                "publication is restricted to the upstream main branch")
        if args.operation=="stage":
            stage()
        elif args.operation=="collect":
            collect(args.bin)
        else:
            publish()
