# AIDE — Module Map (Agent Reference)

> **Per-file public API** so you can work without reading every source file. Signatures are
> abbreviated — read the source before calling anything with side effects. When you add/rename/remove
> a public symbol or file, **update this map in the same pass** (see [README.md](README.md)).

## timeline-test/

### bench.sh — runs `--bench` on a private Xvfb display. `LIMIT` sets the timeout in seconds (40)

### src/main.rs — arguments, window, and still stand-ins for the four agents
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

## terminal-test/

### bench.sh — `./bench.sh [flood|tui|typing] [options]` on a private Xvfb display

### check-input.py — `shell|page|claude|keep`: real key and mouse events on a hidden display, screenshots to `target/`

### src/main.rs — options, messages, and answers to the terminal's requests
- `--folder`, `--keep NAME`, `--font`, `--text`, `--size`, `--bench NAME`, then the program (default `claude`). `--play NAME` is internal.
- `terminal(&mut App, Event)` — titles, clipboard, colour requests, exit. `forget_outer_session()`.

### src/keep.rs — keeps the program running in shpool while the window is closed
- `command(name, program, folder) -> Result<Vec<String>, String>` — opens the running session, or starts one.

### src/session.rs — the running program
- `Session::new(program, args, folder) -> (Session, UnboundedReceiver<Event>)`; the program starts at the first `.resize`.
- `.send(bytes)`, `.resize(Grid) -> io::Result<()>`, `.size()`, `.drawing()` (call before reading the screen), `.term`.
- `Proxy` — event listener that limits wake-ups. `Grid { columns, lines, cell }`.

### src/view.rs — the Iced widget
- `Terminal { session, stats, font, size, dpi }` — drawing, keys, input methods, selection, mouse, wheel.

### src/paint.rs — rows to images
- `Painter::new(font, size_px)`, `.next_frame()`, `.row(&[Look]) -> Piece`, `.cell` (pixels), `.drawn`.
- `Look` — everything that affects how one cell looks. `Piece { handle, x, y, w, h }`.

### src/boxes.rs — `draw(char, w, h) -> Option<Vec<u8>>` for lines, blocks and braille; `thickness(w)`

### src/colors.rs — `resolve(Color, &Colors)`, `numbered(i)`, `dim(c)`, `FOREGROUND`, `BACKGROUND`, `SELECTION`

### src/keys.rs — bytes for the program
- `encode(key, text, mods, mode) -> Option<Vec<u8>>`, `paste(text, mode)`, `mouse(button, pressed, at, mods, mode)`.

### src/measure.rs — `Stats` (`.frame`, `.typed`, `.changed`, `.report`), `play(name)`, `cpu_time(clock)`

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

### iced_tiny_skia/ — patched copy; our changes are marked `AIDE` in `src/raster.rs`, plus one argument in `src/engine.rs` and a written-out `Cargo.toml`
