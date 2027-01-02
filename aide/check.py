#!/usr/bin/env python3
"""Uses the app with real keys and mouse on a hidden display and saves screenshots.

Usage: ./check.py agents|use|commands|crew|widgets|settings|scroll|keys|frame|look|claims|files|review|github|spaces|tray|setup|glow|anywhere|images|fisheye|alive|clear     Needs Xvfb, ImageMagick, libXtst and shpool.
AIDE=/usr/bin/aide ./check.py ... checks an installed one.
Look at target/check-*.png afterwards. It has its own project, settings and sessions, runs a shell
in place of Claude Code, and removes everything again.
"""
import json, os, re, shlex, shutil, subprocess, sys, tempfile, time, tomllib

os.chdir(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, "../tools")
import hidden_screen
from hidden_screen import button, display, hold, key, move, resize, write

PROGRAM = os.environ.pop("AIDE", "target/release/aide")
# ImageMagick 6 has a program for each tool.
MAGICK = ["magick"] if shutil.which("magick") else []
WHAT = sys.argv[1] if len(sys.argv) > 1 else "agents"
SCREEN = {"use": ":93", "widgets": ":94", "keys": ":89", "agents": ":91", "look": ":92", "clear": ":90", "frame": ":88", "settings": ":87", "commands": ":86", "scroll": ":85", "timeline": ":84", "claims": ":83", "files": ":76", "review": ":75", "github": ":74", "spaces": ":82", "tray": ":81", "setup": ":80", "first": ":72", "glow": ":79", "anywhere": ":78", "crew": ":77", "scenes": ":73", "images": ":71", "fisheye": ":70", "alive": ":69"}[WHAT]
# The pointer cannot go past x = 1279 on these displays.
SIZE = "1600x1000" if WHAT in ("use", "commands", "widgets", "scroll", "keys", "timeline", "claims", "files", "review", "github", "spaces", "scenes", "alive") else "1200x760"
if WHAT == "settings":
    SIZE = "1600x1040"  # What it clicks is at fixed places.
if WHAT == "first":
    SIZE = "1366x768"  # A laptop's.
OPEN, BROWSE = (819, 198), (895, 198)  # In the check `first`.
ADD = (985, 102)  # In the check `images`, inside a category.
EDIT = (1158, 108)
server, env = display(SCREEN, SIZE)
home = tempfile.mkdtemp(prefix="aide-check-")
for name, folder in (("XDG_RUNTIME_DIR", "run"), ("XDG_DATA_HOME", "data"), ("XDG_CONFIG_HOME", "config"),
                     ("XDG_STATE_HOME", "state")):
    env[name] = f"{home}/{folder}"
    os.mkdir(env[name], 0o700)
env["PS1"] = "$ "
env["USER"] = "check"  # Part of the names of branches.
env["SHELL"] = "/bin/false"  # Nothing from the user's own shell.
# Nothing from the user's own Git settings, and a name for the commits that Accept makes.
env["GIT_CONFIG_GLOBAL"] = f"{home}/gitconfig"
with open(env["GIT_CONFIG_GLOBAL"], "w") as f:
    f.write("[user]\nname = check\nemail = check@localhost\n")
# A stand-in for Claude in the master prompt, so that nothing is asked for real. `answers` says what it replies.
answers = {}
os.mkdir(f"{home}/bin")
with open(f"{home}/bin/claude", "w") as f:
    f.write(f"""#!{sys.executable}
import json, sys, time
def log(kind, what):
    with open("{home}/asked.jsonl", "a") as f:
        f.write(json.dumps([kind, what]) + chr(10))
log("start", sys.argv[1:])
for line in sys.stdin:
    typed = json.loads(line)["message"]["content"].rsplit("The person typed: ", 1)[-1]
    usual = dict(do="say", text="No answer for: " + typed)
    if "Nobody typed anything" in typed:
        typed, usual = "(next)", dict(do="suggest", text="")
    log("next" if typed == "(next)" else "line", typed)
    with open("{home}/answers.json") as f:
        wait, orders = json.load(f).get(typed, [0, [usual]])
    time.sleep(wait)
    if orders is None:
        sys.exit("Not logged in")
    text = chr(10).join(json.dumps(o) for o in orders)
    print(json.dumps(dict(type="result", is_error=False, result=text)), flush=True)
""")
os.chmod(f"{home}/bin/claude", 0o755)
if WHAT != "clear":
    env["PATH"] = f"{home}/bin:{env['PATH']}"


def asked(kind):
    if not os.path.exists(f"{home}/asked.jsonl"):
        return []
    with open(f"{home}/asked.jsonl") as f:
        return [what for k, what in map(json.loads, f) if k == kind]


def means(line, *orders, wait=0):
    answers[line] = [wait, None if orders == (None,) else orders]
    with open(f"{home}/answers.json", "w") as f:
        json.dump(answers, f)


repo = f"{home}/shop"


def git(*args):
    who = ["-c", "user.name=check", "-c", "user.email=check@localhost", "-c", "commit.gpgsign=false"]
    done = subprocess.run(["git", "-C", repo, *who, *args], capture_output=True, text=True, check=True)
    return done.stdout


def start(*options):
    return hidden_screen.start(env, PROGRAM, "--size", SIZE, *options, repo, "--", "bash", "--norc")


def shot(name):
    hidden_screen.shot(env, name)


def expect(what, ok):
    print("ok  " if ok else "FAIL", what)


def rest(app):
    """Milliseconds of work a second while nothing happens: the middle one of three looks. Counted by the kernel in
    nanoseconds, because its usual clock has ticks of 10 ms, and work of 4 ms a second hides between them."""
    def work():
        total = 0
        for thread in os.listdir(f"/proc/{app.pid}/task"):
            try:
                with open(f"/proc/{app.pid}/task/{thread}/schedstat") as f:
                    total += int(f.read().split()[0])
            except OSError:
                pass  # It ended meanwhile.
        return total

    looks = []
    for _ in range(3):
        before = work()
        time.sleep(2)
        looks.append((work() - before) / 2e6)
    return sorted(looks)[1]


def style(name):
    with open("settings.example.toml") as f:
        text = f.read()
    with open(f"{home}/config/aide/settings.toml", "w") as f:
        f.write(f'style = "{name}"\n' + "".join(l for l in text.splitlines(True) if not l.startswith("style =")))


def cpu():
    with open(f"/proc/{app.pid}/stat") as f:
        return sum(map(int, f.read().rsplit(")", 1)[1].split()[11:13])) / os.sysconf("SC_CLK_TCK")


def seen(name):
    shot(name)
    return subprocess.run([*(MAGICK or ["convert"]), f"target/check-{name}.png", "-crop", "1180x780+0+80", "-depth", "8", "rgb:-"],
                          capture_output=True, check=True).stdout


def copy(agent):
    folders = os.listdir(f"{home}/data/aide/worktrees")
    return f"{home}/data/aide/worktrees/{folders[0]}/{agent}"


if WHAT in ("tray", "files"):
    from hidden_tray import Tray
    tray = Tray(home)
    env["DBUS_SESSION_BUS_ADDRESS"] = tray.address
if WHAT not in ("setup", "first"):
    # Without one it would be the first start.
    os.mkdir(f"{home}/config/aide")
    shutil.copy("settings.example.toml", f"{home}/config/aide/settings.toml")
os.mkdir(repo)
git("init", "-q", "-b", "main")
git("commit", "-q", "--allow-empty", "-m", "start")
app = None
try:
    if WHAT == "agents":
        app = start("--agents", "1")
        time.sleep(1.5)
        write("echo from alpha > a.txt\n")
        shot("one")  # Alpha alone, over the whole window.
        for n in (4, 2, 3):
            key(f"Alt_L+{n}")
            time.sleep(1.2)
            if n == 4:
                shot("two")  # Alpha and Delta side by side.
        write("echo from charlie > c.txt\n")
        shot("four")
        key("Alt_L+2")
        write("echo from bravo > b.txt\n")
        move(700, 450)
        button(1, 1)
        button(1, 0)
        write("echo from delta > d.txt\n")
        time.sleep(0.4)
        mine = {a: os.listdir(copy(a)) for a in ("alpha", "bravo", "charlie", "delta")}
        for a, files in mine.items():
            expect(f"{a} wrote only in its own copy", sorted(files) == sorted([".git", a[0] + ".txt"]))
        expect("the project itself is untouched", os.listdir(repo) == [".git"])
        expect("each has its branch", all(f"check/{a}" in git("branch") for a in mine))
        key("Alt_L+4")
        shot("full")  # Delta over the whole window.
        key("Alt_L+1")
        shot("full-other")  # Alpha instead, being typed in.
        key("Alt_L+1")
        time.sleep(0.3)
        shot("full-back")  # All four again.
        write("for i in 1 2 3 4 5 6 7 8")
        key("semicolon")
        write(" do echo tick")
        key("semicolon")
        write(" sleep .5")
        key("semicolon")
        write(" done\n")
        app.kill()
        app.wait()
        time.sleep(4)
        app = start()
        time.sleep(1.5)
        shot("again")  # The same four, and Alpha finished counting.
        # Stand-ins for the two questions Claude Code asks when it goes on with a long conversation.
        for n, name, choices, end in ((3, "long", "1. Resume\n  2. Start a new conversation", "resume"),
                                      (4, "summary", "1. Resume from summary\n  2. Resume full session as-is\n  3. Don't ask again", "cancel")):
            with open(f"{home}/{name}.sh", "w") as f:
                f.write(f"clear\ncat <<'E'\n> {choices}\n\nE\nprintf 'enter to confirm · esc to {end}'\nread -rsn1 -t 6 k\necho \"$k\" > {home}/{name}.key\n")
            key(f"Alt_L+{n}")
            write(f"bash {home}/{name}.sh\n")
        for _ in range(40):
            if all(os.path.exists(f"{home}/{n}.key") for n in ("long", "summary")):
                break
            time.sleep(0.2)
        time.sleep(0.2)
        keys = [open(f"{home}/{n}.key").read().strip() if os.path.exists(f"{home}/{n}.key") else None for n in ("long", "summary")]
        expect(f"questions about resuming are answered {keys}", keys == ["1", "2"])

        # The usage limit: what is chosen in one agent goes to all that ask the same, also a little later.
        def limit(name, marked=1):
            choices = ["Stop and wait for limit to reset", "Upgrade your plan", "Switch to another model"]
            lines = "\n".join(f"{'❯' if n == marked else ' '} {n}. {c}" for n, c in enumerate(choices, 1))
            with open(f"{home}/limit-{name}.sh", "w") as f:
                f.write(f"rm -f {home}/limit-{name}.key\nclear\ncat <<'E'\nWhat do you want to do?\n\n{lines}\n\nE\nprintf 'Enter to confirm · Esc to cancel'\n"
                        f"read -rsn1 -t 25 k\nprintf '%s' \"${{k:-none}}\" > {home}/limit-{name}.key\nclear\n")

        def chosen():
            names = ("alpha", "bravo", "charlie", "delta")
            return [open(f"{home}/limit-{n}.key").read() if os.path.exists(f"{home}/limit-{n}.key") else None for n in names]

        def ask(*agents, marked=1):
            for n, name in agents:
                limit(name, marked)
                key(f"Alt_L+{n}")
                write(f"bash {home}/limit-{name}.sh\n")
                time.sleep(0.3)

        time.sleep(1)
        ask((1, "alpha"), (2, "bravo"), (3, "charlie"))
        time.sleep(0.8)
        shot("limit")
        write("1")
        time.sleep(2.5)
        expect(f"a choice at the usage limit goes to the others {chosen()}", chosen() == ["1", "1", "1", None])
        ask((4, "delta"),)
        time.sleep(2.5)
        expect(f"and to one that asks later {chosen()}", chosen() == ["1", "1", "1", "1"])
        ask((1, "alpha"), (2, "bravo"), marked=2)
        time.sleep(0.8)
        write("2")
        time.sleep(2.5)
        expect(f"but not what costs money {chosen()}", chosen()[:2] == [None, "2"])
        key("Alt_L+1")
        write("3")
        time.sleep(0.5)
        key("Alt_L+2")
        write("exit\n")
        time.sleep(0.6)
        shot("ended")  # Bravo is gone, Alpha stretches, and the bar says so.
        # Again at once, while shpool may still list the old one.
        for _ in range(4):
            key("Alt_L+2")
            time.sleep(0.8)
            write("exit\n")
            time.sleep(0.05)
        key("Alt_L+2")
        time.sleep(1)
        daemon = subprocess.run(["pgrep", "-f", f"shpool .*{home}/run/aide/.* daemon"], capture_output=True, text=True)
        ours = subprocess.run(["pgrep", "-a", "-P", daemon.stdout.split()[0]], capture_output=True, text=True).stdout
        ours = [line.split(" ", 1)[1] for line in ours.splitlines()]
        expect(f"opening again runs the right program {ours}", ours and all(o == "bash --norc" for o in ours))
        expect("Bravo's work is kept", os.path.exists(copy("bravo") + "/b.txt"))
    elif WHAT == "use":
        def status(agent, word):
            """Says what Claude Code's hooks would say."""
            session = f"{os.listdir(f'{home}/data/aide/worktrees')[0]}-{agent}"
            with open(f"{home}/run/aide/{session}.status", "w") as f:
                f.write(word + "\n")

        def click(x, y):
            move(x, y)
            time.sleep(0.1)
            button(1, 1)
            button(1, 0)
            time.sleep(0.3)

        for n in range(6):
            git("commit", "-q", "--allow-empty", "-m", f"Step {n + 1} of the shop")
        os.makedirs(f"{home}/config/aide", exist_ok=True)
        with open(f"{home}/config/aide/settings.toml", "w") as f:
            f.write('master = "off"\n')
        app = start()
        time.sleep(3)
        shot("use-start")  # Four agents, all ready to use.
        write("echo one > a.txt\n")
        key("Alt_L+Up")
        write("bravo: echo sent > b.txt")
        time.sleep(0.3)
        shot("use-prompt")  # The prompt says it goes to Bravo.
        key("Return")
        time.sleep(1.5)
        expect("the prompt reaches Bravo and is sent", os.path.exists(copy("bravo") + "/b.txt"))
        # Alpha has the focus and Bravo was just told something, so Charlie is the free one.
        status("alpha", "working")
        time.sleep(0.8)
        write("echo free > free.txt")
        time.sleep(0.3)
        shot("use-guess")  # Send to Charlie, and Tab for someone else.
        key("Return")
        time.sleep(0.6)
        expect("a line without a name goes to a free agent", os.path.exists(copy("charlie") + "/free.txt"))
        write("echo tab > tab.txt")
        key("Tab")
        time.sleep(0.3)
        shot("use-tab")
        key("Return")
        time.sleep(0.6)
        told = [a for a in ("alpha", "bravo", "charlie", "delta") if os.path.exists(copy(a) + "/tab.txt")]
        expect(f"Tab sends it to someone else {told}", told and told != ["delta"])
        for a in ("charlie", *told):
            for f in ("free.txt", "tab.txt"):
                if os.path.exists(f"{copy(a)}/{f}"):
                    os.remove(f"{copy(a)}/{f}")
        # What Alpha does shows on the timeline, without a commit.
        session = f"{os.listdir(f'{home}/data/aide/worktrees')[0]}-alpha"
        with open(f"{home}/run/aide/{session}.usage", "w") as f:
            json.dump({"transcript_path": f"{home}/alpha.jsonl"}, f)

        def step(kind, content):
            now = time.strftime("%Y-%m-%dT%H:%M:%S.500Z", time.gmtime(time.time() + 1))
            with open(f"{home}/alpha.jsonl", "a") as f:
                f.write(json.dumps({"type": kind, "timestamp": now, "message": {"content": content}}) + "\n")

        shot("use-steps-0")
        step("user", "Fix the price of tea")
        for tool in ("Read", "Edit", "Bash"):
            time.sleep(0.7)
            step("assistant", [{"type": "tool_use", "name": tool}])
        time.sleep(2)
        shot("use-steps-1")  # Alpha's line has a task and three small dots, and Now moved on.
        os.makedirs(f"{home}/state/aide", exist_ok=True)
        with open(f"{home}/state/aide/account.json", "w") as f:
            f.write('{"rate_limits":{"five_hour":{"used_percentage":6,"resets_at":%d},'
                    '"seven_day":{"used_percentage":84,"resets_at":%d}}}' % (time.time() + 9000, time.time() + 3e5))
        status("alpha", "finished")
        status("bravo", "working")
        status("charlie", "waiting")
        write("charlie: echo no > c.txt")
        key("Return")
        time.sleep(1.8)
        shot("use-states")  # Alpha finished with 1 file, Bravo works, Charlie needs you.
        expect("an agent that asks something gets no Enter", not os.path.exists(copy("charlie") + "/c.txt"))
        status("charlie", "ready")
        write("accept alpha")
        key("Return")
        time.sleep(2.5)
        shot("use-accepted")  # Alpha says what was merged.
        expect("Accept brings Alpha's file into the project", os.path.exists(f"{repo}/a.txt"))
        expect("with a commit of its own", "Accept Alpha" in git("log", "-1", "--format=%s"))
        write("accept bravo")
        key("Return")
        time.sleep(0.6)
        expect("a working agent cannot be accepted", not os.path.exists(f"{repo}/b.txt"))
        status("bravo", "finished")
        time.sleep(1)
        write("changes bravo")
        key("Return")
        time.sleep(1.2)
        shot("use-changes")  # Bravo's changes over its terminal.
        write("q")
        time.sleep(0.4)
        key("Alt_L+Up")
        write("discard bravo")
        key("Return")
        time.sleep(0.4)
        shot("use-discard")  # Bravo asks first.
        expect("Discard asks first", os.path.exists(copy("bravo") + "/b.txt"))
        status("delta", "working")
        write("stop everything")
        key("Return")
        time.sleep(0.5)
        shot("use-stop")
        key("Alt_L+4")
        write("sleep 60 || echo stopped > stopped.txt\n")
        time.sleep(0.4)
        status("delta", "working")
        time.sleep(0.8)
        key("Alt_L+BackSpace")
        time.sleep(0.6)
        shot("use-stop-key")
        key("Alt_L+Down")
        key("Left")
        time.sleep(1.2)
        shot("use-timeline")  # Further back, with the way to Now at the top right.
        key("Escape")
        key("Alt_L+4")
        write("echo four > d.txt\n")
        time.sleep(0.4)
        expect("keys go back to the agents", os.path.exists(copy("delta") + "/d.txt"))
        # A link opens with Ctrl held, and only then.
        with open(f"{home}/bin/xdg-open", "w") as f:
            f.write(f"#!/bin/sh\necho \"$1\" >> {home}/opened\n")
        os.chmod(f"{home}/bin/xdg-open", 0o755)
        key("Alt_L+1")
        write("clear\n")
        write("echo see http://localhost/some/page.\n")
        time.sleep(1.2)
        click(120, 128)
        expect("a click alone opens nothing", not os.path.exists(f"{home}/opened"))
        hidden_screen.hold("Control_L", True)
        time.sleep(0.3)
        move(122, 128)
        time.sleep(0.3)
        shot("use-link")  # Underlined.
        click(120, 128)
        for _ in range(30):
            if os.path.exists(f"{home}/opened"):
                break
            time.sleep(0.1)
        hidden_screen.hold("Control_L", False)
        time.sleep(0.2)
        opened = open(f"{home}/opened").read() if os.path.exists(f"{home}/opened") else ""
        expect(f"Ctrl and a click open the link ({opened.strip()})", opened == "http://localhost/some/page\n")
    elif WHAT == "alive":
        # Every style with something moving: in the graphs, behind them, or both.
        for n in range(24):
            name = ("shop/till.py", "shop/door.rs", "site/index.html", "docs/plan.md", "tools/tea.js", "tools/cup.sh")[n % 6]
            os.makedirs(os.path.dirname(f"{repo}/{name}"), exist_ok=True)
            with open(f"{repo}/{name}", "a") as f:
                f.write("one more line\n" * (4 + n * 7 % 23))
            git("add", "-A")
            when = time.strftime("%Y-%m-%dT12:00:00", time.gmtime(time.time() - (24 - n) * 86400))
            subprocess.run(["git", "-C", repo, "commit", "-q", "-m", f"Step {n}"], env=env | {"GIT_AUTHOR_DATE": when, "GIT_COMMITTER_DATE": when}, check=True)
        names = ["lsd", "shroomz", "nyan", "derp", "arcade", "sea", "space", "lavalamp", "disco"]
        style(names[0])
        app = start("--agents", "1")
        time.sleep(2)
        key("Alt_L+g")
        time.sleep(1.5)
        for name in names:
            style(name)
            time.sleep(1.2)
            before, since = cpu(), time.monotonic()
            first = seen(f"alive-{name}")
            time.sleep(2.5)
            cost = (cpu() - before) / (time.monotonic() - since) * 100
            expect(f"{name} moves, for little of one core ({cost:.1f}%)", seen(f"alive-{name}-later") != first and cost < 45)
        key("Alt_L+g")
        time.sleep(0.5)
        before = cpu()
        time.sleep(3)
        expect("and nothing of it with the graphs closed", cpu() - before < 0.05)
    elif WHAT == "scenes":
        # Behind the graphs: a forest from the commits, and weather from the tests.
        def ran(passed):
            now = time.strftime("%Y-%m-%dT%H:%M:%S.500Z", time.gmtime())
            seen.count = getattr(seen, "count", 0) + 1
            with open(f"{home}/alpha.jsonl", "a") as f:
                for kind, part in (("assistant", {"type": "tool_use", "id": f"t{seen.count}", "name": "Bash", "input": {"command": "cargo test"}}),
                                   ("user", {"type": "tool_result", "tool_use_id": f"t{seen.count}", "is_error": not passed,
                                             "content": "test result: ok. 9 passed; 0 failed" if passed else "Exit code 101\ntest result: FAILED. 1 failed"})):
                    f.write(json.dumps({"type": kind, "timestamp": now, "message": {"content": [part]}}) + "\n")

        for n in range(200):
            git("commit", "-q", "--allow-empty", "-m", f"Step {n}")
        style("world")
        app = start("--agents", "1")
        time.sleep(3)
        key("Alt_L+g")
        time.sleep(2)
        first = seen("scenes-world")  # Trees, a deer and a hut.
        time.sleep(1)
        expect("the forest moves", seen("scenes-world-later") != first)
        before = cpu()
        time.sleep(8)
        cost = (cpu() - before) / 8 * 100
        expect(f"it takes little of one core ({cost:.1f}%)", cost < 15)
        hidden_screen.focus_away()
        time.sleep(0.5)
        first = seen("scenes-behind")
        time.sleep(1)
        expect("it goes on without the keyboard", seen("scenes-behind-later") != first)
        style("matrix")
        time.sleep(2)
        first = seen("scenes-matrix")
        time.sleep(1)
        expect("the code falls while nothing happens", seen("scenes-matrix-later") != first)
        before = cpu()
        time.sleep(6)
        cost = (cpu() - before) / 6 * 100
        expect(f"and takes little of one core ({cost:.1f}%)", cost < 25)
        hidden_screen.focus_back()
        time.sleep(0.5)
        key("Alt_L+g")
        time.sleep(1)
        before = cpu()
        time.sleep(4)
        expect("and nothing with the graphs closed", cpu() - before < 0.05)
        style("weather")
        key("Alt_L+g")
        time.sleep(2)
        skies = [seen("scenes-fair")]
        folder = os.listdir(f"{home}/data/aide/worktrees")[0]
        with open(f"{home}/run/aide/{folder}-alpha.usage", "w") as f:
            json.dump({"transcript_path": f"{home}/alpha.jsonl"}, f)
        for name, passed in (("storm", False), ("rainbow", True), ("clear", True)):
            ran(passed)
            time.sleep(3)
            skies.append(seen(f"scenes-{name}"))
        grounds = [s[:3] for s in skies]
        expect("a storm when tests fail, a rainbow after it, and then sun", len(set(grounds)) == 4)
        key("Alt_L+g")
    elif WHAT == "timeline":
        os.makedirs(f"{repo}/DOCS")
        with open(f"{repo}/DOCS/CHANGELOG.md", "w") as f:
            f.write("# Changes\n\n---\n\n## The shop\n- opened\n")
        with open(f"{repo}/DOCS/ROADMAP.md", "w") as f:
            f.write("| Item | Status |\n|---|---|\n| Tea | todo |\n| Coffee | todo |\n| Cake | todo |\n")
        git("add", "-A")
        git("commit", "-q", "-m", "Docs")
        app = start("--agents", "3")
        time.sleep(2.5)
        shot("timeline-rest")  # Nobody has begun, so nobody has a line.
        folder = os.listdir(f"{home}/data/aide/worktrees")[0]
        for a in ("alpha", "bravo", "charlie"):
            with open(f"{home}/run/aide/{folder}-{a}.usage", "w") as f:
                json.dump({"transcript_path": f"{home}/{a}.jsonl"}, f)
        count = 0

        def log(agent, kind, content, more=None):
            now = time.strftime("%Y-%m-%dT%H:%M:%S.500Z", time.gmtime())
            with open(f"{home}/{agent}.jsonl", "a") as f:
                f.write(json.dumps({"type": kind, "timestamp": now, "message": {"content": content}, "toolUseResult": more}) + "\n")

        def tool(agent, name, given=None, text="", wrong=False, **more):
            global count
            count += 1
            log(agent, "assistant", [{"type": "tool_use", "id": f"t{count}", "name": name, "input": given or {}}])
            log(agent, "user", [{"type": "tool_result", "tool_use_id": f"t{count}", "content": text, "is_error": wrong}], more)

        def work(agent, item, broken):
            log(agent, "user", f"Sell {item.lower()}")
            tool(agent, "Read")
            tool(agent, "Edit", filePath=f"/x/{item}.rs", structuredPatch=[])
            if broken:
                tool(agent, "Bash", {"command": "cargo test"}, "Exit code 101", True)
                tool(agent, "Edit", filePath=f"/x/{item}.rs", structuredPatch=[])
            tool(agent, "Bash", {"command": "cargo test"}, "test result: ok. 3 passed; 0 failed")
            at = copy(agent) + "/DOCS/"
            with open(at + "CHANGELOG.md") as f:
                text = f.read()
            with open(at + "CHANGELOG.md", "w") as f:
                f.write(text.replace("## The shop", f"## {item}\n- sold by {agent}\n\n## The shop"))
            with open(at + "ROADMAP.md") as f:
                text = f.read()
            with open(at + "ROADMAP.md", "w") as f:
                f.write(text.replace(f"| {item} | todo |", f"| {item} | done |"))
            tool(agent, "Edit", filePath=at + "CHANGELOG.md", structuredPatch=[])

        # Work of other people, and of their agents.
        for name, what in (("Sam", "Scales"), ("Sam:Alpha", "Till"), ("Robin", "Sign")):
            git("switch", "-q", "-c", what.lower())
            for n in range(3):
                git("commit", "-q", "--allow-empty", "-m", f"{what} {n + 1}", "--author", f"{name} <x@example.org>")
            git("switch", "-q", "main")
            git("commit", "-q", "--allow-empty", "-m", f"Before {what.lower()}")
            git("merge", "-q", "--no-ff", "-m", f"Add {what.lower()}", what.lower())
        # Three at once, all from the same commit.
        for agent, item, broken in (("alpha", "Tea", True), ("bravo", "Coffee", False), ("charlie", "Cake", False)):
            work(agent, item, broken)
            with open(f"{home}/run/aide/{folder}-{agent}.status", "w") as f:
                f.write("finished\n")
            time.sleep(1.1)
        time.sleep(1.5)
        shot("timeline-work")  # Red, green and yellow dots, and three lines up to Now.
        for agent in ("alpha", "bravo", "charlie"):
            key("Alt_L+Up")
            write(f"accept {agent}")
            time.sleep(0.3)
            key("Return")
            time.sleep(1.8)
        with open(f"{repo}/DOCS/CHANGELOG.md") as f:
            text = f.read()
        expect("three entries in the same place are all accepted", all(text.count(f"sold by {a}\n") == 1 for a in ("alpha", "bravo", "charlie")))
        with open(f"{repo}/DOCS/ROADMAP.md") as f:
            text = f.read()
        expect("and so are three rows next to each other", text.count("done") == 3 and text.count("\n") == 5)
        expect("the project is clean", git("status", "--porcelain") == "")
        authors = set(git("log", "--format=%an").split("\n"))
        expect(f"agents sign as theirs {sorted(authors)}", all(any(n.endswith(f":{a}") for n in authors) for a in ("Alpha", "Bravo", "Charlie")))
        shot("timeline-merged")  # All three are back on your line.
        git("commit", "-q", "--allow-empty", "-m", "Yours")
        time.sleep(1.5)
        with open(f"{home}/run/aide/{folder}-bravo.status", "w") as f:
            f.write("working\n")
        log("bravo", "user", "Sell more coffee")
        tool("bravo", "Edit", filePath="/x/more.rs", structuredPatch=[])
        # Tests run now, and a build and a message are still to come.
        tool("bravo", "Bash", {"command": "cargo build"})
        tool("bravo", "Edit", filePath="/x/more.rs", structuredPatch=[])
        log("bravo", "assistant", [{"type": "tool_use", "id": "long", "name": "Bash", "input": {"command": "cargo test"}}])
        with open(f"{home}/bravo.jsonl", "a") as f:
            f.write(json.dumps({"type": "queue-operation", "operation": "enqueue", "timestamp": "2026-12-31T10:00:00.000Z", "content": "Then the icon"}) + "\n")
        time.sleep(2)
        key("Alt_L+Down")
        time.sleep(0.3)
        shot("timeline-again")  # Bravo leaves again, after Yours.
        key("Alt_L+Down")
        time.sleep(1)
        shot("timeline-full")
        key("Left")
        time.sleep(1.5)
        shot("timeline-names")  # Sam, Sam:Alpha and Robin at their branches.
        with open(f"{home}/data/aide/records/{folder}-bravo") as f:
            expect("each agent's record is kept for the next start", f.read().split() == [f"{home}/bravo.jsonl"])
        app.terminate()
        app.wait()
        # With Claude itself, or its stand-in, the line above the timeline has everyone's context.
        app = hidden_screen.start(env, PROGRAM, "--size", SIZE, repo)
        for a, used, tokens in (("alpha", 4, 39625), ("bravo", 61, 612048), ("charlie", 0, 0)):
            with open(f"{home}/run/aide/{folder}-{a}.usage", "w") as f:
                json.dump({"context_window": {"used_percentage": used or None, "total_input_tokens": tokens}}, f)
        time.sleep(4)
        shot("timeline-percent")
        time.sleep(7)
        shot("timeline-tokens")  # The same place says 39,625tk.
        strips = [subprocess.run([*(MAGICK or ["convert"]), f"target/check-timeline-{n}.png", "-crop", "700x30+900+735", "+repage", "rgb:-"],
                                 capture_output=True, check=True).stdout for n in ("percent", "tokens")]
        expect("the context switches between percent and tokens", strips[0] != strips[1])
        # After a restart of the computer, agents go on where they were.
        def restarted(resume):
            app.terminate()
            app.wait()
            subprocess.run(["pkill", "-f", f"shpool .*{home}/run/aide/.* daemon"])
            time.sleep(1.5)
            os.remove(f"{home}/asked.jsonl")
            with open(f"{home}/config/aide/settings.toml", "a" if resume else "w") as f:
                f.write("" if resume else "resume = false\n")
            new = hidden_screen.start(env, PROGRAM, "--size", SIZE, repo)
            time.sleep(4)
            return new, [a[a.index("--resume") + 1] if "--resume" in a else None for a in asked("start") if "--settings" in a and "--plugin-dir" in a]

        app, now = restarted(True)
        # The others wait until the user has trusted the folder.
        expect(f"an agent resumes its last conversation: {now}", now == ["alpha"])
        app, now = restarted(False)
        expect(f"unless that is off: {now}", now == [None])
    elif WHAT == "claims":
        # Two people with a clone each, and one server. Sam also has a different home.
        os.makedirs(f"{repo}/DOCS")
        with open(f"{repo}/DOCS/ROADMAP.md", "w") as f:
            f.write("# Roadmap\n\n| Item | Status | Owner | Notes |\n|---|---|---|---|\n| Tea | 🔲 | — | hot |\n| Coffee | 🔲 | — | |\n"
                    "| Cake | 🚧 | Kim / main | |\n| Milk | 🔲 | — | |\n")
        git("add", "-A")
        git("commit", "-q", "-m", "Docs")
        server_repo = f"{home}/server.git"
        subprocess.run(["git", "clone", "-q", "--bare", repo, server_repo], check=True)
        git("remote", "add", "origin", server_repo)
        git("fetch", "-q")
        git("branch", "-q", "--set-upstream-to=origin/main")
        git("commit", "-q", "--allow-empty", "-m", "Secret plan that is not pushed")
        sam = f"{home}/sam"
        subprocess.run(["git", "clone", "-q", server_repo, f"{sam}/shop"], check=True)
        subprocess.run(["git", "-C", f"{sam}/shop", "config", "user.name", "Sam"], check=True)
        sams = dict(env, USER="sam", XDG_RUNTIME_DIR=f"{sam}/run", XDG_DATA_HOME=f"{sam}/data", XDG_STATE_HOME=f"{sam}/state", XDG_CONFIG_HOME=f"{sam}/config")
        for folder in ("run", "data", "state", "config"):
            os.mkdir(f"{sam}/{folder}", 0o700)
        binary = os.path.abspath(PROGRAM)

        def aide(where, *args, env=env, given=""):
            done = subprocess.run([binary, *args], cwd=where, env=env, input=given, capture_output=True, text=True)
            return done.returncode, (done.stdout + done.stderr).strip()

        def on_server():
            out = subprocess.run(["git", "-C", server_repo, "for-each-ref", "--format=%(refname) %(contents:subject)", "refs/aide"],
                                 capture_output=True, text=True, check=True).stdout
            return sorted(line.split("Claim: ")[1] for line in out.splitlines())

        app = hidden_screen.start(sams, PROGRAM, "--size", SIZE, "--agents", "1", f"{sam}/shop", "--", "bash", "--norc")
        time.sleep(2.5)
        app.kill()
        app.wait()
        app = start("--agents", "3")
        time.sleep(2.5)
        alpha, bravo, charlie = copy("alpha"), copy("bravo"), copy("charlie")
        theirs = f"{sam}/data/aide/worktrees/{os.listdir(f'{sam}/data/aide/worktrees')[0]}/alpha"

        def guard(where, tool, env=env, **given):
            return aide(where, "--guard", where, env=env, given=json.dumps({"tool_name": tool, "tool_input": given}))

        expect("nothing can be changed without a claim", guard(alpha, "Edit")[0] == 2 and guard(alpha, "Bash", command="touch x")[0] == 2)
        expect("reading works without one", guard(alpha, "Read")[0] == 0 and guard(alpha, "Bash", command="git log | head -3")[0] == 0)
        expect("the agent is told how", "claim a row" in aide(alpha, "--brief", alpha)[1])
        code, said = aide(alpha, "--claim", "Tee")
        expect("a title that does not exist claims nothing", code == 1 and "no row" in said)
        code, said = aide(alpha, "--claim", "tea")
        expect(f"Alpha claims: {said}", code == 0)
        with open(f"{alpha}/DOCS/ROADMAP.md") as f:
            text = f.read()
        expect("its first commit marks the row", "| Tea | 🚧 | check/alpha | hot |" in text
               and subprocess.run(["git", "-C", alpha, "log", "-1", "--format=%s"], capture_output=True, text=True).stdout == "Claim: Tea\n"
               and git("-C", alpha, "status", "--porcelain") == "")
        expect("now it can work", guard(alpha, "Edit")[0] == 0)
        code, said = aide(bravo, "--claim", "Tea")
        expect(f"Bravo cannot have it: {said}", code == 1 and "check / Alpha" in said)
        expect("and sees it is taken", '"Tea" (check / Alpha)' in aide(bravo, "--brief", bravo)[1])
        expect("the server has the claim", on_server() == ["Tea"])
        everything = subprocess.run(["git", "-C", server_repo, "log", "--all", "--glob=refs/aide", "--format=%an %ae %cn %ce %s"],
                                    capture_output=True, text=True).stdout
        expect("but nothing else that was not pushed", "Secret" not in everything and "check@localhost Claim" not in everything)
        code, said = aide(theirs, "--claim", "Tea", env=sams)
        expect(f"Sam cannot have it: {said}", code == 1 and "check / Alpha" in said)
        code, said = aide(theirs, "--claim", "Cake", env=sams)
        expect(f"nor what the roadmap says Kim has: {said}", code == 1 and "Kim" in said)
        code, said = aide(theirs, "--claim", "Coffee", env=sams)
        expect(f"Sam gets another: {said}", code == 0 and on_server() == ["Coffee", "Tea"])

        # All at once: exactly one may win.
        racers = [subprocess.Popen([binary, "--claim", "Milk"], cwd=w, env=e, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
                  for w, e in ((bravo, env), (theirs, sams), (charlie, env))]
        for racer in racers:
            racer.wait()
        won = [racer.returncode for racer in racers].count(0)
        expect(f"of three at once one gets it ({won})", won == 1 and on_server() == ["Coffee", "Milk", "Tea"])
        time.sleep(2)
        folder = os.listdir(f"{home}/data/aide/worktrees")[0]
        with open(f"{alpha}/tea.txt", "w") as f:
            f.write("tea\n")
        with open(f"{home}/run/aide/{folder}-alpha.usage", "w") as f:
            json.dump({"transcript_path": f"{home}/alpha.jsonl"}, f)
        with open(f"{home}/alpha.jsonl", "w") as f:
            now = time.strftime("%Y-%m-%dT%H:%M:%S.500Z", time.gmtime())
            for kind, content in (("user", "Sell tea"), ("assistant", [{"type": "tool_use", "id": "a", "name": "Bash", "input": {"command": "cargo test"}}]),
                                  ("user", [{"type": "tool_result", "tool_use_id": "a", "content": "test result: ok. 3 passed"}])):
                f.write(json.dumps({"type": kind, "timestamp": now, "message": {"content": content}, "toolUseResult": {}}) + "\n")
        with open(f"{home}/run/aide/{folder}-alpha.status", "w") as f:
            f.write("finished\n")
        time.sleep(3.5)
        shot("claims")  # Blue dots, who has what in the panel, and "Tests passed" beside Accept.

        # Offline, a claim still holds here, and is shared later.
        os.rename(server_repo, server_repo + ".away")
        code, said = aide(alpha, "--claim", "--new", "Honey")
        expect(f"without the server: {said}", code == 0 and "cannot see it yet" in said)
        os.rename(server_repo + ".away", server_repo)
        key("Alt_L+Up")
        write("accept alpha")
        time.sleep(0.3)
        key("Return")
        time.sleep(4)
        expect("Alpha's work is accepted", os.path.exists(f"{repo}/tea.txt"))
        expect("the late claim is shared, and Tea stays taken until it is pushed", "Tea" in on_server() and "Honey" in on_server())
        expect("Alpha needs a new claim for more", guard(alpha, "Edit")[0] == 2)
        code, said = aide(theirs, "--claim", "Tea", env=sams)
        expect("so Sam still cannot have it", code == 1)
        git("push", "-q")
        app.terminate()
        app.wait()
        app = start()
        time.sleep(4)
        left = on_server()
        expect(f"after the push it is given back {left}", "Tea" not in left and "Honey" not in left and "Coffee" in left)
        aide(theirs, "--claim", "--release", env=sams)
        expect("an agent can give back its own", "Coffee" not in on_server())
        # Agent 1 merges Bravo's finished work and is accepted. Bravo itself never is, and nothing is pushed.
        with open(f"{repo}/DOCS/ROADMAP.md", "a") as f:
            f.write('| Cups | 🔲 | — | |\n| Plates | 🔲 | — | After: "Cups" |\n')
        git("commit", "-q", "-am", "More rows")
        for where in (alpha, bravo, charlie):
            aide(where, "--claim", "--release")
            git("-C", where, "reset", "-q", "--hard", git("rev-parse", "HEAD").strip())
        aide(bravo, "--claim", "Cups")
        with open(f"{bravo}/DOCS/ROADMAP.md") as f:
            text = f.read()
        with open(f"{bravo}/DOCS/ROADMAP.md", "w") as f:
            f.write(text.replace("| Cups | 🚧", "| Cups | ✅"))
        with open(f"{home}/run/aide/{folder}-bravo.status", "w") as f:
            f.write("waiting\n")
        git("-C", bravo, "commit", "-q", "-am", "Cups are done")
        git("-C", alpha, "merge", "-q", "check/bravo")
        code, said = aide(charlie, "--claim", "Plates")
        expect(f"a row waits for the one before it: {said}", code == 1 and "is not ready yet" in said)
        time.sleep(3)
        key("Alt_L+Up")
        write("accept alpha")
        time.sleep(0.3)
        key("Return")
        time.sleep(2)
        code, said = aide(charlie, "--claim", "Plates")
        expect(f"once it came in through Alpha, the next one is free: {said}", code == 0 and "✅" in git("show", "HEAD:DOCS/ROADMAP.md"))
        expect("and Bravo no longer holds it", guard(bravo, "Edit")[0] == 2)
        # As an AIDE before this left it: the claim is open, though the work is in.
        key_of = [l.split() for l in git("for-each-ref", "--format=%(refname) %(contents:subject)", "refs/aide/claims").splitlines()]
        for ref in (w[0] for w in key_of if w[-1] == "Cups"):
            git("update-ref", "-d", ref.replace("claims", "accepted"))
        aide(charlie, "--claim", "--release")
        git("-C", charlie, "reset", "-q", "--hard", git("rev-parse", "HEAD").strip())
        code, said = aide(charlie, "--claim", "Plates")
        expect(f"a claim that was stuck already comes loose: {said}", code == 0)
        # Delta builds on what Charlie says is ready, before either is accepted.
        aide(charlie, "--claim", "--release")
        rows = "| Walls | 🔲 | — | |\n| Roof | 🔲 | — | After: \"Walls\" |\n| Doors | 🔲 | — | |\n| " + "A very long row about the walls of the base " * 4 + "| 🔲 | — | |\n"
        with open(f"{repo}/DOCS/ROADMAP.md", "a") as f:
            f.write(rows)
        git("commit", "-q", "-am", "House")
        for where in (alpha, bravo, charlie):
            git("-C", where, "reset", "-q", "--hard", git("rev-parse", "HEAD").strip())

        def crew(agent, *words):
            return aide(copy(agent), "--crew", *words, env=dict(env, SHPOOL_SESSION_NAME=f"{folder}-{agent}"))

        def finish(agent, row, status="✅"):
            with open(f"{copy(agent)}/DOCS/ROADMAP.md") as f:
                text = f.read()
            with open(f"{copy(agent)}/DOCS/ROADMAP.md", "w") as f:
                f.write(text.replace(f"| {row} | 🚧", f"| {row} | {status}"))

        code, said = aide(bravo, "--claim", "A very long row about the walls of the base " * 4)
        expect(f"a row with a very long title can be claimed: {said[:60]}", code == 0 and guard(bravo, "Edit")[0] == 0)
        aide(bravo, "--claim", "--release")
        git("-C", bravo, "reset", "-q", "--hard", git("rev-parse", "HEAD").strip())
        aide(charlie, "--claim", "Walls")
        with open(f"{charlie}/walls.txt", "w") as f:
            f.write("walls\n")
        code, said = crew("charlie", "ready")
        expect(f"nothing is ready that is not committed: {said}", code == 1 and "Commit" in said)
        finish("charlie", "Walls")
        git("-C", charlie, "add", "-A")
        git("-C", charlie, "commit", "-q", "-m", "Walls stand")
        code, said = aide(bravo, "--claim", "Roof")
        expect(f"Bravo cannot build on it yet: {said}", code == 1 and "not ready yet" in said)
        expect("then it is ready", crew("charlie", "ready")[0] == 0)
        code, said = aide(bravo, "--claim", "Roof")
        expect(f"and Bravo builds on it: {said}", code == 0 and os.path.exists(f"{bravo}/walls.txt") and not os.path.exists(f"{repo}/walls.txt"))
        with open(f"{bravo}/roof.txt", "w") as f:
            f.write("roof\n")
        finish("bravo", "Roof")
        git("-C", bravo, "add", "-A")
        git("-C", bravo, "commit", "-q", "-m", "Roof is on")

        def accept(agent):
            return aide(copy(agent), "--accept", "it", env=dict(env, SHPOOL_SESSION_NAME=f"{folder}-{agent}"))

        code, said = accept("bravo")
        expect(f"the walls come first: {said}", code == 1 and "accepted first" in said and not os.path.exists(f"{repo}/roof.txt"))
        # Charlie has begun something else meanwhile, which stays its own.
        aide(charlie, "--claim", "Doors")
        code, said = accept("charlie")
        expect(f"Charlie keeps what is not finished: {said}", code == 0 and 'still have "Doors"' in said and guard(charlie, "Edit")[0] == 0)
        code, said = accept("bravo")
        expect(f"then the roof: {said}", code == 0 and os.path.exists(f"{repo}/roof.txt"))
        code, said = guard(bravo, "Edit")
        expect(f"Bravo needs a claim again, and is told of others: {said[-60:]}", code == 2 and '"Doors" (check / Charlie)' in said)
        with open(f"{home}/run/aide/{folder}-charlie.status", "w") as f:
            f.write("finished\n")
        aide(bravo, "--claim", "Nothing like it")
        aide(bravo, "--claim", "Roof")
        expect("also while it rests", guard(charlie, "Edit")[0] == 0)
        said = aide(bravo, "--brief", bravo)[1]
        expect("once", "Doors" not in said)
        finish("charlie", "Doors")
        git("-C", charlie, "commit", "-q", "-am", "Doors are in")
        accept("charlie")
        expect("once they are finished too, Charlie has nothing left", guard(charlie, "Edit")[0] == 2)
        # Work that only began stays claimed.
        aide(alpha, "--claim", "--new", "Spoons")
        aide(bravo, "--claim", "Nothing like it")
        expect("a claim that was just made stays", guard(alpha, "Edit")[0] == 0)
        os.makedirs(f"{home}/config/aide", exist_ok=True)
        with open(f"{home}/config/aide/settings.toml", "w") as f:
            f.write('claims = "off"\n')
        expect("switched off, nothing is asked", guard(alpha, "Edit")[0] == 0 and aide(alpha, "--brief", alpha)[1] == "")
    elif WHAT == "files":
        # A stand-in for the user's editor.
        with open(f"{home}/bin/kate", "w") as f:
            f.write(f"#!/bin/sh\necho \"$*\" >> {home}/opened.txt\n")
        os.chmod(f"{home}/bin/kate", 0o755)
        with open(f"{home}/bin/xdg-open", "w") as f:
            f.write(f"#!/bin/sh\necho \"desktop $*\" >> {home}/opened.txt\n")
        os.chmod(f"{home}/bin/xdg-open", 0o755)
        with open(f"{home}/config/aide/settings.toml", "w") as f:
            f.write(f'claims = "off"\neditor = "kate"\n[setup]\n"{repo}" = "echo $AIDE_PORT > port.txt; cat .env"\n')

        def opened():
            time.sleep(0.8)
            if not os.path.exists(f"{home}/opened.txt"):
                return ""
            with open(f"{home}/opened.txt") as f:
                return f.read().strip().split("\n")[-1]

        os.makedirs(f"{repo}/src")
        os.makedirs(f"{repo}/DOCS")
        for name in ("src/cart.rs", "src/menu.rs", "DOCS/ROADMAP.md"):
            with open(f"{repo}/{name}", "w") as f:
                f.write("one\ntwo\n")
        with open(f"{repo}/.gitignore", "w") as f:
            f.write(".env\nport.txt\nbig/\n")
        git("add", "-A")
        git("commit", "-q", "-m", "Files")
        with open(f"{repo}/.env", "w") as f:
            f.write("KEY=1\n")
        os.mkdir(f"{repo}/big")
        with open(f"{repo}/big/cache", "w") as f:
            f.write("x")
        tray.catch_notes()
        app = start("--agents", "3")
        time.sleep(3)
        alpha, bravo, charlie = copy("alpha"), copy("bravo"), copy("charlie")
        expect("a new copy has the .env file and not the rest", os.path.exists(f"{alpha}/.env") and not os.path.exists(f"{alpha}/big"))
        ports = []
        for a in (alpha, bravo, charlie):
            with open(f"{a}/port.txt") as f:
                ports.append(int(f.read()))
        expect(f"the setup command ran in each, with ports of its own {ports}", len(set(ports)) == 3 and all(10000 <= p < 32768 for p in ports))
        shot("setup")

        folder = os.listdir(f"{home}/data/aide/worktrees")[0]
        binary = os.path.abspath(PROGRAM)

        def ask(agent, *args, given=""):
            here = dict(env, SHPOOL_SESSION_NAME=f"{folder}-{agent}")
            done = subprocess.run([binary, *args], cwd=copy(agent), env=here, input=given, capture_output=True, text=True)
            return done.returncode, (done.stdout + done.stderr).strip()

        def edit(agent, file):
            return ask(agent, "--using", copy(agent), given=json.dumps({"tool_name": "Edit", "tool_input": {"file_path": f"{copy(agent)}/{file}"}}))

        def state(agent, word):
            with open(f"{home}/run/aide/{folder}-{agent}.status", "w") as f:
                f.write(word + "\n")

        def change(agent, file):
            with open(f"{copy(agent)}/{file}", "a") as f:
                f.write(agent + "\n")

        state("alpha", "working")
        state("bravo", "working")
        time.sleep(0.7)
        expect("Alpha may change a file", edit("alpha", "src/cart.rs")[0] == 0)
        change("alpha", "src/cart.rs")
        code, said = edit("bravo", "src/cart.rs")
        expect(f"Bravo may not change the same one: {said}", code == 2 and "Alpha is working on src/cart.rs" in said)
        expect("not on the second try either", edit("bravo", "src/cart.rs")[0] == 2)
        expect("another file is fine, and so are documents", edit("bravo", "src/menu.rs")[0] == 0
               and edit("alpha", "DOCS/ROADMAP.md")[0] == 0 and edit("bravo", "DOCS/ROADMAP.md")[0] == 0)
        said = ask("charlie", "--brief", charlie)[1]
        expect(f"Charlie hears about both: {said}", "- Alpha: working. Changing src/cart.rs" in said and "- Bravo: working. Changing src/menu.rs" in said)
        said = ask("alpha", "--hello", alpha)[1]
        expect("Alpha is told its ports", str(ports[0]) in said and "You are Alpha" in said)
        edit("alpha", "src/cart.rs")

        # Finished, but not accepted yet: once to think about it, then it goes through.
        state("alpha", "finished")
        time.sleep(1.5)
        code, said = edit("bravo", "src/cart.rs")
        expect(f"once Alpha is done, Bravo is told: {said}", code == 2 and "not accepted yet" in said)
        expect("and may go on if it tries again", edit("bravo", "src/cart.rs")[0] == 0)
        change("bravo", "src/cart.rs")
        time.sleep(1.5)
        shot("overlap")  # A bar joins Alpha and Bravo on the timeline, with the file's name at both.
        key("Alt_L+Down")
        key("Alt_L+Down")
        time.sleep(1.2)
        shot("overlap-full")
        key("Alt_L+Down")
        time.sleep(0.6)

        key("Alt_L+1")
        time.sleep(0.4)
        key("Alt_L+e")
        now = opened()
        expect(f"Alt+E opens Alpha's active file: {now.replace(home, '')}", now.endswith("alpha/src/cart.rs"))
        key("Alt_L+Shift_L+e")
        now = opened()
        expect(f"Alt+Shift+E opens its folder: {now.replace(home, '')}", now == f"desktop {alpha}")
        for line, end in (("open menu.rs:2", "-l 2 " + f"{alpha}/src/menu.rs"), ("open src/cart.rs from bravo", f"{bravo}/src/cart.rs")):
            key("Alt_L+Up")
            write(line)
            time.sleep(0.3)
            key("Return")
            now = opened()
            expect(f'"{line}": {now.replace(home, "")}', now == end)
        key("Alt_L+1")
        # What a turn leaves behind is committed.
        def log(agent):
            return subprocess.run(["git", "-C", copy(agent), "log", "-1", "--format=%s|%an"], capture_output=True, text=True).stdout.strip()

        def loose(agent):
            return subprocess.run(["git", "-C", copy(agent), "status", "--porcelain"], capture_output=True, text=True).stdout.strip()

        change("charlie", "src/menu.rs")
        change("charlie", "new.txt")
        done = ask("charlie", "--save", charlie)
        expect(f"after a turn the rest is committed: {log('charlie')}", done == (0, "") and log("charlie").startswith("Charlie: menu.rs, new.txt|") and log("charlie").endswith(":Charlie") and loose("charlie") == "")
        last = subprocess.run(["git", "-C", charlie, "rev-parse", "HEAD"], capture_output=True, text=True).stdout
        ask("charlie", "--save", charlie)
        expect("and nothing when there is nothing", subprocess.run(["git", "-C", charlie, "rev-parse", "HEAD"], capture_output=True, text=True).stdout == last)
        # Both of the others take that in, which is not the same file changed twice.
        for agent in ("alpha", "bravo"):
            state(agent, "finished")
            name = env | {"GIT_AUTHOR_NAME": f"check:{agent.title()}"}
            subprocess.run(["git", "-C", copy(agent), "merge", "-q", "--no-ff", "-m", "Merge Charlie", "check/charlie"], env=name, check=True, capture_output=True)
        state("charlie", "finished")

        def used(agent):
            if not os.path.exists(f"{home}/run/aide/{folder}-{agent}.files"):
                return []
            with open(f"{home}/run/aide/{folder}-{agent}.files") as f:
                return sorted(f.read().split("\n")[:-1])

        for _ in range(40):
            time.sleep(0.25)
            lists = [used(a) for a in ("alpha", "bravo", "charlie")]
            if lists[2] == ["new.txt", "src/menu.rs"]:
                break
        time.sleep(1.5)
        lists = [used(a) for a in ("alpha", "bravo", "charlie")]
        expect(f"merged work still counts as Charlie's alone: {lists}", lists[2] == ["new.txt", "src/menu.rs"] and not {"new.txt", "src/menu.rs"} & {*lists[0], *lists[1]} and "src/cart.rs" in lists[0])
        shot("overlap-merged")  # The only bar is the one for cart.rs.
        for agent in ("alpha", "bravo"):
            subprocess.run(["git", "-C", copy(agent), "reset", "-q", "--keep", "HEAD~1"], check=True)
        change("charlie", "new.txt")
        halfway = subprocess.run(["git", "-C", charlie, "rev-parse", "--git-path", "MERGE_HEAD"], capture_output=True, text=True).stdout.strip()
        halfway = os.path.join(charlie, halfway)
        with open(halfway, "w") as f:
            f.write(last)
        ask("charlie", "--save", charlie)
        os.remove(halfway)
        expect("an unfinished merge is left alone", loose("charlie") == "M new.txt")
        subprocess.run(["git", "-C", charlie, "reset", "-q", "--hard", "HEAD~1"], check=True)

        write("clear; echo src/menu.rs:2\n")
        time.sleep(0.8)
        shot("path")
        hold("Control_L", 1)
        move(60, 124)
        time.sleep(0.15)
        button(1, 1)
        button(1, 0)
        hold("Control_L", 0)
        now = opened()
        expect(f"Ctrl+click on a path opens it at its line: {now.replace(home, '')}", now == f"-l 2 {alpha}/src/menu.rs")
        done = ask("bravo", "--show", "src/menu.rs:1")
        now = opened()
        expect("an agent can open a file for the user", done[0] == 0 and now == f"-l 1 {bravo}/src/menu.rs")

        # Typed for the agents as it is.
        write("clear\n")
        key("Alt_L+Up")
        write("run alpha and bravo")
        time.sleep(0.3)
        shot("run")
        key("Return")
        time.sleep(1)
        expect("run is not asked of Claude", asked("line") == [])
        shot("ran")

        # Someone looking at AIDE is not told.
        state("bravo", "waiting")
        time.sleep(1.2)
        expect(f"no messages while AIDE is in front {tray.notes}", tray.notes == [])
        hidden_screen.focus_away()
        time.sleep(0.5)
        state("bravo", "working")
        time.sleep(1)
        state("bravo", "waiting")
        time.sleep(1.2)
        expect(f"Bravo needs you: {tray.notes}", [n[:2] for n in tray.notes] == [("Bravo needs you", "shop")])
        state("bravo", "working")
        time.sleep(1)
        expect("the message goes when it is answered", tray.closed == [1])
        state("bravo", "finished")
        time.sleep(1.2)
        expect(f"and when it is done: {tray.notes[1:]}", [n[0] for n in tray.notes[1:]] == ["Bravo has finished"])
        tray.click_note(2)
        time.sleep(1)
        shot("clicked")  # Bravo has the keys.

        # Renamed while it runs: messages, the title of its work and the agent itself follow.
        aide = lambda what: subprocess.run([os.path.abspath(PROGRAM), what, copy("bravo")], cwd=copy("bravo"), env=dict(env, SHPOOL_SESSION_NAME=f"{folder}-bravo"),
                                           input='{"hook_event_name": "PreToolUse"}', capture_output=True, text=True).stdout
        aide("--hello")
        with open(f"{home}/config/aide/settings.toml", "a") as f:
            f.write('[names]\nbravo = "Kim"\n')
        time.sleep(1.5)
        said = aide("--news")
        expect(f"the agent hears its new name: {said[:200]}", "calls you Kim now, not Bravo" in said and "calls you" not in aide("--news"))
        hidden_screen.focus_away()
        time.sleep(0.5)
        state("bravo", "working")
        time.sleep(1)
        state("bravo", "waiting")
        time.sleep(1.2)
        expect(f"messages have the new name: {tray.notes[-1]}", tray.notes[-1][0] == "Kim needs you")
        shot("renamed")
        state("bravo", "finished")
        time.sleep(1.2)
        expect(f"also when it is done: {tray.notes[-1]}", tray.notes[-1][0] == "Kim has finished")

        # What others see of an agent has its name too: the branch, and who made the commits.
        def as_bravo(*words, **more):
            return subprocess.run([os.path.abspath(PROGRAM), *words], cwd=copy("bravo"), env=dict(env, SHPOOL_SESSION_NAME=f"{folder}-bravo", **more),
                                  input='{"hook_event_name": "PreToolUse"}', capture_output=True, text=True)

        expect("the branch keeps its name while the agent works", "check/bravo" in git("branch") and "check/kim" not in git("branch"))
        as_bravo("--save", copy("bravo"))
        expect(f"and has the new one after its turn {git('branch').split()}", "check/kim" in git("branch") and "check/bravo" not in git("branch"))
        said = as_bravo("--news", copy("bravo")).stdout
        expect(f"which the agent hears once: {said[:220]}", "branch is called check/kim now" in said and "check/kim" not in as_bravo("--news", copy("bravo")).stdout)
        script = f"{home}/claude-env"
        greeting = as_bravo("--hello", copy("bravo"), CLAUDE_ENV_FILE=script).stdout
        signed = subprocess.run(["sh", "-c", f". {script}; echo $GIT_AUTHOR_NAME"], env=dict(env, GIT_AUTHOR_NAME="check:Bravo"), capture_output=True, text=True).stdout.strip()
        expect(f"its own commits are signed with it: {signed}", signed.endswith(":Kim"))
        expect("it knows to ask, and how to merge after a yes", "You are Kim" in greeting and "check/kim" in greeting and "/accept" in greeting)

        # A set of names, with one of them changed.
        with open(f"{home}/config/aide/settings.toml") as f:
            before = f.read()
        with open(f"{home}/config/aide/settings.toml", "w") as f:
            f.write('team = "roles"\n' + before.replace('bravo = "Kim"', 'delta = "Title"'))
        time.sleep(1.5)
        hidden_screen.focus_away()
        time.sleep(0.5)
        for who in ("bravo", "delta"):
            state(who, "working")
            time.sleep(1)
            state(who, "waiting")
            time.sleep(1.2)
        expect(f"messages have the names of a set: {tray.notes[-2:]}", [n[0] for n in tray.notes[-2:]] == ["Tester needs you", "Title needs you"])
        for who in ("bravo", "delta"):
            state(who, "finished")
        with open(f"{home}/config/aide/settings.toml", "w") as f:
            f.write(before)
        time.sleep(1.5)

        # The list follows Git, and ends with the work.
        hidden_screen.windows()
        time.sleep(0.4)
        state("alpha", "finished")
        key("Alt_L+Up")
        write("accept alpha")
        time.sleep(0.3)
        key("Return")
        time.sleep(4)
        with_alpha = os.path.exists(f"{home}/run/aide/{folder}-alpha.files")
        with open(f"{repo}/src/cart.rs") as f:
            expect("accepted work is no longer in use", "alpha" in f.read() and not with_alpha)
        with open(f"{repo}/.gitignore", "a") as f:
            f.write("more\n")
        git("commit", "-q", "-am", "By hand")
        code, said = edit("charlie", ".gitignore")
        expect(f"a copy from before is told to catch up: {said}", code == 2 and "git merge main" in said)

        # After a yes the agent puts its work into the project itself.
        subprocess.run(["git", "-C", copy("bravo"), "reset", "-q", "--hard", "main"], check=True)
        with open(f"{copy('bravo')}/kim.txt", "w") as f:
            f.write("tea\n")
        done = as_bravo("--accept", "Sell", "tea")
        expect(f"a yes puts the work into the project: {done.stdout.strip()}{done.stderr.strip()}",
               done.returncode == 0 and os.path.exists(f"{repo}/kim.txt") and "Accept Kim: Sell tea" in git("log", "--format=%s"))
        expect("and a second one has nothing to do", "nothing new" in as_bravo("--accept").stdout)
        with open(f"{repo}/kim.txt", "w") as f:
            f.write("coffee\n")
        git("commit", "-qam", "Coffee")
        with open(f"{copy('bravo')}/kim.txt", "w") as f:
            f.write("milk\n")
        clash = as_bravo("--accept", "Milk")
        expect(f"a conflict changes nothing, and the agent is told what to do: {clash.stderr.strip()[:90]}",
               clash.returncode == 1 and "solve it" in clash.stderr and open(f"{repo}/kim.txt").read() == "coffee\n" and git("status", "--porcelain") == "")
        with open(f"{copy('bravo')}/kim.txt", "w") as f:
            f.write("tea\n")
    elif WHAT == "review":
        os.makedirs(f"{repo}/src")
        old = [f"let line_{n} = {n};" for n in range(1, 61)]
        with open(f"{repo}/src/cart.rs", "w") as f:
            f.write("\n".join(old) + "\n")
        with open(f"{repo}/old.txt", "w") as f:
            f.write("gone\n")
        git("add", "-A")
        git("commit", "-q", "-m", "Files")
        app = start("--agents", "2")
        time.sleep(2)
        alpha = copy("alpha")
        new = old[:]
        new[2] = "let price = total * 1.2;"
        new[40:41] = ["// A long line: " + "tax and shipping are worked out here, " * 5, "let last = 1;"]
        with open(f"{alpha}/src/cart.rs", "w") as f:
            f.write("\n".join(new) + "\n")
        os.remove(f"{alpha}/old.txt")
        with open(f"{alpha}/menu.rs", "w") as f:
            f.write("fn menu() {\n\tprice();\n}\n")
        folder = os.listdir(f"{home}/data/aide/worktrees")[0]

        def state(word):
            with open(f"{home}/run/aide/{folder}-alpha.status", "w") as f:
                f.write(word + "\n")

        state("finished")
        time.sleep(1.5)
        write("cat > got.txt\n")
        key("Alt_L+Up")
        write("changes alpha")
        time.sleep(0.3)
        key("Return")
        time.sleep(1)
        shot("review")
        write("and tests")  # On the first change, in menu.rs.
        key("Return")
        key("Tab")  # Past the file that is gone, to its line.
        key("Tab")
        for _ in range(1):
            key("Down")
        write("use a const")
        key("Down")  # Kept too.
        time.sleep(0.4)
        shot("review-comments")
        for _ in range(3):
            key("Next")
        time.sleep(0.4)
        shot("review-end")
        # The agent goes on, and the page follows.
        with open(f"{alpha}/src/cart.rs", "w") as f:
            f.write("\n".join(["// Prices"] + new) + "\n")
        state("working")
        time.sleep(1)
        state("finished")
        time.sleep(1.5)
        key("Prior")
        key("Prior")
        key("Prior")
        time.sleep(0.4)
        shot("review-newer")
        key("Escape")
        time.sleep(0.5)
        shot("review-closed")  # The terminal again, and the button to send them.
        key("Alt_L+Up")
        write("changes alpha")
        time.sleep(0.3)
        key("Return")
        time.sleep(1)
        key("Control_L+Return")
        time.sleep(1)
        key("Control_L+d")
        time.sleep(0.5)
        shot("review-sent")
        with open(f"{alpha}/got.txt") as f:
            got = f.read()
        print("     " + got.strip().replace("\n", "\n     "))
        expect("the comments arrive together", got.startswith("Comments on your changes:\n") and "- menu.rs:1 (fn menu() {): and tests\n" in got
               and "- src/cart.rs:4 (let price = total * 1.2;): use a const" in got)

        # A very long one.
        key("Alt_L+1")
        with open(f"{alpha}/src/cart.rs", "w") as f:
            f.write("".join(f"let changed_{n} = {n} + tax(shipping, country, total);\n" for n in range(20000)))
        key("Alt_L+Up")
        write("changes alpha")
        time.sleep(0.3)
        key("Return")
        time.sleep(1.5)

        def cpu():
            with open(f"/proc/{app.pid}/stat") as f:
                fields = f.read().rsplit(")", 1)[1].split()
            return (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")

        move(300, 400)
        rounds = []
        for _ in range(3):
            before = cpu()
            for i in range(30):
                button(5, 1)
                button(5, 0)
            rounds.append((cpu() - before) * 1000 / 30)
        shot("review-long")
        expect(f"scrolling 20000 changed lines is smooth: {min(rounds):.1f} ms of work for each step of the wheel", min(rounds) < 8)
        before = cpu()
        for _ in range(60):
            key("Down")
        each = (cpu() - before) * 1000 / 60
        expect(f"so is going down line by line: {each:.1f} ms", each < 8)
        before = cpu()
        time.sleep(3)
        expect("and it costs nothing at rest", cpu() - before < 0.05)
    elif WHAT == "github":
        # A folder stands in for GitHub, and a script for its program gh. What it says is in one file.
        server_repo = f"{home}/github/sam/shop.git"
        with open(f"{home}/config/aide/settings.toml", "w") as f:
            f.write('claims = "off"\n')
        with open(f"{repo}/a.txt", "w") as f:
            f.write("one\n")
        git("add", "-A")
        git("commit", "-q", "-m", "Files")
        subprocess.run(["git", "clone", "-q", "--bare", repo, server_repo], check=True)
        with open(env["GIT_CONFIG_GLOBAL"], "a") as f:
            f.write(f'[url "{home}/github/"]\n\tinsteadOf = https://github.com/\n')
        os.environ["GIT_CONFIG_GLOBAL"] = env["GIT_CONFIG_GLOBAL"]
        git("remote", "add", "origin", "https://github.com/sam/shop.git")
        git("fetch", "-q")
        git("branch", "-q", "--set-upstream-to=origin/main")
        first = git("rev-parse", "HEAD").strip()
        with open(f"{home}/bin/gh", "w") as f:
            f.write(f"""#!{sys.executable}
import json, sys
args = sys.argv[1:]
with open("{home}/gh.jsonl", "a") as f:
    f.write(json.dumps(args) + chr(10))
with open("{home}/gh.json") as f:
    said = json.load(f)
if args[:2] == ["pr", "create"]:
    print("https://github.com/sam/shop/pull/12")
elif args[:2] == ["pr", "list"]:
    print(json.dumps(said["pulls"] if "--head" in args else []))
elif args[:2] == ["run", "list"]:
    print(json.dumps(said["runs"]))
""")
        os.chmod(f"{home}/bin/gh", 0o755)
        said = {"pulls": [], "runs": [{"databaseId": 5, "headSha": first, "name": "Test", "status": "completed", "conclusion": "failure"}]}

        def github(**more):
            said.update(more)
            with open(f"{home}/gh.json.new", "w") as f:
                json.dump(said, f)
            os.rename(f"{home}/gh.json.new", f"{home}/gh.json")

        def gh(*start):
            if not os.path.exists(f"{home}/gh.jsonl"):
                return []
            with open(f"{home}/gh.jsonl") as f:
                return [a for a in map(json.loads, f) if a[:len(start)] == list(start)]

        def say(line, wait=2.0):
            key("Alt_L+Up")
            write(line)
            time.sleep(0.3)
            key("Return")
            time.sleep(wait)

        def on_server(ref):
            done = subprocess.run(["git", "-C", server_repo, "rev-parse", "--verify", "--quiet", ref], capture_output=True, text=True)
            return done.stdout.strip()

        github()
        app = start("--agents", "2")
        time.sleep(2.5)
        shot("github-failed")  # A red dot on "Files".
        alpha = copy("alpha")
        folder = os.listdir(f"{home}/data/aide/worktrees")[0]
        with open(f"{alpha}/b.txt", "w") as f:
            f.write("two\n")
        with open(f"{home}/run/aide/{folder}-alpha.status", "w") as f:
            f.write("finished\n")
        time.sleep(1.5)
        git("commit", "-q", "--allow-empty", "-m", "Not pushed")
        say("pull request alpha")
        shot("github-refused")
        expect("no pull request while the user's own branch is not pushed", gh("pr", "create") == [] and on_server("check/work-of-alpha") == "")
        git("reset", "-q", "--hard", "HEAD~1")
        time.sleep(1)

        head = lambda: subprocess.run(["git", "-C", alpha, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
        test = {"name": "unit", "status": "IN_PROGRESS", "conclusion": "", "detailsUrl": "https://github.com/sam/shop/actions/runs/7/job/99"}
        pull = {"number": 12, "url": "https://github.com/sam/shop/pull/12", "state": "OPEN", "headRefOid": "", "statusCheckRollup": [test]}
        github(pulls=[pull])
        say("pull request alpha", 3)
        made = gh("pr", "create")
        expect(f"the work is on GitHub, on a branch of its own", on_server("check/work-of-alpha") == head() != first and on_server("check/alpha") == "")
        expect(f"with a pull request {made}", len(made) == 1 and made[0][made[0].index("--base") + 1] == "main" and made[0][-1] == "sam/shop")
        shot("github-running")
        test.update(status="COMPLETED", conclusion="FAILURE")
        github()

        def look():
            """Has GitHub asked now: adding to a pull request does."""
            say("pull request alpha", 2.5)

        look()
        expect("a second time adds to the same one", len(gh("pr", "create")) == 1)
        shot("github-red")
        key("Alt_L+1")
        write("cat > got.txt\n")
        say("fix checks", 1)
        key("Alt_L+1")
        key("Control_L+d")
        time.sleep(0.4)
        with open(f"{alpha}/got.txt") as f:
            got = f.read()
        os.remove(f"{alpha}/got.txt")
        expect(f"the failure goes to Alpha: {got.strip()!r}", "your pull request #12" in got and "unit: gh run view -R sam/shop --job 99 --log-failed" in got)

        # Squashed on GitHub, so its commit is another one.
        test.update(conclusion="SUCCESS")
        side = f"{home}/side"
        subprocess.run(["git", "clone", "-q", server_repo, side], check=True)
        for args in (["merge", "-q", "--squash", "origin/check/work-of-alpha"], ["-c", "user.name=Sam", "-c", "user.email=sam@localhost", "commit", "-q", "-m", "Two (#12)"], ["push", "-q"]):
            subprocess.run(["git", "-C", side, *args], check=True, capture_output=True)
        github()
        look()
        pull.update(state="MERGED", headRefOid=head())
        github()
        look()
        expect("a merged one is not opened again", len(gh("pr", "create")) == 1)
        shot("github-merged")
        say("accept alpha", 3)
        shot("github-accepted")
        expect("Accept brings in what GitHub merged", git("log", "-1", "--format=%s").strip() == "Two (#12)" and os.path.exists(f"{repo}/b.txt"))
        clean = subprocess.run(["git", "-C", alpha, "status", "--porcelain"], capture_output=True, text=True).stdout == ""
        shot("github-accepted")
        expect("and Alpha starts again from there", head() == git("rev-parse", "HEAD").strip() and clean)
        asked_for = len(gh())
        time.sleep(3)
        expect("nothing is asked of GitHub meanwhile", len(gh()) - asked_for <= 1)
    elif WHAT == "spaces":
        os.makedirs(f"{repo}/DOCS")
        with open(f"{repo}/DOCS/ROADMAP.md", "w") as f:
            f.write("| Item | Status |\n|---|---|\n| Tea | 🔲 |\n")
        git("add", "-A")
        git("commit", "-q", "-m", "Docs")
        bakery = f"{home}/bakery"
        subprocess.run(["git", "clone", "-q", repo, bakery], check=True)
        os.makedirs(f"{home}/state/aide")
        with open(f"{home}/state/aide/projects", "w") as f:
            f.write(f"0 {bakery}\n")

        def sessions():
            out = subprocess.run(["pgrep", "-af", f"shpool .*{home}/run/aide/.* attach"], capture_output=True, text=True).stdout
            return sorted("-".join(line.split()[-1].split("-")[2:]) for line in out.splitlines())

        def threads():
            return len(os.listdir(f"/proc/{app.pid}/task"))

        app = start("--agents", "2")
        time.sleep(2.5)
        shot("spaces-blue")
        before, calm = sessions(), threads()
        key("Alt_L+Right")
        time.sleep(0.8)
        shot("spaces-start")  # Asks for a project: the bakery, and the shop, which is running.
        expect("looking at the second workspace starts nothing", sessions() == before)
        key("Alt_L+Left")
        time.sleep(1.2)
        shot("spaces-back")  # As before, and no lights for the workspaces.
        expect(f"going back leaves nothing behind ({calm} threads, now {threads()})", threads() <= calm)
        write("echo blue > blue.txt\n")
        time.sleep(0.4)
        expect("the first one takes the keys again", os.path.exists(copy("alpha") + "/blue.txt"))

        key("Alt_L+Right")
        time.sleep(0.4)
        write("bak")
        key("Return")
        time.sleep(2)
        write("echo violet > violet.txt\n")
        time.sleep(0.5)
        shot("spaces-violet")  # One agent in the bakery, in violet.
        folders = os.listdir(f"{home}/data/aide/worktrees")
        baked = [f for f in folders if f.startswith("bakery")]
        expect("another project opens there with one agent", baked and os.path.exists(f"{home}/data/aide/worktrees/{baked[0]}/alpha/violet.txt"))
        write("sleep 1")
        key("semicolon")
        write(" echo late > late.txt\n")
        key("Alt_L+Left")
        time.sleep(0.3)
        write("echo again > again.txt\n")
        time.sleep(1.6)
        with open(f"{home}/run/aide/{baked[0]}-alpha.status", "w") as f:
            f.write("waiting\n")
        time.sleep(1)
        shot("spaces-both")  # Two lights, and the violet one is yellow: it needs you.
        shop = [f for f in folders if f.startswith("shop")][0]
        expect("it goes on while the first one is on show", os.path.exists(f"{home}/data/aide/worktrees/{baked[0]}/alpha/late.txt"))
        expect("and the first one has the keys", os.path.exists(f"{home}/data/aide/worktrees/{shop}/alpha/again.txt"))
        key("Alt_L+Right")
        time.sleep(0.8)
        shot("spaces-return")
        write("exit\n")
        time.sleep(0.8)
        key("Alt_L+Left")
        time.sleep(0.8)
        expect("without an agent it is not kept", len(sessions()) == 2)

        # The same project in both: four other agents.
        key("Alt_L+Right")
        time.sleep(0.4)
        write("shop")
        key("Return")
        time.sleep(1)
        shot("spaces-twice")
        expect("it asks before it opens a project twice", len(sessions()) == 2)
        key("Alt_L+3")
        time.sleep(0.8)
        expect("also when an agent is chosen", len(sessions()) == 2)
        key("Return")
        time.sleep(2)
        write("echo second > second.txt\n")
        time.sleep(0.5)
        shot("spaces-same")
        there = os.listdir(f"{home}/data/aide/worktrees/{shop}")
        with open(f"{home}/data/aide/worktrees/{shop}/charlie-2/note.txt", "w") as f:
            f.write("note\n")
        second = f"{home}/data/aide/worktrees/{shop}/charlie-2"
        hook = lambda what: subprocess.run([os.path.abspath(PROGRAM), what, second], cwd=second, env=dict(env, SHPOOL_SESSION_NAME=f"{shop}-charlie-2"), capture_output=True, text=True).stdout
        expect("its agents know their other names", hook("--hello").startswith("You are Mars,"))
        hook("--save")
        log = lambda at: subprocess.run(["git", "-C", at, "log", "-1", "--format=%an"], capture_output=True, text=True).stdout.strip()
        expect(f"and commit in their own copy, as {log(second)}", log(second).endswith(":Mars") and not os.path.exists(f"{second[:-2]}/note.txt"))
        expect(f"the same project gets other copies {sorted(there)}", "charlie-2" in there and os.path.exists(f"{home}/data/aide/worktrees/{shop}/charlie-2/second.txt"))
        time.sleep(2)
        key("Alt_L+Up")
        write("accept mars")
        key("Return")
        time.sleep(2)
        expect("and their work is accepted into it", os.path.exists(f"{repo}/second.txt") and "Accept Mars" in git("log", "-3", "--format=%s") and "charlie-2" in git("log", "-3", "--format=%(trailers:key=Aide-Agent)"))
        key("Control_L+grave")
        time.sleep(0.4)
        shot("spaces-keys")
        key("Control_L+grave")
        # Names for this workspace only.
        with open(f"{home}/config/aide/settings.toml", "a") as f:
            f.write('\n[violet]\nteam = "roles"\n[violet.names]\nalpha = "Boss"\n')
        time.sleep(1.2)
        shot("spaces-names")  # Boss, Tester, Reviewer, Writer.
        expect("names from the settings", hook("--hello").startswith("You are Reviewer,"))
        # How much a busy agent out of sight costs.
        key("Alt_L+3")
        write("while echo busy")
        key("semicolon")
        write(" do sleep .02")
        key("semicolon")
        write(" done\n")
        key("Alt_L+Left")
        time.sleep(1)

        def used():
            with open(f"/proc/{app.pid}/stat") as f:
                parts = f.read().rsplit(")", 1)[1].split()
            return (int(parts[11]) + int(parts[12])) / os.sysconf("SC_CLK_TCK")
        at = used()
        time.sleep(5)
        print(f"     {(used() - at) / 5 * 100:.1f}% of one core with a busy agent out of sight")
        key("Alt_L+Right")
        time.sleep(0.5)
        key("Control_L+c")
    elif WHAT == "commands":
        def say(agent, word):
            session = f"{os.listdir(f'{home}/data/aide/worktrees')[0]}-{agent}"
            with open(f"{home}/run/aide/{session}.status", "w") as f:
                f.write(word + "\n")

        def has(agent, name):
            return os.path.exists(f"{copy(agent)}/{name}")

        os.makedirs(f"{home}/config/aide", exist_ok=True)
        # The command "commit" sends "Commit your changes.", which the shell in place of Claude Code can run too.
        with open(f"{home}/bin/Commit", "w") as f:
            f.write("#!/bin/sh\necho noted >> noted.txt\n")
        os.chmod(f"{home}/bin/Commit", 0o755)
        # A text box like Claude Code's: it shows the last four lines of what is in it, and Enter sends that.
        with open(f"{home}/bin/box", "w") as f:
            f.write(f"#!{sys.executable}" + """
import os, sys, textwrap, tty
tty.setraw(0)
text, pasting, tail = "", False, b""
os.write(1, b"\\x1b[?2004h")
while True:
    lines = textwrap.wrap(text, 40)[-4:]
    os.write(1, ("\\x1b[2J\\x1b[H> " + "\\r\\n  ".join(lines)).encode())
    new = os.read(0, 65536)
    if new == b"\\r":
        with open("box.txt", "a") as f:
            f.write(text + "\\n")
        text = ""
    elif new == b"\\x03":
        os.write(1, b"\\x1b[?2004l")
        os.system("stty sane")
        break
    else:
        text += new.decode().replace("\\x1b[200~", "").replace("\\x1b[201~", "")
""")
        os.chmod(f"{home}/bin/box", 0o755)
        app = start()
        time.sleep(3)
        key("Alt_L+4")
        write("box\n")
        time.sleep(0.8)
        key("Alt_L+Up")
        long = " ".join(f"word{n} of a message" for n in range(40))
        write(f"delta: {long}\n")
        time.sleep(1.5)
        shot("commands-long")
        sent = ""
        if has("delta", "box.txt"):
            with open(copy("delta") + "/box.txt") as f:
                sent = f.read().strip()
        expect(f"a long message is sent, though its beginning is out of sight ({len(sent)} letters)", sent == long)
        write("delta: short one\n")
        time.sleep(1)
        with open(copy("delta") + "/box.txt") as f:
            expect("and a short one", f.read().endswith("\nshort one\n"))
        key("Alt_L+4")
        key("Control_L+c")
        time.sleep(0.3)
        write("rm box.txt\n")
        key("Alt_L+1")
        time.sleep(0.3)
        key("Alt_L+Up")
        write("commit\n")
        time.sleep(1)
        expect("a command sends its text to the agent in use", has("alpha", "noted.txt") and not has("bravo", "noted.txt"))
        write("commit on the orange one\n")
        time.sleep(1)
        expect("a color means the agent that has it", has("charlie", "noted.txt") and not has("bravo", "noted.txt"))
        with open(f"{home}/config/aide/settings.toml", "a") as f:
            f.write('\n[colors]\nbravo = "#ff9020"\ncharlie = "#5cbaf4"\n[names]\ndelta = "Dora"\n')
        time.sleep(1)
        write("commit on the orange one\n")
        time.sleep(1)
        expect("and changes when the settings do", has("bravo", "noted.txt"))
        write("commit dora")
        time.sleep(0.3)
        shot("commands-known")  # Commit your changes.: Dora
        key("Return")
        time.sleep(1)
        expect("so do names", has("delta", "noted.txt"))
        write("effort high on bravo\n")
        write("model opus\n")
        time.sleep(1.2)
        shot("commands-effort")  # Bravo got /effort high, and Alpha /model opus.
        expect("Claude is not asked about commands", asked("line") == [])
        options = asked("start")[-1]
        expect("it has no tools and none of the user's add-ons", "--safe-mode" in options and options[options.index("--tools") + 1] == "")

        def noted(agent):
            with open(f"{copy(agent)}/noted.txt") as f:
                return f.read().count("noted")

        means("wipe the memory of everyone", {"do": "run", "command": "clear", "to": ["all"]})
        write("wipe the memory of everyone\n")
        time.sleep(0.8)
        shot("commands-check")  # Written out as "clear all", and not done yet.
        key("Up")
        time.sleep(0.4)
        shot("commands-back")  # The user's own words, for a free agent.
        for _ in range(30):
            key("BackSpace")
        master = f"{home}/data/aide/master"
        with open(f"{master}/{os.listdir(master)[0]}/CLAUDE.md") as f:
            quickstart = f.read()
        expect("its file has the project, the agents' names and the commands",
               all(w in quickstart for w in ("Name: shop", "- Dora,", "- commit: sends", "## Now", "- Alpha: free, in use")))
        means("make a note", {"do": "run", "command": "commit", "to": ["alpha"]}, wait=3)
        write("make a note\n")
        time.sleep(0.5)
        shot("commands-waiting")  # make a note …
        write("bravo: commit\n")
        time.sleep(0.6)
        expect(f"the prompt can be used while Claude reads {noted('bravo'), noted('alpha')}", noted("bravo") == 2 and noted("alpha") == 1)
        time.sleep(2)
        expect("then its order is carried out", noted("alpha") == 2)
        means("split it", {"do": "send", "to": ["alpha"], "text": "echo 1 > first.txt"}, {"do": "send", "to": ["Dora"], "text": "echo 2 > second.txt"})
        write("split it\n")
        time.sleep(1.2)
        shot("commands-split")  # Says who got what.
        expect("one line can give two agents different work", has("alpha", "first.txt") and has("delta", "second.txt"))
        means("tidy up", {"do": "send", "to": ["alpha"], "text": "!touch shell.txt"})
        write("tidy up\n")
        time.sleep(0.8)
        shot("commands-refused")
        for _ in range(8):
            key("BackSpace")
        means("who is free", {"do": "say", "text": "Alpha and Charlie are free."})
        write("who is free\n")
        time.sleep(0.8)
        shot("commands-say")
        means("touch lost.txt", None)
        write("touch lost.txt\n")
        time.sleep(1)
        shot("commands-failed")  # The line is back, with the reason.
        agents = ("alpha", "bravo", "charlie", "delta")
        expect("without an answer nothing is sent", not any(has(a, "lost.txt") for a in agents))
        key("Tab")
        time.sleep(0.3)
        shot("commands-tab")
        key("Return")
        time.sleep(0.8)
        expect("Tab sends it to an agent without Claude", any(has(a, "lost.txt") for a in agents))
        before = len(asked("start"))
        for n in range(9):
            means(f"line {n}", {"do": "say", "text": f"Read {n}"})
            write(f"line {n}\n")
            time.sleep(0.35)
        time.sleep(0.5)
        expect("it starts afresh after some lines", len(asked("start")) == before + 2)
        means("show me the charts", {"do": "show", "page": "graphs"})
        write("show me the charts\n")
        time.sleep(1)
        shot("commands-graphs")  # The graphs.
        key("Alt_L+Up")
        with open(copy("bravo") + "/more.txt", "w") as f:
            f.write("more\n")
        say("bravo", "finished")
        time.sleep(1.2)
        shot("commands-suggest")  # run all tests on Bravo
        key("Tab")
        time.sleep(0.3)
        shot("commands-taken")
        key("Return")
        time.sleep(1.2)
        shot("commands-next")  # changes Bravo
        expect("Claude is asked for a line once, when somebody finished", len(asked("next")) == 1)
        means("(next)", {"do": "suggest", "text": "Bravo: touch idea.txt"})
        say("bravo", "working")
        time.sleep(1)
        say("bravo", "finished")
        time.sleep(1.8)
        shot("commands-idea")  # Bravo: touch idea.txt
        key("Tab")
        key("Return")
        time.sleep(1.2)
        expect("its line is taken like the others", has("bravo", "idea.txt") and len(asked("next")) == 2)
        means("(next)", {"do": "suggest", "text": "discard bravo"})
        say("bravo", "working")
        time.sleep(1)
        say("bravo", "finished")
        time.sleep(1.8)
        shot("commands-no-idea")  # Not discard bravo.
        app.kill()
        app.wait()
        app = None
        time.sleep(0.5)
        left = subprocess.run(["pgrep", "-f", f"{home}/bin/claude"], capture_output=True, text=True).stdout
        expect("it ends with the app", left == "")
    elif WHAT == "crew":
        def session(agent):
            return f"{os.listdir(f'{home}/data/aide/worktrees')[0]}-{agent}"

        def say(word, *agents):
            for agent in agents:
                with open(f"{home}/run/aide/{session(agent)}.status", "w") as f:
                    f.write(word + "\n")
            time.sleep(1)

        def crew(*words, agent="alpha", wait=True):
            # What the script in an agent's own session does.
            p = subprocess.Popen([os.path.abspath(PROGRAM), "--crew", *words], env=dict(env, SHPOOL_SESSION_NAME=session(agent)),
                                 stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
            return p.communicate(timeout=10)[0].strip() if wait else p

        def ends(p, seconds=5):
            try:
                return p.communicate(timeout=seconds)[0].strip()
            except subprocess.TimeoutExpired:
                return ""

        def got(agent, name):
            try:
                with open(f"{copy(agent)}/{name}") as f:
                    return f.read().strip()
            except OSError:
                return ""

        def hook(agent, flag, **given):
            done = subprocess.run([os.path.abspath(PROGRAM), flag, copy(agent)], cwd=copy(agent), env=dict(env, SHPOOL_SESSION_NAME=session(agent)),
                                  input=json.dumps(given), capture_output=True, text=True)
            return done.returncode, (done.stdout + done.stderr).strip()

        def measure(agent):
            return hook(agent, "--guard", tool_name="Bash", tool_input={"command": "node bench.js"})[0] == 0

        def news(agent, **more):
            said = hook(agent, "--news", hook_event_name="PreToolUse", tool_name="Read", **more)[1]
            return json.loads(said)["hookSpecificOutput"]["additionalContext"] if said else ""

        def crew_in(agent, *words):
            done = subprocess.run([os.path.abspath(PROGRAM), "--crew", *words], cwd=copy(agent), env=dict(env, SHPOOL_SESSION_NAME=session(agent)),
                                  capture_output=True, text=True)
            return (done.stdout + done.stderr).strip()

        # The agents are shells here, where the first word of a message is a program.
        for word in ("From", "plan"):
            with open(f"{home}/bin/{word}", "w") as f:
                f.write(f'#!/bin/sh\necho "$@" >> {word}.txt\n')
            os.chmod(f"{home}/bin/{word}", 0o755)
        app = start()
        time.sleep(3)
        said = crew("send", "bravo", "Too early")
        expect(f"nothing goes to an agent that is not ready: {said}", "not ready" in said)
        say("ready", "alpha", "bravo", "charlie", "delta")
        said = crew()
        expect("agent 1 sees the others, and how to work with them",
               all(w in said for w in ("You are Alpha", "- Bravo: free", "- Delta: free", " wait`", "ROADMAP")) and "- Alpha:" not in said)
        said = crew("send", "bravo", "Look", "around")
        time.sleep(1)
        expect(f"it gives one of them work: {said}", got("bravo", "From.txt") == "Alpha: Look around")
        shot("crew-sent")  # Alpha to Bravo: Look around
        said = crew("send", "Bravo", "Again")
        expect(f"not twice at once: {said}", "still working" in said)
        said = crew("send", "alpha", "Me")
        expect(f"nor to itself: {said}", "No such agent" in said)
        for words in (("accept", "bravo"), ("send", "charlie", "/clear"), ("send", "charlie", "!touch x"), ("send", "charlie")):
            said = crew(*words)
            expect(f"{words} is refused: {said[:60]}", "has it" not in said and got("charlie", "From.txt") == "")
        said = crew("send", "charlie", "Hello", agent="bravo")
        expect(f"the others cannot lead: {said}", "Only Alpha" in said)
        waits = crew("wait", wait=False)
        say("working", "bravo")
        time.sleep(1)
        running = waits.poll() is None
        say("finished", "bravo")
        said = ends(waits)
        expect(f"it hears when that is done: {said}", running and said.startswith("Bravo is done"))
        said = crew("read", "bravo")
        expect(f"and can ask for the answer: {said}", "not said anything" in said)
        say("waiting", "charlie")
        said = crew("send", "charlie", "Hello")
        expect(f"nothing is typed into a question: {said}", "waiting for an answer" in said)
        say("ready", "charlie")
        key("Alt_L+4")
        write("echo mine")
        time.sleep(0.4)
        said = crew("send", "delta", "Hello")
        expect(f"nor into what the user types: {said}", "typing" in said)
        write(" > mine.txt\n")
        time.sleep(0.5)
        said = crew("send", "delta", "Hello")
        time.sleep(1)
        expect(f"but after that: {said}", got("delta", "mine.txt") == "mine" and got("delta", "From.txt") == "Alpha: Hello")
        key("Alt_L+Up")
        write("plan the tea party")
        time.sleep(0.4)
        shot("crew-plan")  # leads Alpha
        key("Return")
        time.sleep(1)
        expect("a line to plan something goes to agent 1, and Claude is not asked", got("alpha", "plan.txt") == "the tea party" and asked("line") == [])
        means("work it out together", {"do": "lead", "text": "plan it together"})
        write("work it out together\n")
        time.sleep(1.2)
        expect("so does what Claude takes for that", got("alpha", "plan.txt").endswith("it together"))
        with open(f"{copy('bravo')}/tea.txt", "w") as f:
            f.write("tea\n")
        waits = crew("wait", wait=False)
        time.sleep(1.5)
        write("accept bravo\n")
        said = ends(waits, 8)
        expect(f"it hears that work was accepted: {said}", "accepted Bravo's work" in said)
        # Work that agent 1 gives out goes under its own claim.
        os.makedirs(f"{repo}/DOCS")
        with open(f"{repo}/DOCS/ROADMAP.md", "w") as f:
            f.write("| Item | Status | Owner |\n|---|---|---|\n| Speed | 🔲 | — |\n| Tea | 🔲 | — |\n")
        git("add", "-A")
        git("commit", "-q", "-m", "Roadmap")
        for agent in ("alpha", "bravo", "charlie"):
            subprocess.run(["git", "-C", copy(agent), "merge", "-q", "main"], env=env, check=True, capture_output=True)
        say("ready", "alpha", "bravo", "charlie")
        time.sleep(1)
        said = crew_in("alpha", "send", "bravo", "Measure it")
        expect(f"without a claim agent 1 gives out nothing: {said[:70]}", "First claim" in said and not measure("bravo"))
        hook("alpha", "--news")
        subprocess.run([os.path.abspath(PROGRAM), "--claim", "Speed"], cwd=copy("alpha"), env=env, check=True, capture_output=True)
        expect("its claim alone frees nobody else", not measure("charlie"))
        said = crew_in("alpha", "send", "bravo", "Measure it")
        expect(f"with one it does: {said}", said == "Bravo has it.")
        said = hook("bravo", "--brief", prompt="From Alpha: Measure it")[1]
        expect(f"and Bravo may run programs for it: {said[:70]}", 'part of "Speed"' in said and measure("bravo") and not measure("charlie"))
        say("working", "bravo", "alpha")
        time.sleep(1)
        shot("crew-ahead")  # What Bravo does next ends in: Report to Alpha
        # What the others do, before and after each step.
        say("working", "bravo")
        news("alpha")
        expect("nothing new, nothing said", news("alpha") == "")
        hook("bravo", "--using", tool_name="Edit", tool_input={"file_path": f"{copy('bravo')}/bench.js"})
        expect("its helpers are not told", news("alpha", agent_id="x") == "")
        said = news("alpha")
        expect(f"an agent hears what changed: {said.splitlines()[-1:]}", 'Bravo: working on "Speed". Changing From.txt, bench.js' in said and "Last commit" not in said)
        expect("once", news("alpha") == "")
        began = time.time()
        for _ in range(10):
            news("alpha")
        each = (time.time() - began) * 100
        expect(f"asking takes little ({each:.0f} ms)", each < 150)
        hook("bravo", "--brief", prompt="<task-notification>The bench is done</task-notification>")
        hook("bravo", "--brief", prompt="Go on")
        expect("other messages do not end the job", measure("bravo"))
        # A shell command changes what Alpha changes too. Nothing was asked before.
        hook("alpha", "--using", tool_name="Edit", tool_input={"file_path": f"{copy('alpha')}/walls.js"})
        for agent in ("alpha", "bravo"):
            with open(f"{copy(agent)}/walls.js", "w") as f:
                f.write(agent)
        news("alpha"), news("bravo")
        done = {"hook_event_name": "PostToolUse", "tool_name": "Bash", "tool_input": {"command": "python build.py"}}
        began = time.time()
        said = hook("bravo", "--news", **done)[1]
        took = (time.time() - began) * 1000
        expect(f"Bravo hears that Alpha has that file too ({took:.0f} ms): {said[-170:]}", "You and Alpha have both changed: walls.js" in said and took < 400)
        said = news("alpha")
        expect("and so does Alpha", "You and Bravo have both changed: walls.js" in said)
        expect("once each", "both changed" not in news("alpha") + hook("bravo", "--news", **done)[1])
        # It stops, but is not done.
        said = crew_in("bravo", "waits", "delta", "the", "base")
        say("finished", "bravo")
        expect(f"Bravo waits for Delta: {said}", "waits for Delta: the base" in news("alpha") and "- Bravo: waits for Delta: the base" in crew())
        shot("crew-waits")
        expect("and for nobody it does not know", "No such agent" in crew_in("bravo", "waits", "zulu"))
        say("working", "bravo")
        hook("bravo", "--brief", prompt="Delta is done")
        say("finished", "bravo")
        expect("until it goes on", "has not said whether it is done" in news("alpha"))
        said = crew("end", "bravo")
        expect(f"agent 1 takes the job back: {said}", "Taken back" in said and not measure("bravo"))
        crew_in("alpha", "send", "bravo", "Measure again")
        time.sleep(1)
        expect("and gives out the next", measure("bravo"))
        subprocess.run(["git", "-C", copy("bravo"), "add", "-A"], check=True)
        subprocess.run(["git", "-C", copy("bravo"), "commit", "-q", "-m", "Measured"], env=env, check=True)
        said = crew_in("bravo", "ready")
        expect(f"which ends when Bravo says that it is ready: {said}", "ready" in said and not measure("bravo"))
        time.sleep(1)
        expect("Alpha hears that", "Bravo: ready" in news("alpha"))
        waits = crew("wait", wait=False)
        app.terminate()
        app.wait()
        time.sleep(1.5)
        expect("it keeps waiting while AIDE is closed", waits.poll() is None)
        app = start()
        said = ends(waits, 8)
        expect(f"and is told when it is back: {said}", "was closed for a while" in said)
    elif WHAT == "widgets":
        def click(x, y):
            move(x, y)
            time.sleep(0.1)
            button(1, 1)
            button(1, 0)
            time.sleep(0.4)

        def remembered():
            with open(f"{home}/state/aide/view") as f:
                return f.read().split()

        def put(name, text):
            os.makedirs(os.path.dirname(f"{repo}/{name}"), exist_ok=True)
            with open(f"{repo}/{name}", "w") as f:
                f.write(text)

        roadmap = "| Item | Status |\n|---|---|\n| Prices | 🚧 |\n| A long row about the basket that wraps | 🚧 built, to check |\n"
        put("DOCS/ROADMAP.md", roadmap + "| Search | 🔲 |\n| Login | ✅ |\n")
        put("DOCS/CHANGELOG.md", "# Log\n\n## 2026-12-28 — The basket\n\n## 2026-12-20 — First page\n")
        put("DOCS/MODULE_MAP.md", "## `src/` — the shop\n\n## `tests/`\n")
        for n, name in enumerate(("src/basket.rs", "src/price.rs", "tests/basket.py", "web/index.html", "web/a.css")):
            put(name, "line\n" * (40 + 37 * n))
            git("add", "-A")
            git("commit", "-q", "-m", f"Add {name}", "--date", f"2026-12-{20 + n}T1{n}:00:00")
        app = start()
        time.sleep(3)
        shot("widgets-roadmap")  # The roadmap on the right, all four agents beside it.
        key("Alt_L+g")
        time.sleep(0.6)
        key("Alt_L+g")
        write("echo again > again.txt\n")
        time.sleep(0.4)
        expect("Alt+G opens the graphs and closes them", os.path.exists(copy("alpha") + "/again.txt"))
        key("Alt_L+g")
        time.sleep(1.2)
        shot("widgets-graphs")  # Nine graphs where the agents were.
        key("1")
        time.sleep(0.5)
        shot("widgets-list")  # The list over the first graph, with (default) on the first line.
        key("Down")
        key("Down")
        key("Return")
        time.sleep(0.6)
        first = remembered()
        expect("1 opens the list, and Return puts Languages there and the old one in its place",
               first[1:] == ["languages", "-", "size"] + ["-"] * 6)
        key("9")
        for _ in range(20):
            key("Down")
        time.sleep(0.4)
        shot("widgets-list-end")  # Scrolled to the end.
        for _ in range(20):
            key("Up")
        time.sleep(0.3)
        shot("widgets-list-top")
        hold("Down", 1)
        time.sleep(2.5)
        hold("Down", 0)
        time.sleep(0.4)
        shot("widgets-list-held")  # The same as at the end.
        parts = [subprocess.run([*(MAGICK or ["convert"]), f"target/check-widgets-list-{w}.png", "-crop", "1100x860+0+40", "-depth", "8", "rgb:-"],
                                capture_output=True, check=True).stdout for w in ("end", "top", "held")]
        expect("holding Down goes on to the end", parts[0] == parts[2] != parts[1])
        key("Escape")
        time.sleep(0.3)
        expect("Escape closes only the list", remembered() == first)
        with open(f"{home}/config/aide/graphs.toml") as f:
            graphs = f.read()
        own = "\n[[graph]]\nname = 'own'\ntitle = 'My own'\nform = 'bars'\ncolor = 'yellow'\nrun = \"echo 'tea 5'; echo 7 milk\"\nnote = 'mine'\n"
        with open(f"{home}/config/aide/graphs.toml", "w") as f:
            f.write(graphs.replace('default = ["size"', 'default = ["own"') + own)
        time.sleep(1.6)
        key("0")
        time.sleep(0.6)
        shot("widgets-own")  # A graph of the user's own, in place 1.
        time.sleep(0.5)
        expect("0 brings the first nine back", remembered() == ["panel"])
        key("Left")
        write("x")  # Back in the agent.
        key("BackSpace")
        write("echo back > back.txt\n")
        time.sleep(0.4)
        expect("Left goes back to the agent", os.path.exists(copy("alpha") + "/back.txt"))
        put("DOCS/ROADMAP.md", roadmap + "| Brand new row | 🔲 |\n")
        key("Alt_L+Up")
        write("graphs")
        key("Return")
        time.sleep(1.2)
        shot("widgets-changed")  # Opened from the prompt, with the new row in the roadmap and its graph.
        key("Alt_L+2")
        write("echo two > two.txt\n")
        time.sleep(0.4)
        expect("Alt+2 closes the graphs", os.path.exists(copy("bravo") + "/two.txt"))
        shutil.rmtree(f"{repo}/DOCS")
        time.sleep(1.2)
        shot("widgets-no-docs")  # How to get docs, or hide this.
        key("Alt_L+Up")
        write("roadmap")
        key("Return")
        time.sleep(0.5)
        expect("the roadmap closes and stays closed", remembered() == ["-"])
        shot("widgets-closed")
    elif WHAT == "scroll":
        app = start()
        time.sleep(3)
        # Agents that just started are looked at for a minute, and that must not wake the window.
        used = rest(app)
        expect(f"nothing at rest right after the start: {used:.1f} ms a second", used < 2)
        key("Alt_L+Up")
        write("settings")
        key("Return")
        time.sleep(1)
        move(640, 500)

        def cpu():
            with open(f"/proc/{app.pid}/stat") as f:
                fields = f.read().rsplit(")", 1)[1].split()
            return (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")

        # The best of three: something else on the computer can only make it look slower.
        rounds = []
        for _ in range(3):
            before = cpu()
            for i in range(120):
                way = 5 if i // 30 % 2 == 0 else 4
                button(way, 1)
                button(way, 0)
                time.sleep(0.016)
            time.sleep(0.3)
            rounds.append((cpu() - before) * 1000 / 120)
        expect(f"scrolling the settings is smooth: {min(rounds):.1f} ms of work for each step of the wheel", min(rounds) < 5)
        # Buttons fade when the mouse comes and goes, and then nothing moves any more.
        # The three in the corner cannot be reached, so these are the agents at the top.
        time.sleep(0.5)
        before = cpu()
        for i in range(40):
            move(60 if i % 2 else 170, 18)
            time.sleep(0.03)
        each = (cpu() - before) * 1000 / 40
        print(f"     {each:.1f} ms of work each time the mouse goes to another button")
        expect("fading buttons cost little", each < 15)
        time.sleep(0.5)
        used = rest(app)
        expect(f"and nothing at rest: {used:.1f} ms a second", used < 2)

        # A full-screen timeline of 3,000 commits, dragged back and forth.
        stream = "".join(
            f"commit refs/heads/main\ncommitter check <check@localhost> {1700000000 + n * 600} +0000\n"
            f"data 12\nChange {n:05}" + ("\nfrom refs/heads/main^0\n" if n == 0 else "\n") for n in range(3000))
        subprocess.run(["git", "-C", repo, "fast-import", "--quiet"], input=stream, text=True, check=True)
        key("Escape")
        time.sleep(2.5)
        for name in ("usual", "full"):
            key("Alt_L+Down")
            time.sleep(1)
            y = 500 if name == "full" else 900
            move(700, y)
            button(1, 1)
            before = cpu()
            for i in range(120):
                x = i % 60 if i % 60 < 30 else 60 - i % 60
                move(700 + x * 15, y)
                time.sleep(0.016)
            each = (cpu() - before) * 1000 / 120
            button(1, 0)
            shot(f"scroll-{name}")
            print(f"     {each:.1f} ms of work for each step of dragging, {name} size")
            expect(f"dragging the timeline is smooth, {name} size", each < 12)
            time.sleep(1.5)
        used = rest(app)
        expect(f"and it costs nothing at rest: {used:.1f} ms a second", used < 2)
    elif WHAT == "settings":
        def click(x, y):
            move(x, y)
            time.sleep(0.1)
            button(1, 1)
            button(1, 0)
            time.sleep(0.3)

        def settings():
            with open(f"{home}/config/aide/settings.toml", "rb") as f:
                return tomllib.load(f)

        with open(f"{home}/bin/gh", "w") as f:  # Without it the page has one more line.
            f.write("#!/bin/sh\nexit 1\n")
        os.chmod(f"{home}/bin/gh", 0o755)
        os.makedirs(f"{home}/config/aide/styles")
        with open("styles/ember.toml") as f:
            ember = f.read()
        with open(f"{home}/config/aide/styles/mine.toml", "w") as f:
            f.write(ember.replace('name = "', 'name = "My '))
        app = start()
        time.sleep(2.5)
        write("echo plain")
        key("Alt_L+Up")
        write("settings")
        key("Return")
        time.sleep(0.8)
        shot("settings-open")
        expect("nothing is written before something is chosen", settings() == {"style": "aide"})
        path = f"{home}/config/aide/settings.toml"
        with open(path) as f:
            before = f.read()
        subprocess.run([*(MAGICK or ["convert"]), "-size", "800x500", "gradient:#c05030-#3050c0", f"{home}/config/aide/wall.png"], check=True)

        def drag(x, to, y):
            move(x, y)
            button(1, 1)
            for part in range(1, 6):
                move(x + (to - x) * part // 5, y)
            held = settings()
            button(1, 0)
            time.sleep(0.8)
            return held

        move(640, 500)
        button(5, 1)  # Past the last line of styles.
        button(5, 0)
        time.sleep(0.5)
        held = drag(440, 340, 481)
        ui = settings().get("ui_opacity", 1)
        expect(f"a slider for the UI elements, written when it is let go: {ui}", 0.4 < ui < 0.6 and "ui_opacity" not in held)
        drag(440, 200, 515)
        expect("one for text, which stays readable", settings().get("text_opacity") == 0.2)
        drag(247, 420, 515)
        shot("settings-faint")  # Fainter boxes and lines, and letters almost as before.
        click(796, 592)  # On Alpha in both Noto Sans and DejaVu Sans.
        click(400, 627)
        write("wall.png\n")
        time.sleep(1)
        click(309, 663)
        time.sleep(1)
        drag(440, 400, 733)
        own = settings().get("agent", {}).get("alpha", {})
        expect(f"an image, a color and an opacity for one agent: {own}", own.get("image") == "wall.png" and "color" in own and own.get("opacity", 1) < 1)
        shot("settings-ground")
        key("Escape")
        time.sleep(0.6)
        shot("settings-ground-agents")  # Behind Alpha.
        with open(path, "w") as f:
            f.write(before)
        time.sleep(1.2)
        key("Alt_L+Up")
        write("settings\n")
        time.sleep(0.6)
        move(640, 500)
        for _ in range(6):  # As high as that section, so that the rest is where it was.
            button(5, 1)
            button(5, 0)
        time.sleep(0.5)
        click(331, 453)
        click(860, 500)
        time.sleep(0.6)
        shot("settings-violet")
        expect("agents of the violet workspace have their own style", settings().get("violet") == {"team": "stars"} and "team" not in settings())
        click(271, 453)
        click(120, 563)
        write("builder")
        time.sleep(0.6)
        click(296, 563)
        time.sleep(0.6)
        expect("a name and a color for Alpha", settings().get("names") == {"alpha": "builder"} and "alpha" in settings().get("colors", {}))
        shot("settings-changed")  # An undo button in Alpha's row.
        click(120, 716)
        write("my crew")
        click(231, 716)
        time.sleep(1)
        now = settings()
        expect("saved as an agent style, which is then in use", now.get("team") == "my-crew" and not now.get("names") and not now.get("colors"))
        with open(f"{home}/config/aide/agents/my-crew.toml") as f:
            expect("with the name in it", '"builder", "Bravo"' in f.read())
        # The new card takes one more line.
        click(120, 662)
        write("other")
        time.sleep(0.6)
        changed = settings().get("names") == {"bravo": "other"}
        shot("settings-crew")
        click(531, 662)
        time.sleep(0.6)
        expect("undo goes back to what was saved", changed and not settings().get("names"))

        def scroll(clicks):
            move(640, 500)
            for _ in range(clicks):
                button(5, 1)
                button(5, 0)
            time.sleep(0.5)

        scroll(5)
        shot("settings-layout")
        # One more line of agent styles than at the start.
        click(430, 681)
        time.sleep(0.6)
        click(430, 717)
        time.sleep(0.6)
        expect("a layout for two and three agents", settings().get("layout") == {"two": "landscape", "three": "landscape"})
        scroll(7)
        shot("settings-master")
        click(276, 495)
        time.sleep(0.6)
        expect("a color for docs on the timeline", "docs" in settings().get("actions", {}))
        click(448, 657)
        time.sleep(0.6)
        expect("another model for the master prompt", settings().get("master") == "haiku")
        click(370, 691)
        time.sleep(0.6)
        expect("a switch turns something off", settings().get("suggestions") is False)
        scroll(5)
        shot("settings-keys-list")
        click(275, 729)
        key("Alt_L+2")
        time.sleep(0.4)
        shot("settings-taken")  # Builder everywhere, and Alt+2 is taken.
        expect("a key that does something else is refused", "keys" not in settings())
        click(275, 729)
        key("Alt_L+x")
        time.sleep(0.7)
        expect("a key of its own for Alpha", settings().get("keys") == {"alpha": "Alt+X"})
        scroll(40)
        # The list of fonts takes one line or two, depending on the system.
        for lower in (0, 37):
            click(335, 202 + lower)
            time.sleep(0.6)
            if settings().get("text") == 14:
                break
        click(224, 242 + lower)
        time.sleep(0.6)
        expect("a font and a text size", settings().get("font") and settings().get("text") == 14)
        shot("settings-end")
        drag(347, 420, 607)
        drag(347, 420, 573)
        now = settings()
        expect(f"sliders for scanlines and the fisheye effect: {now.get('scanlines')} {now.get('fisheye')}", all(0.2 < now.get(k, 0) < 0.6 for k in ("scanlines", "fisheye")))
        shot("settings-lens")
        # A style changes everything at once, also when its file is written by hand.
        path = f"{home}/config/aide/settings.toml"
        with open(path) as f:
            text = f.read()
        with open(path, "w") as f:
            f.write(text.replace('style = "aide"', 'style = "mine"'))
        time.sleep(1.2)
        shot("settings-mine")
        key("Escape")
        time.sleep(0.4)
        shot("settings-agents")
        with open(f"{home}/config/aide/styles/mine.toml", "w") as f:
            f.write(ember.replace("#", "nothing", 1))
        time.sleep(1)
        shot("settings-broken")  # Says which file is wrong, and where.
        with open(path) as f:
            text = f.read()
        with open(path, "w") as f:
            f.write(text.replace('alpha = "Alt+X"', 'schema = "function"\ngraphs = "Ctrl+Alt+K"'))
        time.sleep(1)
        key("Control_L+F2")
        write("echo two > two.txt\n")
        time.sleep(0.5)
        expect("another key schema works at once", os.path.exists(copy("bravo") + "/two.txt"))
        key("Control_L+grave")
        time.sleep(0.5)
        shot("settings-keys")  # The cheatsheet with the new keys.
    elif WHAT == "keys":
        os.mkdir(f"{repo}/DOCS")
        with open(f"{repo}/DOCS/ROADMAP.md", "w") as f:
            f.write("| Item | Status |\n|---|---|\n| Prices | 🚧 |\n")
        app = start("--agents", "3")
        time.sleep(3)

        def view():
            with open(f"{home}/state/aide/view") as f:
                return f.read().split()

        def differs(a, b):
            """How many pixels differ between two pictures."""
            out = subprocess.run([*MAGICK, "compare", "-metric", "AE", f"target/check-{a}.png", f"target/check-{b}.png",
                                  "null:"], capture_output=True, text=True).stderr
            return float(out.split()[0])

        shot("keys-before")
        key("Control_L+Shift_L+grave")
        time.sleep(0.4)
        shot("keys-open")  # Every key over its part. Delta is not open, so it says OPEN DELTA.
        expect("Ctrl+~ opens the keys", differs("keys-before", "keys-open") > 15000)
        resize(1000, 700)
        shot("keys-small")  # The same, smaller.
        resize(860, 700)
        key("Escape")
        time.sleep(0.4)
        shot("keys-narrow")  # Stop all is still there.
        resize(1600, 1000)
        time.sleep(0.4)
        shot("keys-after")
        expect("Escape closes them, and the window is as before", differs("keys-before", "keys-after") < 2000)
        key("Control_L+grave")
        key("Alt_L+r")
        time.sleep(0.6)
        expect("Alt+R hides the changelog", view() == ["-"])
        key("Control_L+grave")
        time.sleep(0.4)
        shot("keys-hidden")  # SHOW CHANGELOG at the right edge.
        write("echo typed > t.txt\n")  # Typing closes them and still arrives.
        time.sleep(0.5)
        expect("typing reaches the agent", os.path.exists(copy("alpha") + "/t.txt"))
        key("Alt_L+r")
        time.sleep(0.6)
        expect("Alt+R shows it again", view() == ["panel"])
        key("Alt_L+Up")
        write("keys\n")
        time.sleep(0.4)
        key("Alt_L+4")
        time.sleep(1.2)
        write("echo four > d.txt\n")
        time.sleep(0.4)
        expect("a key on show works", os.path.exists(copy("delta") + "/d.txt"))

        def open_now():
            folder = f"{home}/data/aide/open"
            with open(f"{folder}/{os.listdir(folder)[0]}") as f:
                return f.read().split()

        # The timeline: once to go there, again for full screen, again to come back.
        for n, line in enumerate(["prices", "orders", "login"]):
            git("commit", "-q", "--allow-empty", "-m", f"Add the {line} page")
        for who, n in (("alpha", 1), ("bravo", 2), ("charlie", 3)):
            key(f"Alt_L+{n}")
            time.sleep(0.3)
            write(f"git commit -q --allow-empty -m {who}-prices\n")
            write(f"git commit -q --allow-empty -m {who}-orders\n")
            time.sleep(0.4)
        key("Alt_L+1")
        time.sleep(2.5)
        key("Alt_L+Down")
        time.sleep(0.6)
        shot("keys-timeline")
        key("Alt_L+Down")
        time.sleep(0.8)
        shot("keys-timeline-full")
        expect("Alt+Down again fills the window with the timeline", differs("keys-timeline", "keys-timeline-full") > 30000)
        key("Control_L+grave")
        time.sleep(0.4)
        shot("keys-timeline-overlay")
        key("Escape")
        key("Down")
        key("Down")
        time.sleep(0.8)
        shot("keys-timeline-lane")
        key("Up")
        key("Up")
        time.sleep(0.8)
        key("Alt_L+Down")
        time.sleep(0.8)
        shot("keys-timeline-back")
        expect("and once more brings the agents back", differs("keys-timeline", "keys-timeline-back") < 2000)
        key("Alt_L+Down")
        time.sleep(0.4)
        key("Escape")
        time.sleep(0.6)
        write("echo back > after.txt\n")
        time.sleep(0.5)
        expect("Escape goes back to the agent", os.path.exists(copy("alpha") + "/after.txt"))
        key("Alt_L+4")
        time.sleep(0.4)
        write("remembered=yes\n")
        time.sleep(0.4)
        for left in (3, 2, 1, 1):
            key("Alt_L+minus")
            time.sleep(0.5)
            expect(f"Alt+Minus leaves {left}", len(open_now()) == left)
            shot(f"keys-left-{left}")  # Three: Alpha tall on the left. Two: side by side.
            if left == 3:
                key("Control_L+grave")
                time.sleep(0.5)
                shot("keys-left-overlay")  # OPEN DELTA is where nobody else's key is.
                key("Control_L+grave")
                time.sleep(0.3)
        shot("keys-one")  # Alpha alone.
        write("echo one > one.txt\n")
        time.sleep(0.5)
        expect("the keyboard goes on to an agent that is left", os.path.exists(copy("alpha") + "/one.txt"))
        app.terminate()
        app.wait()
        time.sleep(0.5)
        app = start()
        time.sleep(2)
        shot("keys-one-again")  # Still Alpha alone.
        key("Alt_L+Shift_L+equal")
        time.sleep(1)
        expect("the next start has the same, and Alt+Plus adds one", open_now() == ["alpha", "bravo"])
        status = f"{home}/run/aide/{os.listdir(f'{home}/data/aide/worktrees')[0]}-bravo.status"
        with open(status, "w") as f:
            f.write("working\n")
        time.sleep(0.8)
        key("Alt_L+minus")
        time.sleep(0.5)
        expect("one that is working stays", open_now() == ["alpha", "bravo"])
        with open(status, "w") as f:
            f.write("ready\n")
        for _ in range(3):
            key("Alt_L+equal")
            time.sleep(1)
        expect("and never more than four", len(open_now()) == 4)
        key("Alt_L+4")
        time.sleep(0.4)
        write("echo $remembered > back.txt\n".replace("$", "$"))
        time.sleep(0.6)
        with open(copy("delta") + "/back.txt") as f:
            expect("one that comes back is as it was", f.read() == "yes\n")
    elif WHAT == "frame":
        # There is no desktop here to move the window, so see what it is asked to do.
        app = start("--agents", "2")
        time.sleep(1)
        hidden_screen.listen()
        w, h = map(int, SIZE.split("x"))

        def click(x, y, times=1):
            move(x, y)
            time.sleep(0.2)
            for _ in range(times):
                button(1, 1)
                button(1, 0)
            time.sleep(0.3)

        def drag(x, y, by):
            """Which way the desktop is asked to drag the window: 8 moves it, 0 to 7 resize it."""
            move(x, y)
            time.sleep(0.2)
            button(1, 1)
            for n in range(1, 6):
                move(x + by * n // 5, y + by * n // 5)
                time.sleep(0.03)
            button(1, 0)
            time.sleep(0.3)
            return [data[2] for name, data in hidden_screen.asked() if name == "_NET_WM_MOVERESIZE" and data[2] < 9]

        shot("frame")  # Agents on the left, the window's buttons on the right.
        expect("the free part of the bar moves the window", drag(w - 400, 18, 40) == [8])
        expect("an agent's button does not", drag(60, 18, 40) == [])
        expect("a corner resizes it", drag(w - 3, h - 3, -40) == [4])
        expect("the left edge resizes it", drag(2, h // 2, 40) == [7])
        expect("a terminal does neither", drag(400, 300, 40) == [])
        click(w - 400, 18, 2)
        states = [name for name, _ in hidden_screen.asked()]
        expect(f"a double click maximizes it {states}", "_NET_WM_STATE" in states)
        click(w - 56, 18)
        states = [name for name, _ in hidden_screen.asked()]
        expect(f"so does its button {states}", "_NET_WM_STATE" in states)
        click(w - 88, 18)
        states = [name for name, _ in hidden_screen.asked()]
        expect(f"the first button minimizes it {states}", "WM_CHANGE_STATE" in states)
        click(w - 24, 18)
        time.sleep(0.7)
        expect("the x closes it", app.poll() is not None)

        # It opens as large as it was.
        def usual():
            return hidden_screen.start(env, PROGRAM, repo, "--", "bash", "--norc")

        def last():
            return open(f"{home}/state/aide/window").read().strip() if os.path.exists(f"{home}/state/aide/window") else None

        expect(f"a size that was asked for is not kept: {last()}", last() is None)
        app = usual()
        time.sleep(1.5)
        hidden_screen.resize(930, 610)
        time.sleep(1)
        expect(f"the size is written down: {last()}", last() == "930x610")
        hidden_screen.resize(1010, 640)
        click(1010 - 24, 18)  # Closed before that could be written down.
        time.sleep(0.7)
        expect(f"also right before it closes: {last()}", app.poll() is not None and last() == "1010x640")
        app = usual()
        time.sleep(1)
        expect(f"and the next start has it: {hidden_screen.size()}", hidden_screen.size() == (1010, 640))
        shot("frame-again")
        app.terminate()
        app.wait()
        with open(f"{home}/state/aide/window", "w") as f:
            f.write("930x610 maximized\n")
        app = usual()
        time.sleep(1.5)
        expect(f"it also remembers that it was maximized: {last()}", last().startswith("930x610"))
        app.terminate()
        app.wait()
        app = start("--agents", "2")
        time.sleep(1)
    elif WHAT == "glow":
        def cpu():
            with open(f"/proc/{app.pid}/stat") as f:
                parts = f.read().rsplit(")", 1)[1].split()
            return (int(parts[11]) + int(parts[12])) / os.sysconf("SC_CLK_TCK") * 1000

        def status(agent, word):
            session = f"{os.listdir(f'{home}/data/aide/worktrees')[0]}-{agent}"
            with open(f"{home}/run/aide/{session}.status", "w") as f:
                f.write(word + "\n")

        def cost(times, *keys):
            at = cpu()
            for _ in range(times):
                for k in keys:
                    key(k)
                    time.sleep(0.35)
            return (cpu() - at) / times / len(keys)

        def run(name, *options):
            global app
            app = start("--agents", "4", *options)
            time.sleep(2)
            shot(f"glow-{name}")
            print(f"     {cost(10, 'Alt_L+2', 'Alt_L+1'):.1f} ms of work for going to another agent, {name}")
            print(f"     {cost(5, 'Alt_L+Up', 'Escape'):.1f} ms for going to the prompt and back, {name}")
            time.sleep(1)
            at = cpu()
            time.sleep(3)
            used = (cpu() - at) / 30
            expect(f"nothing is drawn at rest, {name} ({used:.1f}%)", used < 0.5)

        with open(f"{home}/off.toml", "w") as f:
            f.write("glow = false\nmotion = false\n")
        run("off", "--settings", f"{home}/off.toml")
        app.terminate()
        app.wait()
        run("on")
        status("delta", "working")
        status("charlie", "waiting")
        time.sleep(1.5)
        shot("glow-waiting")  # Charlie in yellow, Delta's light shining.
        with open(copy("alpha") + "/a.txt", "w") as f:
            f.write("a")
        subprocess.run(["git", "-C", copy("alpha"), "add", "-A"], check=True)
        subprocess.run(["git", "-C", copy("alpha"), "commit", "-q", "-m", "A new dot"], env=env, check=True)
        for n in range(8):
            subprocess.run(["import", "-window", "root", f"target/check-glow-pop{n}.png"], env=env)
            time.sleep(0.05)
        key("Alt_L+Up")
        subprocess.run(["import", "-window", "root", "target/check-glow-glide.png"], env=env)
        shot("glow-prompt")
    elif WHAT == "setup":
        from hidden_screen import windows

        def click(x, y):
            move(x, y)
            time.sleep(0.2)
            button(1, 1)
            button(1, 0)
            time.sleep(0.6)

        def copies():
            place = f"{home}/data/aide/worktrees"
            return sorted(name for folder in os.listdir(place) for name in os.listdir(f"{place}/{folder}") if not name.endswith(".branch")) if os.path.exists(place) else []

        def paste(text):
            """Through a terminal, as there is no other program to copy from."""
            with open(copy("alpha") + "/p", "w") as f:
                f.write(text + "\n")
            key("Alt_L+1")
            write("clear\n")
            time.sleep(0.2)
            write("cat p\n")
            time.sleep(0.4)
            move(100, 153)
            time.sleep(0.5)
            for _ in range(3):
                button(1, 1)
                button(1, 0)
            key("Control_L+Shift_L+c")
            key("Alt_L+Up")
            key("Control_L+a")
            key("BackSpace")
            key("Control_L+v")
            time.sleep(0.8)

        app = start("--agents", "2")
        time.sleep(1.5)
        shot("setup-started")
        expect(f"a folder on the command line opens at once {copies()}", copies() == ["alpha", "bravo"])

        # A folder in the master prompt.
        bakery = f"{home}/bakery"
        subprocess.run(["git", "clone", "-q", repo, bakery], check=True)
        paste(repo)
        shot("setup-same")  # It is open here already.
        os.mkdir(f"{home}/plain")
        paste(f"{home}/plain")
        shot("setup-plain")  # Without Git. Set project to plain? [Y/n]
        paste(bakery)
        shot("setup-asks")  # Set project to bakery? [Y/n]
        write("n")
        time.sleep(0.5)
        shot("setup-no")  # Only the folder is left.
        expect("no leaves the project", len(os.listdir(f"{home}/data/aide/worktrees")) == 1)
        paste(bakery)
        write("y")
        time.sleep(2)
        shot("setup-yes")
        both = os.listdir(f"{home}/data/aide/worktrees")
        baked = [f for f in both if f.startswith("bakery")]
        expect("yes sets it", len(both) == 2 and baked)
        write("echo here > here.txt\n")
        time.sleep(0.4)
        expect("and its agent has the keys", baked and os.path.exists(f"{home}/data/aide/worktrees/{baked[0]}/alpha/here.txt"))
        out = subprocess.run(["pgrep", "-af", f"shpool .*{home}/run/aide/.* attach"], capture_output=True, text=True).stdout
        expect("nothing is attached to the ones before", "shop-" not in out)
        app.terminate()
        app.wait()

        # From a menu there is no project.
        app = hidden_screen.start(env, "sh", "-c", f"cd {home} && exec {shlex.quote(os.path.abspath(PROGRAM))} --size {SIZE} -- bash --norc")
        time.sleep(1)
        shot("setup-menu")  # The two projects, and no setup.
        write("shop")
        key("Return")
        time.sleep(2)
        shot("setup-from-menu")
        expect("it opens the project that was picked", app.poll() is None and "shop-" in subprocess.run(
            ["pgrep", "-af", f"shpool .*{home}/run/aide/.* attach"], capture_output=True, text=True).stdout)
    elif WHAT == "first":
        from hidden_screen import windows

        # Somebody new, from the menu: in the home folder, without any project, on a small screen.
        def click(x, y):
            move(x, y)
            time.sleep(0.2)
            button(1, 1)
            button(1, 0)
            time.sleep(0.6)

        def agents():
            return subprocess.run(["pgrep", "-af", f"shpool .*{home}/run/aide/.* attach"], capture_output=True, text=True).stdout

        # The hidden screen says it has another size than it has, until it is told.
        kept = hidden_screen.X.XOpenDisplay(SCREEN.encode())  # It forgets when nobody is connected.
        mode = ("laptop", "0", "1366", "0", "0", "1366", "768", "0", "0", "768")
        for what in (("--newmode", *mode), ("--addmode", "screen", "laptop"), ("--output", "screen", "--mode", "laptop")):
            subprocess.run(["xrandr", *what], env=env, check=True)
        env["PATH"] += f":{os.path.expanduser('~/.cargo/bin')}"  # For shpool, which packages bring along.
        shutil.rmtree(repo)
        mine = f"{home}/my project"
        os.mkdir(mine)
        env |= {"HOME": home, "PORTAL_FOLDER": mine.replace(" ", "%20")}
        env["DBUS_SESSION_BUS_ADDRESS"] = f"unix:path={home}/bus"
        bus = subprocess.Popen(["dbus-daemon", "--session", "--nofork", f"--address={env['DBUS_SESSION_BUS_ADDRESS']}"])
        time.sleep(0.4)
        dialogs = subprocess.Popen(["../tools/portal.py", "sleep", "40"], env=env)
        program = shlex.quote(os.path.abspath(PROGRAM))

        def begin(rest="-- bash --norc"):
            return hidden_screen.start(env, "sh", "-c", f"cd {home} && exec {program} {rest}")

        app = begin()
        time.sleep(1.5)
        windows()
        shot("first")
        click(*OPEN)
        shot("first-no-project")  # Choose a project folder first.
        expect("nothing runs without a project", not agents())
        click(*BROWSE)
        time.sleep(2)
        shot("first-browsed")
        expect("a folder chosen in the desktop's dialog opens", len(agents().splitlines()) == 4)
        app.terminate()
        app.wait()

        # Typed into the master prompt instead.
        shutil.rmtree(f"{home}/config/aide")
        os.remove(f"{home}/data/aide/projects") if os.path.exists(f"{home}/data/aide/projects") else None
        other = f"{home}/bakery"
        os.mkdir(other)
        app = begin()
        time.sleep(0.5)
        windows()
        click(400, 55)
        write(f"{home}/nowhere\n")
        time.sleep(0.5)
        shot("first-nowhere")  # There is no folder ...
        for _ in range(len(f"{home}/nowhere")):
            key("BackSpace")
        write(f"{other}\n")
        time.sleep(2)
        shot("first-typed")
        expect("a folder typed into the master prompt opens it", "bakery" in agents())
        dialogs.terminate()
        bus.terminate()
    elif WHAT == "images":
        place = f"{repo}/DOCS/reference"
        colors = ("teal", "orchid", "orange", "slateblue", "olive", "firebrick", "gold", "seagreen", "navy", "sienna", "plum", "gray")

        def picture(path, n, size):
            os.makedirs(os.path.dirname(path), exist_ok=True)
            subprocess.run([*(MAGICK or ["convert"]), "-size", size, f"gradient:{colors[n % 12]}-{colors[(n + 5) % 12]}", path], check=True)

        for n in range(30):
            picture(f"{place}/ui/screen {n + 1:02}.png", n, ("800x500", "400x700", "640x640")[n % 3])
        for n, name in enumerate(("castle", "swamp", "robot")):
            picture(f"{place}/concept art/{name}.jpg", n + 3, "900x600")
        picture(f"{place}/logo.png", 7, "300x300")
        new = f"{home}/new header.png"
        picture(new, 2, "1200x300")
        env |= {"PORTAL_FILES": new, "DBUS_SESSION_BUS_ADDRESS": f"unix:path={home}/bus"}
        bus = subprocess.Popen(["dbus-daemon", "--session", "--nofork", f"--address={env['DBUS_SESSION_BUS_ADDRESS']}"])
        time.sleep(0.4)
        dialogs = subprocess.Popen(["../tools/portal.py", "sleep", "60"], env=env)

        def click(x, y):
            move(x, y)
            time.sleep(0.2)
            button(1, 1)
            button(1, 0)
            time.sleep(0.6)

        app = start("--agents", "3")
        time.sleep(2)
        # An agent that saves images in its own copy: they show as well.
        picture(f"{copy('bravo')}/DOCS/reference/maps/cave.png", 4, "800x500")
        key("Alt_L+i")
        time.sleep(1.5)
        shot("images-copy")
        shutil.rmtree(f"{copy('bravo')}/DOCS")
        time.sleep(1.5)
        shot("images")  # Two categories and the logo.
        key("Right")
        key("Return")
        time.sleep(2.5)
        shot("images-category")  # 30 images.
        key("Down")
        key("Return")
        time.sleep(0.8)
        shot("images-full")
        key("Return")
        time.sleep(0.5)
        key("Right")
        write("echo got > sent.txt")
        shot("images-send")  # To Bravo.
        key("Return")
        time.sleep(1.5)
        got = [a for a in ("alpha", "bravo", "charlie") if os.path.exists(f"{copy(a)}/sent.txt")]
        expect(f"the fourth Enter sends it to the agent that was picked: {got}", got == ["bravo"])
        shot("images-sent")
        key("Escape")
        key("Delete")
        time.sleep(0.3)
        shot("images-delete")
        count = lambda: len(os.listdir(f"{place}/ui"))
        expect("Delete asks first", count() == 30)
        key("Return")
        time.sleep(0.8)
        expect("and then deletes one", count() == 29)
        click(*ADD)
        time.sleep(1)
        shot("images-added")
        expect("an added image goes into the open category", os.path.exists(f"{place}/ui/new header.png"))
        write("header")
        key("Tab")
        write("top")
        key("Tab")
        write("Menu,  dark blue, menu")
        shot("images-edit")
        key("Return")
        time.sleep(1)
        shot("images-moved")  # In the new category "top".
        expect("and gets its name and category", os.path.exists(f"{place}/top/header.png") and not os.path.exists(f"{place}/ui/new header.png"))
        key("Escape")
        picture(f"{place}/top/from outside.png", 4, "300x200")
        time.sleep(1.5)
        shot("images-outside")
        hook = lambda what: subprocess.run([os.path.abspath(PROGRAM), what, copy("alpha")], cwd=copy("alpha"), input='{"hook_event_name": "PreToolUse"}', capture_output=True, text=True,
                                           env=dict(env, SHPOOL_SESSION_NAME=os.path.basename(os.path.dirname(copy("alpha"))) + "-alpha")).stdout
        said = hook("--hello")
        expect("agents are told of them", place in said and "top/header.png" in said)
        picture(f"{place}/top/late.png", 5, "300x200")
        said = hook("--news")
        expect(f"and of new ones: {said[-160:]!r}", "top/late.png" in said and "header" not in said and "late" not in hook("--news"))
        # Agents find them by their tags, and tag them.
        alpha = dict(env, SHPOOL_SESSION_NAME=os.path.basename(os.path.dirname(copy("alpha"))) + "-alpha")
        def images(*words):
            done = subprocess.run([os.path.abspath(PROGRAM), "--images", *words], cwd=copy("alpha"), env=alpha, capture_output=True, text=True)
            return done.stdout + done.stderr
        found = images("menus", "blue")
        expect(f"agents find an image by the tags typed in the window: {found!r}", found.endswith("top/header.png: menu, dark blue\n"))
        expect("and are told how", f"{home}/run/aide/images WORDS" in hook("--hello"))
        picture(f"{copy('bravo')}/DOCS/reference/maps/cave.png", 4, "800x500")
        said = images("--tag", "concept art/robot.jpg", "robot, rust", "maps/cave.png", "cave, water")
        expect(f"they tag several at once, also in another copy: {said!r}", "Tagged 2" in said and "robot.jpg: robot, rust" in images("rust") and "maps/cave.png: cave, water" in images("water"))
        said = images("--add", new, "maps/old cave", "cave, torch", "--add", new, "maps/new cave", "cave")
        expect(f"they save one with its tags, in the project itself: {said!r}", os.path.exists(f"{place}/maps/old cave.png") and os.path.exists(f"{place}/maps/new cave.png") and "old cave.png: cave, torch" in images("torch"))
        expect("the one who saved them hears nothing of it", "cave" not in hook("--news"))
        expect("an option it does not have is refused", "--add FILE" in images("--help"))
        expect("an image that is not there is refused", "no reference image" in images("--tag", "ui/nothing.png", "x"))
        overview = images()
        expect(f"without words they get an overview: {overview[:200]!r}", "concept art (3)" in overview and "robot (1)" in overview and "without tags" in overview)
        # What an agent does while the question is open stays.
        key("Escape")
        for _ in range(5):
            key("Right")
        click(*EDIT)
        images("--tag", "logo.png", "round, blue")
        key("Return")
        time.sleep(1)
        expect("saving without a change keeps the tags an agent just gave", "logo.png: round, blue" in images("round"))
        click(*EDIT)
        shot("images-tagged")  # Round, blue.
        key("Escape")
        key("Alt_L+i")
        time.sleep(0.5)
        shot("images-closed")
        dialogs.terminate()
        bus.terminate()
    elif WHAT == "anywhere":
        program = os.path.abspath(PROGRAM)

        def copies(name):
            place = f"{home}/data/aide/worktrees"
            folders = [f for f in os.listdir(place) if f.startswith(name)] if os.path.exists(place) else []
            return sorted(agent for f in folders for agent in os.listdir(f"{place}/{f}") if not agent.endswith(".branch"))

        def folder(name, **files):
            os.mkdir(f"{home}/{name}")
            for i, text in files.items():
                with open(f"{home}/{name}/{i.replace('_', '.')}", "w") as f:
                    f.write(text)
            return f"{home}/{name}"

        def close():
            app.terminate()
            app.wait()

        with open(f"{home}/some.toml", "w") as f:
            f.write("")
        common = ("--size", SIZE, "--settings", f"{home}/some.toml")
        cafe = folder("cafe", a_txt="a", b_txt="b")
        app = hidden_screen.start(env, program, *common, "--agents", "2", cafe, "--", "bash", "--norc")
        time.sleep(2)
        shot("anywhere-opens")
        write("echo here > c.txt\n")
        time.sleep(0.5)
        expect("a folder without Git opens, and its agents work in it", sorted(os.listdir(cafe)) == ["a.txt", "b.txt", "c.txt"])
        expect("nothing is copied", copies("cafe") == [])
        key("Alt_L+Up")
        write("accept alpha\n")
        time.sleep(0.6)
        shot("anywhere-accept")  # There is nothing to accept.

        # It gets Git and a roadmap while its agents run. They go on as before.
        os.mkdir(f"{cafe}/DOCS")
        with open(f"{cafe}/DOCS/ROADMAP.md", "w") as f:
            f.write("| Item | Status |\n|---|---|\n| Tea | 🔲 |\n")
        for args in (["init", "-q"], ["add", "-A"], ["commit", "-q", "-m", "Begin"]):
            subprocess.run(["git", "-C", cafe, *args], env=env, check=True)
        time.sleep(4)
        shot("anywhere-live")  # The timeline has its history now.
        close()
        guard = subprocess.run([program, "--guard", cafe], input='{"tool_name": "Edit", "tool_input": {}}', env=env, capture_output=True, text=True)
        expect("agents in the folder itself need no claim once it has Git", guard.returncode == 0)
        app = hidden_screen.start(env, program, *common, cafe, "--", "bash", "--norc")
        time.sleep(2)
        shot("anywhere-git")
        write("echo again > e.txt\n")
        time.sleep(0.5)
        expect("and are still there when it is opened again", os.path.exists(f"{cafe}/e.txt") and copies("cafe") == [])
        close()

        # The first page, with projects from long ago.
        day = 86400
        past = [("today", 0), ("yesterday", 1), ("week", 4), ("week2", 6), ("year", 100), ("old", 500)]
        with open(f"{home}/state/aide/projects", "w") as f:
            for name, days in past:
                f.write(f"0 {int(time.time()) - days * day} {folder(name)}\n")
        line = f"cd {cafe} && exec {shlex.quote(program)} --size {SIZE} --settings {home}/some.toml --agents 1 -- bash --norc"
        app = hidden_screen.start(env, "sh", "-c", line)
        time.sleep(1.2)
        shot("anywhere-page")  # This folder, Today, Yesterday, Last week, Last year, Over a year ago. No Last month.
        write("old")
        time.sleep(0.3)
        shot("anywhere-search")
        key("Return")
        time.sleep(2)
        write("echo here > d.txt\n")
        time.sleep(0.5)
        expect("one that is picked opens", os.listdir(f"{home}/old") == ["d.txt"])
        with open(f"{home}/state/aide/projects") as f:
            first = f.readline().split()
        expect("and is the last one used from then on", first[2] == f"{home}/old" and time.time() - int(first[1]) < 30)
        close()

        # Claude Code asks whether the project is trusted, and keeps the answer for all of its copies.
        os.mkdir(f"{home}/account")
        env["CLAUDE_CONFIG_DIR"] = f"{home}/account"
        with open(f"{home}/bin/claude", "w") as f:
            f.write(f"""#!/bin/sh
case $1 in plugin) echo '[]'; exit ;; auth) echo '{{}}'; exit ;; esac
case " $* " in *" -p "*) exec cat >/dev/null ;; esac
root=$(pwd)
echo "$root" >> {home}/questions
grep -qs "$root" {home}/account/.claude.json || {{
  printf 'Trust? '
  read -r answer
  [ "$answer" = y ] || exit 1
  printf '{{"projects": {{"%s": {{"hasTrustDialogAccepted": true}}}}}}' "$root" > {home}/account/.claude.json
}}
exec bash --norc
""")
        app = hidden_screen.start(env, program, *common, "--agents", "4", f"{home}/today")
        time.sleep(3)
        shot("anywhere-trust")  # Alpha asks, and the others wait.
        questions = lambda: open(f"{home}/questions").read().count("/today")
        expect(f"one agent asks about trust ({questions()})", questions() == 1)
        write("n\n")
        time.sleep(1.5)
        shot("anywhere-distrust")
        expect("after a no the others stay closed", questions() == 1)
        close()
        app = hidden_screen.start(env, program, *common, "--agents", "4", f"{home}/today")
        time.sleep(3)
        write("y\n")
        time.sleep(3)
        shot("anywhere-trusted")
        expect(f"after a yes they open ({questions()})", questions() == 5)
        picture = f"{home}/some.png"
        subprocess.run([*(MAGICK or ["convert"]), "-size", "80x60", "xc:teal", picture], check=True)
        write(f"{home}/run/aide/images --add {picture} ui/menu dark,menu\n")
        time.sleep(0.8)
        shot("anywhere-images")
        saved = f"{home}/today/DOCS/reference/ui/menu"
        expect("its own command saves images, also without Git", os.path.exists(saved + ".png") and open(saved + ".tags").read() == "dark, menu\n")
        close()

        # Claude Code does not count trust in a folder above a repository, and never keeps it for the home folder.
        with open(f"{home}/account/.claude.json", "w") as f:
            json.dump({"projects": {home: {"hasTrustDialogAccepted": True}}}, f)
        for name, more, what in (("inside", {}, "trust in the folder above does not open all four"),
                                 ("house", {"HOME": f"{home}/house", "PATH": env["PATH"] + f":{os.path.expanduser('~/.cargo/bin')}"}, "one agent opens in the home folder")):
            os.mkdir(f"{home}/{name}")
            if name == "inside":
                subprocess.run(["git", "init", "-q", f"{home}/{name}"], check=True)
                subprocess.run(["git", "-C", f"{home}/{name}", "commit", "-q", "--allow-empty", "-m", "start"], env=env, check=True)
            os.remove(f"{home}/questions")
            app = hidden_screen.start(env | more, program, *common, "--agents", "4", f"{home}/{name}")
            time.sleep(2.5)
            shot(f"anywhere-trust-{name}")
            asked = len(open(f"{home}/questions").readlines())
            expect(f"{what} ({asked})", asked == 1)
            close()

        # A desktop's menu starts it without the places that the user's shell adds.
        with open(f"{home}/shell", "w") as f:
            f.write(f'#!/bin/sh\necho Welcome\nPATH={home}/bin:$PATH\nshift 3\neval "$1"\n')
        os.chmod(f"{home}/shell", 0o700)
        menu = dict(env, SHELL=f"{home}/shell", PATH=":".join(p for p in env["PATH"].split(":") if p != f"{home}/bin"))
        os.mkdir(f"{home}/fromthemenu")
        app = hidden_screen.start(menu, program, *common, "--agents", "1", f"{home}/fromthemenu")
        time.sleep(3)
        shot("anywhere-menu")
        expect("started from the menu, agents find Claude Code", "/fromthemenu" in open(f"{home}/questions").read())
    elif WHAT == "tray":
        from hidden_screen import windows
        w = int(SIZE.split("x")[0])

        def close():
            move(w - 24, 18)
            time.sleep(0.2)
            button(1, 1)
            button(1, 0)
            time.sleep(0.8)

        def cpu():
            with open(f"/proc/{app.pid}/stat") as f:
                parts = f.read().rsplit(")", 1)[1].split()
            return (int(parts[11]) + int(parts[12])) / os.sysconf("SC_CLK_TCK")

        def menu():
            """As the desktop's menu starts it: without a project, in the home folder."""
            return subprocess.Popen([os.path.abspath(PROGRAM), "--size", SIZE], env=dict(env, HOME=home), cwd=home, stdout=subprocess.PIPE, text=True)

        def ends(program):
            try:
                return program.wait(6) == 0
            except subprocess.TimeoutExpired:
                program.kill()
                return False

        # Without a tray there would be no way back, so closing ends it.
        app = start("--agents", "2")
        time.sleep(1)
        close()
        expect("without a tray the x ends it", app.poll() is not None)

        tray.show()
        app = menu()
        time.sleep(1.5)
        expect(f"no icon without a project {tray.items}", app.poll() is None and windows() == 1 and tray.items == [])
        expect("starting it from the menu again brings up the same one", ends(menu()) and app.poll() is None and windows() == 1)
        shot("tray-empty")
        close()
        time.sleep(0.5)
        expect("and the x ends it", app.poll() is not None)
        app = start("--agents", "2")
        time.sleep(1.5)
        expect(f"the icon is there {tray.items}", len(tray.items) == 1)
        sizes = [w for w, h, data in tray.get("IconPixmap") if len(data) == 4 * w * h]
        expect(f"in the sizes trays use {sizes}", {22, 32, 48} <= set(sizes))
        names = list(tray.menu())
        expect(f"its menu {names}", names == ["Show AIDE", "Alpha: open", "Bravo: open", "Stop all agents", "Quit"])
        folder = os.listdir(f"{home}/data/aide/worktrees")[0]
        with open(f"{home}/run/aide/{folder}-bravo.status", "w") as f:
            f.write("waiting\n")
        time.sleep(1.2)
        expect("it says when an agent needs you", "Bravo: needs you" in tray.menu() and tray.get("Status") == "NeedsAttention")
        write("sleep 2")
        key("semicolon")
        write(" echo late > late.txt\n")
        close()
        expect("with a tray the x puts the window away", app.poll() is None and windows() == 0)
        same = ends(menu())
        time.sleep(1)
        expect("the menu brings that one back, with one icon", same and windows() == 1 and len(tray.items) == 1)
        close()
        at = cpu()
        time.sleep(4)
        print(f"     {(cpu() - at) / 4 * 100:.1f}% of one core in the tray")
        expect("agents go on", os.path.exists(copy("alpha") + "/late.txt"))
        tray.click()
        time.sleep(1.2)
        expect("a click brings it back", windows() == 1)
        shot("tray-back")
        write("echo back > back.txt\n")
        time.sleep(0.4)
        expect("and it can be typed in", os.path.exists(copy("alpha") + "/back.txt"))
        tray.click()
        time.sleep(0.8)
        expect("another click puts it away", windows() == 0)
        tray.choose("Bravo: needs you")
        time.sleep(1.2)
        windows()
        write("echo hi > hi.txt\n")
        time.sleep(0.4)
        expect("choosing an agent goes to it", os.path.exists(copy("bravo") + "/hi.txt"))
        close()
        again = subprocess.run([PROGRAM, repo, "--", "bash", "--norc"], env=env, capture_output=True, text=True, timeout=10)
        time.sleep(1)
        expect(f"starting it again shows the one that is there ({again.stdout.strip()})", again.returncode == 0 and windows() == 1)
        close()
        tray.hide()
        time.sleep(1.2)
        expect("if the tray goes, the window comes back", windows() == 1)
        tray.show()
        time.sleep(1.2)
        expect("and the icon with the tray", len(tray.items) == 1)
        write("sleep 987\n")
        time.sleep(0.4)
        mine = f"{home}/data/aide/worktrees"
        def inside():
            found = []
            for pid in filter(str.isdigit, os.listdir("/proc")):
                try:
                    if os.readlink(f"/proc/{pid}/cwd").startswith(mine):
                        found.append(pid)
                except OSError:
                    pass
            return found
        expect("agents run something", len(inside()) >= 3)
        tray.choose("Quit")
        began = time.time()
        while app.poll() is None and time.time() - began < 12:
            time.sleep(0.1)
        expect(f"Quit ends it, after {time.time() - began:.1f} s", app.poll() is not None)
        time.sleep(0.5)
        left = subprocess.run(["pgrep", "-af", f"shpool .*{home}/run/aide/"], capture_output=True, text=True).stdout
        expect(f"with every agent and shpool {left}{inside()}", left == "" and inside() == [])
        with open(f"{home}/config/no-tray.toml", "w") as f:
            f.write("tray = false\n")
        tray.items.clear()
        app = start("--settings", f"{home}/config/no-tray.toml")
        time.sleep(1.5)
        expect("the next start opens the same agents again", len(inside()) >= 2)
        expect("no icon if it is turned off", tray.items == [])
        close()
        expect("and the x ends it", app.poll() is not None)
        app = None
    elif WHAT == "fisheye":
        settings = f"{home}/config/lens.toml"

        def lens(on, more=""):
            with open(settings, "w") as f:
                f.write(("fisheye = 0.4\nscanlines = 0.3\n" if on else "") + more)
            time.sleep(1.2)

        lens(False)
        app = start("--agents", "1", "--settings", settings)
        time.sleep(1.5)
        for name, text in (("mouse", "printf '\\033[?1003h\\033[?1006h'; cat -v > mouse.txt"), ("more", "printf '\\033[?1003l\\033[?1006l'; seq 300; echo some more words")):
            with open(f"{copy('alpha')}/{name}.sh", "w") as f:
                f.write(text + "\n")
        write("sh mouse.sh")
        key("Return")
        time.sleep(0.5)
        width, height = (int(n) for n in SIZE.split("x"))


        def cell(x, y):
            move(x + 30, y)
            move(x, y)
            time.sleep(0.3)
            # `cat` gets a line only once there is a line break.
            key("Return")
            time.sleep(0.3)
            with open(f"{copy('alpha')}/mouse.txt") as f:
                seen = re.findall(r"\[<\d+;(\d+);(\d+)[mM]", f.read())
            return tuple(int(n) for n in seen[-1])

        shown = [(200, 150), (350, 420), (800, 300), (700, 180)]
        bare = []
        for x, y in shown:
            u, v = x / width * 2 - 1, y / height * 2 - 1
            by = 1 - 0.08 * (1 - u * u) * (1 - v * v)
            bare.append(cell(round((u * by + 1) / 2 * width), round((v * by + 1) / 2 * height)))
        shot("fisheye-off")
        lens(True)
        bent = [cell(x, y) for x, y in shown]
        expect(f"the pointer is on what it shows: {bare} {bent}", all(abs(a - c) <= 1 and abs(b - d) <= 1 for (a, b), (c, d) in zip(bare, bent)))
        key("Control_L+c")
        write("sh more.sh")
        key("Return")
        move(600, 755)
        time.sleep(1.5)
        shot("fisheye")
        lens(False)
        lens(True)
        shot("fisheye-again")
        differ = subprocess.run([*(["magick", "compare"] if MAGICK else ["compare"]), "-metric", "AE", "target/check-fisheye.png", "target/check-fisheye-again.png", "null:"], capture_output=True, text=True).stderr
        expect(f"drawing only what changed gives the same picture: {differ} pixels differ", float(differ.split()[0]) < 50)
        app.terminate()
        app.wait()
        app = None
        if shutil.which("kwin_wayland"):
            lens(True, "[background]\nopacity = 0.7\n")
            ours = [PROGRAM, "--agents", "3", "--size", "1180x740", "--settings", settings, repo, "--", "bash", "--norc"]
            for name, on in (("wayland", {}), ("x11", {"CAPTURE_X11": "1"})):
                subprocess.run(["../tools/capture.py", f"target/check-fisheye-{name}.png", "1200x760", *ours], env=env | on, check=True)
    elif WHAT == "clear":
        # On a virtual KDE desktop, over a plain orange window.
        settings = f"{home}/config/look.toml"
        with open(settings, "w") as f:
            f.write("[background]\ncolor = '#000000'\nopacity = 0.5\n[agent.bravo]\ncolor = '#0000ff'\n")
        orange = ["../terminal-test/target/release/terminal-test", "--size", "1100x700", "bash", "-c",
                  r"printf '\e[48;2;255;128;0m\e[2J\e[?25l'; sleep 60"]
        ours = [PROGRAM, "--agents", "2", "--size", "900x500", "--settings", settings, repo, "--",
                "bash", "--norc"]
        for name, on in (("clear", {}), ("clear-x11", {"CAPTURE_X11": "1"})):
            picture = f"target/check-{name}.png"
            if os.path.exists(picture):
                os.remove(picture)
            subprocess.run(["../tools/capture.py", picture, "1200x760", *orange, "+", *ours], env=env | on, check=True)
            at = subprocess.run([*(MAGICK or ["convert"]), picture, "-crop", "1x1+300+450", "-format", "%[fx:int(255*r)] %[fx:int(255*g)] %[fx:int(255*b)]", "info:"],
                                capture_output=True, text=True).stdout
            expect(f"half see-through on {'X11' if on else 'Wayland'}: {at}", at == "127 64 0")
    else:
        subprocess.run([*(MAGICK or ["convert"]), "-size", "1600x900", "plasma:navy-orange", f"{home}/config/one.png"])
        subprocess.run([*(MAGICK or ["convert"]), "-size", "600x900", "plasma:green-yellow", f"{home}/config/two.png"])
        settings = f"{home}/config/look.toml"

        def save(text):
            with open(settings, "w") as f:
                f.write(text)
            time.sleep(1.5)

        save("")
        app = start("--agents", "4", "--settings", settings)
        time.sleep(2.5)
        write("ls -la --color=always\n")
        whole = "[background]\nimage = 'one.png'\ndim = 0.5\n"
        save(whole)
        shot("look-app")
        save(whole + "[workspace.blue]\ncolor = '#000000'\nopacity = 0.4\n[segment.bar]\ncolor = '#402060'\n"
             "[agent.bravo]\nimage = 'two.png'\ndim = 0.6\n[agent.charlie]\ncolor = '#101010'\n")
        shot("look-each")  # Bar purple, workspace darker, Bravo its own image, Charlie plain.
        key("Alt_L+2")
        key("Alt_L+2")
        time.sleep(1)
        shot("look-full")  # Bravo's image over everything but the bar.
        key("Alt_L+2")
        save("[background]\ncolour = 'red'\n")
        shot("look-mistake")  # The bar names line 2, and the old look stays.
    expect("still running", app is None or app.poll() is None)
finally:
    for p in filter(None, (app, server)):
        p.terminate()
        p.wait()
    if WHAT in ("tray", "files"):
        tray.stop()
    subprocess.run(["pkill", "-f", f"shpool .*{home}/.*run/aide/.* daemon"])
    time.sleep(0.3)
    shutil.rmtree(home)
