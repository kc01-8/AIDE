#!/bin/sh
# Runs aide/check.py against an aide that is already installed, on a hidden display.
# Usage: packaging/test.sh [CHECK...]. JOBS=1 runs one at a time, PART=2/3 the second third of them. Needs python3, Xvfb, ImageMagick, libXtst, dbus, PyGObject, dbus-python, xrandr, git and a fixed-width font.
set -eu
cd "$(dirname "$0")/../aide"
export AIDE="${AIDE:-/usr/bin/aide}"
"$AIDE" --version
mkdir -p target
# The longest first, so that none of them is left alone at the end.
[ $# -gt 0 ] || set -- scroll commands images settings keys timeline anywhere files spaces use glow first tray github review alive scenes crew agents widgets setup claims fisheye look frame
if [ -n "${PART:-}" ]; then
  n=0
  for check; do
    shift
    [ $((n % ${PART#*/} + 1)) -ne "${PART%/*}" ] || set -- "$@" "$check"
    n=$((n + 1))
  done
  echo "part $PART: $*"
fi
# Some of them measure time, so one core stays free.
jobs=${JOBS:-$(($(nproc) - 1))}
[ "$jobs" -ge 1 ] || jobs=1
[ "$jobs" -le 4 ] || jobs=4
logs=$(mktemp -d)
trap 'rm -rf "$logs"' EXIT
export logs
# Each has a display of its own. What it says is shown in one piece when it is done.
printf '%s\n' "$@" | xargs -P "$jobs" -I{} sh -c '
  timeout 180 python3 check.py {} > "$logs/{}" 2>&1 || touch "$logs/{}.failed"
  if grep -q "^FAIL" "$logs/{}"; then touch "$logs/{}.failed"; fi
  { echo "== {}"; cat "$logs/{}"; } > "$logs/{}.out"
  cat "$logs/{}.out"'
failed=
for check; do [ ! -e "$logs/$check.failed" ] || failed="$failed $check"; done
[ -z "$failed" ] || { echo "failed:$failed"; exit 1; }
