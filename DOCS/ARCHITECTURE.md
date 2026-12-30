# AIDE — Architecture (Agent Reference)

> **Audience: AI agents / developers who need to work on this codebase without reading every file.**
> Pair this with [MODULE_MAP.md](MODULE_MAP.md) (per-file API) and [USER_MANUAL.md](USER_MANUAL.md)
> (domain concepts & end-user behavior). Keep this file current — see [README.md](README.md).

---

## 1. What it is

A Linux desktop app for directing up to four Claude Code agents per workspace, with a live timeline of the
project. The framing idea is that **attention is everything**: each item on screen must earn its place.

- **Status: pre-alpha.** Three standalone tests exist: `timeline-test/`, `terminal-test/` and `session-test/`. The app itself has not
  been started.
- Rust (edition 2024) and **System76's Iced** (`pop-os/iced`, pinned to one revision), drawn on the CPU. Upstream
  Iced replaced its CPU renderer with `vello_cpu` in November 2026; System76 still maintains the one we use.
- "AIDE" is a working name. The real name is undecided.
- The original brief is [archive/AI-Workspace-Design.md](archive/AI-Workspace-Design.md). Where it conflicts
  with these docs, these docs win.

---

## 2. Layers / structure & the hard rules

| Dir | Responsibility | State |
|-----|----------------|-------|
| `timeline-test/` | Standalone test: can Iced draw the timeline smoothly on a CPU? | built, laptop run pending |
| `terminal-test/` | One real terminal running Claude Code, drawn on the CPU | built, to be checked by hand |
| `session-test/` | Which tool can keep an agent running while the window is closed. No drawing | done, `shpool` suggested |
| `vendor/iced_tiny_skia/` | The CPU renderer from the same Iced revision, with our patch; see `vendor/README.md`. Used by both tests | |

**Planned, not built:** two programs. The *engine* runs the Claude Code sessions, Git, tests and task notes. The
*window* draws and takes keys. They talk over SSH when on different machines, and only text and events travel.

Rules for everything built here:

1. **The CPU is the baseline.** Every feature works without a graphics card.
2. **Slow work never holds up drawing.** Git, agents and tests run off the drawing thread.
3. **Draw nothing when nothing changes.** Idle CPU use is about 0%.
4. **Claude Code runs unmodified,** and the connection to it lives in one place.
5. **Looking at the past never changes the user's files.**
6. **Nothing an agent makes joins the project until the user accepts it.** Accepting never pushes.

---

## 3. Key invariants

- **The timeline widget owns its state** (`State` in `timeline.rs`, kept in Iced's widget tree). The camera is the
  only thing that moves, and all input goes through `Camera`.
- **Frames are requested only while something moves.** `State.animating` is the switch. Leaving it on breaks the
  0% idle target.

---

## 4. Conventions

- **Red and green mean failing and passing only.** Never use them as decoration or branch colours.
- **Agents keep fixed places.** Renaming changes a label, never a position or a key.
- **Dragging follows the hand exactly.** Springs act only after release, and any animation can be interrupted.

---

## 5. Data flow

`timeline-test`: `git log` → `history::load` → `history::arrange` (branch lines and lanes) → `Camera` picks the
view → `scene::shapes` lists what is visible at that zoom → `paint::on_canvas` (default) or `paint::Tiles` draws it.
Names and dates go through `paint::Words`.


`terminal-test`: program → pty → `alacritty_terminal` parses it on its own thread into `Session.term` → `Proxy` sends
at most one wake-up until the next frame → `Terminal::read_screen` copies the visible cells to `Look`s and frees the
lock → `Painter::row` turns each row into an image, or finds it already drawn → Iced places the images.
Input goes back through `keys::encode`, `keys::paste` or `keys::mouse` → `Session::send`.

---

## 6. Storage & external services

`timeline-test` only reads a Git repository, through the `git` program. It writes nothing and uses no network.
`terminal-test` stores nothing itself; the program it runs does as it likes. With `--keep`, `shpool` holds the sessions:
one background process for all of them, with its socket and settings in `$XDG_RUNTIME_DIR/aide/`. They end with the
program, or when the PC restarts. `shpool` comes from cargo, version 0.11.8 tested, Apache 2.0.

---

## 7. Known quirks

- **Iced's CPU renderer repaints overlapping changes again and again.** Every changed label or image is its own
  dirty area, and only some get merged. One panned frame made 16 areas and took about 120 ms. The fix is in
  `Timeline::draw`: the layer's height changes by up to 0.064 px with each new picture, which makes Iced repaint the
  layer once, as a whole. Any widget with many moving parts needs this.
- **Placing text is slow, letter by letter,** at about 0.1 ms per label. `paint::Words` draws each text once as an
  image.
- **Placing an image costs about 5 ns a pixel on the test PC, even where it is blank.** Trim images to their content.
- **Iced's canvas `Cache` stores shapes, not pixels,** so on the CPU it saves no drawing.
- **Tiles lost to plain drawing** once the three points above were fixed, against the brief's assumption. They stay
  behind `--tiles` for comparison.
- **Within one Iced layer the CPU renderer draws quads, then shapes, then images, then text.** Anything that
  must sit above an image needs its own layer (`with_layer`).
- **Image positions are cut down to whole pixels,** so `place` in `timeline.rs` aims 0.1 px inside the right one.
  Without that, gaps appear between tiles.
- **Placing images needs our patch for terminals.** Unpatched, a full 1080p redraw takes 16 ms; with it, 7 ms.
- **Terminal rows are cached by content, not position,** so scrolling redraws nothing but new rows. Everything that
  changes how a cell looks must be in `Look`, or stale rows appear.
- **Line, block and braille characters are drawn in `boxes.rs`,** because fonts leave gaps between cells and draw
  unset braille dots. `⏺` is shown as `●`, since most systems only have it as an emoji.
- **Started from inside Claude Code, the app drops the inherited session variables** (`forget_outer_session`), so the
  new session does not think it belongs to the old one.
- **Programs may set the clipboard but not read it.** It could hold a password.
- **The Iced revision is written in three places:** both tests' `Cargo.toml` and `vendor/iced_tiny_skia/Cargo.toml`.
  They must match, or two copies of Iced get built and nothing fits together.
- **Iced needs its `winit` feature named** in System76's version, or `run` does not exist. Space arrives as the
  character `" "`, not as a named key.
- **`perf` is not permitted on the development PC.** Time things in code instead.
- **Connectors crossing more than 4 lanes are drawn as stubs** (`scene::REACH`), for clarity and speed.

---
- **shpool's default engine loses things on reconnecting** (styles, links, special keys). `session_restore_engine = "vterm"`
  does not. It is labelled experimental.
- **shpool reads `{...}` in a command as its own placeholder.** Pass JSON settings to Claude Code as a file.
- **`shpool attach` with an unknown name starts a plain shell.** Check `shpool list` before reconnecting.
- **Start a program only once the window's real size and scale are known.** A size change while shpool restores the screen
  garbles it.
- **Left on an empty Claude Code prompt opens the list of all agents** and moves the session to the background, in any
  terminal. `disableAgentView: true` in a `--settings` file prevents it. It also turns off `claude attach`.

## 8. Build / run / test

```bash
cd timeline-test
cargo build --release
cargo test && cargo clippy
target/release/timeline-test REPO          # try it by hand
./bench.sh REPO                            # measure on a hidden display (needs Xvfb)
taskset -c 0-1 ./bench.sh REPO             # the same, limited to two cores

cd terminal-test                           # build and test the same way
target/release/terminal-test               # runs claude; --help lists the options
./bench.sh tui                             # or: flood, typing
./check-input.py shell                     # or: page, claude. Real keys and mouse, saves screenshots
```

### Results, 2026-12-28, on System76's Iced with our patch

Ryzen 7 5800X3D limited to two cores, drawing on the CPU, 1920x1080. Work per frame in ms; 60 frames a second allows
16.7. The timeline shows 9,589 commits on 426 lanes.

| | X11 median | X11 p99 | Wayland median | Wayland p99 |
|---|---|---|---|---|
| Timeline, dragging | 2.5 | 3.1 | 3.0 | 4.0 |
| Timeline, zooming (its worst part) | 2.9 | 4.8 | 3.1 | 5.4 |
| Terminal, typing | 0.9 | 1.2 | 0.9 | 1.0 |
| Terminal, fast output | 3.1 | 4.9 | | |
| Terminal, every letter changing on every frame | 7.0 | 11.1 | 7.4 | 9.6 |

Key press to the start of the frame showing it: median 0.9 ms on X11 and 2.3 ms on Wayland, p99 under 4 ms. Drawing and
showing that frame comes on top. Idle CPU 0.00%. Wayland was a nested KWin and kept a steady 16.7 ms between frames.

**Not yet measured:** a real laptop, and busy terminals beside the timeline.

### Which tool keeps agents running, 2026-12-29
`cd session-test && ./run.sh check|programs|claude|speed [TOOL...]`. Needs tmux 3.8a and shpool 0.11.8, or `TMUX_BIN` and
`SHPOOL_BIN`. A game was using about eight cores during the speed runs.

| | shpool, `vterm` | shpool, default | tmux, control mode | tmux | Claude Code's service |
|---|---|---|---|---|---|
| Checks passed, of 15 | 15 | 11 | 13 | 7 | 13 |
| Fails | nothing | looks and keys after reconnecting | special keys after reconnecting | special keys, history | history, Ctrl+Z closes the view (shell jobs) |
| Key to screen, median (direct: 0.11 ms) | 0.22 ms | 0.27 ms | 0.38 ms | 0.31 ms | 0.50 ms |
| 100,000 lines (direct: 0.27 s) | 0.88 s | 0.44 s | 0.67 s | 0.78 s | 0.32 s |
| Memory, one session | 6 MB | 23 MB | 3 MB | 3 MB | 111 MB |

With the real Claude Code, `shpool` (`vterm`) passes everything: Shift+Enter, resizing, the same screen and keys in a new
window. In Claude Code's service, resizing and Shift+Enter work too, but Left always opens the list of all agents.
Not tested: SSH, long runs, and two windows on one session.
