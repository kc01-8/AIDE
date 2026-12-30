# AIDE — Roadmap

Planned/desired work and **who is doing what**. This is the coordination surface — check it before
starting, claim what you take, and don't duplicate.

## How to use this (claim before you start)
1. Pick an item, set its **Status → 🚧** and **Owner** to your name + branch (e.g. `kc / feat-thing`).
2. **Commit that change first and push** so collaborators see the claim before you sink time in.
3. When it ships: move a one-line summary to `CHANGELOG.md` (newest first) and either delete the row
   or mark it ✅. **Then destroy the branch** — its creator deletes it from every remote and locally.
4. If you abandon it, set Status back to 🔲 and clear Owner.

**Status:** 🔲 Todo · 🚧 In progress · ✅ Done (pending move to CHANGELOG) · 🧊 Deferred / idea

---

## First version (riskiest first)
| Item | Status | Owner | Notes |
|------|--------|-------|-------|
| 1. Timeline test on the CPU | 🚧 to check | kc / main | Passes on the PC: slowest 1% of frames at most 5.4 ms of 16.7. Left: run it on a laptop, and judge the feel by hand. Then Iced (System76's version) is confirmed |
| 2. One real terminal | 🚧 to check | kc / main | Built in `terminal-test/` and fast on the PC. Left: use it for real work, and run it on a laptop. Clickable links are missing |
| 3. Engine and window split | 🚧 tool tested | kc / main | `shpool` passes all checks in `session-test/`, so we don't need our own engine for this. Next: use it from the terminal, on one computer, then laptop to PC over SSH |
| 4. Four agents | 🔲 | — | Fixed corners, each in its own Git worktree |
| 5. Live timeline | 🔲 | — | Fed by agents, tests and Claude Code hooks |
| 6. Accept, Send back, Discard | 🔲 | — | Discard always asks first |
| 7. Master prompt and tray | 🔲 | — | Quick command list, "stop everything" |

## Decisions to make
| Item | Status | Owner | Notes |
|------|--------|-------|-------|
| Step 3: who keeps the agents running | 🔲 | kc | Suggested after testing: `shpool` with its `vterm` engine. Second choice: tmux in control mode. See ARCHITECTURE section 8 |
| The name | 🔲 | kc | "AIDE" is the folder name only |
| Key: from typing in an agent to selecting its window | 🔲 | kc | Suggested Alt+Esc, if the desktop does not use it |
| Key: stop all agents | 🔲 | kc | Must not depend on typing a command |
| How branches look | 🔲 | kc | Stacked lines are built in the timeline test, ready to judge |
| The 10 to 15 quick commands | 🔲 | kc | |
| The nine default graphs | 🔲 | kc | |
| Items marked *suggested* in the brief | 🔲 | kc | A project per workspace, how agents ask for attention, permissions |

## After the first version
| Item | Status | Owner | Notes |
|------|--------|-------|-------|
| Agents menu, graphs, extra workspaces, startup choices | 🔲 | — | Once the first version feels right |
| Keybind styles, voice, small local model, other agents, drawing on plans, sound | 🧊 | — | Parked. Voice test: 62 of 70 commands correct, not good enough |

## Infra / dev
| Item | Status | Owner | Notes |
|------|--------|-------|-------|
| Offer the image-placing patch to System76's Iced | 🧊 | — | Small, and it more than halves full redraws. Then `vendor/` can go away |
| Watch whether System76 moves to `vello_cpu` | 🧊 | — | Upstream Iced did (PR 3306, 2026-11-19). Before any Iced update, run both `bench.sh` and `check-input.py` |
| GPL 3 licence file with the author-credit term | 🔲 | — | Needed before release |
