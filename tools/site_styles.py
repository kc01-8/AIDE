#!/usr/bin/env python3
"""Makes site/styles.js, the website's copy of the app's styles, from aide/styles/. With --check it only looks whether that is up to date."""
import glob, json, os, sys, tomllib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
styles = []
for path in glob.glob(f"{ROOT}/aide/styles/*.toml"):
    with open(path, "rb") as f:
        s = tomllib.load(f)
    agents = s.get("agents") or [s["cyan"], s["magenta"], s["yellow"], s["blue"]]
    styles.append([s["name"], *(s[c] for c in ("background", "text", "red", "green", "yellow", "blue", "magenta", "cyan")), *agents])
styles.sort(key=lambda s: (s[0] != "AIDE", s[0].lower()))
text = "// Made by tools/site_styles.py from aide/styles/. Name, background, text, red, green, yellow, blue, magenta, cyan, four agents.\nconst STYLES = [\n"
text += "".join(f"  {json.dumps(s)},\n" for s in styles) + "];\n"
place = f"{ROOT}/site/styles.js"
old = open(place).read() if os.path.exists(place) else ""
if "--check" in sys.argv:
    sys.exit(None if old == text else "site/styles.js is out of date: run tools/site_styles.py")
with open(place, "w") as f:
    f.write(text)
