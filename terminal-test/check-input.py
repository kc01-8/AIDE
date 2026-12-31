#!/usr/bin/env python3
"""Sends real key and mouse events to the terminal on a hidden display and saves screenshots.

Usage: ./check-input.py shell|page|claude|keep     Needs Xvfb, ImageMagick and libXtst.
Look at target/check-*.png afterwards. Nothing is ever submitted to Claude Code.
"""
import os, shutil, subprocess, sys, tempfile, time

os.chdir(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, "../tools")
import hidden_screen
from hidden_screen import button, display, key, move, write

WHAT = sys.argv[1] if len(sys.argv) > 1 else "shell"
SCREEN, SIZE = {"shell": (":93", "700x400"), "page": (":94", "620x200"), "claude": (":95", "1100x640"),
                "keep": (":96", "1100x640")}[WHAT]
server, env = display(SCREEN, SIZE)
if WHAT == "keep":  # Its own sessions, apart from the user's.
    env["XDG_RUNTIME_DIR"] = tempfile.mkdtemp(prefix="aide-check-")


def start(*command):
    return hidden_screen.start(env, "target/release/terminal-test", "--size", SIZE, *command)


def shot(name):
    hidden_screen.shot(env, name)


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
