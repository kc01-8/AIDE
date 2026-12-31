#!/usr/bin/env python3
"""Records the clip in the README, or the one on the website (site/demo.mp4): AIDE on a hidden display, with scripted agents in a made-up project.

Usage: tools/demo.py [CLIP.gif|CLIP.mp4]     Needs Xvfb, ffmpeg, libXtst, shpool, and a release build of aide.
"""
import json, os, random, shutil, subprocess, sys, tempfile, threading, time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import hidden_screen
from hidden_screen import display, key, move, write

CLIP = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else f"{HERE}/../assets/demo.gif")
W, H, FPS = 1280, 800, 12
AIDE = f"{HERE}/../aide/target/release/aide"
home = tempfile.mkdtemp(prefix="aide-demo-")
server, env = display(":76", f"{W}x{H}")
for name, folder in (("XDG_RUNTIME_DIR", "run"), ("XDG_DATA_HOME", "data"), ("XDG_CONFIG_HOME", "config"), ("XDG_STATE_HOME", "state")):
    env[name] = f"{home}/{folder}"
    os.mkdir(env[name], 0o700)
env |= {"SHELL": "/bin/false", "DEMO_HOME": home, "GIT_CONFIG_GLOBAL": f"{home}/gitconfig", "PATH": f"{home}/bin:{env['PATH']}"}
with open(env["GIT_CONFIG_GLOBAL"], "w") as f:
    f.write("[user]\nname = Sam\nemail = sam@example.org\n")
# In place of the real one, which the clip never needs.
os.mkdir(f"{home}/bin")
with open(f"{home}/bin/claude", "w") as f:
    f.write("#!/bin/sh\nexit 1\n")
os.chmod(f"{home}/bin/claude", 0o755)
for folder in ("config/aide", "state/aide"):
    os.makedirs(f"{home}/{folder}")
settings = f"{home}/config/aide/settings.toml"


def style(name):
    with open(settings + ".new", "w") as f:
        f.write(f'style = "{name}"\nmaster = "off"\nsuggestions = false\ntray = false\n')
    os.rename(settings + ".new", settings)


style("aide")
now = time.time()
with open(f"{home}/state/aide/account.json", "w") as f:
    json.dump({"rate_limits": {"five_hour": {"used_percentage": 34, "resets_at": int(now + 9000)},
                               "seven_day": {"used_percentage": 18, "resets_at": int(now + 300000)}}}, f)

# ------------------------------------------------------------------ the project
repo = f"{home}/webshop"
os.mkdir(repo)
random.seed(7)


def git(*args, at=None, who="Sam"):
    more = {"GIT_AUTHOR_NAME": who, "GIT_COMMITTER_NAME": who}
    if at:
        more |= {"GIT_AUTHOR_DATE": f"@{int(at)} +0000", "GIT_COMMITTER_DATE": f"@{int(at)} +0000"}
    subprocess.run(["git", "-C", repo, *args], env=env | more, check=True, capture_output=True)


def grow(path, by):
    os.makedirs(os.path.dirname(f"{repo}/{path}") or repo, exist_ok=True)
    with open(f"{repo}/{path}", "a") as f:
        f.write("".join(f"    let part_{random.randrange(10**6)} = {n};\n" for n in range(by)))


FILES = ["src/cart.rs", "src/auth/session.rs", "src/reports/view.rs", "src/reports/totals.rs", "src/images/cache.rs", "src/api/orders.rs", "src/api/errors.rs",
         "tests/login.rs", "tests/cart.py", "web/index.html", "web/style.css", "web/app.ts"]
WORDS = ["Show totals per day", "Sort the cart", "Round prices", "Keep the cart after a restart", "Bigger buttons on phones", "Say when an item is sold out",
         "Search by color", "Faster checkout", "Fix the date of an order", "Add gift cards", "Tidy the menu", "Remember the language"]
os.makedirs(f"{repo}/DOCS")
with open(f"{repo}/DOCS/ROADMAP.md", "w") as f:
    f.write("# Roadmap\n\n| Item | Status | Owner | Notes |\n|---|---|---|---|\n| CSV export for reports | 🚧 | Sam / aide/alpha | |\n"
            "| Login test fails now and then | 🚧 | Sam / aide/bravo | |\n| Docs for the orders API | 🚧 | Sam / aide/charlie | |\n| Faster product page | 🚧 | Sam / aide/delta | |\n"
            "| Gift cards | 🚧 to check | Sam | |\n| Search by color | 🚧 to check | Sam | |\n| Refunds | 🔲 | — | |\n| Dark mode | 🔲 | — | |\n| Wish lists | 🔲 | — | |\n"
            + "".join(f"| Done {n} | ✅ | Sam | |\n" for n in range(9)))
with open(f"{repo}/DOCS/MODULE_MAP.md", "w") as f:
    f.write("## `src/auth/` — signing in\n\n## `src/reports/` — reports\n\n## `src/images/` — pictures\n\n## `src/api/` — for other programs\n\n## `tests/`\n\n## `web/` — the pages\n")
with open(f"{repo}/DOCS/CHANGELOG.md", "w") as f:
    days = [time.strftime("%Y-%m-%d", time.gmtime(now - 86400 * d)) for d in (1, 3, 4, 9, 15, 16, 24, 33)]
    f.write("# Changes\n" + "".join(f"\n## {d} — {w}\n- Done.\n" for d, w in zip(days, WORDS)))
git("init", "-q", "-b", "main")
for n in range(120):
    for path in random.sample(FILES, random.randint(1, 3)):
        grow(path, random.randint(6, 40))
    git("add", "-A")
    ago = 86400 * 40 * (1 - n / 120) ** 1.1 + random.randint(600, 9000)
    git("commit", "-q", "-m", WORDS[n % len(WORDS)], at=now - ago - 1500, who=random.choice(["Sam", "Sam", "Robin", "Kim"]))

# ------------------------------------------------------------------ the recording
raw = f"{home}/raw.mkv"
app = recorder = None
marks = []


def mark(speed):
    """From here on, the clip runs this much faster than it was recorded."""
    marks.append((time.time(), speed))


def rest(on):
    path = f"{home}/rest"
    open(path, "w").close() if on else os.remove(path)


try:
    app = hidden_screen.start(env, AIDE, "--size", f"{W}x{H}", "--agents", "4", repo, "--", "python3", f"{HERE}/demo_agent.py")
    move(W - 2, H - 2)
    time.sleep(9)  # Until there is something in every terminal.
    recorder = subprocess.Popen(["ffmpeg", "-loglevel", "error", "-y", "-f", "x11grab", "-draw_mouse", "0", "-framerate", "30", "-video_size", f"{W}x{H}",
                                 "-i", env["DISPLAY"], "-c:v", "libx264rgb", "-qp", "0", "-preset", "ultrafast", raw], stdin=subprocess.PIPE)
    time.sleep(0.6)
    began = time.time()
    # All four at work, and the keys moving from one to the next.
    mark(1.3)
    time.sleep(1.4)
    for n in (2, 4, 3, 1):
        key(f"Alt_L+{n}")
        time.sleep(0.7)
    # A line in the master prompt.
    key("Alt_L+Up")
    for c in "bravo, delta: check it on phones too":
        key("comma") if c == "," else write(c)
        time.sleep(0.03)
    time.sleep(0.4)
    key("Return")
    time.sleep(1.3)
    key("Alt_L+1")
    # Taking agents away and bringing them back.
    rest(True)
    time.sleep(1.2)
    mark(1.0)
    for keys in (["minus"] * 3, ["plus"] * 3, ["minus"] * 2, ["plus"] * 2):
        for k in keys:
            key(f"Alt_L+{'Shift_L+' if k == 'plus' else ''}{k}")
            time.sleep(0.33)
        time.sleep(0.25)
    rest(False)
    time.sleep(0.8)
    # Calm styles over the agents. The file is looked at twice a second.
    mark(1.7)
    for name in ("midnight", "blackout", "matrix", "gruvbox", "abyss", "forest", "slate", "aide"):
        style(name)
        time.sleep(0.9)
    # The graphs, while the project grows, and the loud styles over them.
    key("Alt_L+g")
    mark(1.6)
    n = 0
    for name, long in (("aide", 3.0), ("nyan", 2.4), ("shroomz", 2.4), ("matrix", 3.2), ("corpo", 2.4), ("world", 2.4)):
        style(name)
        ends = time.time() + long
        while time.time() < ends:
            for path in random.sample(FILES, 3):
                grow(path, random.randint(8, 40))
            git("add", "-A")
            git("commit", "-q", "-m", WORDS[n % len(WORDS)], who=random.choice(["Sam", "Robin", "Kim"]))
            n += 1
            time.sleep(0.22)
    style("aide")
    key("Alt_L+g")
    time.sleep(0.5)
    # The timeline alone, then the keys with the logo.
    mark(1.2)
    key("Alt_L+Down")
    time.sleep(0.3)
    key("Alt_L+Down")
    time.sleep(2.6)
    key("Alt_L+Down")
    key("Alt_L+1")
    time.sleep(0.3)
    key("Control_L+grave")
    mark(1.0)
    time.sleep(2)
    ended = time.time()
    recorder.communicate(b"q", timeout=20)
finally:
    for p in (recorder, app):
        if p and p.poll() is None:
            p.terminate()
            p.wait()
    subprocess.run(["pkill", "-f", f"{home}/run/aide"])
    server.terminate()

# ------------------------------------------------------------------ the clip
offset = float(subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", raw], capture_output=True, text=True).stdout) - (ended - began)
parts = []
for (start, speed), end in zip(marks, [m[0] for m in marks[1:]] + [ended]):
    a, b = start - began + offset, end - began + offset
    parts.append(f"[0:v]trim={a:.3f}:{b:.3f},setpts=(PTS-STARTPTS)/{speed}[v{len(parts)}]")
joined = "".join(f"[v{n}]" for n in range(len(parts)))
os.makedirs(os.path.dirname(CLIP), exist_ok=True)
if CLIP.endswith(".mp4"):
    # For the website, with its first picture beside it.
    graph = ";".join(parts) + f";{joined}concat=n={len(parts)},fps=30,format=yuv420p"
    out = ["-an", "-c:v", "libx264", "-preset", "veryslow", "-crf", "23", "-movflags", "+faststart"]
else:
    graph = ";".join(parts) + f";{joined}concat=n={len(parts)},fps={FPS},scale=960:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=200:stats_mode=full[p];[b][p]paletteuse=dither=none:diff_mode=rectangle"
    out = ["-loop", "0"]
subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-i", raw, "-filter_complex", graph, *out, CLIP], check=True)
if CLIP.endswith(".mp4"):
    subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-i", CLIP, "-frames:v", "1", "-q:v", "3", CLIP[:-4] + ".jpg"], check=True)
print(f"{CLIP}: {os.path.getsize(CLIP) / 1e6:.1f} MB, {sum((b - a[0]) / a[1] for a, b in zip(marks, [m[0] for m in marks[1:]] + [ended])):.1f} s")
shutil.rmtree(home, ignore_errors=True)
