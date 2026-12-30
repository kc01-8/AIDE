# AIDE — User Manual

> **Audience: humans using AIDE.** This is the reference for the domain and for observable
> behavior — what things mean and how to use them. It is authoritative on *behavior and domain*, not on
> code structure (that's [ARCHITECTURE.md](ARCHITECTURE.md) / [MODULE_MAP.md](MODULE_MAP.md)).
> Keep it current — see [README.md](README.md).

The app does not exist yet. Only the two tests can be run.

## Part I — Concepts

- **Branch line:** one row on the timeline. The main branch is the top row and others stack below it.
- **Milestone, task, commit:** a tagged commit, a merge, and any other commit. Zooming out hides commits
  first, then tasks.
- **Now:** the right-hand end of history.

<!-- TODO(human): the ideas behind agents, workspaces and accepting work, in your own words, once built. -->

## Part II — The timeline test

Build it with `cargo build --release` in `timeline-test/`, then run `target/release/timeline-test REPO` on any Git
repository. It only reads the repository.

| Do this | To |
|---|---|
| Drag sideways, or ← → | Move through time |
| Drag up or down, or ↑ ↓ | Change branch. Past halfway it snaps on; short of that it springs back |
| Wheel, or + and - | Zoom |

The number in the corner is the milliseconds of work the last frame took. Below 16.7 is 60 frames a second.
`--bench` runs a scripted test, prints the figures and closes. Quiet periods are compressed, so equal distances are
not equal times. A short stub means the branch joins a line too far away to draw.

## Part III — The terminal test

Build it with `cargo build --release` in `terminal-test/`, then run `target/release/terminal-test`. It starts Claude
Code in the current folder. Give a program to run that instead, such as `terminal-test bash`.

| Do this | To |
|---|---|
| Drag, double-click, triple-click | Select text, a word, a line. Selecting copies for the middle button |
| Ctrl+Shift+C, Ctrl+Shift+V | Copy, paste |
| Middle button, Shift+Insert | Paste the last selection |
| Wheel, Shift+PageUp and PageDown | Scroll back |
| Hold Shift with the mouse | Select even when the program uses the mouse |

To keep Claude Code running when the window closes, give it a name: `terminal-test --keep alpha`. Run the same command to
open it again. It ends when you leave Claude Code (`/exit`) or restart the PC. If that name is already open in another
window, that window closes. This needs shpool: `cargo install shpool`.

`--help` lists the options for font, text size and folder. Links cannot be clicked yet.
