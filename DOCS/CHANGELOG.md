# AIDE — Change Log

> Record of changes. Newest first. Keep this updated whenever behavior, APIs, files, or known issues
> change — see [README.md](README.md).
>
> **Archival rule:** keep this file under **500 lines**. When it exceeds 500, cut the oldest entries
> (keep the most recent ~6 months) into `DOCS/archive/CHANGELOG-archive-NN.md` (zero-padded,
> incrementing: `-01`, `-02`, …). Leave a pointer line under this header:
> `Older entries: [archive/CHANGELOG-archive-01.md].` Never delete history — move it. Do the cut as
> its own commit so diffs stay readable.

<!-- Older entries: none archived yet. -->

---

## 2026-12-29 — Close the window, keep the agent

- **Added `terminal-test --keep NAME`.** The program keeps running when the window closes or crashes, and the same name
  opens it again. Needs `cargo install shpool`.
- **Kept Claude Code sessions have `disableAgentView` on,** so Left no longer leads to the list of all agents.

## 2026-12-29 — Tested what can keep agents running

- **Added `session-test/`,** which puts tmux, shpool and Claude Code's own background service through the same checks.
- **`shpool` with its `vterm` engine passes everything,** also with the real Claude Code, and adds about 0.1 ms per key.

## 2026-12-28 — Switched to System76's Iced

- **Both tests now use `pop-os/iced`,** pinned. Upstream Iced dropped the CPU renderer we rely on; System76 maintains it.
- **Terminal speed is unchanged.** The timeline is slower, 4.8 ms (5.4 on Wayland) instead of 3.3 in its worst part, of 16.7
  allowed.
- **Added `terminal-test/check-input.py`,** which checks typing, copy, paste, scrolling and looks with real input.

## 2026-12-28 — One real terminal

- **Added `terminal-test/`:** Claude Code, or any program, in a terminal drawn on the CPU. Colours, scrolling, copy and
  paste, mouse, input methods, and Shift+Enter for a new line.
- **A key press reaches a frame in about 2 ms,** 600,000 lines pass in 1.3 s, and idle CPU is 0%.
- **Added `vendor/iced_tiny_skia`,** a patched copy of Iced's CPU renderer. It makes full redraws over twice as fast.

## 2026-12-28 — Timeline test

- **Added `timeline-test/`:** real Git history as stacked branch lines in Iced, drawn on the CPU, with dragging,
  snapping, zoom and a scripted measurement (`bench.sh`).
- **It holds 60 frames a second on the PC limited to two cores,** with idle CPU at 0%. A laptop run is still to do.
- **Found and worked around slow repainting in Iced,** which had made frames take about 120 ms.
- **Plain drawing beat tiles,** so it is the default. Tiles stay behind `--tiles`.

## 2026-12-28 — Docs system initialized

- Scaffolded `DOCS/` (ARCHITECTURE, MODULE_MAP, USER_MANUAL, CHANGELOG, ROADMAP) and `CLAUDE.md`
  via the docs-system plugin's `/docs-init`.
- **Design brief archived** as `DOCS/archive/AI-Workspace-Design.md`. Its plan and open decisions now live in ROADMAP.

<!-- Entry format: `## YYYY-MM-DD — Short title`, then bullets. Lead each bullet with the **bold
     essence** of the change; include renamed/new public symbols by name so MODULE_MAP diffs are
     traceable. Group same-day related changes under one heading. -->
