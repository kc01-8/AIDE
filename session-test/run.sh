#!/bin/bash
# Usage: ./run.sh check|programs|claude|speed [TOOL...]. Checks run side by side, speed one at a time.
cd "$(dirname "$0")" && cargo build --release -q || exit 1
test=$PWD/target/release/session-test out=$PWD/target/results what=$1; shift
tools=("$@"); [ $# = 0 ] && tools=(direct tmux tmux-control shpool shpool-vterm claude)
mkdir -p "$out"; cd .. # Claude Code only starts in a folder you have trusted.
for t in "${tools[@]}"; do case $what in
  check) [ "$t" = direct ] || for s in app shell; do timeout 75 "$test" check "$t" $s >"$out/$t-$s.txt" 2>&1 & done;;
  claude) timeout 75 "$test" claude "$t" >"$out/$t-claude.txt" 2>&1 & ;;
  programs) [ "$t" = direct ] || timeout 75 "$test" $what "$t" >"$out/$t-$what.txt" 2>&1 & ;;
  speed) timeout 60 taskset -c 0-1 "$test" speed "$t";;
esac; done; wait
case $what in speed) ;; check) cat "$out"/*-{app,shell}.txt;; *) cat "$out"/*-$what.txt;; esac
