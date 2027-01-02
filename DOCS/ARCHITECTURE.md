# AIDE — Architecture (Agent Reference)

> **Audience: AI agents / developers who need to work on this codebase without reading every file.**
> Pair this with [MODULE_MAP.md](MODULE_MAP.md) (per-file API) and [USER_MANUAL.md](USER_MANUAL.md)
> (domain concepts & end-user behavior). Keep this file current — see [README.md](README.md).

---

## 1. What it is

A Linux desktop app that runs up to four Claude Code agents side by side, with a live timeline of the project.

- **Status: pre-alpha.** The app, `aide/`, runs four agents with a timeline, a master prompt, two workspaces and a
  tray icon. Three standalone tests came first: `timeline-test/`, `terminal-test/`, `session-test/`.
- Rust (edition 2024) and **System76's Iced** (`pop-os/iced`, pinned to one revision), drawn on the CPU. Upstream
  Iced replaced its CPU renderer with `vello_cpu` in November 2026; System76 still maintains the one we use.
- The original brief is [archive/AI-Workspace-Design.md](archive/AI-Workspace-Design.md). Where it conflicts
  with these docs, these docs win.

---

## 2. Layers / structure & the hard rules

| Dir | Responsibility | State |
|-----|----------------|-------|
| `aide/` | The app | in use |
| `terminal/` | The terminal widget, its program, and keeping that running. A library that does not depend on `aide/` | in use |
| `timeline-test/` | Standalone test of drawing the timeline on the CPU | laptop run pending |
| `terminal-test/` | One `terminal/` in a window, for measuring | done |
| `session-test/` | Which tool can keep an agent running while the window is closed. No drawing | done: `shpool` |
| `packaging/`, `.github/` | Packages, their tests, and releases | in progress |
| `tools/` | Hidden displays and real key presses for the check scripts; the README's clip and Features section | in use |
| `vendor/iced_tiny_skia/` | The CPU renderer from the same Iced revision, with our patch; see `vendor/README.md` | in use |

**The engine is `shpool`:** it runs the Claude Code sessions, so they outlive the window.

Rules for everything built here:

1. **The CPU is the baseline.** Every feature works without a graphics card.
2. **Slow work never holds up drawing.** Git, agents and tests run off the drawing thread.
3. **Draw nothing when nothing changes.** Idle CPU use is about 0%.
4. **Claude Code runs unmodified,** and the connection to it lives in one place.
5. **Looking at the past never changes the user's files.**
6. **Nothing an agent makes joins the project until the user accepts it.** Accepting never pushes.

---

## 3. Key invariants

- **The timeline widget owns its state** (`State` in `timeline/mod.rs`, kept in Iced's widget tree). The camera is the
  only thing that moves, and all input goes through `Camera`.
- **Frames are requested only while something moves.** `State.animating` is the switch. Leaving it on breaks the
  0% idle target.
- **Every key of ours that works while typing in an agent has Alt,** so it never reaches Claude Code, and no mode is needed. The one
  exception is Ctrl+~, because desktops keep Alt+~. Users can choose others in the settings, always with Alt, Ctrl or Super. Ask
  `keys::now()`; never write a key into code or a message.
- **Colours come from `style::now()`,** never from constants. A style is only a file, so code must work with any of them.
- **Glow is eight small pictures around a place** (`glow.rs`), made once for each look and kept. A new `Handle` for the same look would repaint them
  every frame. While one glides they are made again for each frame, which is cheap because the middle is left out.
- **Only outlines move, never what is in them.** A terminal that changes size makes its program draw everything again.
- **Everything new glides or pops by comparing with what was there before** (`Rings::aim`, `State.known` in the timeline). A change of the window's
  size, or many new commits at once, is shown at once.
- **The first start is the usual start page,** with defaults for everything else. There was a setup page once. Nobody needed it, and people got stuck in it.
- **Text in a weight that no installed font has is not drawn at all,** without an error. Ubuntu has no Open Sans, so every bold word was missing there.
  The font of the interface is therefore in the program (`fonts.rs`, `aide/fonts/`): add a weight there before using it. Terminals use Noto Sans Mono,
  or what fontconfig calls `monospace` where that is missing. Look at the pictures of checks that ran on Ubuntu too, not only at their results.
- **Agents' own names are in commits** ("Accept Kim: …"), so which agent it was stands in the merge's last line, `Aide-Agent: bravo`. Older merges are
  known by their title. A running agent hears about a new name with its next news. Claude Code reads `SESSION.sign` before each command
  (`CLAUDE_ENV_FILE`), so its commits have the new name too. Sessions started before 0.1.9 keep the old author until they are opened again.
- **The window's size is in `~/.local/state/aide/window`** (`frame::Shape`), written half a second after it last changed, and when it closes. It is the size
  without being maximized. Wayland does not tell or take positions. With `--size` nothing is kept.
- **The window is made to fit the screen once** (`Message::Screen`, `fitting`), and then fills it: 1600x1000 does not fit a laptop, or 1920x1080 at
  125%. `--size` turns that off. On Wayland the screen's size is known only some time after the window opens, so it is asked again until it is.
- **A paste in the master prompt is a change of more than one letter** (`workspace::added`). Only then is the line looked up as a folder.
- **Links are only opened if they are `http` or `https`** (`links.rs`), because any program can mark any address as one. Claude Code marks its own
  because `FORCE_HYPERLINK` is in the settings it is started with, so one broken over two lines opens whole.
- **AIDE can be without a window.** `App.window` is None in the tray, and nothing is painted then. `close_window` and `show_window` are the only
  places that close and open it. On Wayland a window cannot raise itself, so `show_window` replaces one that is behind others.
- **Agents' names belong to a workspace** (`agent::name_in`, `Settings::agents_of`). `agent::name` means the one on show, or on another thread and for
  news from the one behind, the one that `agent::within` says. Projects know theirs (`Project.workspace`), and hooks read it from
  `SET.workspace` in the runtime folder.
- **A message to an agent is only sent once it is seen in its text box:** its first or its last 16 letters, because Claude Code scrolls a long one
  (`App::deliver`).
- **Scenes behind the graphs** (`scene.rs`) are pictures of their own under the graphs' one, painted off the drawing thread eight times a second. They
  always move while the graphs are open, without focus too, because the user wants it so. What moves in the graphs themselves (`charts::Wanted.step`:
  falling code, flowing fills, creatures from `scene::guest`) takes every second step of the same clock (`App::blow`, `Look::alive`). Motion off
  stops all of it. 8 to 25% of a core while the graphs are open, and nothing otherwise. Many small pieces go straight into the pixels
  (`charts::lay`).
- **Scenes are pixel art in letters,** each a color in `scene::PAINTS` or in what is given with it. Sizes are in points. Everything follows from
  `step` alone, so nothing is remembered between pictures. Rows of one drawing must be equally long. `SCENES=FOLDER cargo test --release scene_time --
  --ignored --nocapture` saves a picture of each and says how long it takes.
- **The weather comes from `scene::weather`,** over the test results of all four agents. `scene::lit` gives the style its colours for it, but not a
  style whose colours the user changed. `App.look` stays the file's.
- **A start without a project brings up an AIDE that is open.** Each one listens at `.aide-PID.window` in the runtime folder
  (`instance::open_own`, `show_any`), besides the socket of each project. There is no tray icon while no project is open.
- **The tray decides whether closing may hide the window** (`App.in_tray`): if the desktop's tray goes away, the window comes back.
- **How see-through shapes and text are is one pair of numbers,** set by `style::see_through`. The renderer in `vendor/` applies them to boxes
  and letters as they are recorded. Whatever paints its own picture has to apply them itself and paint again when they change: terminal
  rows, the timeline's words and shapes, the graphs, and small icons. Use `style::clear()` in anything new of that kind.
- **A slider changes `App.settings` at once and the file when it is let go** (`Message::Slide`, `Slid`), or every step would be a write.
- **Each open project has a socket `SESSION.window`** in the runtime folder, for `instance.rs`.
- **Agent 1 leads through that socket** (`crew.rs`). Its session runs the script `crew` in the runtime folder, which asks the window. The
  window decides: only agent 1, only free agents, no text that starts with `/`, `!` or `#`, and nothing that is the user's to do. A message
  begins with "From NAME:", so that nobody takes it for the user's. `crew wait` asks once a second, which the socket's own thread
  answers, so nothing is drawn. What it waits for is in `Space.news`, and is lost when the window closes: then `wait` ends and says so.
- **`After: "TITLE"` in a roadmap row** makes `claim::blocked` refuse it until that row is in the project's own roadmap as done, or as an
  agent's row that was accepted. A row that is gone counts as done. Work that its agent says is ready can be built on: the claim merges that branch into
  the copy, and `claim::comes_first` has the first one accepted before the second. Agent 1 is left out, because it merges everyone's on purpose.
- **What an agent says when it stops** is in `SESSION.says` (`says.rs`, `crew ready` and `crew waits NAME`), for every agent and without the window. Claude Code only tells that a turn
  ended. "Ready" holds the commit it was said about, and is void once there is another. "Waits" ends with the next message.
- **A suggestion by Claude** (`Job::Suggest`) is asked for in `App::wonder`: only in the empty prompt, once per finished turn, because it
  counts toward the user's plan. `order::suggests` lets nothing through that loses work.
- **`ksni` stays at 0.3.7** until 0.4 has been out for a while.
- **What belongs to a project is in `Space`,** and `App.here` is the one on show. `App::update` swaps the other one in for news about it
  (`Message::In`, by serial number) and sets `behind`, so that nothing is painted or focused for it. A new message about one project
  has to be added to `Message::within`, or it reaches whichever is on show.
- **A workspace that is left without an agent is dropped.** Its threads end with `Space.alive`, and late news finds no serial number.
- **Agents of the same project in the second workspace are named `alpha-2`** and so on (`Project::agent`), in folders, branches, sessions and merges.
- **No agent changes anything without a claim** (`claim.rs`). A `PreToolUse` hook with `onFailure: "block"` asks `aide --guard`, unless
  `SESSION.claims` in the runtime folder says there is one. `harmless` lists what works without, and says no when in doubt.
- **A job from agent 1 needs no claim of its own** (`claim::held`). `claim::lend` writes the keys of agent 1's claims to `SESSION.job`, and those count for
  that agent until it says `crew ready`, agent 1 says `crew end NAME`, or they are closed. Messages do not end it, because notices of Claude Code are
  messages too. `crew send` is refused while agent 1 has no claim itself.
- **Agents hear of each other before and after every tool** (`aide --news`, `in_use::news`): only lines that changed since the last time, which are in
  `SESSION.news`. Helpers of an agent hear nothing. It takes about 6 ms. Claims of others are told once too (`SESSION.taken`, with `--brief`). `SessionStart`
  forgets both, because it also comes after a conversation was shortened.
- **A new session gets `--resume ID`** (`Project::conversation`): the newest record of this agent that has an answer in it, as Claude Code refuses one
  without. A session that still runs is only attached to.
- **Claude Code asks whether to resume a long conversation after a break,** in one of two ways, and no setting of its own stops both. AIDE answers
  for the whole conversation in an agent's first minute (`agent::resume_key`, `App::resume`), only while the question is the last thing on its screen. `App::watch` looks on a
  thread of its own: `Event::Wakeup` comes once until the window is drawn, so the last output can go unseen, and a timer in the app costs work at rest.
  Resuming uses nothing by itself: the usage comes with the next message. With Resume on startup off, it asks.
- **The usage limit is the account's,** so `App::share_choice` sends the user's choice to every agent that asks the same within a minute.
  `agent::limit_question` reads the choices from the screen, because Claude Code has no hook for them. What may cost money is never passed on.
- **Agents are always told where reference images go** (`in_use::hello`), also before there are any. They guessed, and Alt+I stayed empty. It shows those in
  the agents' copies too (`Library::everywhere`).
- **Hooks belong to a session from its start.** One that was open before an update keeps the old ones until it is closed and opened again.
- **A claim is a ref,** `refs/aide/claims/KEY`, because Git makes a ref only once, here and on the server (`--force-with-lease` with
  nothing expected). KEY is a hash of the title, so `claim::key` and `same` must never change. The ref points to a commit of its own
  without files or parents: pushing the agent's commit would push the user's unpushed work with it.
- **Refs of claims:** `claims/` made here, `shared/` what the server had, `accepted/` the merge that brought the work in. A claim stays
  until the server has that merge, or others would begin again. `.git/aide-place` tells this clone's claims from others'.
- **A claim is done once its work is in the project, not once its agent was accepted:** agent 1 merges the others' work. `claim::settle` closes those whose
  first commit and branch are both in HEAD, if the row is finished or the agent is not busy. It runs before a row is refused, and with each sync.
  An agent with several rows keeps those that its roadmap does not call finished (`claim::close`). `refs/aide/going/` marks them, or its next rest would close them.
- **Everything about claims that uses the network is in `claim::net`:** it asks for no password, gives up after 25 s, and skips the
  project's own hooks.
- **Everything about GitHub goes through the program `gh`** (`github.rs`), so AIDE holds no login. One thread per project asks every 60 s, or
  20 s while checks run, and only about branches that have a pull request, or a pushed commit whose checks are not through.
- **An agent's work leaves this PC only in `github::pull`,** which only the user's order calls. The branch there is `sam/WORK`, after
  what the work is about, not the agent's own branch. The copy's `branch.NAME.aidePull` in Git's config remembers it.
- **A squashed merge has another commit than the agent's,** so Accept does not merge then. `github::bring` moves the user's branch
  forward and `Project::renew` starts the copy again there, keeping the old work under `refs/aide/discarded/`.
- **Files in use** (`in_use.rs`) are names in `SESSION.files` in the runtime folder, the last changed one at the end. They are not in `DOCS/`,
  because the agents' copies would see each other's lists only after a merge. A `PreToolUse` hook on edits runs `aide --using`, which adds the
  file or refuses it with exit code 2. A busy agent's file is always refused; one that waits to be accepted, or that is newer in the project,
  once per file (`SESSION.told`). `DOCS/*.md` are left out.
- **The lists follow Git:** `Project::work` calls `in_use::refresh`, which takes off what has no changes, but never while the agent is busy,
  since the hook runs before the edit. Changes made through the shell get in there too, so they show but are not prevented. `--news` refreshes
  the list after each shell command that does more than read, and `in_use::clashes` tells both agents once about each file they share.
- **Only an agent's own commits count** (`in_use::own`), by their author, because agents merge each other's branches and would all seem to have
  changed the same files. Of a merge only what was settled by hand counts (`git log --remerge-diff`), and what an unfinished one staged does not.
  Commits with an author nobody has, as after a change of names, count on the branch where they were made.
- **Agents commit without being asked.** `--hello` tells them to after each step, and a `Stop` hook (`aide --save`, `Project::save_turn`) commits the
  rest. The hook runs without AIDE's window too. It skips a merge or rebase that is not finished, and names the commit after the claim and
  the files, never after what the user typed, because commits can become public.
- **The setup command comes from the user's settings only,** never from the project: a cloned project could otherwise run anything. It waits in
  `$XDG_DATA_HOME/aide/setup/SESSION.sh` and removes itself once it went well.
- **Changes are laid out once** (`review::Rows`, by content and width) and drawn from the first visible row, so a long diff costs no more than a
  short one. Moving the cursor raises `version`, other lines or comments raise `content`; mixing them up makes every key slow.
- **While the changes are open the keys belong to the comment field** (`Spot::Review`), so that typing never needs a mode. `App::go(Spot::Agent)`
  turns into it by itself.
- **Nothing on the screen is ever run.** `editor::open` gives text files (no zero byte in the first 8000) to the editor, a fixed list of other
  kinds to `xdg-open`, and refuses the rest. `xdg-open` with any file could start a program.
- **The settings file belongs to the user.** Only `look::change` writes to it, and keeps comments and everything else. All of it
  goes through the watcher thread, one change after another, and shows once the file has been read again (`Message::Loaded`).
- **Commands in `graphs.toml` run as the user.** They come only from the user's own settings folder, never from a project. Each
  gets 10 seconds, and nothing it starts is left running.
- **`Screen` decides who gets each key:** only the part in `Spot` does. Every widget would otherwise type along.
- **Enter follows a message only once its text shows on the agent's screen** (`App::deliver`), and never while the agent asks
  something. Otherwise Enter could approve a permission question.
- **Accept is all or nothing:** `Project::accept` tries the merge with `git merge-tree` before touching a file.
- **`DOCS/*.md` merges line by line,** through `merge.rs` as Git's merge driver, because agents who work at once all add to the top of
  the same changelog. Only two different changes of one line are a conflict. It is passed with `-c` for these merges alone, so the
  project's own Git settings stay as they are, and an agent that merges by itself does not have it.
- **Two and three agents are placed in order, four by corner** (`Layout::slots`).
- **Only `places::arrange` decides where things go.** Backgrounds are painted for exactly those places.
- **The user's own Claude Code settings are never changed.** Everything AIDE needs goes in a `--settings` file per session.
- **The graphs are counted only while they show,** on another thread, and again when a branch moves or a document is saved.
  Painting them is slow too: `charts::paint` makes one picture on another thread, and `Sheet` shows the last one until then.
- **Red and green dots have to be true.** `steps::outcome` says nothing unless it knows: a test behind a pipe needs a result in its
  output, and one in the background stays plain. A command counts as a test by `steps::runs_tests`.
- **An agent that has nothing new has no line** (`Branch.resting`). Its line leaves yours at its first step, not at the commit its copy
  is from. Accepted work is known by its merge's message, `Accept AGENT:`, so that wording must stay.
- **An agent's steps are drawn, never stored:** `History::with_steps` adds them to a copy of the Git history. They come from the
  session's record, whose place Claude Code gives its status line. Its format is not promised, so `steps.rs` skips what it does
  not know, and the timeline then shows commits only.
- **The prompt chooses an agent once, at the first letter** (`App::guess`), so that it cannot change just before Enter.
- **Exact lines never reach a model:** `order::exact` reads commands and lines that begin with a name. Everything else goes to the
  master prompt's own Claude (`master.rs`), unless the user picked an agent with Tab or `master` is "off".
- **The master prompt's Claude has no tools** and only answers with orders. The app carries them out, with its usual checks: clear
  and accept are written out in the prompt first (`Order::check`), Discard asks on the agent. A text that begins with `/`, `!` or
  `#` is sent only if the person typed it. If anything goes wrong the line comes back and nothing is sent.
- **What it knows is one short file,** made from `master.md`. Add to that rather than to the code, and keep it short: it is sent
  with every new conversation. After a change run `real_master` (the numbers are below, under The master prompt).
- **Only `master.rs` knows which program that is.** Another one needs its own `Talk`: text in, JSON lines out.
- **An agent's name and colour:** the user's own (`[names]`, `[colors]`), else the agent style's (`team`), else, for a colour, the style's.
- **Names and colours are looked up when a line is read,** so the prompt always knows what the settings say now.
- **Other people see an agent's name, never its place:** in commits, claims (`name:`) and its branch. Before
  it stands the Linux username (`project::person`), not the name in Git. A roadmap's owner is the branch alone, `sam/alpha`; `of_agent` and `taken` in
  `claim.rs` still know the `Sam / aide/alpha` of before 0.1.10. Git cannot have both `sam` and `sam/alpha`, so with a branch `sam` the old name stays. Folders and sessions use `project::AGENTS`, because
  Claude Code keeps conversations by folder. The branch is in `worktrees/ID/AGENT.branch`, so ask `Project::branch` and never build its name. It is renamed
  only when nothing is about to use the old one: before an agent opens, and after its turn (`name_branch`, `aide --save`).
- **Agents merge their own work after a yes** (`aide --accept`, in the runtime folder as `accept`). They ask in their own prompt, so the title bar has no
  buttons for it. Only the greeting tells them to wait for the yes: nothing else stops an agent that does not.
- **Late news about an ended agent must not reach the next one in its corner:** compare `run` first (`App::terminal`).

---

- **Reference images are only files,** `DOCS/reference/CATEGORY/NAME.png` in the project's own folder, also for agents in a worktree: they get full
  paths, and a rule in their settings lets Claude Code read that folder without asking (`reads` of `keep::command`). Committing them is left to the
  user, because they may be somebody else's pictures and the project may be public.
- **Tags are a text file beside each image,** `NAME.tags`, one line with commas. One file for all would have four agents writing to it at once. Everything in
  `images.rs` that moves, deletes or replaces an image does the same with its tags, unless another of the same name (`a.jpg` beside `a.png`) still has them.
- **Agents use the command `images` for them** (`aide --images`): `images WORDS` finds, `--add FILE CATEGORY/NAME TAGS` saves, `--tag FILE TAGS` tags. Their own text
  search skips what `.gitignore` names, which reference images often are, and Claude Code asks the user each time an agent writes outside its copy.
  All such commands are in `keep::scripts`, which is what may run without asking and without a claim.
- **Pictures are read two at a time off the drawing thread,** at exactly the size they are shown in (`App::load_images`). Small ones are kept while
  AIDE runs.
- **What a button did shows where it was clicked.** Accept once only said so in the prompt line, and it looked as if nothing had happened
  (`Space.outcome`).

## 4. Conventions

- **Red and green mean failing and passing only.** Never use them as decoration or branch colours.
- **Agents keep fixed places.** Renaming changes a label, never a position or a key.
- **Dragging follows the hand exactly.** Springs act only after release, and any animation can be interrupted.

---

## 5. Data flow

`timeline-test`: `git log` → `history::load` → `history::arrange` (branch lines and lanes) → `Camera` picks the
view → `scene::shapes` lists what is visible at that zoom → `paint::on_canvas` (default) or `paint::Tiles` draws it.
Names and dates go through `paint::Words`.


`aide`: `Project::open` makes the agent's Git worktree and gives the shpool command → `Session` runs it → `Terminal` draws it.
`Screen` takes the app's keys (`app_key`) and passes the rest to the part with the focus.
Claude Code hooks write one word to a status file → a watcher thread reads it every 0.5 s, with the settings' and branches'
times → `Message::States`, `Moved` or `Loaded`, only on a change. Output or a change → `App::look` → `Project::work`
1.5 s later. Branch moved → `history::load` → `Timeline`. Settings → `App::wear` → `App::paint` →
`Backdrop::paint` on another thread → `Screen` places the finished pictures. Settings page → `App::change` → the watcher writes the
file → `Loaded`.

Usage: Claude Code gives its status line command JSON → our stand-in (`keep::USAGE`) saves it to `NAME.usage`, and to
`account.json` when it has the account's limits, and prints nothing → the watcher → `Message::Usage`. Documents:
`Project::documents` → `Message::Board` → the panel. Graphs: `facts::load` →
`Message::Counted` → `charts::paint` → `Message::Sheet` → `graphs::Sheet`.

Master prompt: a line → `order::exact` → an `Order`. If that finds nothing: `Job::Ask` with what each agent is doing → the thread in
`master.rs`, which keeps one `claude -p` running → `Message::Master` → `App::heard` → one or more `Order`s.

`terminal`: program → pty → `alacritty_terminal` parses it on its own thread into `Session.term` → `Proxy` sends
at most one wake-up until the next frame → `Terminal::read_screen` copies the visible cells to `Look`s and frees the
lock → `Painter::row` turns each row into an image, or finds it already drawn → Iced places the images.
Input goes back through `keys::encode`, `keys::paste` or `keys::mouse` → `Session::send`.

---

Edits: the hook's `aide --using` writes `SESSION.files` → the watcher thread reads all four every 0.5 s → `Message::Using` → Alt+E and the
timeline's overlaps (`in_use::overlaps`). `SessionStart` runs `aide --hello`, which tells an agent its name, ports and how to show a file.

## 6. Storage & external services

`timeline-test` only reads a Git repository, through the `git` program. It writes nothing and uses no network.
`aide` keeps the agents' copies in `$XDG_DATA_HOME/aide/worktrees/PROJECT-HASH/AGENT` (default `~/.local/share`), and adds a
branch `aide/AGENT` per agent to the project. It never removes either. Discarded work stays in `refs/aide/discarded/`. Settings are in
`$XDG_CONFIG_HOME/aide/`: `settings.toml`, `graphs.toml` and the user's own styles in `styles/`. `$XDG_DATA_HOME/aide/docs-system/` is our copy of the
docs-system plugin (MIT), used with `--plugin-dir` in new sessions of users who do not have it.
The last known account limits are in `$XDG_STATE_HOME/aide/account.json` (default `~/.local/state`), because a session knows them
only after its first answer. `view` beside it holds the open panel and the chosen graphs. `projects` lists the projects used in each workspace. `$XDG_DATA_HOME/aide/open/PROJECT-HASH` lists the
agents that were open, for the next start. The plan's name comes from
`claude auth status`. AIDE itself uses the network only for
GitHub (`gh`, see section 3) and roadmap claims. Those go through `git`: it fetches the project's branch and `refs/aide/claims/` from its server once a minute, and pushes claims.
With `claims = "local"` or `"off"`, or without a server or a roadmap, it uses none.
The master prompt's Claude runs in `$XDG_DATA_HOME/aide/master/PROJECT-HASH/`. The `CLAUDE.md` there is its quickstart, rewritten with
the current state for every line, and handed over as its system prompt, because `--safe-mode` keeps the user's add-ons and instructions
out. It gets the project's name and folder, the agents and their last tasks, the commands, and the names of programs running in the
project (without options, which can hold passwords). It counts toward the user's plan, starts afresh after 8 lines so that old ones
do not get mixed into new ones, and leaves memory after 5 minutes without a line.
`aide --install-icon` writes `aide.desktop` and two icons to `$XDG_DATA_HOME`; nothing else does.
Its own libraries: `serde_json` (Claude Code's JSON), `image` (backgrounds), `toml`, `toml_edit` and `serde` (settings), `tiny-skia` (graphs;
BSD), the rest MIT or Apache 2.0. The styles and the look of the graphs are ported from Claude Customizer (MIT).
`terminal-test` stores nothing. With `--keep`, `shpool` holds the sessions:
one background process for all of them, with its socket, settings, and each session's Claude Code settings and status
file in `$XDG_RUNTIME_DIR/aide/`. They end with the
program, or when the PC restarts. `shpool` comes from cargo, version 0.11.8 tested, Apache 2.0.

---

## 7. Known quirks

- **Iced's CPU renderer repaints overlapping changes again and again.** Every changed label or image is its own
  dirty area, and only some get merged. One panned frame made 16 areas and took about 120 ms. The fix is in
  `Timeline::draw`: the layer's height changes by up to 0.064 px with each new picture, which makes Iced repaint the
  layer once, as a whole. Any widget with many moving parts needs this.
- **Unpatched, the CPU renderer wipes and fills a mask as large as the window for everything that sticks out of its
  area,** which is most of a page while it scrolls: 42 ms a step on the settings page. Our `direct.rs` draws boxes and
  letters without masks, about 1 ms. Repainted areas are whole pixels, or see-through boxes get lines through them.
- **Buttons and other controls come from `ui.rs`,** so that they look and answer the same everywhere. `Kind::Main` is
  for the one thing to do next.
- **Fades ask for a frame every 8 ms** with `request_redraw_at` (`press.rs`). `request_redraw` alone draws as fast as it can on
  displays that do not hold frames back, which cost five times as much. `check.py scroll` measures it.
- **Placing text is slow, letter by letter,** at about 0.1 ms per label. `paint::Words` draws each text once as an
  image.
- **Placing an image costs about 5 ns a pixel on the test PC, even where it is blank.** Trim images to their content.
- **Iced's canvas `Cache` stores shapes, not pixels,** so on the CPU it saves no drawing.
- **Plain drawing beat tiles** in `timeline-test`. Tiles stay behind `--tiles` for comparison.
- **Within one Iced layer the CPU renderer draws quads, then shapes, then images, then text.** Anything that
  must sit above an image needs its own layer (`with_layer`).
- **Image positions are cut down to whole pixels,** so `place` in `timeline.rs` aims 0.1 px inside the right one.
  Without that, gaps appear between tiles.
- **Placing images needs our patch for terminals.** Unpatched, a full 1080p redraw takes 16 ms; with it, 7 ms.
- **Terminal rows are cached by content, not position,** so scrolling redraws nothing but new rows. Everything that
  changes how a cell looks must be in `Look`, or stale rows appear.
- **Line, block and braille characters are drawn in `boxes.rs`,** because fonts leave gaps between cells and draw
  unset braille dots. `⏺` is shown as `●`, since most systems only have it as an emoji.
- **Started from inside Claude Code, the app drops the inherited session variables** (`forget_outer_session`), so the
  new session does not think it belongs to the old one.
- **Programs may set the clipboard but not read it.** It could hold a password.
- **The Iced revision is written in five places:** `Cargo.toml` in `aide`, `terminal`, both tests that draw, and
  `vendor/iced_tiny_skia`.
  They must match, or two copies of Iced get built and nothing fits together.
- **Iced needs its `winit` feature named** in System76's version, or `run` does not exist. Space arrives as the
  character `" "`, not as a named key.
- **Connectors crossing more than 4 lanes are drawn as stubs** (`scene::REACH`), for clarity and speed.
- **shpool's default engine loses things on reconnecting** (styles, links, special keys). `session_restore_engine = "vterm"`
  does not. It is labelled experimental.
- **shpool reads `{...}` in a command as its own placeholder.** Pass JSON settings to Claude Code as a file.
- **`shpool attach` with an unknown name starts a plain shell,** and a session that ended a moment ago can still be in
  `shpool list`. So always pass `--cmd`; a running session ignores it.
- **Start a program only once the window's real size and scale are known.** A size change while shpool restores the screen
  garbles it.
- **Left on an empty Claude Code prompt opens the list of all agents** and moves the session to the background, in any
  terminal. `disableAgentView: true` in a `--settings` file prevents it. It also turns off `claude attach`.
- **See-through windows on X11 need our copy of softbuffer** (`vendor/softbuffer`): the original refuses a window with an alpha channel, and the
  app stops at once. `check.py clear` tries both X11 and Wayland.
- **The fisheye effect and scanlines change finished pixels** (`lens.rs` in the renderer), so nothing that draws knows of it. The flat picture is kept, and only
  what changed is bent again. `Screen` passes the pointer through `lens::at`, so a menu drawn outside of `Screen` (an Iced overlay) would need that too.
  Edges stay in place, which keeps resizing at the window's edge right. Four agents redrawing all the time at 1920x1080 on two cores: about 50 frames
  a second with it, 215 without (`bench.sh tui fisheye`).
- **Only some desktops blur what is behind a window.** GNOME does not, and on X11 the window library cannot ask for it. `no_blur()` has the reason,
  and Settings shows it in place of the switch.
- **Each level of backgrounds is its own Iced layer,** because within a layer images always cover plain areas.
- **A new worktree of a trusted project opens without Claude Code's trust question.** In an untrusted one every agent would ask, so only the first
  opens, and the others (`Space.held`) once the answer is in Claude Code's own file or the first agent reports something. AIDE never writes there.
- **Trust in a folder above does not count** (`trust::given`): Claude Code does not extend it to a repository inside. For a plain folder the first
  agent opens without the question, and the others follow as soon as it reports. For the home folder the answer is never kept, so only one agent opens.
- **shpool gives sessions the `PATH` of `/etc/environment`** where that has one, as on Ubuntu. `keep::command` starts programs through
  `env PATH=…` for that reason.
- **Without Git (`Project.git` is false) every agent's place is the user's folder itself.** Nothing of AIDE may be written there, and what resets or
  commits must stop first: `work`, `changes`, `accept`, `discard`, and all of `claim.rs`. Its sessions have another ID than with Git. A
  project that gets Git while they run stays as it is until they have ended (`Project::continued`).
- **`projects` in the state folder has a line per project: workspace, time, folder.** Lines from before the time was kept have none.
- **`shpool list` starts shpool's background process,** so `keep::running` is called before several sessions open at once.
- **Never start Claude Code with `XDG_DATA_HOME` changed.** Its updater installs itself there and points the user's `claude`
  command at it, so removing a temporary folder breaks `claude`. `aide/check.py` runs a shell instead.
- **Finding interface add-ons:** `claude plugin list --json`, then any whose folder has `"modules"` in `hooks/*.json` or
  `.claude-plugin/*.json`, plus the built-in ones for interface and notices. `enabledPlugins: {id: false}` turns each off for the
  session. `cc-plugin-buddy@builtin` is not in that list and is always named.
- **`--safe-mode` and `--bare` are no use for clean terminals:** they also drop `CLAUDE.md`, skills and hooks.
- **Claude Code's logo has no off switch.** `view.rs::hide_logo` leaves those rows blank, by their block characters and
  "Claude Code v". A new logo design needs a change there.
- **Claude Code keeps an empty row for a status line,** whatever that prints. `view.rs::close_gap` moves the row to the top when
  drawing, and `locate` undoes that for the mouse. It looks for two rules with the typing area between them.
- **KDE and GNOME use Alt+` and Alt+~ to switch between an app's windows** and never pass them on. Hence Ctrl+~ for the keys overlay.
- **On Wayland a window has no icon of its own:** the desktop finds it by the app id, `aide`, in an installed `aide.desktop`. A running
  desktop remembers a missing icon, so `icon::install` ends with `xdg-icon-resource forceupdate`
  and KDE's `iconChanged` signal.
- **The window has no title bar of the desktop's.** Iced resizes such a window at its edges by itself, so the outer 8 points never
  reach our widgets. Nested KWin cannot draw on Xvfb, so `check.py frame` checks what the desktop is asked to do.
- **The pointer on a hidden display stops at x = 1279,** however wide the display is.
- **The keys overlay is one picture** (`hotkeys::paint`). As separate blocks, one redraw took over a second.
- **Settings reach a session only when it starts.** One that is already running keeps its look until it is opened anew.
- **Promotions are a table in `usage.rs`.** The 2x one ends 2027-01-04 UTC.
- **Alt+Minus only detaches** (`App::remove`): the session keeps running in shpool, so Alt+Plus shows it as it was. An agent
  that is working or asking something cannot be removed, because nobody would see it.
- **A session started before its hooks existed shows as "open"** and gets no light until it is started again.
- **Claude Code's `Stop` hook does not run on Escape;** the `Interrupt` hook does. Both are needed for a correct light.
- **What is right of NOW is drawn beside the canvas**, as text and small boxes from the dot on, for as long as there is
  room before the names, which sit at the right edge and leave it with Now. It is not part of
  the history, so the camera still ends at Now. `steps::ahead` only says "tests" or "docs" is due after an edit, if the project has them, and "build" only if
  the agent built before. Messages that wait come from `queue-operation` lines of the session's record.
- **Agents sign as `NAME:AGENT`** through `GIT_AUTHOR_NAME` in their session (`Project::signed`), so only sessions opened since then do. The committer and the
  address stay the user's. Work accepted before that is known by its merge (`History::maker`).
- **`Project.git` says whether agents have copies, not whether there is history.** A folder that gets Git while open shows its log at once, with every
  agent at its HEAD.
- **What agents did in earlier sessions stays on the timeline.** `Project::records` keeps the places of their session records in
  `~/.local/share/aide/records/SESSION`. An agent that has no commits of its own gets a line from before its first step since its last merge, not from the
  last commit.
- **Desktop menus give a shorter PATH than terminals,** often without Claude Code. `terminal::path` asks the user's shell once, unless AIDE was started in a
  terminal. Start programs with `path::command`, never `Command::new`, if they can be in the home folder.
- **Quit ends sessions by name** (`Project::set_of`), in every project except those another window has open. `keep::end` tells all programs to close at once and
  waits up to 3 seconds, because `shpool kill` takes half a second for each. Then it stops shpool's background process, found through its socket, if no session is left. `App.quitting` keeps the ended agents remembered as open.
- **A full-screen timeline hides the agents but keeps their sizes** (`Places.tall`), so their programs do not redraw. Dragging it
  costs 2.1 ms per step against 1.6 ms at the usual size (1600x1000, 3,000 commits, two cores; `check.py scroll`).
- **Keep the timeline's shapes in its `canvas::Cache`.** Rebuilding them on every frame cost 2 ms with 9,589 commits, even while
  nothing in it moved.
- **KWin crashes when its picture is taken while it draws in software,** so `tools/capture.py` lets it use the graphics card.

## 8. Build / run / test

```bash
cd aide
cargo build --release && cargo test && cargo clippy
target/release/aide PROJECT                # opens all four agents; --agents 1 only one
./check.py use                             # or: commands, widgets, settings, scroll, keys, frame, agents, look, setup, first, anywhere, images, fisheye, clear. Real keys and mouse, saves screenshots
taskset -c 0-1 ./bench.sh agent images     # or: tui, flood, typing; plain, images or fisheye

cd terminal && cargo test                  # the library both programs use

cd timeline-test
cargo build --release
cargo test && cargo clippy
target/release/timeline-test REPO          # try it by hand
./bench.sh REPO                            # measure on a hidden display (needs Xvfb)
taskset -c 0-1 ./bench.sh REPO             # the same, limited to two cores

cd terminal-test                           # build and test the same way
target/release/terminal-test               # runs claude; --help lists the options
./bench.sh tui                             # or: flood, typing
./check-input.py shell                     # or: page, claude. Real keys and mouse, saves screenshots
```

### Releases

```bash
packaging/build.sh                         # .tar.gz, .deb and SHA256SUMS in dist/. CI runs it on Debian 12, for its old glibc
packaging/install-test.sh PACKAGE          # installs it and runs check.py against it. Only in a throwaway container
AIDE=/usr/bin/aide aide/check.py use       # one check on an installed AIDE
```

- **To release:** set `version` in `aide/Cargo.toml`, put `<!-- released X.Y.Z -->` above the newest entry in `CHANGELOG.md`, commit, and
  push the tag `vX.Y.Z`. `release.yml` then runs every test, and publishes only if all pass: GitHub release, AUR, apt source on GitHub Pages.
- **Each system's checks run in thirds on three machines** (`PART` in `packaging/test.sh`), and the libraries come from GitHub's cache. Commits named
  `Release …` are tested only under their tag.
- **Work at rest is counted in nanoseconds** (`rest` in `check.py`, from `schedstat`). The usual clock has ticks of 10 ms and missed a timer that took 4 ms a second.
- **If a system cannot wait,** put its tested package into a prerelease of the same tag by hand. `release.yml` replaces the files and finishes it.
- **The two AUR packages are published by separate jobs,** so one that is refused does not hold up the other. Files of a former package under the same name are removed.
- **Secrets on GitHub:** `AUR_SSH_KEY` (a key used for nothing else) and `APT_GPG_KEY`, in the environment `release`, never as repository secrets.
  Only tags `v*` can use that environment; `github-pages` also takes `main`, for the website. Without the keys a release stops before the tests. The key that signs
  the apt source cannot be replaced without every user noticing, so keep a copy of it outside GitHub.
- **The website and the apt source share one address,** and GitHub Pages always replaces all of it. A release makes both. When only the
  website changes, `site.yml` copies the apt source that is online, after `packaging/apt-copy.sh` has checked its key, signature, sums and version.
- **`packaging/aide.gpg` is the public half of the signing key,** and users get exactly that file. Older versions of GnuPG can write a key in a way
  Debian 13 refuses, so it is never exported in CI. `packaging/apt-check.sh` installs from every new source on three systems before it goes online.
- **GitHub Pages shows only the first upload of a commit** and calls the second one a success. So `site.yml` does not run on commits named `Release …`,
  and takes the apt source from the release's own upload while GitHub keeps it.
- **People on Arch install `aide-git` from the AUR.** `packaging/aur/aide-bin/PKGBUILD` waits for the adoption: after a release, put its checksum there.
- **The website is plain HTML, CSS and JS in `site/`,** without a build step or anything from other servers. Its styles come from the app:
  run `tools/site_styles.py` after changing one, or GitHub's tests fail. Its video is made by `tools/demo.py site/demo.mp4`.
- **The AIDE you can try there is a stand-in** written in `site/app.js`. It draws only while something moves, like the app.
- **Actions are pinned to a commit,** jobs only read by default, and checkouts leave no token behind. Keep it that way when adding a step.
- **Packages are called `aide-bin` and `aide-git`,** and conflict with `aide`, the intrusion detection tool, because both install `/usr/bin/aide`.
- **The packaged shpool is in `lib/aide/`** next to `bin/`, and `keep::find` prefers it. `aide-git` uses the AUR's `shpool` instead.

### Results, 2026-12-28, on System76's Iced with our patch

Ryzen 7 5800X3D limited to two cores, drawing on the CPU, 1920x1080. Work per frame in ms; 60 frames a second allows
16.7. The timeline shows 9,589 commits on 426 lanes.

| | X11 median | X11 p99 | Wayland median | Wayland p99 |
|---|---|---|---|---|
| Timeline, dragging | 2.5 | 3.1 | 3.0 | 4.0 |
| Timeline, zooming (its worst part) | 2.9 | 4.8 | 3.1 | 5.4 |
| Terminal, typing | 0.9 | 1.2 | 0.9 | 1.0 |
| Terminal, fast output | 3.1 | 4.9 | | |
| Terminal, every letter changing on every frame | 7.0 | 11.1 | 7.4 | 9.6 |

Key press to the start of the frame showing it: median 0.9 ms on X11 and 2.3 ms on Wayland, p99 under 4 ms. Drawing and
showing that frame comes on top. Idle CPU 0.00%. Wayland was a nested KWin and kept a steady 16.7 ms between frames.

**Not measured:** a real laptop.

### Four agents at once, 2026-12-30
`aide/bench.sh`, same limits, X11, whole interface on screen, 9,589 commits in the timeline. The hidden display does not wait
for the screen, so the four terminals mostly land in frames of their own. On a real screen, count up to four times the median.

| Work per frame, ms | Median | p99 |
|---|---|---|
| Four agents at work, with background images | 1.8 | 3.1 |
| Typing in one, with background images | 1.0 | 1.4 |
| Every letter changing in all four, plain, before the interface was added | 2.0 | 5.0 |

Idle CPU 0.000%. Scrolling the settings page takes 1.2 ms a step (`check.py scroll`). Counting the graphs takes about 3.5 s of Git
with 5,000 commits, the most it reads. With the real Claude Code, idle: `aide` 0.2% of a core and 29 MB, each session 104 to 111 MB.

### The master prompt, 2026-12-30
`AIDE_MODEL=sonnet cargo test --release real_master -- --ignored --nocapture` asks the real Claude about `aide/master-lines.txt`. It counts
toward your plan. `AIDE_LINES` is a file with other lines.

| Model | The 75 lines used to word `master.md` | 30 others | Wait, median | Longest |
|---|---|---|---|---|
| **Sonnet 5.6** | 72 | 28 | 1.1 s | 3.5 s |
| Haiku 5.5 | 60 | 26 | 0.7 to 1.0 s | 2.9 s |

Sonnet's misses were all sensible choices the list does not have. Haiku sometimes takes a line to be about itself or sends it to everyone.
At API prices 100 lines cost about 19 cents with Sonnet and 2 with Haiku, measured with a shorter quickstart, so expect somewhat more. The local model used before (`d3:2b` in Ollama) found 25 of 31
commands on other lines, could not use what the agents are doing, and needed a graphics card.

### Which tool keeps agents running, 2026-12-29
`cd session-test && ./run.sh check|programs|claude|speed [TOOL...]`. Needs tmux 3.8a and shpool 0.11.8, or `TMUX_BIN` and
`SHPOOL_BIN`. The speed runs shared the PC with a game using about eight cores.

| | shpool, `vterm` | shpool, default | tmux, control mode | tmux | Claude Code's service |
|---|---|---|---|---|---|
| Checks passed, of 15 | 15 | 11 | 13 | 7 | 13 |
| Fails | nothing | looks and keys after reconnecting | special keys after reconnecting | special keys, history | history, Ctrl+Z closes the view (shell jobs) |
| Key to screen, median (direct: 0.11 ms) | 0.22 ms | 0.27 ms | 0.38 ms | 0.31 ms | 0.50 ms |
| 100,000 lines (direct: 0.27 s) | 0.88 s | 0.44 s | 0.67 s | 0.78 s | 0.32 s |
| Memory, one session | 6 MB | 23 MB | 3 MB | 3 MB | 111 MB |

With the real Claude Code, `shpool` (`vterm`) passes everything: Shift+Enter, resizing, the same screen and keys in a new
window. In Claude Code's service, resizing and Shift+Enter work too, but Left always opens the list of all agents.
Not tested: SSH, long runs, and two windows on one session.
