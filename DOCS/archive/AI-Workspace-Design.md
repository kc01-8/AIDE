# AI development workspace: design writeup

2026-12-28

## Summary

A desktop app for running a software project with AI agents. You direct up to four agents at a time, see what is happening on a live timeline, and decide what gets kept. The name is still to be chosen.

**The central rule is that attention is everything.** People filter out excess anyway, so the app filters first. Every item on screen has to earn its place, and silence means things are fine.

Four rules follow from it:

- **Decisions before data.** Show what needs an answer, not everything that happened.
- **Fixed places.** Agents and workspaces never move, so finding them becomes muscle memory.
- **Hidden, not lost.** Anything filtered out can still be searched, with the reason it was hidden.
- **Some things always show:** data loss, security problems, spending, permanent changes, and an agent going beyond its task.

It is built for one person first, on Linux, then released publicly under GPL 3. It must run well on a laptop with no graphics card, including when the agents run on another PC.

Items marked *suggested* are proposals nobody has confirmed yet. Performance figures are targets, not measurements.

## The screen

One workspace fills the screen, with the timeline at the bottom and the master prompt at the top. You can swap those two.

```
 [ BLUE ]  [ violet ]  [ amber ]
┌──────────────────────────────────────────────────────┐
│ Master prompt                                        │
├──────────────────────────┬───────────────────────────┤
│ 1 Alpha                  │ 2 Bravo                   │
│   a real Claude Code     │                           │
│   session                │                           │
├──────────────────────────┼───────────────────────────┤
│ 3 Charlie                │ 4 Delta                   │
│                          │                           │
│                          │                           │
├──────────────────────────┴───────────────────────────┤
│ past ────●──────●─────────●────── NOW ┄┄┄○┄┄┄┄┄ next │
└──────────────────────────────────────────────────────┘
```

### Workspaces and agents

- There are up to three workspaces, always in the same order and colours: Blue, Violet, Amber.
- Each holds one to four agents named **Alpha, Bravo, Charlie and Delta**. The first start offers these names, numbers, or your own.
- An agent owns its corner. A neighbour may stretch over an empty corner, but nobody moves.
- Renaming changes the label, never the position or the key.
- Each window is a real, unmodified Claude Code session working on one task.
- *Suggested:* each workspace can hold a different project.

### Timeline

The timeline works like the scrubber in a video editor. The past is what happened, **Now** shows tests and agents running live, and the future shows what is queued.

- Drag sideways to move through time, and up or down to move between branches.
- Drag past halfway and it snaps to the next branch. Let go sooner and it springs back.
- Zooming out filters: you see milestones first, then tasks, then single commits.
- Looking at the past never changes your files. A separate "Work here" action opens that point in its own copy.

### Master prompt

One line that directs the whole workspace, such as "run all tests", "stop everything" or "Bravo: use CSV instead".

- Known commands run at once, without AI. The list knows the project and keeps itself up to date.
- Anything else shows its best guess, and you confirm it.
- "Stop everything" halts agents immediately and keeps their work.

### Agents menu and graphs

The agents menu lists every agent across the workspaces. The graphs page is a grid of nine, and any graph can go full screen.

One optional graph is a **node map of the project's modules**. It shows how they connect and lights up the ones agents are working on.

## Keys

They stay the same if the timeline is moved to the top.

| Key | Does |
| --- | --- |
| Alt+↑ | Go to the master prompt |
| Alt+↓ | Go to the timeline |
| Alt+← / Alt+→ | Switch workspace |
| Alt+1 to Alt+4 | Go to Alpha, Bravo, Charlie or Delta |
| ← | Open the agents menu |
| → | Open the graphs |
| Enter | Full screen the selected graph or agent, and again to go back |
| Alt+Enter | Customize it: change the graph, rename the agent |

Plain arrows and Enter only do this when you are not typing. While you type in an agent they go to Claude Code, which needs Enter to send a message.

Stopping all agents also needs its own key, so it never depends on typing a command. That key is not chosen yet.

## How work flows

Nothing an agent makes joins the project until you accept it.

1. **Give a task.** Type it to an agent directly, or aim it from the master prompt.
2. **The agent works in its own copy** of the project (a Git worktree), so agents cannot overwrite each other.
3. **Its progress appears on the timeline** as it happens, including tests that are running.
4. **It finishes, and you see the changes with their test results.** You choose one of three:
    - **Accept** adds the work to the project. It does not push it anywhere.
    - **Send back** returns it to the same agent with your note.
    - **Discard** throws it away, and always asks first.

### When an agent needs you

*Suggested.* The edge of its window lights up, its workspace gets a dot, and one line beside the master prompt shows the most important item. The dots stay visible when another window is full screen.

### What agents may do

*Suggested.* Agents follow your existing Claude Code permission settings. Pushing, deleting and spending always ask.

### History you can read

Git records what changed. The app adds a layer above it: one short Markdown note per task. Each note holds the request, the reason, what was tried and dropped, the decisions, the tests and the commits. Notes stay on your computer unless you choose to share them.

## Look and motion

The reference is [Septabee](https://cdm.link/septabee-is-here/), a music studio with a fluid, zooming interface. The qualities to borrow are a near-black background, thin bright outlines with a faint tint inside, and shape and colour that carry meaning in place of text.

**Glow means "look here".** It belongs on the timeline, workspace colours, status and switching. Terminals stay calm and sharp, because you read them for hours. Red and green are reserved for failing and passing.

Motion follows four rules:

- **Dragging follows your hand exactly.** Springs take over only when you let go.
- **Any animation can be interrupted.** You never wait for one to finish.
- **Nothing moves without a reason.**
- **Slow work never holds up drawing.** Git, agents and tests run separately from the screen.

## How it is built

The app is two programs: an **engine** that runs the agents, and a **window** that draws and takes your keys.

```
 WINDOW (laptop)                          ENGINE (PC)
┌───────────────────────┐                ┌────────────────────────┐
│ Drawing               │ keys, commands │ Claude Code sessions   │
│ Keys, master prompt   │ ─────────────▶ │ Git and tests          │
│ Tray icon             │ ◀───────────── │ Timeline, task notes   │
└───────────────────────┘  text, events  └────────────────────────┘
                             over SSH
```

On one computer both run together. From a laptop, they connect over SSH, so there is no server or account of ours. Only text and events travel, never video. If the laptop sleeps or drops off, agents carry on and you reconnect where you left off.

### Parts

| Part | Choice | Why |
| --- | --- | --- |
| Language | Rust | Fast, with low memory use |
| Interface | [Iced](https://github.com/iced-rs/iced) | Has its own CPU drawing, uses the graphics card when there is one, and allows custom effects |
| Terminal | [alacritty_terminal](https://docs.rs/alacritty_terminal), with [COSMIC Terminal](https://github.com/pop-os/cosmic-term) as a guide | A proven engine, and a GPL 3 terminal that already draws both ways |
| Timeline logic | [craft-timeline](https://github.com/storytold/craft-libs/tree/main/crates/timeline) | Zoom, scrolling and snapping, kept separate from drawing |
| Agents | The user's own Claude Code | Sign-in and plan stay with Claude Code. Its hooks feed the timeline |

Iced is confirmed only if it passes the timeline test. GPUI was set aside because no CPU drawing of its own was found, and craft-libs as a whole because it is still changing a lot.

### Fast on a CPU

The CPU is the starting point, and the default when no graphics card is found. Every feature works there.

- Redraw only the parts that changed.
- Draw each letter once, then reuse it.
- Draw the timeline in tiles, so panning mostly slides finished pieces.
- Skip hidden terminals, and group fast output into one update per frame.
- Draw nothing when nothing changes, which also saves battery.

Frames are capped to the screen's refresh rate (vsync).

| Computer | Visuals |
| --- | --- |
| Graphics card | Full glow, springs and smooth zoom |
| Integrated graphics | The same, with simpler glow |
| CPU only | No glow, short animations |

The app picks a level by timing its own frames and steps down if they run late. You can also set it yourself.

### Closing

- **Closing the window** sends it to the tray, and agents keep working. A setting can make it quit instead.
- **Quitting** stops the agents. Their files stay, and their conversations can be resumed. If any are mid-task, it asks once.
- **On a remote PC,** quitting asks whether to disconnect or stop the agents.
- **Where no tray exists,** such as standard GNOME, closing asks whether to quit or keep running.

### Licence

GPL 3. Anyone who shares a modified version must share its source too. The licence also allows an added term that keeps the author's credit in place, which this project should use.

## First version

The first version is one workspace, four agents, the timeline and "stop all". The riskiest parts come first, so a failure changes the plan early.

1. **Timeline test on the CPU.** Real Git history, dragged and zoomed on a laptop with no graphics card in use. This confirms or rules out the toolkit.
2. **One real terminal** running Claude Code, with colours, scrolling, copy and paste, and fast output.
3. **Engine and window split,** first on one computer, then from a laptop to a PC.
4. **Four agents** in fixed corners, each in its own copy of the project.
5. **Live timeline,** fed by what the agents and tests are doing.
6. **Accept, Send back and Discard.**
7. **Master prompt** with the quick command list, and the tray.

The agents menu, graphs, extra workspaces and startup choices follow once these feel right.

### How we judge it

| Measure | Target |
| --- | --- |
| CPU use when nothing is happening | About 0% |
| Dragging the timeline, CPU only | 60 frames a second |
| Typing in a terminal | Appears within 1 to 2 frames |
| Laptop disconnects | Agents keep working, and you return to the same place |
| Coming back after a break | You know what needs you within a few seconds |
| Finding an agent | You reach the right one without reading labels |

## Risks and open questions

The biggest risk is the toolkit: this design has not yet been measured drawing on a CPU.

| Risk | What we do about it |
| --- | --- |
| Iced is too slow on a CPU, or changes too much between releases | Test the timeline first, before anything depends on it |
| Four Claude Code sessions use too much memory on a small laptop | Run fewer agents there, or run them on a PC |
| A terminal mishandles something Claude Code draws | Reuse proven terminal code and test with real sessions |
| Anthropic changes its rules or Claude Code's hooks | Run Claude Code unmodified and keep that connection in one place |
| The app itself becomes clutter | Every addition must replace something or prove it saves attention |

### Still to decide

- [ ] The name
- [ ] The key that takes you from typing in an agent to having its window selected. *Suggested:* Alt+Esc, if the desktop does not already use it
- [ ] The key that stops all agents
- [ ] How branches look. *Suggested:* stacked lines, judged on real history
- [ ] The 10 to 15 quick commands
- [ ] Which nine graphs show by default

### Parked for later

- **Keybind styles** such as Vim and tmux
- **Voice.** It must be fast and right nearly every time. An early test sent 62 of 70 clear commands to the right place, which is not good enough. That test used computer-generated voices
- **A small local model** for the master prompt
- **Other agents** besides Claude Code
- **Drawing on plans, and sound**
