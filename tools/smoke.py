#!/usr/bin/env python3
"""Cross-check sealed snapshots and evidence following a bounded local run."""
from pathlib import Path
from tempfile import TemporaryDirectory
import argparse
import json
import os
import subprocess
import sys
from verify_chain import verify, parse
from verify_origin import check

parser=argparse.ArgumentParser()
parser.add_argument("--bin",type=Path,default=Path("target/release/genesis"))
binary=parser.parse_args().bin.resolve()
env={k:v for k,v in os.environ.items() if not k.startswith("GENESIS_")}

def run(*args,workers=2):
    task=subprocess.run([str(binary),*map(str,args)], stdout=subprocess.PIPE, timeout=100,
                        check=True,env=env|{"GENESIS_WORKERS":str(workers)})
    return task.stdout

with TemporaryDirectory(prefix="genesis-local-smoke-") as folder:
    root=Path(folder)
    world=root/"world"
    manifest=json.loads(run("init",world,88731))
    run("exercise",world,128)
    state=json.loads(run("verify",world))
    assert state["residuals"]==[0,0] and state["tick"]==128
    origin=world/"origin"
    require_origin=check(origin,binary=binary)
    assert require_origin["state"]==manifest["initialHash"] and not require_origin["public"]
    assert run("hash",origin).decode().strip()==manifest["initialHash"]
    links=root/"chain.ndjson"
    run("export-chain",world,links)
    evidence=links.read_bytes()
    tip,states=verify(manifest,evidence)
    assert tip["hash"]==state["chain"] and states[128]==state["hash"]
    assert json.loads(run("check-chain",origin,links))["hash"]==tip["hash"]
    parts=evidence.splitlines()
    prior=parse(parts[-2])
    assert verify(manifest,parts[-1],prior)[0]==tip
    for bad in [b"\n".join(parts[1:]),evidence+parts[-1],parts[-1],evidence.replace(b'"tick":0',b'"tick":1',1)]:
        try:
            verify(manifest,bad)
        except ValueError:
            continue
        raise AssertionError("accepted changed evidence")
    a,b=root/"single.bin",root/"many.bin"
    run("replay",origin,128,a,workers=1)
    run("replay",origin,128,b,workers=8)
    step= root/"step.bin"
    run("replay",origin,29,step)
    review=json.loads(run("review",step,b,root/"range"))
    assert review["from"]==29 and review["to"]==128 and review["replay"]
    assert review["hash"]==state["hash"] and review["balance"]==[0,0]
    report=json.loads(run("compare",a,b))
    assert report["observerEqual"] and report["coreEqual"] and report["a"]==state["hash"]
    queue = root / "jobs"
    def operate(action, *files, fail=False):
        command = [sys.executable, str(Path(__file__).with_name("replay_queue.py")),
                   action, str(queue), *map(str, files), "--bin", str(binary), "--chunk", "64"]
        response = subprocess.run(command, capture_output=True, timeout=100)
        if fail:
            assert response.returncode != 0
            return
        assert not response.returncode, response.stderr
        return json.loads(response.stdout)
    assert operate("init", origin/"initial.bin", b, step, a)["status"] == "ready"
    assert operate("run", "--chunks", 1)["cursor"]["tick"] == 64
    assert operate("pause")["pauseRequested"]
    assert operate("run")["status"] == "paused"
    saved = queue / "0/64.bin"
    content = saved.read_bytes()
    saved.write_bytes(content[:64])
    operate("resume", fail=True)
    assert operate("status")["status"] == "interrupted"
    saved.write_bytes(content)
    done = operate("resume")
    assert done["status"] == "complete" and done["completed"] == 2
    assert all(r["state"] == state["hash"] for r in done["reports"])
    print(json.dumps({"steps":128,"links":len(states),"passed":True,"hash":report["a"],
                      "verifiedIntervals":done["completed"]}))

