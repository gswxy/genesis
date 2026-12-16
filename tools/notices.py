#!/usr/bin/env python3
"""Generate the dependency index or a redistribution aid from Cargo's local registry."""
import argparse
import json
from pathlib import Path
import subprocess
import tomllib

def route(expr):
    if expr == "MIT AND BSD-3-Clause":
        return expr, ["LICENSE","LICENSE.httprouter"]
    if expr == "(MIT OR Apache-2.0) AND Unicode-3.0":
        return "Apache-2.0 AND Unicode-3.0", ["LICENSE-UNICODE"]
    if expr == "BSD-3-Clause AND BSD-2-Clause":
        return expr, ["LICENSE.BSD-3-Clause","LICENSE.BSD-2-Clause","zstd/LICENSE"]
    if "Apache-2.0" in expr and " AND " not in expr:
        if expr not in {
            "MIT OR Apache-2.0","MIT/Apache-2.0","Apache-2.0 OR MIT","Apache-2.0",
            "0BSD OR MIT OR Apache-2.0","MIT OR Zlib OR Apache-2.0",
            "MIT OR Apache-2.0 OR LGPL-2.1-or-later","Apache-2.0 OR BSL-1.0",
            "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT",
        }:
            raise ValueError("Review dual license before distribution: "+expr)
        return "Apache-2.0", []
    if expr in {"MIT","Unlicense OR MIT"}:
        return "MIT", ["MIT"]
    if expr in {"BSD-3-Clause","Zlib"}:
        return expr, ["LICENSE"]
    raise ValueError("Missing license review: "+str(expr))

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--texts",action="store_true",help="print applicable notices for an independent build")
    args=parser.parse_args()
    meta = json.loads(subprocess.check_output(["cargo","metadata","--format-version","1","--locked"]))
    lock = tomllib.loads(Path("Cargo.lock").read_text(encoding="utf-8"))
    hashes={(p["name"],p["version"]):p["checksum"] for p in lock["package"] if "checksum" in p}
    deps=[p for p in meta["packages"] if p["source"]]
    if set(hashes)!={(p["name"],p["version"]) for p in deps}:
        raise ValueError("lockfile coverage")
    if not args.texts:
        print("# Dependency inventory\n")
        print(f"All {len(deps)} registry packages in the lockfile, including build and platform-specific dependencies. "
              "Rebuild from the repository root with `python3 tools/notices.py`. See [NOTICE](../NOTICE.md).\n")
        print("| Package | Declared by publisher | Selected terms | Registry SHA-256 |")
        print("| --- | --- | --- | --- |")
    else:
        print(Path("NOTICE.md").read_text(encoding="utf-8"))
        print(Path("LICENSE").read_text(encoding="utf-8"))
    for dep in sorted(deps,key=lambda d:(d["name"],d["version"])):
        name,ver,expr=dep["name"],dep["version"],dep["license"]
        folder=Path(dep["manifest_path"]).parent
        terms,files=route(expr)
        if not args.texts:
            print(f"| [{name} {ver}](https://crates.io/crates/{name}/{ver}) | {expr} | {terms} | `{hashes[name,ver]}` |")
            continue
        print(f"\n## {name} {ver} — {terms}\n")
        for label in files + [p.name for p in folder.glob("NOTICE*") if p.is_file()]:
            if label=="MIT":
                label=next(s for s in ("LICENSE-MIT","LICENSE","LICENSE.txt","LICENSE.md") if (folder/s).is_file())
            print((folder/label).read_text(encoding="utf-8"))
if __name__=="__main__":
    main()
