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
