#!/bin/sh
# Runs the measurement on a private virtual display, so nothing appears on screen.
# Usage: ./bench.sh REPO [timeline-test options]
cd "$(dirname "$0")" || exit
Xvfb :97 -screen 0 2560x1440x24 >/dev/null 2>&1 &
server=$!
sleep 0.7
env -u WAYLAND_DISPLAY DISPLAY=:97 timeout "${LIMIT:-40}" target/release/timeline-test "$@" --bench
kill $server
