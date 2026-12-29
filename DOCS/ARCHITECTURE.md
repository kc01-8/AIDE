# AIDE — Architecture (Agent Reference)

> **Audience: AI agents / developers who need to work on this codebase without reading every file.**
> Pair this with [MODULE_MAP.md](MODULE_MAP.md) (per-file API) and [USER_MANUAL.md](USER_MANUAL.md)
> (domain concepts & end-user behavior). Keep this file current — see [README.md](README.md).

---

## 1. What it is

A Linux desktop app for directing up to four Claude Code agents per workspace, with a live timeline of the
project. The framing idea is that **attention is everything**: each item on screen must earn its place.

- **Status: pre-alpha.** Only `timeline-test/` exists. The app itself has not been started.
- Rust (edition 2024) and Iced 0.14, drawn on the CPU. Iced is provisional until the timeline test passes.
- "AIDE" is a working name. The real name is undecided.
- The original brief is [archive/AI-Workspace-Design.md](archive/AI-Workspace-Design.md). Where it conflicts
  with these docs, these docs win.

---

## 2. Layers / structure & the hard rules

| Dir | Responsibility | State |
|-----|----------------|-------|
| `timeline-test/` | Standalone test: can Iced draw the timeline smoothly on a CPU? | built, laptop run pending |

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

---

## 6. Storage & external services

`timeline-test` only reads a Git repository, through the `git` program. It writes nothing and uses no network.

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
- **`perf` is not permitted on the development PC.** Time things in code instead.
- **Connectors crossing more than 4 lanes are drawn as stubs** (`scene::REACH`), for clarity and speed.

---

## 8. Build / run / test

```bash
cd timeline-test
cargo build --release
cargo test && cargo clippy
target/release/timeline-test REPO          # try it by hand
./bench.sh REPO                            # measure on a hidden display (needs Xvfb)
taskset -c 0-1 ./bench.sh REPO             # the same, limited to two cores
```

### Timeline test results, 2026-12-28

Ryzen 7 5800X3D limited to two cores, drawing on the CPU, a history of 9,589 commits on 426 lanes. Work per frame in ms;
60 frames a second allows 16.7.

| | Median | Slowest 1% (p99), worst part |
|---|---|---|
| X11 1920x1080 | 0.9 to 1.3 | 3.3 (zooming) |
| X11 2560x1440 | 1.2 to 2.0 | 4.4 (zooming) |
| Wayland 1920x1080, nested KWin | 1.0 to 1.4 | 3.8 (zooming), steady 16.7 ms between frames |

Idle CPU was 0.000%. **Not yet measured:** a real laptop, and busy terminals beside the timeline.
