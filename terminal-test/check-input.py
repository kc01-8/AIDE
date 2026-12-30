#!/usr/bin/env python3
"""Sends real key and mouse events to the terminal on a hidden display and saves screenshots.

Usage: ./check-input.py shell|page|claude|keep     Needs Xvfb, ImageMagick and libXtst.
Look at target/check-*.png afterwards. Nothing is ever submitted to Claude Code.
"""
import ctypes as C, os, shutil, subprocess, sys, tempfile, time

os.chdir(os.path.dirname(os.path.abspath(__file__)))
WHAT = sys.argv[1] if len(sys.argv) > 1 else "shell"
SCREEN, SIZE = {"shell": (":93", "700x400"), "page": (":94", "620x200"), "claude": (":95", "1100x640"),
                "keep": (":96", "1100x640")}[WHAT]
env = {k: v for k, v in os.environ.items() if k != "WAYLAND_DISPLAY"} | {"DISPLAY": SCREEN}
if WHAT == "keep":  # Its own sessions, apart from the user's.
    env["XDG_RUNTIME_DIR"] = tempfile.mkdtemp(prefix="aide-check-")
server = subprocess.Popen(["Xvfb", SCREEN, "-screen", "0", SIZE + "x24"], stderr=subprocess.DEVNULL)
time.sleep(0.6)

X, T = C.CDLL("libX11.so.6"), C.CDLL("libXtst.so.6")
P, U, I = C.c_void_p, C.c_ulong, C.c_int
X.XOpenDisplay.restype, X.XDefaultRootWindow.restype, X.XStringToKeysym.restype = P, U, U
X.XDefaultRootWindow.argtypes, X.XSync.argtypes = [P], [P, I]
X.XKeysymToKeycode.argtypes, X.XSetInputFocus.argtypes = [P, U], [P, U, I, U]
X.XQueryTree.argtypes = [P, U, P, P, P, P]
T.XTestFakeKeyEvent.argtypes = T.XTestFakeButtonEvent.argtypes = [P, C.c_uint, I, U]
T.XTestFakeMotionEvent.argtypes = [P, I, I, I, U]
# Focusing a window that is not shown is an error, and winit has one of those.
ignore = C.CFUNCTYPE(I, P, P)(lambda *_: 0)
X.XSetErrorHandler(ignore)


def sync(pause):
    X.XSync(d, 0)
    time.sleep(pause)


def start(*command):
    global d
    app = subprocess.Popen(["target/release/terminal-test", "--size", SIZE, *command], env=env)
    d = X.XOpenDisplay(SCREEN.encode())
    time.sleep(1.2)
    root, parent, kids, n = U(), U(), C.POINTER(U)(), C.c_uint()
    X.XQueryTree(d, X.XDefaultRootWindow(d), *map(C.byref, (root, parent, kids, n)))
    for i in range(n.value):
        X.XSetInputFocus(d, kids[i], 1, 0)
    sync(0.2)
    return app


def key(combo):
    codes = [X.XKeysymToKeycode(d, X.XStringToKeysym(k.encode())) for k in combo.split("+")]
    for k in codes:
        T.XTestFakeKeyEvent(d, k, 1, 0)
    for k in reversed(codes):
        T.XTestFakeKeyEvent(d, k, 0, 0)
    sync(0.03)


def write(text):
    for c in text:
        key({" ": "space", "-": "minus", ".": "period", "\n": "Return"}.get(c, c))


def move(x, y):
    T.XTestFakeMotionEvent(d, 0, x, y, 0)
    sync(0.05)


def button(n, down):
    T.XTestFakeButtonEvent(d, n, down, 0)
    sync(0.05)


def shot(name):
    time.sleep(0.4)
    subprocess.run(["import", "-window", "root", f"target/check-{name}.png"], env=env)


PAGE = r"""
echo -e "\e[1mBold\e[0m \e[3mItalic\e[0m \e[2mDim\e[0m \e[4mUnder\e[0m \e[9mStrike\e[0m \e[7mInverse\e[0m"
for i in {0..15}; do echo -ne "\e[48;5;${i}m   "; done; echo -e "\e[0m"
for i in {0..60}; do echo -ne "\e[48;2;$((i*4));80;$((250-i*4))m "; done; echo -e "\e[0m"
echo '╭────┬────╮ ┏━━┳━━┓ ╔══╦══╗  ▐▛███▜▌'; echo '│ ab │ cd │ ┃  ┃  ┃ ║  ║  ║ ▝▜█████▛▘'
echo '├────┼────┤ ┣━━╋━━┫ ╠══╬══╣   ▘▘ ▝▝'; echo '╰────┴────╯ ┗━━┻━━┛ ╚══╩══╝ ░▒▓█ ▁▂▃▄▅▆▇█'
echo '日本語 wide | emoji 🦀 👍 | ⠋⠙⠹ | ✓ ✗ ● ⏺ ❯ → …'; echo 'gjpqy ÅÄÖ |{}[]()| 0O1lI'; sleep 20
"""
app = None
try:
    if WHAT == "page":
        app = start("bash", "-c", PAGE)
        shot("page")
    elif WHAT == "claude":
        app = start("--folder", "..")
        time.sleep(5)
        write("first line")
        key("Shift_L+Return")
        write("second line")
        shot("claude")
    elif WHAT == "keep":
        # Count in a shell and close the window halfway, as a crash would.
        app = start("--keep", "count", "bash", "--norc")
        write("for i in ")
        key("Shift_L+braceleft")
        write("1..30")
        key("Shift_L+braceright")
        key("semicolon")
        write(" do echo tick ")
        key("Shift_L+dollar")
        write("i")
        key("semicolon")
        write(" sleep .2")
        key("semicolon")
        write(" done\n")
        time.sleep(1)
        shot("keep-1")  # Still counting.
        app.kill()
        app.wait()
        time.sleep(6)
        app = start("--size", "800x560", "--keep", "count")  # Another size than before.
        shot("keep-2")  # The count finished without a window, and nothing is missing.
        write("exit\n")
        print("the window closes with the program:", app.wait(5) == 0)
        app = start("--keep", "claude", "--folder", "..")
        time.sleep(5)
        write("first line")
        app.kill()
        app.wait()
        app = start("--keep", "claude")
        time.sleep(1)
        key("Shift_L+Return")
        write("second line")
        shot("keep-3")  # Both lines, typed in different windows.
    else:
        app = start("bash", "--norc")
        write("seq 60\necho one two\necho ")
        move(300, 200)
        for _ in range(4):
            button(4, 1)
            button(4, 0)
        move(6, 100)
        button(1, 1)
        move(20, 130)
        move(30, 150)
        button(1, 0)
        shot("select")  # Scrolled back, with four lines selected.
        key("Control_L+Shift_L+c")
        key("Control_L+Shift_L+v")
        shot("paste")  # At the bottom again, with those lines after "echo".
        key("Control_L+c")
        write("cat -v\n")
        for combo in ("Up", "Control_L+Left", "Alt_L+b", "F5", "Shift_L+Tab", "Control_L+space"):
            key(combo)
        write("\n")
        shot("keys")  # Expect ^[[A^[[1;5D^[b^[[15~^[[Z^@
finally:
    for p in filter(None, (app, server)):
        p.terminate()
        p.wait()
    if WHAT == "keep":
        subprocess.run(["pkill", "-f", f"shpool .*{env['XDG_RUNTIME_DIR']}/aide/.* daemon"])
        shutil.rmtree(env["XDG_RUNTIME_DIR"])
