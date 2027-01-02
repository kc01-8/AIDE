# AIDE — Module Map (Agent Reference)

> **Per-file public API** so you can work without reading every source file. Signatures are
> abbreviated — read the source before calling anything with side effects. When you add/rename/remove
> a public symbol or file, **update this map in the same pass** (see [README.md](README.md)).

## timeline-test/

### bench.sh — runs `--bench` on a private Xvfb display. `LIMIT` sets the timeout in seconds (40)

### src/main.rs — arguments and window
- Options: `REPO`, `--bench`, `--tiles`, `--size WxH`, `--look ALONG,SCALE`.

### src/history.rs — Git log to stacked branch lines
- `load(repo) -> Result<History, String>` — runs `git`, then `arrange`.
- `arrange(raw: Vec<Raw>, head) -> Result<History, String>` — pure layout. Input is oldest first.
- `History { commits, branches, lane_of, lanes, end }`; `Commit { x, level, label, date }`;
  `Branch { lane, commits, fork, merge }`; `Raw` — one parsed log line.
- `enum Level { Commit, Task, Milestone }` — other commits, merges, tagged commits.

### src/camera.rs — position, zoom and motion
- `Camera::new(end, lanes)`; fields `x, y, scale, lane`.
- `.press(at)`, `.drag_to(at, dt)`, `.release()`, `.dragging()` — follow the hand, then snap to a lane.
- `.push(px_per_s)`, `.stop_glide()`, `.zoom_by(factor, at)`, `.go_to_lane(i)`, `.jump(along, scale)`.
- `.step(dt) -> bool` — advances motion; true while anything still moves.
- `LANE`, `MIN_SCALE`, `MAX_SCALE`.

### src/scene.rs — what is visible, as shapes
- `shapes(&History, Area) -> Vec<Shape>` — shared by both drawing methods.
- `visibility(Level, points_per_unit) -> f32` — the zoom filter.
- `Area`, `Shape { Path, Level, Dot }`, `Cmd`, `Rgb`, `MAIN`.

### src/paint.rs — drawing
- `on_canvas(&mut Frame, &History, Area)` — every shape, every frame. The default and the faster method.
- `Tiles::show(&History, Area, ahead, workers) -> Vec<Piece>` — reused pieces; `.waited` is time spent on helpers.
- `Words::next_frame(moving)`, `.get(text, size, color, alpha) -> Option<Piece>`, `.pending` — texts as images.
- `Piece { handle, x, y, w, h }`, `PANEL`, `TILE`.

### src/timeline.rs — the Iced widget
- `Timeline { history, method, bench, dpi, look }`, `Method { Tiles, Canvas }`, `HEIGHT`.

### src/bench.rs — scripted movement and measurement
- `Bench::frame(&mut Camera, waited) -> bool`, `.finish(about)` prints results and exits; `cpu_time(clock)`, `DT`.

## aide/ — the app

### bench.sh — `./bench.sh [agent|tui|flood|typing] [plain|images]`: four terminals on a private Xvfb display

### check.py — `agents|use|timeline|claims|files|review|commands|crew|widgets|settings|scroll|keys|frame|look|setup|first|anywhere|clear`: uses the app with real keys and mouse, with a shell in place of Claude Code
- Its own project, settings and sessions, removed afterwards, and a stand-in for the `claude` of the master prompt (`means(line, orders)`, `asked(kind)`). Screenshots in `target/check-*.png`. `clear` needs KDE.

### settings.example.toml — written to `~/.config/aide/settings.toml` on the first start. `#: ` marks lines a test uncomments

### src/main.rs — options, messages, keys, the bar, the prompt and the strips above the agents
- `App`: `.open(i)` (makes the copy, off the drawing thread), `.start(i, command)`, `.key(key)` (keys of one part), `.act(Act)` (keys that work everywhere), `.terminal(i, run, event)`,
  `.remove()` (Alt+Minus), `.remember_open()`, `.settle()` (moves the focus off an ended agent), `.paint()` (has missing backgrounds painted), `.places()`.
- `.go(spot)`, `.give(order)`, `.tell(i, message)` then `.deliver(Delivery)`, `.look(i)`, `.reload()`, `.may_move(i)`.
- `enum Corner { Empty, Opening, Open { session, title, run, changes } }`. `reserved(key, mods)` — keys agents never get;
  `app_key(spot, key, mods)` — keys the app takes. `later(wait, message)`. `lamp`, `gauge` — small widgets.
- `Loaded { settings, looks, teams, specs, wrong }`: `::from(file)`, `::stamp(file)`; `.wear(loaded)` takes it over. `.change(changes)` sends
  changes to the watcher thread, which writes them. `new_key`, `open_file(path)`, `theme()`.
- `.type_in(line)`, `.submit()`, `.order()` (None if Claude has to say), `.asks()`, `.seen(i)`, `.heard(news)`, `.next_check()`, `.suggestion()`, `Hint` — the prompt.
- `wayland()`, `no_blur()` (why the desktop cannot blur), `away(work, done)` — runs slow work off the drawing thread.
- `.count()`, `.nine()`, `.usual(n)`, `.choose(i)`, `.remember()` — the graphs. `usage_line`, `panel`, `gauge` — the widgets around the agents. `.switch()` — context in tokens or percent.

### src/places.rs — `arrange(size, open, full, Extras { panel, page, timeline, layout }) -> Places`, `Page { Graphs, Settings, Images, Start }`, `.shows(corner)`, `.fixed()` (all but the agents)
- `Layout { two, three }`, `Shape { Portrait, Landscape }`, `.slots(agents) -> &[Slot]`, `slot(size, gap, Slot) -> Rectangle`. The icons in the settings use them too.

### src/usage.rs — account limits and context, from Claude Code's status line JSON
- `Usage { account, sessions }`, `Account { five_hours, week, spend }`, `Meter` (`.at(now)`), `Session { model, context, tokens, record }`.
- `Plan::ask()` (slow), `.promotion(now)`, `PROMOTIONS`. `now()`, `moment(at, now)`, `local(at)`, `when(at, format)`, `tokens(count)`.

### src/board.rs — `Board { changes, doing, check, todo, done, docs, claims, tests }`: `::load(project)` with the claims, `::read(root)` without. `split(title)` — its date or number, and the rest. `document(root, name)`, `file`

### src/facts.rs — what the graphs show: `load(root, &Specs) -> Vec<Graph>` (slow), in the order of the specs
- `Specs { default, all }` — `graphs.toml`: `::parse(text)`, `.at(name)`. `Spec { name, title, form, color, count, run, note }`, `COUNTS`, `FILE`.
- `Graph { None(why), Columns { note, values, ticks }, Items { note, items } }`, `Form`, `short(n)`. `output(root, run)`, `own(spec, text)` — the user's commands.

### graphs.toml — the graphs AIDE comes with, written to `~/.config/aide/graphs.toml` on the first start

### src/charts.rs — paints the graphs in the widget app's look: `paint(Wanted) -> Page` (slow), `place(size, n)`
- `Wanted { size, dpi, look, cards }`, `Card { title, form, hue, graph }`, `Page { wanted, picture, words }`, `Words`.

### src/style.rs — the colours of everything
- `load(folder) -> (Vec<Look>, wrong)`, `wear(&Look, agents, acts)`, `now() -> Now { ground, ink, quiet, accent, attention, agents, acts, lines }`.
- `ink()`, `quiet()`, `accent()`, `attention()`, `color(rgb)`, `hex(rgb)`, `mix(a, b, share)`. `Look`, `Fill`, `Hue`, `Rgb`, `Dot { Agent, Own }` (a step's colour in the settings), `FILES`. `Look::alive()`: whether the graphs themselves move.

### styles/*.toml — one file per style. `aide.toml` explains the format; most others are the widget app's themes

### src/team.rs — agent styles, names and colours together: `load(folder) -> (Vec<Team>, wrong)`, `save(folder, name, names, colors) -> Result<key>`, `twice(names)`
- `Team { key, name, names, colors, own }`, `::usual()`.

### agents/*.toml — one file per agent style. `default.toml` explains the format. The user's are in `~/.config/aide/agents/`

### src/keys.rs — which keys do what: `now() -> Keys`, `set(keys)`
- `Keys::new(&own)`, `.of(Act)`, `.act(key, mods)`. `Act { Agent(i), Prompt, Timeline, Graphs, Roadmap, StopAll, Keys, More, Fewer }`, `Combo` (`::new`, `.words()`), `SCHEMAS`.

### src/settings_page.rs — the page behind the Settings button: `App::settings_page()`, `Draft`, `own_style(look, name)`, `fonts()`, `about(table, i)`, `color_of(i)`

### src/press.rs — `Press::new(inside, look)` — a button that fades between looks: `.width`, `.height`, `.padding`, `.on_press`, `.on_press_maybe`
- `look: Fn(Status) -> Face`. `Status { Rest, Hovered, Pressed, Disabled }`, `Face { back, ink, line, thick, round }`.

### src/ui.rs — the controls everything is built from
- `Kind { Bare, Plain, On, Main }`, `button_in(inside, color, kind)`, `push(label, kind, press)`, `stepper(value, less, more)`, `switch(on, press)`,
  `field(value, hint, width, change)`, `swatch(color, on, usual, press)`, `undo(press)`, `caps(combo)`, `words(label)`, `bold()`, `filled(color, radius)`,
  `scroll(inside)` (slim scrollbar), `ROUND` (the corners of panels).

### src/docs.rs — our copy of the docs-system plugin: `plugin(data) -> folder`, `PLUGIN`, `INIT`. The files are in `docs-system/`

### src/hotkeys.rs — the keys overlay: `labels(size, places, &Now) -> Vec<Label>`, `paint(size, work, labels, dpi) -> Handle`, with the logo
- `letter(c)` — our own 5 by 7 block letters. A new character in a label needs one there; a test checks it.

### src/icon.rs — `icon()` for X11, `install()` for the desktop, `picture(side)`, `APP`. Made from `icon.svg`; `icon.png` is that at 256 pixels
- After changing the drawing: `rsvg-convert -w 256 -h 256 icon.svg -o icon.png`.

### src/graphs.rs — `Sheet { page, dpi, version }` puts a painted page on the window; `Picker { place, at }` is the list (`.view(...)`, `.scroll(...)`)

### src/agent.rs — `name(i)`, `name_in(place, i)`, `within(place, work)`, `visit(place)`, `rename(place, names)`, `named(word)`, `bad_name(name)`, `color(i)`, `State { Unknown, Ready, Working, Waiting, Finished }` (`::read(word)`, `.words()`, `.busy()`)
- `Work { commits, files }` (`.any()`, `.words()`). `resume_key(letters)`: what to press when Claude Code asks whether to resume. `Choice`, `limit_choice(letters, key)`, `same_choice(letters, choice)`: the question at the usage limit.

### src/scene.rs — what lives behind the graphs in some styles: `Scene { World, Weather, Trip, Shrooms, Lava, Disco, Nyan, Derp, Arcade, Sea, Space }` (`.name()`), `Weather`, `weather(steps)`, `lit(look, weather)`
- `Wanted { scene, size, hues, growth, weather, step, ... }`, `paint(&Wanted) -> Handle`, `FRAME`. `guest(scene, step, n) -> Option<Guest>`: a creature for the end of a line or bar.
- `Canvas` has the drawing: `sprite`, `bent`, `stand`, `shape`, `words`, `motes`, `faint`.
- `src/scene/nature.rs`: World and Weather. `trips.rs`: Trip (LSD), Shrooms, Lava, Disco. `web.rs`: Nyan, Derp. `games.rs`: Arcade, Sea, Space.

### src/frame.rs — the window's own buttons: `buttons(maximized, message)`, `Act { Move, Menu, Minimize, Maximize, Close }`. `Shape { size, maximized }`, `.load()`, `.save()`: how the window was last

### src/steps.rs — what an agent did, from its session's record: `Follower::follow(file) -> bool`, `.steps`, `.coming() -> Coming` (running, queued), `ahead(steps, coming, Due { tests, docs, git, claimed, unsaved, lead }) -> Vec<Ahead>` (what comes next, never empty), `Step { time, words, act }`, `tested(steps) -> Tested`
- `Act { Task, Tool, Passed, Failed, Docs, Edit }`, `Act::COLORED`. Ignored test `real_record` counts them in a real record (`AIDE_RECORD`).

### src/claim.rs — roadmap claims, `settle(project, mode)` closes those whose work is in: `Claim { title, owner, agent, mine, done }`, `Mode { Shared, Local, Off }`
`all(project)` — cheap, no network. `sync(project)` — with the Git server, slow. `accepted`, `discarded`. `run(args)` — `--claim TITLE`,
`--claim --new TITLE`, `--claim --release`, `--claim --list`, `--guard COPY` (before a tool) and `--brief COPY` (with each message). `lend(project, i)`: a job from agent 1, `end_job(project, agent)`, `cannot_lend(folder)`. `of(project, agent)`: the titles it has, `comes_first(project, i)`, `reads(command)`, `forget_told`. `MESSAGE` begins its commits.

### src/github.rs — pull requests and checks through `gh`: `follow(project, asked, tell)` (a thread's loop), `pull(project, i, about)`, `bring(project, i, claims)`, `forget(project, i)`, `has_all(project, i, pull)`, `fix(failed, what)`, `set(on)`; `News { pulls, commits }`, `Pull`, `Checked`, `Checks { None, Running, Passed, Failed }`, `Failure`
### src/review.rs — an agent's changes with comments on lines: `Review` (`.load(diff)`, `.step(by)`, `.next_file()`, `.press(On, control)`, `.keep()`, `.message()`, `.clear()`), `Sheet` draws it
### src/in_use.rs — files each agent is changing: `all(project)`, `overlaps(&all) -> Vec<Overlap { agents, files }>`, `refresh(project, i, busy)` (slow), `clear(project, agent)`, `briefing(copy)`, `find(folder, text)` for `open FILE`. `note_place(project)`, `know_names(copy)`. Runs `--accept`, `--save`, `--hello`, `--news`, `--using`, `--show` tells hooks the workspace. `run(args)` answers `--using`, `--news`, `--hello`, `--save` and `--show`
### src/notify.rs — `start(click) -> Sender<Note>`: messages on the desktop, one per agent. `Note { Show, Close }`

### src/glow.rs — `Ring`, what glows, and `Rings`, which moves and draws them. `Lamp`, a light. `set`, `glows()`, `moves()`, `ease`, `FRAME`
### src/trust.rs — `given(root)`: whether Claude Code was told to trust this folder itself. `is_home(root)`. `file()`, where it keeps that
### src/tray.rs — `start(tell)` puts the icon in the tray and returns where to send its `Line`s. `Act`, what is done with it
### src/instance.rs — `show(project)` asks a running AIDE for its window, `show_any()` the newest one. `is_open(root)`. `open_own()` is the `Door` of this AIDE as a whole. `open(project)` returns the `Door` that waits for that. `elsewhere(own)` — the sets other windows have open. `ask(set, text)` — a question to one of them, answered in `Door::listen`

### src/workspace.rs — `Space`, everything that belongs to one workspace. `NAMES`, `recent(place)`, `used(place, root)`
`App::visit(place)` switches, and drops an unused one. `App::start_page()` asks for a project (`Start`), `App::choose_project(at, agent)` opens it.
`folder(line)` is the folder a pasted line names, `added(before, now)` how much was typed. `App::open_project` puts a project in the place of the one on show.

### src/merge.rs — merges documents line by line, as Git's merge driver: `files(base, ours, theirs) -> bool`, `FLAG`

### commands.toml — the commands for agents: `name` and `send` (the exact text)

### src/fonts.rs — `load()`: gives the interface its font, which comes with AIDE, and terminals the system's. Before anything is drawn

### src/images.rs — the reference images in `DOCS/reference`: `Library::load(root)`, `Library::everywhere(places)`, `.files()`, `Picture { name, file, saved, tags }`, `tag(image, tags)`, and for agents `find(root, library, words)`, `save_all(root, all)`, `tag_all(library, pairs)`, `belongs(root)`, `folder`, `stamp`, `briefing(root)` (for agents and the master prompt), `add`, `keep` (from the clipboard), `rename`, `category`, `delete`, `load(file, size)`

### src/images_page.rs — their window: `Gallery` (its state), `Act` (its messages), `grid(size)`, `App::{open_images, images, image_key, load_images, images_page}`

### src/dialog.rs — `image()`, `folder() -> Result<Option<PathBuf>, String>`, `images() -> Result<Vec<PathBuf>, String>`, `paths(copied)`: the desktop's file dialog, through its portal. Waits for the user

### src/code_rain.rs — the falling letters of the `code` fill: `CELL`, `dots(column, row, step)`, `light(column, row, step)`, `sparse(column)`

### src/says.rs — what an agent says when it stops: `Says { Ready, Waits(who, what) }` (`.words()`, `.whole()`), `of(project, agent)`, `say(project, me, i, copy, words)`, `goes_on(project, agent)`
### src/crew.rs — how agent 1 works with the others: `run(args)` is the `crew` command in its session, `call(text, answer) -> Option<Call>` reads it in the app, `Ask { Show, Send, Read, End, News }`, `task(line)`, `guide(..)`, `refused(text)`, `LEAD`
### crew.md, crew-git.md, crew-plain.md — what `crew` alone prints: the agents now, the commands, how to plan

### src/commands.rs — the commands: `ALL`, `find(text) -> Option<Command>`, `Command { name, send }`
- `Command::is_slash()`. `agent_word(word)`, `colored(word, agents)`, `color_word(i)` — names, numbers and colours.

### src/master.rs — the master prompt's own Claude: `start(tell) -> Sender<Job>`, `installed()`, `short(text, most)`, `OFF`
- `Job { Warm(About), Ask(About, seen, line) }`, `News = (line, Result<Vec<Said>>)`, `Said { Do(Order), Say(text) }`.
- `About { project, model }`, `Seen { open, in_use, state, work, task, context }` — what goes along with a line.

### master.md — its quickstart: what it is, the project, the agents, what it can do. `{words}` are filled in by `master.rs`

### master-lines.txt — lines to try it on, with what each one should do. Its first lines say how

### src/order.rs — the master prompt: `read(line, &To) -> Option<Order>`, `exact(line, &To)` (nothing for Claude to decide)
- `To { free, here }`. `Order::verb()` and `Order::who()` — shown on the right, `Order::check()` — the exact command to show first when Claude chose it.
- `Order { Tell(who, message), Run(who, Command), Which(what), Stop(who), Open(who), Full(i), Changes(i), Accept(i), Discard(i), Graphs, Settings, Roadmap, Keys }`.

### src/project.rs — the project and, with Git, each agent's copy. `Project.git` says which; `SHARED` is why there is nothing to accept
- `.merge_into(copy, branch)`: into an agent's copy, or not at all.
- `person()`, `author(place, i)`, `.author(i)`: who an agent's commits are by, as in `sam:Alpha`.
- `Project::find(folder)`, `.running() -> Result<Vec<usize>>`, `.open(i, program) -> Result<command>` (slow).
- `.remember(open)`, `.remembered()` — which agents were open. `.set()`, `Project::set_of(session)`. `.records(i, now)` — its session records so far.
- `.states()`, `.usage()`, `.documents()`, `.stamp()` (cheap, for the watcher), `.place(i)`, `.master()`, `.root()`.
- Slow, run git: `.work(i)`, `.changes(i) -> Result<diff>`, `.accept(i, about)`, `.discard(i) -> Result<ref>`, `.save_turn(i)` (commits after a turn), `.save_loose(i, about)`, `.renew(i, claims)`.
- `person()` (the Linux username), `branch_owner()`. `AGENTS`, `branch(i)`, `branch_of(agent)`, `name_branch(i)` (slow), `signed(i)`, `accepted(title, by, second)` (whose work a merge brought in), `retitled(title, i, name)`, `TRAILER`. `hash` names folders on disk and must never change.
- `image_places()`: the project and the agents' copies. `copy_of(agent)`: the folder of an agent's copy, by the last part of its branch

### src/look.rs — the settings file: `Settings { style, font, text, blur, system_frame, layout, team, names, colors, actions, keys, master, suggestions, background, ... }`
- `change(file, &[Change])` — writes settings and keeps the user's comments. `Change::new(path, value)`, `::none(path)`.
- `Settings::load(path)`, `.show_lens()`, `.at(Area) -> Option<&Backdrop>`, `.clear()`. `Area::{App, Workspace, Bar, Prompt, Timeline, Usage, Panel, Graphs, Agent(i)}`.
- `Backdrop::colored()` (with the style's colour), `::paint((w, h), round) -> Result<Handle, String>` — finished picture at real size (slow). `EXAMPLE`.

### src/screen.rs — `Screen { places, dpi, spot, focus, backdrops, frames, children, overlay, on_close, on_key, on_press }` widget
- `Spot { Agent, Prompt, Timeline, Graphs, Picker, Settings, Capture }` — what has the keys. `Frame { place, line, thick, round, fill }`. `pixels(rect, dpi)`.

### src/timeline/ — started as a copy of `timeline-test/`
- `mod.rs`: `Timeline { history, version, states, notes, dpi, full }` widget.
- `history.rs`: `load(repo, agents)`, `arrange(raw, head, tips)`, `History::with_steps(steps, loose)`, `History.people`, `.maker(branch)` (name and agent), `Person { name, agent }`; `Branch { agent, resting, leaves, ... }`, `Commit.act`, `Level::Now` ends the project's and agents' lines.
- `camera.rs`: as in the test, plus `.extend(end, lanes) -> bool` (glides along with Now), `.go_to_now()`, `row` (room per lane), `fixed` and `.top()` (lanes that all fit do not scroll). `scene.rs`, `paint.rs`: as in the test.

## terminal/ — the terminal, as a library for `aide` and `terminal-test`

### src/lib.rs — `prepare()`: call first in `main`; drops an outer Claude Code session's variables

### src/session.rs — the running program
- `Session::new(program, args, folder) -> (Session, UnboundedReceiver<Event>)`; the program starts at the first `.resize`.
- `.handle(Event) -> Reply { Nothing, Title, Copy, CopySelected, Ended(Option<why>) }` — answers the program itself.
- `.send(bytes)`, `.paste(text)`, `.letters()` (the screen without spaces), `.reader()` (the same for another thread), `.answered()` (the screen and the key when the user answered something), `.resize(Grid)`, `.size()`, `.drawing()` (call before reading the screen), `.term`.
- `Proxy` — event listener that limits wake-ups. `Grid { columns, lines, cell }`.

### src/links.rs — `at(term, point, folder)` is the `Link { to, start, end }` there, `Target { Web, File }`. `file(text, folder)` finds a path with its line (outside: `find_file`)
### src/editor.rs — `open(file, line)` shows a file in the user's editor, `choose(command)` sets another one, `browse(url)`
### src/view.rs — the Iced widget
- `Terminal { session, stats, font, size, dpi, plain, active, on_press, reserved, files }` — drawing, keys, input methods, selection,
  mouse, wheel. Only the `active` one takes keys. `plain` hides Claude Code's logo
  (`hide_logo`) and its empty status row (`close_gap`), and puts the last row at the bottom.

### src/path.rs — where programs are found: `path()` (slow the first time), `find(name)`, `command(name)`
### src/keep.rs — keeps programs running in shpool while the window is closed
- `command(name, program, folder, ours, first, vars) -> Result<Vec<String>, String>` — opens the running session, or starts one. `ours` is a
  plugin that goes along when the user does not have it. `first` is a shell script that runs before the program. `vars` are added to its environment.
- `end(ours)` — ends the sessions that `ours` picks, and shpool when none is left.
- `claude_settings(...)` — the session's settings: hooks, no tips, interface add-ons off (`addons(folder)`, slow the first time),
  and `USAGE` in place of the status line. `usage_file(name)`, `account_file()`.
- `claims_file(name)`, `claim_script()` — what the session has claimed, and the command it claims with. `claims(...)` makes the hooks.
- `scripts()` — all commands for agents, which they may run without asking. `images_script()` — finds, saves and tags reference images.
- `accept_script()` — what an agent runs after a yes. `using_file(name)`, `show_script()` — the files it is changing, and the command it shows the user a file with.
- `status_file(name)` — one word from Claude Code's hooks (`EVENTS`).
- `running() -> Result<Vec<String>, String>` — session names; also starts shpool's background process.

### src/paint.rs — rows to images
- `Painter::new(font, size_px)`, `.next_frame()`, `.row(&[Look]) -> Piece`, `.cell` (pixels), `.drawn`.
- `Look` — everything that affects how one cell looks. `Piece { handle, x, y, w, h }`.

### src/boxes.rs — `draw(char, w, h) -> Option<Vec<u8>>` for lines, blocks and braille; `thickness(w)`

### src/colors.rs — `Palette { foreground, background, selection, base }`: `.resolve(Color, &Colors)`, `.numbered(i)`, `.dim(c)`. `now()`, `set(palette)`, `PLAIN`

### src/keys.rs — bytes for the program
- `encode(key, text, mods, mode) -> Option<Vec<u8>>`, `paste(text, mode)`, `mouse(button, pressed, at, mods, mode)`.

### src/measure.rs — `Stats` (`.frame`, `.typed`, `.changed`, `.report`), `play(name)`, `cpu_time(clock)`

## terminal-test/

### bench.sh — `./bench.sh [flood|tui|typing] [options]` on a private Xvfb display

### check-input.py — `shell|page|claude|keep`: real key and mouse events on a hidden display, screenshots to `target/`

### src/main.rs — one `terminal::Terminal` in a window
- `--folder`, `--keep NAME`, `--font`, `--text`, `--size`, `--bench NAME`, then the program (default `claude`). `--play NAME` is internal.

## packaging/

### build.sh — `.tar.gz`, `.deb` and `SHA256SUMS` in `dist/`
### licenses.py — `FOLDER...`: prints the licenses of all linked crates
### install-test.sh — `PACKAGE [CHECK...]`: installs a package as root and runs `test.sh`
### test.sh — `[CHECK...]`: runs `aide/check.py` against the program in `$AIDE` (`/usr/bin/aide`), up to four checks side by side (`JOBS`), or a part of them (`PART=2/3`)
### notes.sh — `VERSION`: prints its release notes, and fails if the version or the change log's mark does not fit
### apt.sh — `FOLDER`: signed apt source of `dist/*.deb`, with the website
### apt-check.sh — `FOLDER`: installs AIDE from it on Debian 12, 13 and Ubuntu 24.04, with Docker
### aide.gpg — the public signing key
### site.sh — `FOLDER`: puts the website together: `site/`, the logo and the picture for links
### apt-copy.sh — `FOLDER VERSION`: copies the apt source that is online, and fails if anything about it is not ours
### aur/build.sh — `aide-bin|aide-git FOLDER`: builds the AUR package from this checkout
### aur/publish.sh — `PACKAGE...`: sets version and checksum, removes files of a former package, and pushes to the AUR
### aur/*/PKGBUILD, aide.desktop — what gets packaged

## .github/workflows/ — `test.yml` (every push), `release.yml` (tags `v*`), `site.yml` (the website changed)

## site/ — the website

### index.html, style.css — text and look. The colors are variables with the names of the app's styles
### app.js — `setStyle`, `drawPast` (both timelines), the small AIDE (`JOBS`, `order(line)`, `give`, `accept`, `advance`), the day (`DAY`, `SAYS`), install commands (`WAYS`)
### styles.js — made by `tools/site_styles.py`. demo.mp4, demo.jpg — made by `tools/demo.py`. fonts/ — Zilla Slab, Inter, JetBrains Mono (OFL)

## tools/ — shared by the check scripts

### hidden_screen.py — `display(name, size)`, `start(env, *command)`, `key("Alt_L+2")` (an error if the keyboard has no such key), `resize(w, h)`, `size()`, `write`, `move`, `button`, `shot(env, name)`, `listen()`, `asked()` (requests to the desktop)

### readme_features.py — `[--check]`: makes the README's Features section from Part II of the manual, and fails if the manual leaves out a style, graph, command or shortcut
### site_styles.py — `[--check]`: makes `site/styles.js` from `aide/styles/`
### demo.py — `[CLIP.gif|CLIP.mp4]`: records the README's clip, or the website's on a hidden display. Run it again after a visible change
### demo_agent.py — the scripted agent in it. Writes the status, usage and session record that AIDE reads from a real one
### portal.py — `COMMAND...`: stands in for the desktop's file dialog, for the test `asks_the_portal` and `check.py first`. Finds the folder in `PORTAL_FOLDER`, and several files in `PORTAL_FILES`
### capture.py — `PICTURE WxH COMMAND... [+ COMMAND...]`: a picture of programs on a virtual KDE Wayland desktop. `CAPTURE_X11=1`: the last one as an X11 program

## session-test/

### run.sh — `./run.sh check|programs|claude|speed [TOOL...]`; results in `target/results/`

### tmux.conf, shpool.toml — settings that keep each tool out of the program's way

### src/main.rs — the tools and the checks
- `Tool::new(kind, what)`, `.start(program)` and `.again()` (commands for a first and a later window), `.processes(&Window)`, `.stop()`.
- `check(kind, screens)`, `programs(kind)`, `claude(kind)` (submits nothing), `speed(kind)`.

### src/window.rs — stands in for the app's window, without drawing
- `Window::open(command, columns, lines)`, `.send`, `.resize`, `.until(wait, done)`, `.rest(ms)`, `.screen()`, `.kill()`.
- `Screen::differences(&other)`, `.missing_modes(&other)`, `.text()`.

### src/probe.rs — the program under test: `run(log, full_screen)`; also `raw_mode`, `read`, `size`, `watch_size`, `resized`

### src/bridge.rs — `run(tmux, name)`: tmux control mode as a plain terminal stream

## vendor/

### iced_tiny_skia/ — patched copy; our changes are marked `AIDE`. `src/lens.rs` is ours: the fisheye effect and scanlines, `lens::{Lens, set, now, at(point, size)}`. `src/direct.rs` is ours: `draw_box` (a radius for each corner), `draw_letter`

### softbuffer/ — patched copy, so that windows on X11 can be see-through
