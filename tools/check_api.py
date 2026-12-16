#!/usr/bin/env python3
"""Read-only API contract check. Requires jsonschema 4.x with Draft 2020-12."""
from argparse import ArgumentParser
from pathlib import Path
import json
from jsonschema import Draft202012Validator
from verify_chain import download, parse, require, digest

p = ArgumentParser()
p.add_argument("--base", default="http://127.0.0.1:19541/api/genesis/")
args = p.parse_args()
base = args.base
require(base.startswith(("https://", "http://127.0.0.1:", "http://localhost:")) and base.endswith("/"), "bad base URL")
spec = parse((Path(__file__).resolve().parents[1]/"docs/openapi.json").read_bytes())
schemas = spec["components"]["schemas"]
for sch in schemas.values():
    Draft202012Validator.check_schema(sch)
covered = set()

def validate(value, schema):
    doc = {"components": spec["components"], "allOf":[schema]}
    errors = Draft202012Validator(doc).iter_errors(value)
    problem = next(errors, None)
    if problem:
        raise ValueError(f"schema failure at {problem.json_path} ({problem.validator})")

def get(path, param=None):
    op = spec["paths"]["/"+path]["get"]
    raw = download(base,path if param is None else path.split("{")[0]+str(param))
    covered.add(path)
    types = op["responses"]["200"]["content"]
    if "application/json" in types:
        value = parse(raw)
        validate(value, types["application/json"]["schema"])
        return value
    return raw

manifest = get("world")["manifest"]
require(manifest["id"] == get("health")["worldId"], "identity changed")
frame = get("frame")
require(frame["worldId"] == manifest["id"] and frame["residual"] == [0,0], "frame")
require(len(frame["points"]) == frame["structures"] == frame["totalStructures"]-frame["ledger"]["ended"], "count")
require(len(get("terrain")["height"]) == manifest["side"]**2, "terrain size")
get("patch/{index}",0)
families = get("families")
if frame["points"]:
    record = get("structure/{id}",frame["points"][0][0])
    get("family/{id}", record["family"])
if families["ended"]:
    get("structure/{id}",families["ended"][0]["id"])
for path in ("witnesses","trend","events","snapshots","maintenance"):
    get(path)
get("replay/{tick}",0)
require(get("data.csv").startswith(b"step,world_seconds,"), "CSV")
for line in get("chain.ndjson").splitlines():
    validate(parse(line),schemas["Link"])
require(get("origin/{file}","world.json")==manifest,"manifest")
require(digest(get("snapshot/{tick}",0)) == manifest["snapshotSha256"], "first snapshot")
print(json.dumps({"world":manifest["id"],"checked":len(covered),
                  "skippedWithoutInstance":sorted({p[1:] for p in spec["paths"]}-covered)}))
