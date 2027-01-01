#!/bin/sh
# Runs aide/check.py against an aide that is already installed, on a hidden display.
# Usage: packaging/test.sh [CHECK...]. Needs python3, Xvfb, ImageMagick, libXtst, dbus, PyGObject, dbus-python, xrandr, git and a fixed-width font.
set -eu
cd "$(dirname "$0")/../aide"
export AIDE="${AIDE:-/usr/bin/aide}"
"$AIDE" --version
mkdir -p target
failed=
[ $# -gt 0 ] || set -- agents use commands crew widgets settings keys frame look timeline claims files review github spaces tray setup first glow scenes anywhere images fisheye scroll
for check; do
  echo "== $check"
  if ! out=$(timeout 180 python3 check.py "$check" 2>&1) || echo "$out" | grep -q '^FAIL'; then failed="$failed $check"; fi
  echo "$out"
done
[ -z "$failed" ] || { echo "failed:$failed"; exit 1; }
