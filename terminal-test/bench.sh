#!/bin/sh
# Measures the terminal on a private virtual display. Usage: ./bench.sh [flood|tui|typing] [options]
cd "$(dirname "$0")" || exit
Xvfb :98 -screen 0 1920x1080x24 >/dev/null 2>&1 &
server=$!
sleep 0.5
name=${1:-tui}
[ $# -gt 0 ] && shift
env -u WAYLAND_DISPLAY DISPLAY=:98 timeout "${LIMIT:-30}" \
    target/release/terminal-test --bench "$name" --size 1920x1080 "$@"
kill $server
wait $server 2>/dev/null
