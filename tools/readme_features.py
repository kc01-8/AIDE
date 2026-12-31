#!/usr/bin/env python3
"""Makes the Features section of README.md from Part II of DOCS/USER_MANUAL.md.

Usage: tools/readme_features.py [--check]. --check changes nothing and fails if the README is out of date.
Either way it fails if the manual leaves out a style, agent style, graph, command or shortcut that the app has.
"""
import html, os, re, sys, tomllib

os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
BEGIN, END = "<!-- features: made by tools/readme_features.py from DOCS/USER_MANUAL.md -->\n", "<!-- /features -->"


def read(path):
    with open(path, encoding="utf-8") as f:
        return f.read()


def sections(lines, level):
    """The text before the first heading of this level, and a (title, lines) for each one."""
    before, found, code = [], [], False
    for line in lines:
        code ^= line.startswith("```")
        if not code and line.startswith("#" * level + " "):
            found.append((line[level:].strip(), []))
        else:
            (found[-1][1] if found else before).append(line)
    return before, found


def dropdowns(lines, level):
    before, found = sections(lines, level)
    text = "\n".join(before).strip()
    parts = [text] if text else []
    for title, inside in found:
        title = re.sub(r"`(.+?)`", r"<code>\1</code>", html.escape(title, quote=False))
        if level == 3:
            title = f"<b>{title}</b>"
        # The quote block is what sets the inside off from the rest.
        parts.append(f"<details>\n<summary>{title}</summary>\n<blockquote>\n\n{dropdowns(inside, level + 1)}\n\n</blockquote>\n</details>")
    return "\n\n".join(parts)


def missing(part):
    names = []
    for folder in ("aide/styles", "aide/agents"):
        names += [tomllib.loads(read(f"{folder}/{f}"))["name"] for f in sorted(os.listdir(folder)) if f.endswith(".toml")]
    names += [g["title"] for g in tomllib.loads(read("aide/graphs.toml"))["graph"]]
    names += [f"| {c['send']} |" if not c["send"].startswith("/") else f"`{c['send']}`" for c in tomllib.loads(read("aide/commands.toml"))["command"]]
    for keys in re.findall(r'^    \("[a-z-]+", "[^"]+", \[(.+)\]\),$', read("aide/src/keys.rs"), re.M):
        keys = re.findall(r'"([^"]+)"', keys)
        names += [f"{keys[0]} to {keys[3]}"] + keys[4:]
    return [n for n in names if n not in part]


manual = re.search(r"^## Part II — .*?\n(.*?)^## ", read("DOCS/USER_MANUAL.md"), re.M | re.S)[1]
if gone := missing(manual):
    sys.exit(f"DOCS/USER_MANUAL.md, Part II does not mention: {', '.join(gone)}")
manual = re.sub(r"<!--.*?-->\n*", "", manual, flags=re.S)
manual = re.sub(r"\]\((?!https?:|#)", "](DOCS/", manual)
readme = read("README.md")
start, end = readme.index(BEGIN) + len(BEGIN), readme.index(END)
new = readme[:start] + "\n" + dropdowns(manual.splitlines(), 3) + "\n\n" + readme[end:]
if new == readme:
    print("README.md is up to date")
elif "--check" in sys.argv:
    sys.exit("README.md is out of date: run tools/readme_features.py")
else:
    with open("README.md", "w", encoding="utf-8") as f:
        f.write(new)
    print("README.md updated")
