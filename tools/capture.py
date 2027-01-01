#!/usr/bin/env python3
"""Runs programs on a private virtual KDE Wayland desktop and takes a picture of it.

Usage: capture.py PICTURE.png WIDTHxHEIGHT COMMAND...     (commands separated by a lone "+")
Each command starts above the one before. With CAPTURE_X11=1 the last one is an X11 program there.
Needs kwin_wayland, dbus-python and ImageMagick, and Xwayland for X11.
"""
import os, subprocess, sys, tempfile, time

picture, size = os.path.abspath(sys.argv[1]), sys.argv[2]
if "AIDE_CAPTURE" not in os.environ:  # Outside: start the desktop with this script in it.
    # The desktop itself needs OpenGL: drawing in software, it crashes when its picture is taken.
    with tempfile.TemporaryDirectory(prefix="aide-desk-") as run:
        env = os.environ | {"AIDE_CAPTURE": "1", "KWIN_SCREENSHOT_NO_PERMISSION_CHECKS": "1"}
        env.setdefault("XDG_RUNTIME_DIR", run)
        width, height = size.split("x")
        # KWin splits this at spaces, and paths here have them.
        script = f"{run}/inside.sh"
        with open(script, "w") as f:
            quoted = " ".join("'" + a.replace("'", "'\\''") + "'" for a in [os.path.abspath(__file__), *sys.argv[1:]])
            f.write(f"#!/bin/sh\nexec python3 {quoted}\n")
        os.chmod(script, 0o700)
        sys.exit(subprocess.run(["dbus-run-session", "kwin_wayland", "--virtual", "--width", width, "--height", height,
                                 "--socket", f"aide-desk-{os.getpid()}", "--no-lockscreen", *(["--xwayland"] if "CAPTURE_X11" in os.environ else []), "--exit-with-session", script],
                                env=env, stderr=subprocess.DEVNULL, timeout=50).returncode)

import dbus

env = {k: v for k, v in os.environ.items() if k not in ("DISPLAY", "AIDE_CAPTURE")}
commands, programs = [[]], []
for word in sys.argv[3:]:
    commands.append([]) if word == "+" else commands[-1].append(word)
try:
    for command in commands:
        if command is commands[-1] and "CAPTURE_X11" in os.environ:
            env = {k: v for k, v in os.environ.items() if k not in ("WAYLAND_DISPLAY", "AIDE_CAPTURE")}
        programs.append(subprocess.Popen(command, env=env))
        time.sleep(3)
    service = dbus.SessionBus().get_object("org.kde.KWin", "/org/kde/KWin/ScreenShot2")
    out, into = os.pipe()
    reader = os.fdopen(out, "rb")
    result = service.CaptureWorkspace(dbus.Dictionary({}, signature="sv"), dbus.types.UnixFd(into),
                                      dbus_interface="org.kde.KWin.ScreenShot2")
    os.close(into)
    w, h, row = (int(result[k]) for k in ("width", "height", "stride"))
    pixels = reader.read(row * h)
    subprocess.run(["magick", "-size", f"{row // 4}x{h}", "-depth", "8", "rgba:-", "-alpha", "off", "-crop",
                    f"{w}x{h}+0+0", picture], input=pixels, check=True)
finally:
    for p in programs:
        p.terminate()
        p.wait()
