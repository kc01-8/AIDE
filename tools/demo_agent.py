#!/usr/bin/env python3
"""A scripted agent for tools/demo.py. It looks busy, and leaves the traces that AIDE reads from a real one."""
import json, os, random, re, select, subprocess, sys, termios, time, tty, unicodedata

SESSION = os.environ.get("SHPOOL_SESSION_NAME", "demo-alpha")
NAME = SESSION.rsplit("-", 1)[-1]
RUN = os.environ["XDG_RUNTIME_DIR"] + "/aide/" + SESSION
RECORD = os.environ["DEMO_HOME"] + f"/{NAME}.jsonl"
PACE = float(os.environ.get("DEMO_PACE", "1"))
random.seed(NAME)
GRAY, RED, GREEN, BOLD, OFF = "\x1b[38;5;245m", "\x1b[48;2;70;22;30m", "\x1b[48;2;18;58;34m", "\x1b[1m", "\x1b[0m"
DOT = {"alpha": "\x1b[36m", "bravo": "\x1b[35m", "charlie": "\x1b[33m", "delta": "\x1b[34m"}[NAME] + "●" + OFF

JOBS = {
    "alpha": ("Add CSV export to the reports page", "Opus 5.6", "high", 38, [
        ("say", "I'll add an exporter beside the report view and wire it to a button."),
        ("read", "src/reports/view.rs", "214 lines"),
        ("read", "src/reports/totals.rs", "96 lines"),
        ("edit", "src/reports/export.rs", ["pub fn csv(rows: &[Row]) -> String {", "    let mut out = String::from(\"day,orders,total\\n\");", "    for row in rows {", "        out += &row.line();", "    }", "    out", "}"], []),
        ("edit", "src/reports/view.rs", ["    button(\"Export\").on_press(Message::Export)"], ["    // TODO: export"]),
        ("test", "cargo test reports", False, "a comma in a name splits the column"),
        ("say", "Names can hold commas, so fields need quotes."),
        ("edit", "src/reports/export.rs", ["        out += &row.quoted();"], ["        out += &row.line();"]),
        ("test", "cargo test reports", True, "18 passed"),
        ("commit", "Export reports as CSV"),
    ]),
    "bravo": ("Find out why the login test fails now and then", "Sonnet 5.6", "medium", 52, [
        ("say", "The test fails about one time in twenty. I'll run it in a loop first."),
        ("test", "cargo test login -- --repeat 40", False, "2 of 40 failed"),
        ("read", "src/auth/session.rs", "161 lines"),
        ("say", "The token's age is rounded to seconds, so it can expire a moment too early."),
        ("edit", "src/auth/session.rs", ["    age.as_millis() < LIFETIME.as_millis()"], ["    age.as_secs() < LIFETIME.as_secs()"]),
        ("test", "cargo test login -- --repeat 400", True, "400 passed"),
        ("commit", "Compare token ages in milliseconds"),
        ("read", "tests/login.rs", "88 lines"),
        ("edit", "tests/login.rs", ["#[test]", "fn a_token_lives_its_whole_time() {", "    assert!(token_of(LIFETIME - ms(1)).is_valid());", "}"], []),
        ("test", "cargo test", True, "143 passed"),
        ("commit", "Test the edge of a token's life"),
    ]),
    "charlie": ("Document the orders API", "Sonnet 5.6", "low", 21, [
        ("read", "src/api/orders.rs", "302 lines"),
        ("docs", "DOCS/API.md", ["## POST /orders", "", "Creates an order. Needs a cart with at least one item.", "", "| Field | Type | |", "|---|---|---|", "| `cart` | id | required |", "| `note` | text | up to 500 letters |"]),
        ("say", "The error codes are only in the code so far. I'll list those too."),
        ("read", "src/api/errors.rs", "74 lines"),
        ("docs", "DOCS/API.md", ["## Errors", "", "- `409`: the cart changed while you paid", "- `422`: an item is sold out", "- `429`: more than 60 requests a minute"]),
        ("commit", "Document orders and their errors"),
        ("docs", "DOCS/CHANGELOG.md", ["- The orders API is documented."]),
    ]),
    "delta": ("Make the product page load faster", "Opus 5.6", "xhigh", 64, [
        ("say", "Most of the time goes into images. I'll measure before changing anything."),
        ("run", "cargo bench images", "decode 41.2 ms   resize 18.7 ms"),
        ("read", "src/images/cache.rs", "187 lines"),
        ("edit", "src/images/cache.rs", ["    let key = (path, size.rounded_up(64));", "    if let Some(done) = self.ready.get(&key) {", "        return done.clone();", "    }"], ["    let image = decode(path)?;"]),
        ("test", "cargo test images", True, "27 passed"),
        ("run", "cargo bench images", "decode 0.3 ms   resize 0.1 ms"),
        ("commit", "Keep resized images"),
        ("say", "From 60 ms to under 1 ms once an image was shown. Next, the first view."),
        ("edit", "src/images/load.rs", ["    pool.spawn(move || cache.warm(&visible));"], []),
        ("test", "cargo test images", True, "28 passed"),
        ("commit", "Load visible images first"),
    ]),
}
TASK, MODEL, EFFORT, used, STEPS = JOBS[NAME]
lines, count, began = [], 0, time.time()
typed = ""


def width(text):
    return sum(2 if unicodedata.east_asian_width(c) in "WF" else 1 for c in re.sub("\x1b\\[[0-9;]*m", "", text))


def hear():
    """What is typed goes into the box, and to the work above on Return."""
    global typed
    while select.select([0], [], [], 0)[0]:
        new = os.read(0, 4096).decode(errors="ignore")
        for part in re.findall("\x1b\\[[0-9;?]*[A-Za-z~]|.", new, re.S):
            if part == "\r":
                if typed:
                    lines.extend(["", f"> {typed}", ""])
                    log("user", typed)
                typed = ""
            elif len(part) == 1 and part.isprintable():
                typed += part


def paint(verb="Working"):
    hear()
    rows, columns = os.get_terminal_size()[::-1]
    spin = "·✢✳✶✻✽✻✶✳✢"[int(time.time() * 9) % 10]
    seconds = int(time.time() - began)
    foot = ["", f"\x1b[38;5;174m{spin} {verb}…{OFF} {GRAY}({seconds}s · ↓ {count / 10:.1f}k tokens){OFF}" if verb else "",
            GRAY + "─" * columns + OFF, f"> {typed}"[:columns - 1], GRAY + "─" * columns + OFF, f"{GRAY}  ⏵⏵ auto mode on{OFF}"]
    shown = lines[-(rows - len(foot)):]
    out = "".join(f"\x1b[{n + 1};1H{line}\x1b[K" for n, line in enumerate(shown + foot))
    sys.stdout.write("\x1b[?2026h\x1b[?25l" + out + "\x1b[J\x1b[?2026l")
    sys.stdout.flush()


def wait(seconds, verb="Working"):
    end = time.time() + seconds * PACE
    while True:
        paint(verb)
        left = end - time.time()
        if left <= 0:
            return
        time.sleep(min(left, 0.08))


def add(text, pause=0.05):
    global count
    columns = os.get_terminal_size().columns
    count += len(text) // 3
    # Long lines are cut, as a wrapped one would need more rows than it is counted for.
    while width(text) >= columns:
        text = text[:-1]
    lines.append(text + OFF)
    wait(pause)


def state(word):
    with open(RUN + ".status", "w") as f:
        f.write(word + "\n")


def usage():
    with open(RUN + ".usage", "w") as f:
        json.dump({"transcript_path": RECORD, "model": {"display_name": MODEL}, "effort": {"level": EFFORT},
                   "context_window": {"used_percentage": used, "total_input_tokens": int(used * 2000 + count)}}, f)


def log(kind, content, more=None):
    now = time.strftime("%Y-%m-%dT%H:%M:%S.", time.gmtime()) + f"{int(time.time() * 1000) % 1000:03}Z"
    with open(RECORD, "a") as f:
        f.write(json.dumps({"type": kind, "timestamp": now, "message": {"content": content}, "toolUseResult": more}) + "\n")


def tool(name, given, pause, text="", wrong=False, **more):
    one = f"{NAME}{time.time()}"
    log("assistant", [{"type": "tool_use", "id": one, "name": name, "input": given}])
    wait(pause)
    log("user", [{"type": "tool_result", "tool_use_id": one, "content": text, "is_error": wrong}], more)


def change(path, added, append=True):
    os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
    with open(path, "a") as f:
        f.write("\n".join(added) + "\n")


def step(kind, *of):
    if kind == "say":
        words, line = of[0].split(), f"{DOT} "
        room = os.get_terminal_size().columns - 4
        lines.append("")
        for word in words:
            if width(line) + len(word) > room:
                line = "  "
                lines.append("")
            line += word + " "
            lines[-1] = line
            wait(0.045)
        lines.append("")
    elif kind == "read":
        add(f"{DOT} {BOLD}Read{OFF}({of[0]})")
        tool("Read", {"file_path": of[0]}, 0.35)
        add(f"  {GRAY}⎿  Read {of[1]}")
        add("")
    elif kind in ("edit", "docs"):
        path, new, old = of[0], of[1], of[2] if kind == "edit" else []
        add(f"{DOT} {BOLD}Update{OFF}({path})", 0.2)
        add(f"  {GRAY}⎿  Added {len(new)} line{'s' * (len(new) > 1)}" + (f", removed {len(old)}" if old else ""))
        at = random.randint(12, 140)
        room = os.get_terminal_size().columns - 1
        for sign, color, some in (("-", RED, old), ("+", GREEN, new)):
            for text in some:
                text = f"     {at:>4} {sign} {text}"[:room]
                add(color + text + " " * (room - width(text)), 0.07)
                at += 1
        change(path, new)
        tool("Edit", {"file_path": path}, 0.2, filePath=os.path.abspath(path), structuredPatch=[])
        add("")
    elif kind == "test":
        add(f"{DOT} {BOLD}Bash{OFF}({of[0]})")
        good, said = of[1], of[2]
        tool("Bash", {"command": of[0].split(" -- ")[0]}, 1.1, "test result: ok. 9 passed; 0 failed" if good else "Exit code 101", not good)
        add(f"  {GRAY}⎿{OFF}  " + (f"\x1b[32m✓ {said}" if good else f"\x1b[31m✗ {said}"), 0.3)
        add("")
    elif kind == "run":
        add(f"{DOT} {BOLD}Bash{OFF}({of[0]})")
        tool("Bash", {"command": of[0]}, 0.7)
        add(f"  {GRAY}⎿{OFF}  {of[1]}", 0.3)
        add("")
    elif kind == "commit":
        add(f"{DOT} {BOLD}Bash{OFF}(git commit -m \"{of[0]}\")")
        subprocess.run(["git", "add", "-A"], capture_output=True)
        subprocess.run(["git", "commit", "-q", "-m", of[0]], capture_output=True)
        wait(0.2)
        add(f"  {GRAY}⎿  {of[0]}")
        add("")


tty.setraw(0, termios.TCSANOW)
sys.stdout.write("\x1b[?2004h")
state("ready")
usage()
wait(0.3, "")
lines += [f"> {TASK}", ""]
log("user", TASK)
state("working")
# Not all at the same place in their work.
quiet = os.environ["DEMO_HOME"] + "/rest"
while True:
    for one in STEPS:
        step(*one)
        used = min(used + 0.6, 90)
        usage()
        if os.path.exists(quiet):
            # Lets the recording take agents away, which needs them to be at rest.
            state("finished")
            while os.path.exists(quiet):
                wait(0.1, "")
            state("working")
