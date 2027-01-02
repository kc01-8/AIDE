# AIDE — Change Log

> Record of changes. Newest first. Keep this updated whenever behavior, APIs, files, or known issues
> change — see [README.md](README.md).
>
> **Archival rule:** keep this file under **500 lines**. When it exceeds 500, cut the oldest entries
> (keep the most recent ~6 months) into `DOCS/archive/CHANGELOG-archive-NN.md` (zero-padded,
> incrementing: `-01`, `-02`, …). Leave a pointer line under this header:
> `Older entries: [archive/CHANGELOG-archive-01.md].` Never delete history — move it. Do the cut as
> its own commit so diffs stay readable.

Older entries: [archive/CHANGELOG-archive-01.md](archive/CHANGELOG-archive-01.md)

---

## 2027-01-02 — Agents work together with fewer hold-ups

- **Work from agent 1 stays allowed** until it is reported done or taken back. Before, any other message ended it, even a notice of Claude Code.
- **Agents can build on each other's work before you accept it.** A row after another one can start once the first is ready. AIDE has the first accepted first.
- **Agents say how it stands when they stop:** `work ready` or `waits for Delta`, in the top bar, on the timeline and to each other. They all counted as done before.
- **Files changed by shell commands count right away,** and both agents are told if they changed the same one.
- **Accepting closes only the rows that are finished,** if an agent has more than one and says which.
- Agents hear of claims and of each other only when something changed. Rows with very long titles can be claimed.
- Code: `says.rs`, `crew ready`, `crew waits`, `crew end`, `claim::{close, comes_first, end_job}`, `in_use::clashes`, `Project::merge_into`.

<!-- released 0.1.12 -->
## 2027-01-02 — No false warnings about the same files

- **When agents merge each other's branches, they no longer seem to have changed the same files.** The yellow bars and labels on the timeline are only for
  files that two agents each changed themselves, and agents are no longer held back for the others.
- Code: `in_use::{own, loose}`, `project::author`.

## 2027-01-02 — Animated styles

- **LSD, Shroomz, Nyan Cat, Lava Lamp and Disco move,** in the graphs and behind them. Nyan Cat flies at the end of each line and bar.
- **Four new ones:** Derp (the internet of 2008, on acid), Arcade, Deep Sea and Outer Space.
- **Growing World** has days and nights, trees that sway, falling petals, rabbits, a deer that walks and grazes, and smoke from the hut.
- **Test Weather** has hills with a windmill, a kite, balloons, wind, rain and lightning, and a pot of gold under the rainbow.
- Small words on the graphs are brighter in styles with something behind them.
- Code: `src/scene/`, `scene::guest`, `Look::alive`. Your own styles can use any of the scenes: `scene = "sea"`. Check: `alive`.

<!-- released 0.1.11 -->
## 2027-01-01 — Tags on reference images

- **Agents find reference images by their tags,** without opening them all again. A category says what an image is a reference for, and tags say what is in it.
  Agents tag what they save, and any without tags that they open.
- **Edit** in the image window has the tags beside the name and the category. It was called Rename.
- Agents save images into the project without a permission question for each.
- Agents hear about all new images, not only the first 20, and no longer that one they saved themselves came from you.
- Tags are in `NAME.tags` beside each image, and go along when it is renamed, moved or deleted.
- Code: `images::{tag, find, save_all, tag_all}`, `keep::{images_script, scripts}`, `aide --images`.

<!-- released 0.1.10 -->
## 2027-01-01 — Branches, claims and commits have your Linux username

- **Branches are `sam/alpha`, not `aide/alpha`,** and so are roadmap claims and the branches of pull requests. Commits are by `sam:Alpha`. Branches from
  before are renamed when their agent opens or after its next turn. Claims from before still count as yours.
- Code: `project::person`, `project::branch_owner`, `claim::of_agent`.

<!-- released 0.1.9 -->
## 2027-01-01 — Agents ask before they merge, names everywhere, the window keeps its size

- **Agents ask whether their work should go into your project,** and a yes in their own prompt does it. Send back and Discard are gone from the title bar.
  `accept alpha` and `discard alpha` still work in the master prompt.
- **Other people see the names you gave your agents.** Branches and roadmap claims still said `aide/alpha`, and so did messages about claims. A branch is
  renamed after the agent's next turn. Commits follow a new name without opening the agent again.
- **The window opens as large as it was,** and maximized if it was.
- Code: `aide --accept`, `Project::name_branch`, `Project::branch_of`, `frame::Shape`, `keep::accept_script`. `Message::SendBack` is gone.

<!-- released 0.1.8 -->
## 2027-01-01 — One answer at the usage limit, images agents added, no Accept button

- **What you choose at the usage limit goes to all agents that ask the same.** Each of the four had to be answered. Choices that cost money stay with the one.
- **Alt+I shows images that agents saved in their own copies,** and agents now know from the start where images go. They guessed, so the window stayed empty.
- **The Accept button is gone.** Type `accept alpha`.
- The apt source no longer stays at the old version when the website changed in the same commit as a release.
- The website's small AIDE has the timeline of the app: names at the right edge, the dotted line from the dot, and no Accept button.
- GitHub tests a release faster: each system's checks run on three machines, and libraries are not built again.
- The check for work at rest counts in nanoseconds and also looks right after the start. It had missed the fault in 0.1.6.
- Code: `agent::limit_choice`, `App::share_choice`, `Session::answered`, `images::Library::everywhere`, `Project::image_places`.

<!-- released 0.1.7 -->

## 2027-01-01 — Arch installs from the AUR

- The website and the README say `yay -S aide-git` for Arch and Omarchy.

## 2027-01-01 — Agents no longer wait for work that is already in

- **Claims close when the work is in the project, whichever way it got there.** When agent 1 merged the others' work and you accepted agent 1, the
  others' claims stayed open. Every row after theirs was refused, and the agents stopped to ask you. Claims that are stuck now come loose by themselves.
- **A refused claim says what it waits for.** "Not in the project yet" made agents think you had to push.
- Code: `claim::settle`, `Project::copy_of`.

## 2027-01-01 — Timeline: names at the right edge

- **What comes next starts right at the dot of its line,** and the names are at the right edge of the timeline.

## 2027-01-01 — No resume questions at the start

- **Agents go straight on with their last conversation.** Claude Code asked "Resume this conversation?" or offered a summary in each of them after a
  long break. With Resume on startup on, AIDE answers for the whole conversation, also on a slow PC or with the window minimized.
- Code: `agent::resume_key`, `App::watch`, `Session::reader`.

## 2027-01-01 — Animated graphs always move

- **Matrix, Growing World and Test Weather keep moving** for as long as the graphs are open. Matrix's code only fell when the project changed, and
  the other two stood still while you were in another window. Motion in Settings turns it off.
- Matrix is painted twice as fast.
- Code: `charts::Wanted.step`, `charts::lay`, `hidden_screen.focus_back`.

## 2027-01-01 — Releases come out sooner

- GitHub runs three checks at a time instead of one (`packaging/test.sh`, `JOBS`).

<!-- released 0.1.5 -->

## 2027-01-01 — The apt source gets updates again

- `apt` still had 0.1.0. The release emptied the website's own folder, `site/`, before it copied from it. It now uses `public/`, and `apt.sh`
  refuses `site/`.

<!-- released 0.1.4 -->

## 2027-01-01 — Scanlines

- **Scanlines** like those of an old screen, with a slider in Settings, Window. They follow the curve of the fisheye effect.
- **The fisheye effect has a slider** in place of the switch. If it was on, it is at 40% now, which looks the same.

<!-- released 0.1.3 -->

## 2027-01-01 — Fisheye effect, and window opacity on X11

- **Fisheye effect** in Settings, Window: the whole window bulges a little. Off by default, and the same on X11 and Wayland.
- **Window opacity works on X11 too.** The slider and Blur background were missing there without a word.
- Blur background always shows. Where the desktop has no blur, as on GNOME, it says so.
- Code: `lens.rs` in the renderer, `check.py fisheye`, `vendor/softbuffer`, `no_blur`. `Settings::make_solid` is gone. `tools/capture.py` can run an X11 program (`CAPTURE_X11=1`).

## 2027-01-01 — Reference images, and Accept says what it did

- **Reference images on Alt+I.** Categories, a grid that follows the size of the window, full size with a click, names, and a question before
  deleting. Enter on a full-size image sends it to an agent, with a message if you like. Agents and the master prompt know all of them.
- Add images with the file dialog or Ctrl+V, or put them into `DOCS/reference/CATEGORY/`.
- **After Accept, the agent's title bar says what was merged,** or why it was not. Before, the buttons only went away.
- docs-system 1.3.0 knows `DOCS/reference/`.
- Checks type underscores. Folders with one in their name failed by chance.
- Code: `images.rs`, `images_page.rs`, `dialog::{images, paths}`, `Order::Images`, `Space.outcome`, `check.py images`. `keep::command` has `reads`.

## 2027-01-01 — New users no longer get stuck on the first start

- **No setup screen.** AIDE only asks for the project. Names, style and shortcuts start with the defaults and are in Settings.
- **Bold text shows on Ubuntu.** Headings, agents' names and the word on the Start button were missing wherever Open Sans was not installed.
  The font now comes with AIDE.
- **Open** and **Browse…** beside the project field. Browse opens the desktop's folder dialog. Open without a folder says what is missing.
- **The window fits the screen.** On laptops, the lower part and the buttons of the title bar were outside of it.
- A folder entered in the master prompt opens as the project when none is open.
- **Claude Code's trust question comes up in one agent only,** also if a folder above the project is trusted. In the home folder only one agent opens.
- **Names you gave your agents are used everywhere:** also in the titles of accepted work, in the message about a conflict and in the shortcut
  overlay. Agents that are open hear their new name.
- The start page says if Claude Code is missing, and the master prompt works once it is installed, without a restart.
- Code: `fonts.rs`, `dialog::folder`, `trust::is_home`, `project::retitled`, `project::TRAILER`, `check.py first`. `App.setup` and
  `setup_page` are gone. `tools/portal.py` also finds folders.

## 2026-12-31 — AUR packages published separately

- `release.yml` publishes `aide-bin` and `aide-git` in separate jobs, and `publish.sh` removes files of a former package.

## 2026-12-31 — A website
- **https://kc01-8.github.io/AIDE/** has a small AIDE you can try in the browser, a video of the real one, every style, and how to install it.
- The README has install commands for Ubuntu, Debian, Arch and Omarchy.

<!-- released 0.1.0 -->
## 2026-12-31 — AIDE 0.1.0, the first release
- **Up to four Claude Code agents side by side,** each with its own copy of your project, and one prompt for all of them.
- **A live timeline** of commits, tests and docs, for your agents and everyone else on the project.
- **You decide what gets in:** look at an agent's changes, then accept, send back or discard them, or open a pull request.
- **Agents that work together:** agent 1 can plan and hand out work, and two agents never edit the same file at the same time.
- **Your look:** 28 styles, live graphs, backgrounds and transparency.
- For Linux on x86-64, on Wayland and X11. No graphics card needed. Packages for Arch, Ubuntu 24.04 and Debian 12 or newer.

<!-- released 0.0.0 -->
## 2026-12-31 — Agents resume their conversation
- **After Quit or a restart of the PC, each agent goes on with its last conversation.** Settings, Window: Resume on startup.

## 2026-12-31 — Agents that work together
- **Work from agent 1 is no longer blocked:** the others do it under agent 1's roadmap claim, and may run programs and tests for it.
- **Agents hear what the others do** before and after everything they do, if something changed.
- **The timeline always shows what a working agent does next,** also before its first edit: edits, tests, docs, a commit, a report to agent 1.
- Agents that were open before the update need to be closed and opened again for this.

## 2026-12-31 — A forest and weather behind the graphs
- **Growing World has its forest:** it grows with commits and finished roadmap items, up to a deer and a hut.
- **Test Weather follows the tests:** a storm while an agent's fail, a rainbow when they pass again, then sun. The app's colors change with it.
- **Settings use plain names:** Global, Agent 1 to 4, Blur background, Image tint, Worktrees, Keyboard shortcuts and others.
- A style of your own can have a scene too: `scene = "world"` or `"weather"`.

## 2026-12-31 — Two workspaces you can tell apart
- **Agents in the second workspace have names of their own:** Mercury, Venus, Mars and Saturn, or what you pick in Settings, Agents.
- **Projects that are open say `[running]`** in the list, and AIDE warns before it opens one in both workspaces.
- **Long messages are sent again.** AIDE typed them into the agent's prompt, but did not press Enter if the beginning had scrolled out of sight.
- The master prompt passes your words on as you typed them.
- Fixed: agent 1 in the workspace behind handed its work to agents of the one on show, and what agents in a second set left was committed
  in the copies of the first.

## 2026-12-31 — One tray icon
- **Starting AIDE from the menu brings up the one that is open.** Before, each start made another empty window with an icon of its own.
- Without a project there is no tray icon, and closing the window ends AIDE.

## 2026-12-31 — Agents commit as they go
- **Every step is in the history:** agents are told to commit after each one, and what is left when they stop is committed for them.
- Agents that are already open get this once they are closed and opened again.

## 2026-12-31 — Pull requests and GitHub's checks
- **`pull request alpha`** opens a pull request with an agent's work, or adds to it. The strip above the agent shows how its checks went.
- **A failed check goes to the agent** with **Fix** or `fix checks`. Commits on your branch turn green or red on the timeline.
- **Accept brings in a pull request that was merged on GitHub,** also a squashed one.
- Needs GitHub's program `gh`. Settings, GitHub turns it off. `check.py github` checks it with stand-ins for GitHub and `gh`.
- `check.py settings` clicks in the right places again. It failed since the page got its section for new copies.

## 2026-12-31 — Comment on lines of an agent's changes
- **The changes have a page of their own** instead of a pager. Choose a line, type a comment, and send all of them back as one message.
  Comments stay with their lines while the agent goes on, and Ctrl+click opens a line in your editor.
- `check.py review` checks it, also with 20000 changed lines.

## 2026-12-31 — Files open in your editor, and agents keep out of each other's files
- **Open files in your default editor:** Ctrl+click a path in a terminal, `open cart.rs:20 from bravo` in the master prompt, or ask an agent.
  Alt+E opens the file the agent changed last, Alt+Shift+E its folder.
- **Two agents no longer change the same file at once.** AIDE keeps a short list of names per agent and checks before every edit. If it happens
  anyway, a yellow bar joins the two on the timeline.
- **New copies are ready to run:** `.env` files or those in `.worktreeinclude` come along, a setup command per project runs first (Settings, New
  copies of this project), and each agent has ports of its own (`$AIDE_PORT`).
- **`run`** in the master prompt has agents start the project: `run alpha and bravo`.
- **Notifications** when an agent needs you or has finished, while you are in another window.
- `check.py files` checks all this. `check.py scroll` takes the best of three rounds, because one slow moment on GitHub's computers failed it.

## 2026-12-31 — Features in the README, made from the manual
- **The README has a Features section** with dropdowns inside dropdowns. `tools/readme_features.py` makes it from Part II of the manual.
- **Part II of the manual is sorted by feature:** agents, master prompt, timeline, graphs, look, shortcuts and settings, projects. It now has the
  names of all styles, agent styles and graphs, and all four sets of shortcuts.
- GitHub's tests fail if the README is out of date, or if the manual leaves out a style, graph, command or shortcut.

## 2026-12-31 — Plainer README text
- The README says why you would use AIDE, instead of listing its features.
- `check.py widgets` and `settings` run with ImageMagick 6 (Debian 12, Ubuntu 24.04), and `settings` finds Alpha's button with DejaVu Sans too.

## 2026-12-31 — Matrix graphs are made of falling code
- **The Matrix style has a fill of its own,** `code`: bars, areas and pies of falling letters with shining edges, and faint rain behind each
  graph. The rain moves on when the graphs change, so it costs nothing at rest. Any style can use it.
- **The README's clip shows more styles:** calm ones over the agents, and Nyan Cat, Shroomz, Matrix, 80s Corpo and Growing World over the graphs.
- `assets/social.png` is the picture for links to the project. It is set by hand on GitHub: Settings, General, Social preview.
- Code: new `aide/src/code_rain.rs`, `Fill::Code`.

## 2026-12-31 — README with a clip of everything
- **New README:** logo, name, subtitle, and one clip in `assets/demo.gif`, recorded by `tools/demo.py` with scripted agents in a made-up project.
- **In narrow windows an agent's bar fits:** the test result is a green or red dot, and "changed" is left out. Buttons used to run over the edge.
- **Signs that are also emoji are drawn as text** when they have one cell, such as the star Claude Code turns while it works.
- Code: new `tools/demo.py`, `tools/demo_agent.py`; `Painter::letter`, `SIGNS`.

## 2026-12-31 — Backgrounds and transparency in Settings
- **A section in Settings:** separate sliders for the window, the UI elements and the text, and an image, a color and an opacity for the whole app,
  all agents, each agent, and each part of the window. "Choose…" opens the desktop's file dialog.
- **New settings `ui_opacity` and `text_opacity`.** They reach everything, also the terminals, the timeline and the graphs.
- Three agents: the choices are called Portrait and Landscape, as for two.
- Code: new `aide/src/dialog.rs`, `style::see_through`, `colors::set_clear`, `Settings::own`, `Area::table`, `tools/portal.py`; `set_clear` in `vendor/`.

## 2026-12-31 — Agent 1 leads
- **Lines to plan, discuss, delegate or research go to agent 1,** which works with the others: it gives them work, hears when they are done
  or need you, reads their answers, and hands out what comes next. It cannot accept, discard, stop or open anything.
- **A plan is rows on the roadmap.** You agree to it with Accept. A row with `After: "TITLE"` in its notes cannot be claimed before that one is in
  the project.
- **`effort high` and `model opus`,** for the agent in use or with a name. Each agent shows its model and effort.
- **The gray suggestion can be a line by Claude,** from what the agents just did. Asked for only while you are in the prompt.
- **Holding ↑ or ↓** keeps moving through the graph list and the project list.
- The master prompt also works when AIDE is started from the desktop's menu.
- Code: new `aide/src/crew.rs`, `crew*.md`, `instance::ask`, `Door::listen`, `Order::Lead`, `keep::crew_script`, `Session::drafting`, `check.py crew`.

## 2026-12-31 — Agents open from the menu again
- **Started from the desktop's menu, AIDE finds Claude Code** and everything else a terminal finds. Agents closed at once there. If Claude Code is
  missing, AIDE says so.
- **Quit is immediate.** The window and icon go at once and all agents close together, instead of half a second each.
- **Full screen names every commit** and shows who made your own line too.
- **What agents did before the last commit, and in earlier sessions,** is on the timeline.
- Code: new `terminal/src/path.rs`, `Project::records`, `without_git`.

## 2026-12-31 — What comes next, and who made what
- **The timeline shows what is next,** right of Now, faint and dotted: builds and tests that run, those still due, docs, waiting messages, and
  the next rows of the roadmap.
- **Every branch has a name in full screen:** who made it, with a color from the style. Agents commit as `NAME:AGENT`, such as `Sam:Alpha`.
- **Quit in the tray ends everything:** all agents, their programs and AIDE. Closing the window is what keeps agents running.
- **A folder that gets Git while it is open** shows its history at once. Its agents go on in the folder, and need no claim there, until they are closed.
- Code: `steps::ahead`, `Follower::coming`, `History.people`, `keep::end`, `Project::set_of`, `Project::continued`, `instance::elsewhere`.

## 2026-12-31 — Ubuntu finds Claude Code
- Agents get the `PATH` that AIDE was started with. On Ubuntu they got the system's own, which leaves out programs in the home folder, such as
  Claude Code.

## 2026-12-31 — Open any folder
- **Git is not needed any more.** Any folder opens. Without Git, or before the first commit, all agents work in the folder itself, so there is
  nothing to accept or discard, and claims are off.
- **`aide` without a folder always shows the first page.** Projects are grouped by when they were last open: today, yesterday, last week, last
  month, last year, over a year ago. Groups without a project are hidden, and the folder AIDE was started in comes first.
- **Claude Code asks once whether it can trust a project.** The other agents open after the answer.
- `--agents` also counts for a project chosen on the first page.
- Code: `Project.git`, `project::SHARED`, `workspace::recent` with times, new `trust.rs`, `check.py anywhere`.

## 2026-12-31 — Glow and motion
- **What has the keys glows,** and the glow glides to the next agent, prompt or timeline, also to and from full screen.
- **An agent that needs you gets a yellow glow** that closes in on it once. Lights of agents at work shine.
- New commits and steps pop in on the timeline with a ring.
- "Glow" and "Motion" in Settings turn them off (`glow`, `motion`). Terminals never move or change size for it.
- Going to another agent takes about 26 ms of work in all, 9 ms with both off. At rest it is nothing.
- Code: new `glow.rs`, `scene::Shape::Halo`, `check.py glow`.

## 2026-12-31 — Startup setup, setting the project, links
- **The first start asks what you want:** project, how many agents and which names, style and keys. Nothing runs before Start.
- **AIDE is in the desktop's menu,** and starts without a project: it asks for one. `aide` outside a project does the same.
- **Paste a folder into the master prompt** and it asks `Set project to NAME? [Y/n]`. Enter or y goes there, n leaves the text.
- "In a new project" in Settings (`agents = 4`) sets how many agents one starts with.
- **Ctrl and a click open a link in a terminal,** underlined while Ctrl is held. Only `http` and `https`.
- Fixed: news after a change of workspace could go to the one that was left.
- Code: `terminal/src/links.rs`, `App::setup_page`, `App::open_project`, `workspace::folder`, `check.py setup`.

## 2026-12-31 — Tray
- **Closing the window puts AIDE in the tray,** and agents keep working. Click the icon to bring the window back or put it away. Its menu goes
  to an agent, stops all, or quits. The icon gets a yellow light when an agent needs you.
- Without a tray, or with "Stay in the tray when closed" off in Settings (`tray = false`), closing ends AIDE as before.
- **Starting AIDE again for a project that is open shows the window that has it.** Two would have taken the agents from each other.
- Code: new `tray.rs` (with `ksni`) and `instance.rs`; the app is an `iced::daemon` now; `tools/hidden_tray.py`, `check.py tray`. Check scripts no
  longer reach the real desktop's message bus.

## 2026-12-31 — A second workspace
- **Alt+Right goes to a second, violet workspace, Alt+Left back.** It asks for a project: one from the list, or a folder you type. Open
  the project you already have, and it gets four other agents (`aide/alpha-2` and so on).
- **It loads only when you open something in it,** and unloads when you leave it without an agent. Out of sight, its agents go on.
- Two lights beside Settings show and switch workspaces while there are two. One turns yellow when an agent there needs you.
- Stop all (Alt+Backspace) stops the agents of both.
- Code: new `workspace.rs` with `Space`, the state of one workspace; `Message::In` brings news to the right one; `Project.second`;
  `check.py spaces`.

## 2026-12-31 — Roadmap claims, and test results beside Accept
- **Agents claim a row of `DOCS/ROADMAP.md` before they can change anything.** Until then AIDE blocks every tool that could, also if
  the check itself fails. Reading and answering questions need no claim. AIDE makes the commit, as the first one on the agent's
  branch, with a blue dot on the timeline.
- **Nobody gets a row that somebody has:** not another agent, and not another person who uses the same Git server. Only the row's title
  and your Git name are pushed. The claim ends when the work is on the server, is discarded, or is given back.
- **Settings, Roadmap claims:** shared over Git, only this PC, or off. The roadmap panel shows who has what.
- **Beside Accept:** whether the tests passed, failed, never ran, or are older than the last change.
- Agents that are running already get this after `/exit` and opening them again.
- Code: new `claim.rs`; `aide --claim`, `--guard` and `--brief` for the agents; `keep::claim_script`, `claims_file`; `check.py claims`.

## 2026-12-31 — Layouts, agent styles, and a timeline that shows more
- **Settings, Layout:** two agents side by side or one above the other, and three with a tall one on the left or a wide one at the
  bottom. Agents take these places in order, so with two or three open they no longer keep the corners they have with four.
- **Timeline:** an agent's line rejoins yours when its work is accepted, and breaks off again when it begins something new. Accepted
  work keeps its color and its dots, also after `/clear`.
- **Dots have colors:** tests that passed are green, failed red, docs yellow. Settings, Timeline dots changes them.
- **Accept merges `DOCS/*.md` line by line,** so several agents can each add a changelog entry or change neighboring roadmap rows.
- **Settings, Agents:** agent styles (names and colors) to pick from, save and share. The first color is the usual one, with an
  outline. An undo button goes back to what was saved.
- **Context** above the timeline switches between percent and tokens every 7 seconds.
- Code: new `merge.rs`, `team.rs`, `agents/*.toml`; `Step.act` replaces `Step.task`; `check.py timeline`.
