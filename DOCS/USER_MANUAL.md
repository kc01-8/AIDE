# AIDE — User Manual

> **Audience: humans using AIDE.** This is the reference for the domain and for observable
> behavior — what things mean and how to use them. It is authoritative on *behavior and domain*, not on
> code structure (that's [ARCHITECTURE.md](ARCHITECTURE.md) / [MODULE_MAP.md](MODULE_MAP.md)).
> Keep it current — see [README.md](README.md).

AIDE runs up to four Claude Code agents side by side on one project.

## Part I — Concepts

- **Branch line:** one row on the timeline. The main branch is the top row and others stack below it.
- **Milestone, task, commit:** a tagged commit, a merge, and any other commit. Zooming out hides commits
  first, then tasks.
- **Now:** the right-hand end of history.

<!-- TODO(human): the ideas behind agents, workspaces and accepting work, in your own words, once built. -->

## Part II — The app

Run `aide FOLDER` with any folder, or `aide` to choose from the projects you had open before. It needs Claude Code and shpool.

With Git, each agent works in its own copy and you accept its work. Without Git, or before the first commit, all agents work in the folder itself:
their changes are there at once, and there is nothing to accept or undo in AIDE. Give them different files then.
If the project gets Git later, agents that are still open stay in the folder. Copies begin once those have been closed.

It opens all four agents, or the ones you had open last time, and picks up those still running. `--agents 1` opens Alpha, and any
still running.

From top to bottom you see the bar with a button per agent and the window's own buttons, the master prompt, the agents with the
roadmap beside them, the usage line, and the timeline.

| Do this | To |
|---|---|
| Alt+1 to Alt+4 | Go to Alpha, Bravo, Charlie or Delta, or open it. Again: full screen, and back |
| Alt+Plus, Alt+Minus | Add or remove an agent, from one to four. A removed one keeps its conversation, and one that is working stays |
| Click | Go to that agent, the prompt or the timeline |
| Ctrl+~ | Show every key over its part of the window. Escape, typing or a click closes it |
| Alt+Backspace | Stop all agents. Their work is kept |
| Alt+R | Show or hide the roadmap and change log |
| Alt+Up | Go to the master prompt |
| Alt+Down | Go to the timeline. Again: full screen, and back |
| Escape, in the prompt, timeline or graphs | Go back to the agent |
| Alt+G | Show the graphs, and back |
| Settings, at the top right | Change all of these keys, names, colors and more |

Drag the free part of the bar to move the window, double click it to maximize, and right click it for your desktop's window
menu. Drag the edges to resize.

Selecting, copying and scrolling work as in Part IV.

`aide --install-icon`, once, gives AIDE its icon in the taskbar.

### The first start
AIDE asks for a project, how many agents you want and what they are called, a style, and keys. Start opens them. It is all in Settings too.
Started from the desktop's menu, or outside a project, it asks which project to open.

### Changing the project
Paste its folder into the master prompt, as a path or copied from a file manager. AIDE asks `Set project to NAME? [Y/n]`: Enter or y goes there,
n leaves the text alone. Agents of the project before keep running, and are there when you come back.

### Glow
The part of the window that takes your keys glows. A yellow glow is an agent that needs you. In Settings, under Window, you can turn off the glow or
only its motion.

### Links
Hold Ctrl and click a web link in a terminal to open it in your browser.

### Closing the window
AIDE stays in the tray, and agents go on. Click the icon to show the window or put it away, or right-click it for the agents, Stop all and Quit.
Quit ends every agent and closes AIDE at once; the next start opens the same agents, and `/resume` brings a conversation back. A yellow light on the icon means an agent needs you. To have the window's x end AIDE instead, turn off
"Stay in the tray when closed" in Settings.

### Two workspaces
Alt+Right goes to a second workspace, in violet, and Alt+Left back to the first one. The second one asks for a project: pick one with the
arrows and Enter, search, or type a folder. Alt+1 to Alt+4 opens that agent there right away. If you choose the project you already
have, you get four more agents on it, with branches such as `aide/alpha-2`.

Going there and back without opening anything leaves nothing running. Once it has an agent, it stays and works on while you are in the
other one. Two lights beside Settings then show both. A yellow one has an agent that needs you.

### What an agent is doing

The light beside its name is hollow when it is **ready** or **finished**, filled while it is **working**, and yellow when it
**needs you**, with a yellow frame around its window. "Open" means it has not said anything yet.

### The master prompt

On the right is the agent that gets the line, and the command if it is one. Enter sends it.

| Type | To |
|---|---|
| `Bravo: use CSV instead` | Send that to Bravo. `alpha, delta: ...` and `all: ...` work too, and so do numbers |
| `tell bravo to use CSV`, `bravo, use CSV` | The same |
| `the blue one: ...`, `tell purple to ...` | The agent with that color, as long as only one has it |
| Anything else | Claude decides who gets what. Tab picks an agent yourself, or all |
| `stop everything`, `stop bravo` | Stop them. Their work is kept |
| `open delta`, `full alpha` | Open an agent, show it full screen |
| `graphs`, `settings`, `roadmap`, `keys` | Open or close them |
| `changes alpha`, `accept alpha`, `discard alpha` | The same as the buttons below |

**Commands.** Each one sends one exact text, however you write it. It goes to the agent you are in. Add a name, a color or `all` to
choose: `compact all`, `run all tests on bravo`.

| Command | Sends exactly |
|---|---|
| `clear` | `/clear` |
| `compact` | `/compact` |
| `review` | `/code-review` |
| `run all tests` | Run all tests. |
| `fix tests` | Fix the failing tests. |
| `build` | Build the project. |
| `commit` | Commit your changes. |
| `update docs` | Update the docs. |
| `status` | Give me a short status update. |
| `continue` | Continue. |

Texts that start with `/` are Claude Code's own commands and skip agents that are still working. Up brings back the last line you sent.

**Everything else is read by Claude.** It knows the agents, what each one is doing, your project and your commands, so you can write
as you would to a person:

- `have whoever's free fix the login test`
- `split the todo list between bravo and charlie`
- `wipe everyone's memory` or `lceared all`
- `who is free`

It takes about a second, and you can go on typing. The right side of the prompt then says who got what. Clear and accept are written
out first, and Enter does them. Up brings your own words back instead. If Claude cannot be reached, your line comes back with the
reason, and Tab and Enter send it to an agent directly.

This Claude has no tools: it cannot read your files or run anything, only hand out work. It counts toward your Claude plan. Exact
commands and lines that begin with a name never go through it. Settings, Master prompt has the choice between Sonnet and Haiku, which is faster but
makes more mistakes, and Off, which sends such lines to a free agent as they are. What it is told about your project is in
`~/.local/share/aide/master/`.

**Model and effort.** `effort high`, `model opus on bravo`, `effort low all`. They need the agent to be at rest. Claude Code also keeps
what you choose as the default for new sessions, except for `max`.

**Planning and working together.** A line to plan, discuss, delegate or research something goes to agent 1, Alpha at first, which leads the
others. It sees who is free, gives them work, hears when they are done, and reads their answers. The prompt shows each message it sends.

- `research tray libraries with everyone`: the agents look into it, and agent 1 puts it together.
- `plan splitting main.rs into parts`: agent 1 writes the parts as rows on the roadmap. Look at them and accept its work if you agree.
  Then it hands them out. A row can wait for another one. Accept that one, and agent 1 gives out the next.

Agent 1 cannot accept, discard, stop or open anything, and does not disturb an agent that is working, asks you something, or has a
line of yours that you have not sent yet. Name another agent, as in `bravo: plan ...`, to keep it to that one.

**Suggestions.** The empty prompt sometimes shows a line in gray, and Tab takes it. It is `compact` when a conversation is getting full.
When an agent has finished, Claude suggests what you may want next, or else it is running the tests and looking at the changes. Claude is
asked only while you are in the prompt, once each time an agent finishes. They can be turned off in Settings.

You can call the agents something else in the settings, one word each. The prompt then knows both names.
Branches and folders keep the first ones.

An agent that is asking you something does not get the message, because Enter could answer its question.

### Roadmap claims
In a project with `DOCS/ROADMAP.md`, an agent first claims the row it works on. AIDE commits that to the agent's branch, which is the blue
dot on the timeline. Until then the agent can read and answer, but not change anything. If no row fits, it adds one.

A row that somebody has is not given to anyone else. That includes other people, if the project has a Git server that you can push to:
the row's title and your Git name go there, and nothing else. The panel on the right shows who has what. The claim ends when you
discard the work, or accept it and push. An agent can also give it back if you tell it to.

Settings, Roadmap claims keeps claims on this PC or turns them off. People without AIDE see a claim once it is in the roadmap they have.

### Accept, Send back, Discard

An agent with new work shows these, once it has stopped working:

- **The tests:** passed, failed, not tested, or changed since they ran.
- **The count,** such as "2 commits, 1 changed file", shows the changes. `q` closes them.
- **Accept** saves the work and merges it into the branch your project is on. It pushes nothing. If it does not fit with newer
  work in your project, nothing changes and it says so.
- **Send back** starts a message to that agent.
- **Discard** asks first, then puts the copy back to where your project is. Files Git ignores stay.

### Usage

The line above the timeline shows how much of your plan's 5 hours and week is used, for the whole account, and when each
starts again. On the right is how full each agent's context is. Yellow means over 80%.

The terminals show Claude Code alone: add-ons that change its look are off here, and stay as they are everywhere else.

### The graphs and the roadmap

The graphs page takes the agents' place and shows nine graphs of your project. `1` to `9` open a list to choose what goes in that
place, with the arrows and Enter or the mouse. "(default)" marks what was there at first. If the graph you choose is already in
another place, the two change places. `0` brings the first nine back, and Left or Escape closes the page. Your choice is remembered.

**Your own graphs** go in `~/.config/aide/graphs.toml`, which has every graph in it and explains itself. Settings, Graphs opens it.
A graph can come from any command that prints names and numbers:

```toml
[[graph]]
name = "todos"
title = "Notes in the code"
form = "bars"        # or line, upright, pie
color = "yellow"
run = "git grep -hoIwE 'TODO|FIXME|HACK' | sort | uniq -c | sort -nr"
```

The roadmap on the right shows `DOCS/ROADMAP.md` and `DOCS/CHANGELOG.md`, and follows them as they change. A project without them
gets a note there on how to begin: tell an agent `/docs-system:docs-init`, or write your own. That command comes from the docs-system plugin;
agents opened from now on have it even if you never installed it.

### Settings

The Settings button is at the top right. Everything shows at once and is written to `~/.config/aide/settings.toml`.

| Part | What it does |
|---|---|
| Style | 28 looks for the whole app, its terminals and its graphs. **Make your own** copies the current one to a file and opens it |
| Agents | Pick an agent style, or change names and colors yourself. The first color, with an outline, is the usual one. The arrow goes back to what was saved. To save your own, give it a name and press Save; the same name again replaces it |
| Layout | Where two and three open agents go |
| Timeline dots | The colors for tests, docs and edits |
| Master prompt | Which Claude model reads it, or none, and suggestions |
| Keys | Four sets of keys, and a key of your choice for anything. Click one, then press the new one. Escape keeps the old one |
| Terminals | Text size and font |
| Backgrounds and transparency | Opacity of the window, the UI elements and the text, blur, and a background for each part. Window opacity and blur need Wayland |
| Window | System title bar and borders, tray, glow and motion |
| Files | Opens the settings, the graphs, and the folders with your styles and agents |

**An agent style** is one small file too, in `~/.config/aide/agents/`: four names and four colors.

**A style is one small file** in `~/.config/aide/styles/`: eight colors, how graphs are filled, and whether they have outlines. It changes on
screen each time you save it, and if there is a mistake in it, AIDE says in which line. To share a style, share the file. One with
the name of a built-in style, such as `nord.toml`, replaces that.

### The timeline

The top line is your project, and each agent has a line of its own that runs up to Now. Larger dots are merges, tags and
the tasks you gave. The small dots are the tools an agent used, as it uses them: green for tests that passed, red for tests that
failed, yellow for docs, blue for a roadmap claim. When you accept an agent's work its line joins yours, and it leaves again when it begins something new. Drag
or use the arrows to move, the wheel or + and - to zoom, and End to come back to Now. Full screen (Alt+Down again), the
lines spread out and each one shows its names. Looking never changes any files.

Right of Now, faint and dotted, is what comes next. For a working agent that is a build or tests it is running (brighter), then a build, tests
and docs it still owes after its last change, and messages you sent that wait their turn. For your project it is the next rows of the roadmap.

In full screen every commit has its name, and every line the name of who made it. Agents commit as you with their own name behind it, such as `Sam:Alpha`, and with your
address. Your agents have their own colors, and everyone else gets one from the style.

- **Each agent works in its own copy** of the project, on its own branch: `aide/alpha`, `aide/bravo` and so on. A new copy
  starts from your last commit, so changes you have not committed, and ignored files such as `.env`, are not in it.
- **The copies are in `~/.local/share/aide/worktrees/`.** Nothing reaches your own branch until you accept it.
- **Closing the window** leaves the agents running. Open the project again to get them back.
- **Leaving Claude Code** (`/exit`) ends an agent. Its files and branch stay, and its key opens it there again. Restarting
  the PC ends all of them; `/resume` in Claude Code brings a conversation back.

### Backgrounds and transparency

Settings, Backgrounds and transparency has three sliders: the window, which lets your desktop show through and needs Wayland, the UI
elements, and the text. Below them, choose a part of the window and give it an image, a color and an opacity of its own.

The same is in `~/.config/aide/settings.toml`: Settings, Files, Settings. Changes show when you save it. The sliders are `opacity` under
`[background]`, `ui_opacity` and `text_opacity`.

| Section | Covers |
|---|---|
| `[background]` | The whole app |
| `[workspace.blue]` | All agents together |
| `[segment.bar]`, `[segment.prompt]`, `[segment.timeline]`, `[segment.usage]`, `[segment.panel]`, `[segment.graphs]` | The bar, the master prompt, the timeline, the usage line, the roadmap, the graphs |
| `[agent.alpha]`, `bravo`, `charlie`, `delta` | One terminal |

They lie on top of each other in that order. Each can have an `image` (PNG, JPEG or WebP), a `color`, `dim` (how strongly the
color covers the image, 0 to 1) and `opacity` (how much it hides what is behind it, 0 to 1). `opacity` under `[background]`
lets your desktop show through, on Wayland only. `blur = true`, at the top of the file, blurs the desktop where it can.

## Part III — The timeline test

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

## Part IV — The terminal test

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
