# CLAUDE.md — AIDE

Guidance for Claude Code (and humans) working in this repo. Solo project, GPL 3.
Read this, then the docs below, before changing code.

## Read first
All real documentation lives in **`DOCS/`** — keep it current as you work.
- **`DOCS/README.md`** — doc index + maintenance rules.
- **`DOCS/ARCHITECTURE.md`** *(agent)* — structure, hard rules, conventions, known quirks, build/run/test.
  **Start here.**
- **`DOCS/MODULE_MAP.md`** *(agent)* — per-file public API.
- **`DOCS/USER_MANUAL.md`** *(human)* — concepts and end-user behavior.
- **`DOCS/CHANGELOG.md`** — what changed (newest first).
- **`DOCS/ROADMAP.md`** — planned work, open decisions, what is in progress.
- **`DOCS/archive/AI-Workspace-Design.md`** — the original design brief. Never edit it.

## Hard rules (see ARCHITECTURE.md for detail)
1. **The CPU is the baseline.** Every feature works without a graphics card. Measure drawing changes with `bench.sh`.
2. **Slow work never holds up drawing.** Git, agents and tests stay off the drawing thread.
3. **Draw nothing when nothing changes.** Ask for frames only while something moves; idle CPU stays about 0%.
4. **A widget with many moving parts repaints as one area.** See the first quirk in ARCHITECTURE section 7.
5. **Red and green mean failing and passing only.**
6. **Looking at history never changes the user's files,** and Claude Code itself runs unmodified.
7. **Changes in `vendor/` are marked `AIDE`** and listed in `vendor/README.md`.
8. **We use System76's Iced, pinned.** Before changing the revision or adding a library, check where its project is
   heading, not just its latest release.

## Build / run / test
```bash
cd aide
cargo build --release && cargo test && cargo clippy
target/release/aide PROJECT                # opens all four agents; --help lists the options
./check.py use                             # or: claims, files, review, github, timeline, commands, widgets, settings, scroll, keys, frame, agents, look, spaces, tray, setup, first, glow, scenes, anywhere, images, fisheye, alive, clear. Real keys and mouse, saves screenshots
taskset -c 0-1 ./bench.sh agent images     # or: tui, flood, typing; plain, images or fisheye

cd timeline-test
cargo build --release
cargo test && cargo clippy
target/release/timeline-test REPO          # try it by hand
./bench.sh REPO                            # measure on a hidden display (needs Xvfb)
taskset -c 0-1 ./bench.sh REPO             # the same, limited to two cores

cd terminal && cargo test                  # the terminal itself, used by aide and terminal-test
cd terminal-test                           # the same terminal alone
target/release/terminal-test               # runs claude; --help lists the options
./bench.sh tui                             # or: flood, typing
target/release/terminal-test --keep alpha  # stays running when the window closes; needs shpool
./check-input.py shell                     # or: page, claude, keep. Real keys and mouse, saves screenshots

cd session-test
./run.sh check shpool-vterm                # or: programs, claude, speed. Needs shpool, tmux
```
Gitignored / per-machine (each clone recreates): `*/target/`

## Working together
- **Remote:** https://github.com/kc01-8/AIDE
- **Code change ⇒ doc change in the same commit:** new/renamed public symbol or file → `MODULE_MAP.md`; new
  behavior/quirk/dependency → `ARCHITECTURE.md`; any of the above → a `CHANGELOG.md` entry (newest first).
- **Something users see changed ⇒ update `USER_MANUAL.md` Part II, then run `tools/readme_features.py`.** It makes the README's
  Features section from that part. Never edit that section by hand; GitHub's tests fail if it is out of date.
