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
