#!/usr/bin/env python3
"""Prints the license files of every crate that is linked into the programs in the given folders."""
import json, pathlib, subprocess, sys

seen = set()
for folder in sys.argv[1:]:
    out = subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-unknown-linux-gnu"],
                         cwd=folder, capture_output=True, check=True, text=True).stdout
    for p in sorted(json.loads(out)["packages"], key=lambda p: p["name"]):
        if p["source"] is None or (p["name"], p["version"]) in seen:
            continue
        seen.add((p["name"], p["version"]))
        print(f"\n=== {p['name']} {p['version']} ({p['license']}) {p['repository'] or ''}\n")
        here = pathlib.Path(p["manifest_path"]).parent
        files = [f for f in sorted(here.iterdir()) if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE"))]
        for f in files:
            print(f.read_text(errors="replace"))
