<p align="center">
  <img src="aide/icon.svg" width="220" alt="AIDE logo">
</p>

<h1 align="center">AIDE</h1>

<p align="center">A new IDE for the Age of AI, rebuilt from first principles.</p>

<p align="center">
  <img src="assets/demo.gif" alt="Four agents at work in AIDE, agents being removed and added, live graphs, styles and the timeline">
</p>

<div align="center">

Run four Claude Code agents on the same project and see what all of them are doing on one screen.

Give each one a task, or describe the whole job and let the first agent split it up.

Every agent works in its own copy of your repo, so they don't get in each other's way, and you decide what gets merged.

Close the window and they keep working. The timeline shows you what you missed.

For Linux. No graphics card needed.

[Website](https://kc01-8.github.io/AIDE/) · [Install](#install)

</div>

## Features

<!-- features: made by tools/readme_features.py from DOCS/USER_MANUAL.md -->

<details>
<summary><b>Agents</b></summary>
<blockquote>

Each agent is a normal Claude Code session in its own terminal. You can have one to four of them.

<details>
<summary>Open, add and remove agents</summary>
<blockquote>

AIDE opens all four, or the ones you had open last time, and picks up those that are still running. `aide --agents 1 FOLDER` opens only Alpha,
and any still running.

- **Alt+1 to Alt+4** goes to an agent, or opens it. Press it again for full screen, and again to go back.
- **Alt+Plus and Alt+Minus** add or remove one. A removed agent keeps its conversation, and an agent that is working is not removed.
- **Alt+Backspace** stops all of them. Their work is kept.
- `/exit` in Claude Code ends an agent. Its files and branch stay, and its key opens it again.

Settings, Layout has the arrangement for two and for three agents: portrait or landscape.

</blockquote>
</details>

<details>
<summary>See what each one is doing</summary>
<blockquote>

The light beside an agent's name is hollow when it is **ready** or **finished**, filled while it is **working**, and yellow when it
**needs you**, with a yellow frame around its window. "Open" means it has not said anything yet.

The bar above each terminal also shows its model and effort, how full its context is, and whether its tests passed.

</blockquote>
</details>

<details>
<summary>A copy of the project for each agent</summary>
<blockquote>

In a Git project, each agent works in its own Git worktree on its own branch. It has
your Linux username and the agent's name, such as `sam/alpha`.

- The copies are in `~/.local/share/aide/worktrees/`. Nothing reaches your own branch until you accept it.
- A new copy starts from your last commit. Changes you have not committed are not in it.
- **Agents commit as they go,** after each finished step. What is left when an agent stops is committed too, so its branch always has the full
  history. To go back, tell the agent: "go back to the commit before the menu change".
- Agents commit as you, with their own name behind yours, such as `Sam:Alpha`, and with your address.

Without Git, or before the first commit, all agents work in the folder itself. Their changes are there at once, and there is nothing to
accept or undo in AIDE. If the project gets Git later, agents that are open stay in the folder until they are closed.

<details>
<summary>Get a new copy ready to run</summary>
<blockquote>

- **Ignored files:** AIDE copies `.env` files into each new copy. To choose others, list them in `.worktreeinclude` in your project, one pattern
  per line as in `.gitignore`. Claude Code reads the same file.
- **A setup command,** such as `npm install`, runs once in each new copy before the agent starts. Set it for each project in Settings, Worktrees. If it fails, it runs again the next time.
- **Ports:** each agent has five of its own, so that all of them can run your project at the same time. `$AIDE_PORT` is the first.

</blockquote>
</details>

</blockquote>
</details>

<details>
<summary>Agents know what the others do</summary>
<blockquote>

Before and after everything an agent does, AIDE tells it what changed with the others: what they work on, which files they are changing and what they
committed. If nothing changed, it hears nothing, so this costs few tokens.

</blockquote>
</details>

<details>
<summary>Two agents, one file</summary>
<blockquote>

AIDE knows which files each agent is changing and checks before every edit.

- A file that another agent is working on is refused. The agent does its other parts first, or tells you that it waits.
- If the other agent is done but you have not accepted its work yet, or the file changed in your project meanwhile, the agent is told once and
  then decides.
- Files that a shell command changes cannot be checked before. When two agents have changed the same one that way, both are told right after.
- When two agents have still changed the same file, a yellow bar joins their lines on the timeline and names it. Work that one agent merged from
  another counts only for the agent that did it.

Documents in `DOCS/` are left out, because AIDE merges them line by line. Without Git, a file is free again when the agent stops working.

</blockquote>
</details>

<details>
<summary>When the usage limit is reached</summary>
<blockquote>

The limit counts for your whole account, so every agent asks what to do. What you choose in one goes to all that ask the same, also a minute
later. Choices that cost money, such as a bigger plan, stay with the agent you made them in.

</blockquote>
</details>

<details>
<summary>Put their work into your project</summary>
<blockquote>

When an agent is finished, it asks you. Say yes, and it merges its work into the branch your project is on. Say no, or what should be different,
and your project stays as it is. Nothing is pushed. If the work conflicts with newer work in your project, nothing changes, and the agent solves it
first.

`accept alpha` in the master prompt does the same without the question. `discard alpha` throws the work away: it asks first, then puts the copy
back to where your project is. Files that Git ignores stay.

An agent with new work shows these in its title bar:

- **The tests:** passed, failed, not tested, or changed since they ran.
- **The count,** such as "2 commits, 1 changed file", shows the changes line by line.

<details>
<summary>Comment on lines</summary>
<blockquote>

In the changes, choose a line and type. Your comments collect under their lines, and **Send 2 comments** gives them to the agent as one message.
While the agent goes on, the page keeps up and comments stay with their lines.

| Key | Does |
|---|---|
| Up, Down, Page Up, Page Down, or a click | Choose a line |
| Enter | Keep the comment. Choosing another line keeps it too |
| Click a comment | Change it. Empty it to remove it |
| Tab | Next file |
| Ctrl+Enter | Send all comments |
| Ctrl+click a line | Open it in your editor |
| Escape | Back to the agent. Comments stay until you send them |

New lines have the agent's color, and lines that are gone are struck through.

</blockquote>
</details>

</blockquote>
</details>

<details>
<summary>Pull requests and GitHub's checks</summary>
<blockquote>

For projects on GitHub, with GitHub's own program `gh` installed and logged in (`gh auth login`).

- **`pull request alpha`** in the master prompt puts Alpha's work on GitHub, on a branch named after the work, and opens a pull request into the
  branch you are on. Said again, it adds what is new. AIDE never does this by itself.
- Push your own branch first. Otherwise your commits would be in the pull request too, so AIDE refuses.
- **The strip above the agent** shows the pull request and its checks: `#12 checks passed`. Click it to open it in your browser.
- **When a check fails,** **Fix** sends the agent the names of the failed checks and how to read their logs. `fix checks` does the same, and
  works for your own branch too.
- **On the timeline,** a commit on your branch turns green or red when GitHub's checks are through.
- **Merged on GitHub?** `accept alpha` brings it into your branch, and the agent starts again from there.

Settings, GitHub turns all of this off.

</blockquote>
</details>

<details>
<summary>Claim work on the roadmap</summary>
<blockquote>

In a project with `DOCS/ROADMAP.md`, an agent has to claim the row it works on before it can change any files. AIDE commits the claim to the
agent's branch, and it shows as a blue dot on the timeline. If no row fits, the agent adds one.

<details>
<summary>With other people</summary>
<blockquote>

A row that somebody has claimed is not given to anyone else. That includes other people, if the project has a Git server you can push to.
Only the row's title and your Git name are sent there. The panel on the right shows who has what. People without AIDE see a claim once it is
in the roadmap they have.

</blockquote>
</details>

<details>
<summary>When a claim ends</summary>
<blockquote>

A claim ends when you discard the work, or accept it and push. If an agent has several rows and has marked only some as finished, it keeps the others.
Accepting agent 1 is enough for work it merged from the others. An agent can also give it back if you tell it to. Settings, Roadmap claims can
keep claims on this PC or turn them off.

</blockquote>
</details>

</blockquote>
</details>

<details>
<summary>Clean terminals</summary>
<blockquote>

The terminals show Claude Code by itself. Add-ons that change its look are off here, and stay as they are everywhere else.

| Do this | To |
|---|---|
| Drag, double-click, triple-click | Select text, a word, a line |
| Ctrl+Shift+C, Ctrl+Shift+V | Copy, paste |
| Middle button, Shift+Insert | Paste the last selection |
| Wheel, Shift+PageUp and PageDown | Scroll back |
| Hold Shift with the mouse | Select even when the program uses the mouse |
| Ctrl+click on a web link | Open it in your browser |
| Ctrl+click on a file or folder | Open it in your editor or file manager, at the line that is named |

</blockquote>
</details>

<details>
<summary>Open files in your editor</summary>
<blockquote>

AIDE has no text editor. Files open in your default one, from the copy of the agent they belong to:

- Ctrl+click a path in a terminal.
- Alt+E opens the file the agent changed last, and Alt+Shift+E its folder.
- `open cart.rs` in the master prompt, or `open cart.rs:20 from bravo`.
- Tell an agent to show you a file.

Settings, Files can name another editor. Pictures, PDFs, audio and video open in their own programs, and nothing is ever run.

</blockquote>
</details>

</blockquote>
</details>

<details>
<summary><b>Master prompt</b></summary>
<blockquote>

One line at the top of the window for all agents. Alt+Up goes there. On the right it shows who gets the line, and Enter sends it.

<details>
<summary>Send work to an agent</summary>
<blockquote>

| Type | To |
|---|---|
| `Bravo: use CSV instead` | Send that to Bravo. `alpha, delta: ...`, `all: ...` and numbers work too |
| `tell bravo to use CSV`, `bravo, use CSV` | The same |
| `the blue one: ...`, `tell purple to ...` | Send it to the agent with that color, if only one has it |
| `stop everything`, `stop bravo` | Stop them. Their work is kept |
| `open cart.rs`, `open cart.rs:20 from bravo` | Open a file in your editor |
| `open delta`, `full alpha` | Open an agent, or show it full screen |
| `accept alpha` | Merges its work into your project |
| `changes alpha` | Shows the changes line by line |
| `discard alpha` | Throws its work away, after asking |
| `graphs`, `settings`, `roadmap`, `keys` | Open or close them |

Tab picks an agent yourself, or all of them. Up brings back the last line you sent. An agent that is asking you something does not get the
message, because Enter could answer its question.

</blockquote>
</details>

<details>
<summary>Commands</summary>
<blockquote>

Each command sends one exact text to the agent you are in. Add a name, a color or `all` to choose: `compact all`, `run all tests on bravo`.

| Command | Sends exactly |
|---|---|
| `clear` | `/clear` |
| `compact` | `/compact` |
| `review` | `/code-review` |
| `run all tests` | Run all tests. |
| `fix tests` | Fix the failing tests. |
| `run` | Run the project and tell me where to see it. If it needs a port, use $AIDE_PORT. |
| `build` | Build the project. |
| `commit` | Commit your changes. |
| `update docs` | Update the docs. |
| `status` | Give me a short status update. |
| `continue` | Continue. |

Texts that start with `/` are Claude Code's own commands, and skip agents that are still working.

</blockquote>
</details>

<details>
<summary>Write it in your own words</summary>
<blockquote>

Claude reads everything else and decides who gets what. It knows the agents, what each one is doing, your project and your commands:

- `have whoever's free fix the login test`
- `split the todo list between bravo and charlie`
- `wipe everyone's memory` or `lceared all`
- `who is free`

It takes about a second, and you can go on typing. The prompt then says who got what. Clear and accept are written out first, and only
happen when you press Enter. If Claude cannot be reached, your line comes back with the reason.

<details>
<summary>What it can see and what it costs</summary>
<blockquote>

This Claude has no tools. It cannot read your files or run anything, only hand out work. It counts toward your Claude plan. Exact commands and
lines that begin with a name never go through it. What it is told about your project is in `~/.local/share/aide/master/`.

</blockquote>
</details>

<details>
<summary>Which model reads it</summary>
<blockquote>

Settings, Master prompt has Sonnet, Haiku and Off. Haiku is faster but makes more mistakes. Off sends such lines to a free agent as they are.

</blockquote>
</details>

</blockquote>
</details>

<details>
<summary>Change model and effort</summary>
<blockquote>

`effort high`, `model opus on bravo`, `effort low all`. The agents have to be at rest. Claude Code also keeps what you choose as the default for
new sessions, except for `max`.

</blockquote>
</details>

<details>
<summary>Plan a big job and split it up</summary>
<blockquote>

A line to plan, discuss, delegate or research something goes to agent 1, Alpha at first, which leads the others. It sees who is free,
gives them work, hears when they are done, and reads their answers. The prompt shows each message it sends.

- `research tray libraries with everyone`: the agents look into it, and agent 1 puts it together.
- `plan splitting main.rs into parts`: agent 1 writes the parts as rows on the roadmap. Look at them, and accept its work if you agree.
  Then it hands them out.

What agent 1 hands out runs under its own roadmap claim, so the others can run programs, measure and test right away. Agent 1 claims a row first.
The others may work under it until they report that they are ready, or agent 1 takes the job back. Messages in between change nothing.

<details>
<summary>Rows that build on each other</summary>
<blockquote>

A row with `After: "TITLE"` in its notes comes after another one. An agent can start on it as soon as the agent before it says that its work is ready.
AIDE puts that work into its copy. You still accept both, the first one first.

</blockquote>
</details>

<details>
<summary>Ready, or waiting for another agent</summary>
<blockquote>

When an agent stops, the top bar and the timeline show what it says about its work: `work ready`, or `waits for Delta`. Agent 1 and the others see that too.

</blockquote>
</details>

<details>
<summary>What agent 1 cannot do</summary>
<blockquote>

It cannot accept, discard, stop or open anything. It does not disturb an agent that is working, that is asking you something, or that has a line
of yours you have not sent yet. Name another agent, as in `bravo: plan ...`, to keep the job to that one.

</blockquote>
</details>

</blockquote>
</details>

<details>
<summary>Suggestions</summary>
<blockquote>

The empty prompt sometimes shows a line in gray, and Tab takes it. It is `compact` when a conversation is getting full. When an agent has
finished, Claude suggests what you may want next, or else it is running the tests or looking at the changes. Claude is asked only while you are
in the prompt, once each time an agent finishes. You can turn suggestions off in Settings.

</blockquote>
</details>

</blockquote>
</details>

<details>
<summary><b>Timeline</b></summary>
<blockquote>

Your project's history and what every agent is doing now, on one map. Looking at it never changes any files.

<details>
<summary>Lines and dots</summary>
<blockquote>

The top line is your project. Each agent has a line of its own that runs up to Now. When you accept an agent's work, its line joins yours, and it
leaves again when the agent begins something new.

Larger dots are merges, tags and the tasks you gave. Small dots are the tools an agent used, as it uses them:

| Dot | Means |
|---|---|
| Green | Tests passed |
| Red | Tests failed |
| Yellow | Docs changed |
| Blue | A row on the roadmap was claimed |
| The agent's own color | Other files changed |

Settings, Timeline colors changes these colors.

A yellow bar between two agents means that both changed the same file.

</blockquote>
</details>

<details>
<summary>Move and zoom</summary>
<blockquote>

Drag or use the arrows to move, the wheel or `+` and `-` to zoom, and End to come back to Now.

</blockquote>
</details>

<details>
<summary>What comes next</summary>
<blockquote>

Faint and dotted, from the dot at Now on, is what comes next. The names are at the right edge. For a working agent that is a build or tests it is running, then edits, a build, tests,
docs and a commit, as far as they are still due, and the messages that wait for it. An agent that works for agent 1 ends with its report. For your
project it is what the roadmap has next.

</blockquote>
</details>

<details>
<summary>Full screen, with everyone's branches</summary>
<blockquote>

Alt+Down goes to the timeline, and again to full screen. The lines spread out, every commit shows its title, and every line the name of who made
it, other people included. Your agents have their own colors, and everyone else gets one from the style.

</blockquote>
</details>

</blockquote>
</details>

<details>
<summary><b>Reference images</b></summary>
<blockquote>

<details>
<summary>The window</summary>
<blockquote>

Alt+I shows the pictures you want your agents to go by: screenshots, designs, concept art. They are sorted into categories, in a grid of 12 by 12 on
a large screen and down to 7 by 7 on a small one. Typing `images` in the master prompt opens it too.

| Key | In the grid | On one image |
|---|---|---|
| Arrows | Move | Previous and next image |
| Enter, or a click | Open the category or the image | Enter: send it to an agent. Click: back to the grid |
| Escape | One level up | Back to the grid |
| Delete | Delete, after a question | The same |
| Ctrl+V | Add the image, or the image files, you copied | The same |

</blockquote>
</details>

<details>
<summary>Add, name and sort</summary>
<blockquote>

**Add images…** opens the file dialog. New images go into the category that is open, and you can name one right away. **Edit** changes the name,
the category or the tags, and a category that does not exist yet is made. PNG, JPEG and WebP work.

</blockquote>
</details>

<details>
<summary>Categories and tags</summary>
<blockquote>

A category says what the images are a reference for in your project, such as `menus` or `enemies`. Tags say what is in the picture, such as
`robot, crane legs, rust`. Agents search names, categories and tags as text, so they find the right image without opening all of them again. They tag
each image they save, and any without tags that they open. To have the rest done, tell one agent: `tag all reference images that have no tags`.

</blockquote>
</details>

<details>
<summary>Send one to an agent</summary>
<blockquote>

Press Enter on an image at full size, pick the agent with the arrows or a click, and press Enter again. You can write a message to go with it.
Without one, the agent is told to look at the image and use it for its work.

</blockquote>
</details>

<details>
<summary>What agents know</summary>
<blockquote>

Agents hear which images there are when they start, and about new ones while they work. The master prompt knows them too: `have bravo build the
menu like the header image`. The files are in your project, in `DOCS/reference/CATEGORY/NAME.png`, with
the tags beside each in `NAME.tags`. You can also tell an agent to add some: it knows
where they go, and those it saved in its own copy of the project show too. AIDE does not commit them, so that is up to you.

</blockquote>
</details>

</blockquote>
</details>

<details>
<summary><b>Graphs, usage and roadmap</b></summary>
<blockquote>

<details>
<summary>Project graphs</summary>
<blockquote>

Alt+G shows nine graphs of your project in the agents' place, and they follow the project as it changes. There are fifteen to choose from:

- **Over time:** Project size over time, Commits over time, Lines changed over time, Changelog entries over time
- **Code:** Modules, Languages, Folders, Biggest files, Most changed files, Code, tests and docs
- **Commits:** Commits by weekday, Commits by hour, Commits by person
- **Docs:** Roadmap, Docs files

Press `1` to `9` to choose the graph for that place, with the arrows and Enter or the mouse. "(default)" marks what was there at first. If the
graph is already in another place, the two change places. `0` brings the first nine back, and Left or Escape closes the page.

</blockquote>
</details>

<details>
<summary>Your own graphs</summary>
<blockquote>

They go in `~/.config/aide/graphs.toml`, which has every graph in it and explains itself. Settings, Files opens it. A graph can come from any
command that prints names and numbers:

```toml
[[graph]]
name = "todos"
title = "Notes in the code"
form = "bars"        # or line, upright, pie
color = "yellow"
run = "git grep -hoIwE 'TODO|FIXME|HACK' | sort | uniq -c | sort -nr"
```

</blockquote>
</details>

<details>
<summary>Plan usage and context</summary>
<blockquote>

The line above the timeline shows how much of your plan's 5 hours and week is used, for the whole account, and when each starts again.
On the right is how full each agent's context is. Yellow means over 80%.

</blockquote>
</details>

<details>
<summary>Roadmap and changelog</summary>
<blockquote>

The panel on the right shows `DOCS/ROADMAP.md` and `DOCS/CHANGELOG.md`, and follows them as they change. Alt+R shows or hides it.

A project without them gets a note there on how to begin: tell an agent `/docs-system:docs-init`, or write your own. That command comes from the
docs-system plugin, which comes with AIDE.

</blockquote>
</details>

</blockquote>
</details>

<details>
<summary><b>Look</b></summary>
<blockquote>

<details>
<summary>Styles</summary>
<blockquote>

A style changes the whole app, its terminals and its graphs. There are 32:

Abyss, AIDE, Arcade, Blackout, Campfire, Catppuccin, 80s Corpo, Deep Sea, Derp, Disco, Doge, Dracula, Ember, Forest, Growing World, Gruvbox,
Hot Dog Stand, Lava Lamp, LSD, Matrix, Midnight, Nord, Nyan Cat, Orchid, Outer Space, Quote Box, Shroomz, Slate, Sunrise & Sunset, Test Weather, Tokyo Night, Vaporwave.

Twelve styles are alive while the graphs (Alt+G) are open. Settings, Window, Motion stops them:
- **Matrix:** falling code in and behind the graphs.
- **Growing World:** a forest that grows with your commits and finished roadmap items, from bare soil to trees, rabbits, a deer and a hut. Days and
  nights pass over it.
- **Test Weather:** a storm with lightning while an agent's tests fail, a rainbow when they pass again, and sun and balloons after that. The app's
  colors change with it.
- **Nyan Cat:** every line and bar is a rainbow with the cat in front.
- **Derp:** 2008 on acid. Googly-eyed faces, dancing bananas, a ROFLcopter and error windows.
- **LSD:** a kaleidoscope with eyes, flowers and melting smileys. The graphs flow.
- **Shroomz:** dancing mushrooms, and graphs made of them.
- **Arcade:** aliens, a maze chase and falling blocks.
- **Deep Sea:** fish, jellyfish, a whale and a yellow submarine.
- **Outer Space:** planets, a rocket, and a UFO that steals cows.
- **Lava Lamp** and **Disco:** rising wax, and a dance floor under a mirror ball.

<details>
<summary>Your own styles</summary>
<blockquote>

A style is one small file in `~/.config/aide/styles/`: eight colors, how graphs are filled, and whether they have outlines. **New style** in
Settings copies the current style to a file and opens it. It changes on screen each time you save it, and if there is a mistake in it, AIDE says in
which line.

To share a style, share the file. One with the name of a built-in style, such as `nord.toml`, replaces that.

</blockquote>
</details>

</blockquote>
</details>

<details>
<summary>Agent names and colors</summary>
<blockquote>

Change them yourself, or pick a set: Default, Greek, Planets, Roles, Stars. The first color, with an outline, is the usual one, and the arrow goes back
to what was saved. To keep your own set, give it a name and press Save. It becomes a small file in `~/.config/aide/agents/`.

**Each workspace has its own.** Choose Blue or Violet above the sets. Until you pick another one, the agents in Violet are called Mercury, Venus, Mars
and Saturn, so that you can tell them from those in Blue.

A name is one word, and it is used everywhere: in notifications, commits (`sam:Alpha`), roadmap claims and the name of the branch, together with your Linux username. An agent that is open takes it on after
its current turn. The master prompt also knows the first name, and the folder of the copy keeps it.

</blockquote>
</details>

<details>
<summary>Backgrounds and transparency</summary>
<blockquote>

Three sliders change the opacity of the window, the UI elements and the text. The window's lets your desktop show through. Blur works on desktops that offer it, such as KDE on Wayland. GNOME does not.

Below them, choose a part of the window and give it an image, a color and an opacity of its own: the whole app, all agents, one agent, the
top bar, the master prompt, the timeline, the usage line, the roadmap or the graphs.

<details>
<summary>In the settings file</summary>
<blockquote>

Changes to `~/.config/aide/settings.toml` show when you save it. The sliders are `opacity` under `[background]`, `ui_opacity` and `text_opacity`.

| Section | Covers |
|---|---|
| `[background]` | The whole app |
| `[workspace.blue]` | All agents together |
| `[segment.bar]`, `[segment.prompt]`, `[segment.timeline]`, `[segment.usage]`, `[segment.panel]`, `[segment.graphs]` | The bar, the master prompt, the timeline, the usage line, the roadmap, the graphs |
| `[agent.alpha]`, `bravo`, `charlie`, `delta` | One terminal |

They lie on top of each other in that order. Each can have an `image` (PNG, JPEG or WebP), a `color`, `dim` (how strongly the color covers the
image, 0 to 1) and `opacity` (how much it hides what is behind it, 0 to 1). `blur = true`, at the top of the file, blurs the desktop where it can.

</blockquote>
</details>

</blockquote>
</details>

<details>
<summary>Glow and motion</summary>
<blockquote>

The part of the window that takes your keys glows. A yellow glow is an agent that needs you. Settings, Window turns off the glow or only its motion.

</blockquote>
</details>

<details>
<summary>Fisheye effect and scanlines</summary>
<blockquote>

Settings, Window has a slider for each, and 0% is off. The fisheye effect bends the whole window like a lens, which makes letters slightly softer.
Scanlines are those of an old screen, and follow the curve. Both take more of the processor while something moves.

</blockquote>
</details>

</blockquote>
</details>

<details>
<summary><b>Shortcuts and settings</b></summary>
<blockquote>

<details>
<summary>Shortcuts</summary>
<blockquote>

Ctrl+~ shows every shortcut over its part of the window. Escape, typing or a click closes it. There are four sets, and you can give anything a key
of your choice: click it in Settings, then press the new one.

| | Alt and arrows | Alt and J K | Function keys | Ctrl and Shift |
|---|---|---|---|---|
| Agents 1 to 4 | Alt+1 to Alt+4 | Alt+1 to Alt+4 | Ctrl+F1 to Ctrl+F4 | Ctrl+Shift+1 to Ctrl+Shift+4 |
| Master prompt | Alt+Up | Alt+K | Ctrl+F5 | Ctrl+Shift+Up |
| Timeline | Alt+Down | Alt+J | Ctrl+F6 | Ctrl+Shift+Down |
| Graphs | Alt+G | Alt+G | Ctrl+F7 | Ctrl+Shift+G |
| Reference images | Alt+I | Alt+I | Ctrl+Shift+F7 | Ctrl+Shift+I |
| Roadmap and changelog | Alt+R | Alt+R | Ctrl+F8 | Ctrl+Shift+R |
| Stop all agents | Alt+Backspace | Alt+Backspace | Ctrl+F12 | Ctrl+Shift+Backspace |
| Show all shortcuts | Ctrl+~ | Ctrl+~ | Ctrl+~ | Ctrl+~ |
| Add agent | Alt+Plus | Alt+Plus | Ctrl+F9 | Ctrl+Shift+Plus |
| Remove agent | Alt+Minus | Alt+Minus | Ctrl+F10 | Ctrl+Shift+Minus |
| Open active file | Alt+E | Alt+E | Ctrl+F11 | Ctrl+Shift+E |
| Open its folder | Alt+Shift+E | Alt+Shift+E | Ctrl+Shift+F11 | Ctrl+Shift+F |
| Blue workspace | Alt+Left | Alt+H | Ctrl+Shift+F1 | Ctrl+Shift+Left |
| Violet workspace | Alt+Right | Alt+L | Ctrl+Shift+F2 | Ctrl+Shift+Right |

Escape in the prompt, the timeline or the graphs goes back to the agent.

</blockquote>
</details>

<details>
<summary>Settings</summary>
<blockquote>

The Settings button is at the top right. Changes show at once and are written to `~/.config/aide/settings.toml`.

| Part | What it does |
|---|---|
| Style | The look of the whole app |
| Agents | Names, colors and sets of both |
| Worktrees | A command to run in each new worktree |
| Layout | Where two and three open agents go |
| Timeline colors | What color means what |
| Master prompt | Which Claude model reads it, or none, and suggestions |
| Roadmap claims | Shared over Git, local, or off |
| GitHub | Show checks and pull requests |
| Keyboard shortcuts | The four sets, and your own |
| Font | Text size and font |
| Backgrounds and transparency | Opacity, blur, and a background for each part |
| Window | System title bar and borders, resume on startup, tray, notifications, glow and motion |
| Files | Your editor. Opens the settings, the graphs, and the folders with your styles and agents |

</blockquote>
</details>

</blockquote>
</details>

<details>
<summary><b>Projects and window</b></summary>
<blockquote>

<details>
<summary>Start AIDE</summary>
<blockquote>

Run `aide FOLDER` with any folder, with or without Git. `aide` by itself, or from the desktop's menu, shows the projects you had open before, by when
that was. If AIDE is open already, also in the tray, starting it from the menu brings up that window. For a second window, run `aide FOLDER`
with another project. The window opens as large as it was last time. It needs Claude Code and shpool. `aide --install-icon`, once, gives a version you built yourself its icon in the taskbar.

The first time there are no projects yet. Type the folder of yours, or choose it with **Browse…**. Four agents open in it. How many, their names, the
style and the shortcuts are in Settings.

Claude Code asks once whether you trust a new project. The first agent shows the question, and the others open after you answer. In your home folder
only one agent opens, because Claude Code asks about that folder every time.

</blockquote>
</details>

<details>
<summary>Change the project</summary>
<blockquote>

Paste its folder into the master prompt, as a path or copied from a file manager. AIDE asks `Set project to NAME? [Y/n]`: Enter or `y` goes there, and `n`
leaves the text alone. Agents of the project before keep running, and are there when you come back.

</blockquote>
</details>

<details>
<summary>Two workspaces</summary>
<blockquote>

Alt+Right goes to a second workspace, in violet, and Alt+Left back to the first one. The second one asks for a project: pick one with the
arrows and Enter, search, or type a folder. A project that is open already says `[running]`.

If you choose one that is open in the other workspace, AIDE warns you first. Open it here too, and you get four more agents on it, with branches
such as `sam/mercury-2`. Agents in the second workspace have names of their own, see Agent names and colors.

Going there and back without opening anything leaves nothing running. Once it has an agent, it keeps working while you are in the other one. Two
lights beside Settings then show both, and a yellow one has an agent that needs you.

</blockquote>
</details>

<details>
<summary>Closing the window, and the tray</summary>
<blockquote>

AIDE stays in the tray and the agents go on. Click the icon to show the window or put it away, or right-click it for the agents, Stop all and Quit.
A yellow light on the icon means an agent needs you. Without a project there is no icon, and closing the window ends AIDE.

Quit ends every agent and closes AIDE. The next start opens the same agents, and each goes on with its last conversation, also after
restarting the PC. Claude Code's question whether to resume a long conversation is
answered for you. `/clear` begins a new one, and Settings, Window turns this off with "Resume on startup". To have the window's x end AIDE instead, turn off "Close to tray" in Settings.

</blockquote>
</details>

<details>
<summary>Notifications</summary>
<blockquote>

While you are in another window, your desktop tells you when an agent needs you or has finished. Click the message to go to that agent. For work
that agent 1 handed out, only agent 1 reports. Settings, Window turns this off.

</blockquote>
</details>

<details>
<summary>AIDE's own window frame</summary>
<blockquote>

Drag the free part of the bar to move the window, double-click it to maximize, and right-click it for your desktop's window menu. Drag the edges
to resize. "Use system title bar and borders" in Settings gives you your desktop's own frame.

</blockquote>
</details>

<details>
<summary>Runs on the CPU</summary>
<blockquote>

AIDE does not need a graphics card, and draws nothing while nothing changes.

</blockquote>
</details>

</blockquote>
</details>

<!-- /features -->

## Install

You need [Claude Code](https://code.claude.com) and Linux on x86-64.

**Ubuntu 24.04 or newer, Debian 12 or newer**

```bash
sudo apt install curl
sudo curl -fsSLo /usr/share/keyrings/aide.gpg https://kc01-8.github.io/AIDE/aide.gpg
echo "deb [signed-by=/usr/share/keyrings/aide.gpg arch=amd64] https://kc01-8.github.io/AIDE stable main" | sudo tee /etc/apt/sources.list.d/aide.list
sudo apt update && sudo apt install aide-bin
```

**Arch and Omarchy**

```bash
yay -S aide-git
```

It comes from the AUR and is built on your computer, which takes a few minutes.

Then run `aide FOLDER`, or start AIDE from the menu.

## Build

Needs [Rust](https://rustup.rs), Git, the development files of libxkbcommon (`libxkbcommon-dev` on Debian and Ubuntu) and [Claude Code](https://code.claude.com).

```bash
cargo install shpool --version 0.11.8 --locked
git clone https://github.com/kc01-8/AIDE.git
cd AIDE/aide && cargo build --release
target/release/aide PROJECT
```

## Docs

- [User manual](DOCS/USER_MANUAL.md)
- [Change log](DOCS/CHANGELOG.md)
- [Architecture](DOCS/ARCHITECTURE.md), for working on the code

## License

[GPL 3 or later](LICENSE), with an attribution term in [NOTICE](NOTICE).
