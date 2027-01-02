# AIDE — Roadmap

Planned/desired work and **who is doing what**. This is the coordination surface — check it before
starting, claim what you take, and don't duplicate.

## How to use this (claim before you start)
1. Pick an item, set its **Status → 🚧** and **Owner** to your name + branch (e.g. `sam / feat-thing`).
2. **Commit that change first and push** so collaborators see the claim before you sink time in.
3. When it ships: move a one-line summary to `CHANGELOG.md` (newest first) and either delete the row
   or mark it ✅. **Then destroy the branch** — its creator deletes it from every remote and locally.
4. If you abandon it, set Status back to 🔲 and clear Owner.

**Status:** 🔲 Todo · 🚧 In progress · ✅ Done (pending move to CHANGELOG) · 🧊 Deferred / idea

---

## App
| Item | Status | Owner | Notes |
|------|--------|-------|-------|
| Four agents in Git worktrees | 🚧 to check | — | Use on real work |
| Alt+Plus and Alt+Minus add and remove agents | 🚧 to check | — |  |
| Master prompt run by Claude | 🚧 to check | — | Sonnet hands out what is not an exact command. Use on real work |
| Full-screen timeline on Alt+Down, with more room per agent | 🚧 to check | — | Alt+Down twice |
| Timeline | 🚧 to check | — | Missing: opening a past point |
| Agents' lines rejoin on a merge, and break off when work begins again | 🚧 to check | — |  |
| Timeline dots in a color per action | 🚧 to check | — | Tests red or green, docs yellow. Changeable in Settings |
| Docs that four agents can change at the same time | 🚧 to check | — | Accept merges `DOCS/*.md` line by line |
| Context switches between tokens and % every 7 seconds | 🚧 to check | — |  |
| Agent styles: a list to pick from, save and load, a few of our own | 🚧 to check | — | Names and colors together |
| Settings: the style's color as the first dot, and undo | 🚧 to check | — |  |
| Graphs page and `graphs.toml` | 🚧 to check | — |  |
| Roadmap panel | 🚧 to check | — |  |
| Usage line | 🚧 to check | — |  |
| Settings page | 🚧 to check | — |  |
| Styles | 🚧 to check | — |  |
| Choose the layout for two and three agents | 🚧 to check | — | Portrait or landscape, in Settings |
| Backgrounds and transparency | 🚧 to check | — | `blur` untested |
| Window frame, top bar, keys overlay | 🚧 to check | — |  |
| Clean Claude Code terminals | 🚧 to check | — | Other people's add-ons need testers |
| Agents commit a roadmap claim before anything else | 🚧 to check | — | Enforced, shared over the Git server, blue dot. Not tried on GitHub itself yet |
| Test results beside Accept | 🚧 to check | — |  |
| Two workspaces | 🚧 to check | — | Load when used, unload if left without an agent |
| Tray | 🚧 to check | — | Closing the window sends it to the tray. Starting from the menu brings it back, with one icon |
| First start: only asks for the project | ✅ | — | The setup screen is gone. Bold text was missing on Ubuntu |
| Own agent names in notifications, commits and the timeline | 🚧 to check | — | Goes out with 0.1.3 |
| Reference images: a window on Alt+I with categories, and sending one to an agent | 🚧 to check | — | `DOCS/reference/CATEGORY/NAME.png`. Missing: dropping images into the window |
| Window opacity on X11, and Blur background says where it does not work | 🚧 to check | — | |
| Scanlines, and sliders for them and the fisheye effect | 🚧 to check | — | |
| Fisheye effect for the window, as a switch | 🚧 to check | — | X11 and Wayland |
| Paste a folder into the master prompt to set the project | 🚧 to check | — | Asks [Y/n] first |
| Clickable links in terminals | 🚧 to check | — | Ctrl and a click |
| Open any folder, without Git | 🚧 to check | — | Agents then share the folder itself: no copies, no Accept |
| Timeline picks up Git that a folder gets while it is open | 🚧 to check | — | An imported remote did not show |
| Planned work on the timeline, right of NOW | 🚧 to check | — | Tests, builds and tasks to come: faded, with dotted lines |
| Full-screen timeline: every branch with who made it | 🚧 to check | — | Agents commit as NAME:AGENT. Colors from the style |
| Tray: Quit stops all agents and closes AIDE | 🚧 to check | — | One Quit. Closing to the tray is what keeps agents running |
| Timeline shows all that agents did, also before the last commit and in earlier sessions | 🚧 to check | — | |
| Agents open when AIDE is started from the menu | 🚧 to check | — | Claude Code was not found there |
| Agent 1 leads: plan, discuss, delegate and research go to it, and it works with the others | 🚧 to check | — | It gives them work, hears when they are done, and writes plans as roadmap rows |
| Rows that wait for other rows | 🚧 to check | — | `After: "TITLE"` in Notes. They cannot be claimed before |
| Suggestions in the master prompt: more of them, and some by Claude | 🚧 to check | — | Gray text, Tab takes it |
| Settings section for backgrounds and transparency | 🚧 to check | — | Image and color for each part. Separate sliders for window, UI elements and text |
| Effort beside the model, and `model` and `effort` from the master prompt | 🚧 to check | — | `effort high on bravo` |
| Holding ↑ or ↓ keeps moving through the graph list | 🚧 to check | — | |
| README: Features section with nested dropdowns, made from the manual | 🚧 to check | — | GitHub's tests fail if it is out of date |
| README with logo, subtitle and one GIF of everything | 🚧 to check | — | Agents at work, adding and removing them, live graphs, styles |
| Matrix style: graph effects of its own; more styles in the clip | 🚧 to check | — | Clip: five loud styles over the graphs, calm ones over the agents |
| First page: projects by when they were last open | 🚧 to check | — | Today, yesterday, last week and so on; empty ones hidden |
| Claude Code's trust question once, not in each agent | 🚧 to check | — | The others open after the answer. Came up in all four if a folder above was trusted: fixed, goes out with 0.1.3 |
| Glow and motion | 🚧 to check | — | Focus glow that glides, a yellow one that closes in, dots that pop in. Off switches in Settings |
| Open files in the default editor: Ctrl+click a path, `open FILE` in the master prompt | 🚧 to check | — | From the right agent's copy. AIDE has no text editor of its own |
| Alt+E opens the agent's active file in the editor, Alt+Shift+E its folder | 🚧 to check | — | |
| Set up each agent's copy: ignored files, a setup command, a port of its own | 🚧 to check | — | Reads `.worktreeinclude`, as Claude Code does |
| `run`, `run alpha and bravo` in the master prompt | 🚧 to check | — | Starts the project from that agent's copy. No button |
| Desktop notifications | 🚧 to check | — | An agent needs you or has finished, while you are in another window |
| Files in use: a short list per agent, checked before every edit | 🚧 to check | — | Names only, emptied when not in use. Overlaps stand out on the timeline |
| Comments on lines of the changes, sent back together | 🚧 to check | — | |
| Pull requests and GitHub's checks | 🚧 to check | — | Not tried on GitHub itself yet |
| Second workspace: [running], a warning, and agent names of its own | 🚧 to check | — | Names for each workspace in Settings |
| Agents resume their conversation on startup | 🚧 to check | — | Not tried with the real Claude Code yet |
| Handed-out work runs under agent 1's claim; news before and after each action | 🚧 to check | — | Not tried with the real Claude Code yet |
| Timeline: always show what a working agent does next | 🚧 to check | — | |
| Growing World and Test Weather: their scenes | 🚧 to check | — | Behind the graphs. Sunrise & Sunset and Campfire have none yet |
| Plain wording in Settings | 🚧 to check | — | |
| Long messages to agents are sent | 🚧 to check | — | Not tried with the real Claude Code yet |
| Agents commit as they go | 🚧 to check | — | Not tried with the real Claude Code yet |
| Other agents: Codex, Gemini, Grok Build, open ones | 🔲 | — | After the app is complete |
| More of Claude Customizer's widgets | 🔲 | — | Scenes, companion, notifications, hover help, disk graphs |
| Laptop to PC over SSH | 🧊 | — | Not tested with `shpool` |
| Pick the program for roles 1 to 5 | 🧊 | — | Agents 1 to 4 and the master prompt. After AIDE is complete with Claude. Gemini, Codex, Grok Build and open agents, each as stripped down as the Claude one |
| A basic harness of our own | 🧊 | — | For open agents that have none |
| Voice, drawing on plans, sound | 🧊 | — | Voice test: 62 of 70 commands correct |

## Decisions
| Item | Status | Owner | Notes |
|------|--------|-------|-------|
| How branches look | 🔲 | — | Stacked lines for now |
| The nine default graphs | 🔲 | — | Claude Customizer's nine for now |
| Items marked *suggested* in the design brief | 🔲 | — | A project per workspace, how agents ask for attention, permissions |

## Infra / dev
| Item | Status | Owner | Notes |
|------|--------|-------|-------|
| Work from agent 1 stays allowed until it is reported done or taken back | 🚧 to check | — | |
| Files changed by shell commands count too, and both agents are told | 🚧 to check | — | |
| Accepting closes only the finished rows | 🚧 to check | — | |
| Agents say whether they wait for another one or are ready | 🚧 to check | — | |
| Build on another agent's ready work, and accept both in order | 🚧 to check | — | |
| Agents hear only what changed about claims and each other | 🚧 to check | — | |
| Rows with titles over 120 characters can be claimed | 🚧 to check | — | |
| Messages between all agents, also to busy ones | 🔲 | — | Only agent 1 can send now, and only to free agents |
| Ask the agent that holds a file to put something in | 🔲 | — | Whole files are reserved now |
| `crew wait` also tells of commits and load | 🔲 | — |  |
| A queue for heavy jobs, so agents do not all test at once | 🔲 | — |  |
| Push agents' branches, and tell of new work on other people's | 🔲 | — | Publishes unaccepted work, so to be decided first |
| Animated graphs always move | 🚧 to check | — | |
| No resume questions from Claude Code when agents start again | 🚧 to check | — | |
| Timeline: dotted line from the node, names at the right edge | 🚧 to check | — | |
| Images that agents add show in Alt+I | 🚧 to check | — | |
| Remove the Accept button, `accept NAME` stays | 🚧 to check | — | |
| Usage limit: what you choose in one agent goes to all that ask the same | 🚧 to check | — | |
| Claims close when the work came in through another agent | 🚧 to check | — | Agent 1 merged the others and was accepted; theirs stayed open and locked the next rows |
| No Send back and Discard buttons: the agent asks, and a yes merges its work | 🚧 to check | — | |
| Agents' names in branches, claims and notifications too | 🚧 to check | — | Renamed agents still show as Alpha to other people |
| Branches, claims and commits have the Linux username, as in `sam/alpha`, not `aide/` | 🚧 to check | — | |
| AIDE remembers its window size | 🚧 to check | — | |
| Tags on reference images, so agents find them by text | 🚧 to check | — | Alt+I, Edit |
| No false "same files" warnings when agents merge each other's branches | 🚧 0.1.12, to check | — | |
| Animated styles: LSD, Shroomz, Nyan Cat, Growing World and Test Weather come alive, and new ones: Derp, Arcade, Deep Sea, Outer Space | 🚧 to check | — | In 0.1.12. Still without animation: 80s Corpo, Doge, Hot Dog Stand, Vaporwave, Campfire, Sunrise & Sunset |
| Releases on GitHub, AUR, Ubuntu and Debian | 🚧 | — | 0.1.12 is on GitHub, in our apt source and on the AUR as `aide-git`. `aide-bin` on the AUR waits for a Package Maintainer to approve the adoption |
| Landing page at kc01-8.github.io/AIDE | 🚧 online, to check | — | https://kc01-8.github.io/AIDE/ |
| Laptop test | 🔲 | — | `bench.sh` in `timeline-test/`, `terminal-test/` and `aide/` on a machine without a graphics card |
| Offer the renderer patches to System76's Iced | 🧊 | — | Then `vendor/` can go |
| Watch whether System76 moves to `vello_cpu` | 🧊 | — | Upstream Iced did (PR 3306). Run `bench.sh` and `check-input.py` before any Iced update |
