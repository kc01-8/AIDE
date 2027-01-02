"use strict";
const $ = id => document.getElementById(id);
const el = (tag, cls, text) => {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text != null) e.textContent = text;
  return e;
};
const calm = matchMedia("(prefers-reduced-motion: reduce)");
const NAMES = ["Alpha", "Bravo", "Charlie", "Delta"];
const lower = s => s[0].toLowerCase() + s.slice(1);
const upper = s => s[0].toUpperCase() + s.slice(1);

// ---------------------------------------------------------------- styles
const VARS = ["--bg", "--text", "--red", "--green", "--yellow", "--blue", null, null, "--a1", "--a2", "--a3", "--a4"];
const root = document.documentElement;
let pal = {}, fading = 0;

function readColors() {
  const now = getComputedStyle(root);
  for (const v of VARS) if (v) pal[v.slice(2)] = now.getPropertyValue(v).trim();
}
function setStyle(name) {
  const style = STYLES.find(s => s[0] === name) || STYLES[0];
  VARS.forEach((v, i) => v && root.style.setProperty(v, style[i + 1]));
  document.querySelector("meta[name=theme-color]").content = style[1];
  for (const b of $("swatches").children) b.setAttribute("aria-pressed", b.dataset.name === style[0]);
  fading = performance.now() + 600;
  wake();
}
for (const s of STYLES) {
  const b = el("button");
  b.type = "button";
  b.dataset.name = s[0];
  const shot = el("i");
  shot.style.cssText = `--b:${s[1]};--t:${s[2]}`;
  for (const c of s.slice(9)) shot.append(Object.assign(el("s"), { style: `--k:${c}` }));
  b.append(shot, el("span", "", s[0]));
  b.onclick = () => {
    setStyle(s[0]);
    try { localStorage.setItem("style", s[0]); } catch {}
  };
  $("swatches").append(b);
}

// ---------------------------------------------------------------- drawing timelines
function fit(canvas) {
  const w = canvas.clientWidth, h = canvas.clientHeight, d = Math.min(devicePixelRatio || 1, 2);
  if (canvas.width !== Math.round(w * d) || canvas.height !== Math.round(h * d)) {
    canvas.width = Math.round(w * d);
    canvas.height = Math.round(h * d);
  }
  const c = canvas.getContext("2d");
  c.setTransform(d, 0, 0, d, 0, 0);
  c.clearRect(0, 0, w, h);
  c.lineWidth = 2;
  c.textBaseline = "middle";
  return [c, w, h];
}
function dot(c, x, y, r, color, filled) {
  c.beginPath();
  c.arc(x, y, r, 0, 7);
  c.fillStyle = filled ? color : pal.bg;
  c.strokeStyle = color;
  c.lineWidth = 1.6;
  c.fill();
  c.stroke();
  c.lineWidth = 2;
}
const DOTS = { good: "green", bad: "red", docs: "yellow" };
const BEND = 26;
/** The lines up to now: the project's on top, and one for each agent that leaves it and joins it again. */
function drawPast(c, h, x, now, top, main, lanes) {
  const gap = (h - top - 22) / 4, end = x(now);
  c.save();
  c.beginPath();
  c.rect(0, 0, end, h);
  c.clip();
  lanes.forEach((spans, i) => {
    const y = top + gap * (i + 1), color = pal["a" + (i + 1)];
    for (const s of spans) {
      const a = x(s.from), b = Math.min(s.to == null ? end : x(s.to), end + BEND);
      if (b < -40) continue;
      c.strokeStyle = color;
      c.beginPath();
      c.moveTo(a, top);
      c.bezierCurveTo(a + BEND * .5, top, a + BEND * .3, y, a + BEND, y);
      if (s.to != null && s.merged) {
        c.lineTo(Math.max(b - BEND, a + BEND), y);
        c.bezierCurveTo(b - BEND * .3, y, b - BEND * .5, top, b, top);
      } else c.lineTo(b, y);
      c.stroke();
      for (const d of s.dots) {
        const at = x(d.t);
        if (at < a + BEND || (s.merged && at > b - BEND)) continue;
        if (d.kind === "commit") dot(c, at, y, 4, color);
        else if (DOTS[d.kind]) dot(c, at, y, 3.6, pal[DOTS[d.kind]], true);
        else dot(c, at, y, 2.2, color, d.kind === "edit");
      }
    }
  });
  c.strokeStyle = pal.text;
  c.beginPath();
  c.moveTo(0, top);
  c.lineTo(end, top);
  c.stroke();
  c.fillStyle = pal.text;
  let free = -1e9;
  for (const d of main) {
    const at = x(d.t);
    if (at < -300 || at > end) continue;
    dot(c, at, top, d.label ? 4 : 3, pal.text);
    const from = d.label && Math.min(at - 4, end - c.measureText(d.label).width - 8);
    if (d.label && from > free) {
      c.globalAlpha = .72;
      c.fillStyle = pal.text;
      c.fillText(d.label, from, top - 16);
      c.globalAlpha = 1;
      free = from + c.measureText(d.label).width + 18;
    }
  }
  c.restore();
  c.globalAlpha = .55;
  c.strokeStyle = pal.text;
  c.lineWidth = 1;
  c.beginPath();
  c.moveTo(end, 0);
  c.lineTo(end, h);
  c.stroke();
  c.lineWidth = 2;
  c.globalAlpha = 1;
  return gap;
}

// ---------------------------------------------------------------- the small AIDE: what the agents do
const JOBS = [
  ["Add a CSV export to the reports page", [
    ["read", "src/reports/view.rs", 240],
    ["edit", "src/reports/view.rs", ['button("Export").on_press(Message::Export)'], ["// TODO: export"]],
    ["test", "cargo test reports", false, "a comma in a name splits the column"],
    ["say", "Names can hold commas, so fields need quotes."],
    ["edit", "src/reports/export.rs", ["out += &row.quoted();"], ["out += &row.line();"]],
    ["test", "cargo test reports", true, "18 passed"],
    ["commit", "Export reports as CSV"],
    ["docs", "DOCS/REPORTS.md", ["## Export", "The button saves a .csv file."]],
    ["commit", "Document the export"],
    ["say", "Done. The export button is on the reports page."]]],
  ["Find out why the login test fails now and then", [
    ["say", "It fails about one time in twenty. I'll run it in a loop first."],
    ["test", "cargo test login -- --repeat 40", false, "2 of 40 failed"],
    ["read", "src/auth/session.rs", 161],
    ["say", "The token's age is rounded to seconds, so it can expire too early."],
    ["edit", "src/auth/session.rs", ["age.as_millis() < LIFETIME.as_millis()"], ["age.as_secs() < LIFETIME.as_secs()"]],
    ["test", "cargo test login -- --repeat 400", true, "400 passed"],
    ["commit", "Compare token ages in milliseconds"],
    ["say", "Found it. The login test holds now."]]],
  ["Document the orders API", [
    ["read", "src/api/orders.rs", 302],
    ["docs", "DOCS/API.md", ["## POST /orders", "Creates an order from a cart."]],
    ["read", "src/api/errors.rs", 74],
    ["docs", "DOCS/API.md", ["- 409: the cart changed while you paid", "- 422: an item is sold out"]],
    ["commit", "Document orders and their errors"],
    ["say", "Orders and their errors are documented. Refunds are still missing, want those too?"]]],
  ["Make the product page load faster", [
    ["say", "Most of the time goes into images. I'll measure before I change anything."],
    ["run", "cargo bench images", "decode 41.2 ms   resize 18.7 ms"],
    ["read", "src/images/cache.rs", 187],
    ["edit", "src/images/cache.rs", ["if let Some(done) = self.ready.get(&key) {", "    return done.clone();"], ["let image = decode(path)?;"]],
    ["test", "cargo test images", true, "27 passed"],
    ["run", "cargo bench images", "decode 0.3 ms   resize 0.1 ms"],
    ["commit", "Keep resized images"],
    ["say", "From 60 ms to under 1 ms once an image was shown."]]],
];
const LATER = ["remember the cart after a restart", "add gift cards", "bigger buttons on phones", "search by color", "show when an item is sold out", "add a dark mode"];
const PLACES = [[/cart|checkout|gift|pay/, "src/cart.rs"], [/log ?in|sign|password|token/, "src/auth/session.rs"], [/report|export|csv|total/, "src/reports/view.rs"],
  [/image|photo|picture|fast|slow|load/, "src/images/cache.rs"], [/api|order|error/, "src/api/orders.rs"], [/dark|style|color|button|phone|page|design|css/, "web/style.css"], [/search/, "src/search.rs"]];
const TAKES = { say: 1.6, read: 1.7, edit: 2.6, docs: 2.4, test: 3.4, run: 2.8, commit: 1.4, hand: 1.3 };
const NEXT = { say: "Answer", read: "Edits", edit: "Edits", docs: "Docs", test: "Tests", run: "Measuring", commit: "Commit", hand: "Hand out work" };

/** Steps for whatever someone typed. */
function stepsFor(text) {
  const t = text.toLowerCase();
  const file = (PLACES.find(([p]) => p.test(t)) || [0, "src/main.rs"])[1];
  const name = upper(text.replace(/[.!?\s]+$/, ""));
  if (/^(hi|hello|hey|yo|thanks|thank you|good (morning|evening))\b/.test(t)) return [["say", "Hi. What should I work on?"]];
  if (/^(status|how|what|why|who|where|when|is|are|can|do|does)\b|\?$/.test(t)) return [["say", "I’m a made-up agent, so I can’t answer that. The real one reads your code first and then tells you."]];
  if (/^(run|fix)\b.*\btests?\b/.test(t)) return [["test", "cargo test", true, "143 passed"], ["say", "All 143 tests pass."]];
  if (/\bdocs?\b|document|readme|manual/.test(t)) return [["read", file, 120], ["docs", "DOCS/README.md", ["Brought up to date."]], ["commit", name], ["say", "The docs are up to date."]];
  if (/\btests?\b/.test(t)) return [["read", file, 180], ["edit", "tests/shop.rs", ["#[test]"], []], ["test", "cargo test", true, "146 passed"], ["commit", name], ["say", "Three new tests, and they all pass."]];
  const web = file.startsWith("web/");
  return [["read", file, 90 + text.length * 3], ["edit", file, [], []], ["test", web ? "npm test" : "cargo test", true, web ? "31 passed" : "144 passed"], ["commit", name], ["say", "Done. Have a look, and accept it if you like it."]];
}

let T = 0, flow = 0, on = 0;
const main = [[-46, "Round prices"], [-37], [-30, "Sort the cart"], [-21], [-13], [-5, "Faster checkout"]].map(([t, label]) => ({ t, label }));
const agents = NAMES.map((name, i) => ({ i, name, model: ["Opus 5.6 high", "Sonnet 5.6 medium", "Sonnet 5.6 low", "Opus 5.6 xhigh"][i], steps: [], step: null, until: 0, began: 0, queue: [], spans: [], commits: 0, files: new Set(), tested: null, asked: false }));
const working = a => a.step != null || a.steps.length > 0;
const hasWork = a => !working(a) && a.commits + a.files.size > 0;

function build(a) {
  const pane = el("section", "pane"), head = el("header"), light = el("i", "lamp"), color = `var(--a${a.i + 1})`;
  pane.style.setProperty("--c", color);
  pane.setAttribute("aria-label", a.name);
  a.pane = pane;
  a.what = el("span", "what");
  head.append(light, el("b", "", a.name), el("span", "dim model", a.model), a.what);
  a.term = el("div", "term");
  a.busy = el("div", "busy");
  a.term.append(a.busy);
  pane.append(head, a.term);
  pane.addEventListener("pointerdown", () => focusOn(a.i));
  a.light = el("button");
  a.light.type = "button";
  a.light.style.setProperty("--c", color);
  a.word = el("span");
  a.light.append(el("i", "lamp"), a.name, a.word);
  a.light.onclick = () => focusOn(a.i);
  $("panes").append(pane);
  $("lights").append(a.light);
}
function focusOn(i) {
  on = i;
  agents.forEach(a => {
    a.pane.classList.toggle("on", a.i === i);
    a.light.setAttribute("aria-pressed", a.i === i);
  });
}
function print(a, cls, text, strong) {
  const line = el("div", cls);
  if (strong) line.append(el("b", "", strong), text);
  else line.textContent = text;
  a.busy.before(line);
  while (a.term.childElementCount > 26) a.term.firstChild.remove();
}
function refresh(a) {
  const busy = working(a), parts = [];
  if (a.commits) parts.push(`${a.commits} commit${a.commits > 1 ? "s" : ""}`);
  if (a.files.size) parts.push(`${a.files.size} file${a.files.size > 1 ? "s" : ""}`);
  a.what.textContent = parts.join(", ");
  a.pane.classList.toggle("busy", busy);
  a.light.classList.toggle("busy", busy);
  a.pane.querySelector(".lamp").style.background = busy ? "var(--c)" : "none";
  a.word.textContent = busy ? "working" : hasWork(a) ? "finished" : "ready";
  a.busy.hidden = !busy;
}
function mark(a, kind) {
  a.spans.at(-1)?.dots.push({ t: T, kind });
}
function news(text) {
  $("meanwhile").textContent = text;
}
function give(a, text, steps) {
  if (working(a)) {
    a.queue.push([text, steps]);
    print(a, "out", `Next: ${text}`);
    return;
  }
  print(a, "you", `> ${text}`);
  a.began = T;
  a.steps = steps.slice();
  const last = a.spans.at(-1);
  if (!last || last.to != null) a.spans.push({ from: T, to: null, dots: [] });
  flow = T + 2;
  refresh(a);
  wake();
}
function begin(a) {
  const s = a.step = a.steps.shift(), [kind, one] = s;
  a.until = T + TAKES[kind] * (.8 + Math.random() * .5);
  if (kind === "say") print(a, "say", one);
  if (kind === "read") print(a, "tool", `(${one})`, "Read");
  if (kind === "edit" || kind === "docs") print(a, "tool", `(${one})`, "Update");
  if (kind === "test" || kind === "run") print(a, "tool", `(${one})`, "Bash");
  if (kind === "commit") print(a, "tool", `(git commit -m "${one}")`, "Bash");
  if (kind === "hand") print(a, "tool", `(crew send ${NAMES[one]} "${s[2]}")`, "Bash");
}
function finish(a) {
  const [kind, one, two, three] = a.step;
  a.step = null;
  if (kind === "read") print(a, "out", `Read ${two} lines`), mark(a, "tool");
  if (kind === "edit" || kind === "docs") {
    const minus = three || [];
    for (const l of minus) print(a, "minus", `    - ${l}`);
    for (const l of two) print(a, "plus", `    + ${l}`);
    if (!two.length) print(a, "out", "Added 14 lines, removed 3");
    a.files.add(one);
    mark(a, kind === "docs" ? "docs" : "edit");
  }
  if (kind === "test") {
    print(a, two ? "out good" : "out bad", three);
    a.tested = two;
    mark(a, two ? "good" : "bad");
    news(`${a.name}: ${two ? three : "a test failed, looking into it"}.`);
  }
  if (kind === "run") print(a, "out", two), mark(a, "tool");
  if (kind === "commit") {
    a.commits++;
    a.files.clear();
    mark(a, "commit");
    a.title = one;
    news(`${a.name} committed “${one}”.`);
  }
  if (kind === "hand") {
    const to = agents[one];
    give(to, `From ${a.name}: ${two}`, stepsFor(two));
    mark(a, "tool");
  }
  if (!a.steps.length) {
    if (a.queue.length) {
      a.steps = [];
      const [text, steps] = a.queue.shift();
      give(a, text, steps);
    } else {
      flow = T + 2;
      if (a.commits) {
        news(`${a.name} is finished and waits for you.`);
        print(a, "say", "Should it go into your project?");
      }
      const span = a.spans.at(-1);
      // Nothing came of it, so there is no branch to keep.
      if (!a.commits && !a.files.size && span) span.to = T;
    }
  }
  refresh(a);
}
function accept(a) {
  if (!hasWork(a)) return false;
  const span = a.spans.at(-1);
  span.to = T + .4;
  span.merged = true;
  main.push({ t: T + .4, label: a.title || `Work of ${a.name}` });
  print(a, "out good", "Merged. It’s in your project now.");
  clean(a);
  return true;
}
function discard(a) {
  if (!hasWork(a)) return false;
  a.spans.at(-1).to = T;
  print(a, "out", "Discarded.");
  clean(a);
  return true;
}
function clean(a) {
  a.commits = 0;
  a.files.clear();
  a.tested = null;
  flow = T + 3;
  refresh(a);
  wake();
}
function stop(a) {
  if (!working(a)) return;
  a.step = null;
  a.steps = [];
  a.queue = [];
  print(a, "out bad", "Interrupted");
  flow = T + 1;
  const span = a.spans.at(-1);
  if (!a.commits && !a.files.size && span) span.to = T;
  refresh(a);
}

const list = who => who.length === 4 ? "everyone" : who.map(a => a.name).join(" and ");
/** Does what a typed line says, and returns what the prompt answers. */
function order(line) {
  const t = line.toLowerCase();
  const all = /\b(all of them|everyone|everybody|every agent|all agents)\b|^all[:,]|\bon all\b|\b(stop|accept|discard) (all|everything)\b/.test(t);
  let who = agents.filter(a => all || new RegExp(`\\b${lower(a.name)}\\b`).test(t));
  if (/^(accept|merge)\b/.test(t)) {
    const done = (who.length ? who : agents).filter(accept);
    return done.length ? `Accepted ${list(done)}` : "Nothing to accept yet";
  }
  if (/^discard\b/.test(t)) return who.filter(discard).length ? `Discarded ${list(who)}` : "Nothing to discard";
  if (/^stop\b/.test(t)) {
    (who.length ? who : agents).forEach(stop);
    return "Stopped";
  }
  let text = line.replace(/^\s*(tell|ask)?\s*((alpha|bravo|charlie|delta|all|everyone|everybody|and)[\s,&]*)+(to\b|:|,)?\s*/i, "").replace(/[\s,]+(on|for|with|between) ((alpha|bravo|charlie|delta|everyone|everybody|all|and)[\s,]*)+$/i, "").trim() || line;
  if (/\b(plan|split|refactor|rewrite|delegate|research|discuss|together)\b/.test(t) && (all || !who.length)) {
    const what = text.replace(/^(plan|split up|split|refactor|rewrite|delegate|research|discuss)\s+/i, "").replace(/\s+(and|then) split.*$/i, "").replace(/^the\s+/i, "") || "it";
    give(agents[0], line, [["read", "DOCS/ROADMAP.md", 64], ["say", `The ${what} splits into three parts, so I'll hand those out.`],
      ["hand", 1, `write the ${what}`], ["hand", 2, `document the ${what}`], ["hand", 3, `write tests for the ${what}`], ["say", "Everyone has a part. I'll check what comes back."]]);
    return "To Alpha, who leads the others";
  }
  // The answer to an agent that asked.
  const yes = /^(yes|yep|yeah|y|ok|okay|sure|go ahead|do it)\b/i.test(text);
  if (yes || /^(no|nope|n)[.!]?$/i.test(text)) {
    who = (who.length ? who : agents).filter(hasWork);
    who.forEach(a => print(a, "you", `> ${text}`));
    if (yes) who.forEach(accept);
    return who.length ? `To ${list(who)}` : "Nobody is asking anything";
  }
  if (!who.length) who = [/\btests?\b/.test(t) ? agents[on] : agents.find(a => !working(a) && !hasWork(a)) || agents[on]];
  who.forEach(a => give(a, upper(text), stepsFor(text)));
  if (innerWidth <= 720) focusOn(who[0].i);
  return `To ${list(who)}`;
}

let sentAt = 0;
function send(line) {
  $("sent").textContent = order(line.trim().slice(0, 200));
  sentAt = performance.now();
  wake();
}
let mine = false;
$("form").onsubmit = e => {
  e.preventDefault();
  mine = true;
  if ($("line").value.trim()) send($("line").value);
  $("line").value = "";
};
for (const line of ["alpha: add a dark mode", "plan the new checkout and split it up", "run all tests on everyone", "everyone: yes"]) {
  const b = el("button", "", line);
  b.type = "button";
  b.onclick = () => {
    mine = true;
    $("line").value = "";
    send(line);
  };
  $("lines").append(b);
}
$("app").addEventListener("pointerdown", () => mine = true);
$("line").addEventListener("focus", () => {
  if (!mine) $("line").value = "";
  mine = true;
});
$("close").onclick = () => {
  $("tray").style.minHeight = `${$("app").offsetHeight}px`;
  $("app").classList.add("away");
  setTimeout(() => {
    $("app").hidden = true;
    $("tray").hidden = false;
    $("reopen").focus({ preventScroll: true });
  }, calm.matches ? 0 : 320);
};
$("reopen").onclick = () => {
  $("tray").hidden = true;
  $("app").hidden = false;
  requestAnimationFrame(() => requestAnimationFrame(() => $("app").classList.remove("away")));
  wake();
};

// Until someone takes over, the prompt types by itself.
let typing = null, turn = 0, later = 0;
function demo(now) {
  if (mine || calm.matches || $("app").hidden) {
    $("form").classList.remove("typing");
    typing = null;
    return;
  }
  if (typing) {
    if (now < typing.next) return;
    if (typing.at < typing.line.length) {
      $("line").value = typing.line.slice(0, ++typing.at);
      typing.next = now + (typing.at === typing.line.length ? 650 : 34 + Math.random() * 46);
    } else {
      const line = typing.line;
      typing = null;
      $("line").value = "";
      $("form").classList.remove("typing");
      send(line);
      turn = now + 3800;
    }
    return;
  }
  if (now < turn) return;
  const done = agents.find(hasWork), free = agents.find(a => !working(a) && !hasWork(a));
  if (!done && !free) return;
  const line = done ? `${lower(done.name)}: yes` : `${lower(free.name)}: ${LATER[later++ % LATER.length]}`;
  typing = { line, at: 0, next: now };
  $("form").classList.add("typing");
}

function advance(dt) {
  const busy = agents.some(working);
  if (!busy && T >= flow) return false;
  T += dt;
  for (const a of agents) {
    if (a.step ? T >= a.until : false) finish(a);
    if (!a.step && a.steps.length) begin(a);
  }
  return true;
}
function drawTimeline() {
  const canvas = $("timeline"), [c, w, h] = fit(canvas), small = w < 700, top = 50;
  c.font = "13px Inter, sans-serif";
  const nowX = small ? w - 118 : Math.round(w * .735), speed = small ? 14 : 21;
  c.fillStyle = pal.text;
  c.globalAlpha = .035;
  c.fillRect(0, top - 27, w, 46);
  c.globalAlpha = 1;
  const gap = drawPast(c, h, t => nowX - (T - t) * speed, T, top, main, agents.map(a => a.spans));
  dot(c, nowX, top, 6, pal.text);
  c.fillStyle = pal.text;
  c.fillText("Your project", w - 14 - c.measureText("Your project").width, top);
  c.globalAlpha = .6;
  c.fillText("Now", nowX + 8, 13);
  c.globalAlpha = 1;
  for (const a of agents) {
    const y = top + gap * (a.i + 1), color = pal["a" + (a.i + 1)], busy = working(a);
    if (busy) {
      c.globalAlpha = .22 + .08 * Math.sin(T * 4 + a.i);
      c.fillStyle = color;
      c.beginPath();
      c.arc(nowX, y, 12, 0, 7);
      c.fill();
      c.globalAlpha = 1;
    }
    dot(c, nowX, y, 6, color, busy);
    c.fillStyle = color;
    // As in AIDE: who it is at the right edge, and what comes next on a dotted line from the dot.
    const word = busy ? "working" : hasWork(a) ? "finished" : "ready", right = w - 14;
    const label = small ? a.name : `${a.name}  ${word}`, left = right - c.measureText(label).width;
    c.fillText(label, left, y);
    const next = busy && (a.steps.find(s => s[0] !== "say") || [""])[0];
    if (!busy || nowX + 58 > left) continue;
    c.globalAlpha = .55;
    c.setLineDash([2, 4]);
    c.strokeStyle = color;
    c.beginPath();
    c.moveTo(nowX + 9, y);
    c.lineTo(nowX + 30, y);
    c.stroke();
    c.setLineDash([]);
    dot(c, nowX + 36, y, 3, color);
    c.fillStyle = color;
    const what = NEXT[next] || "Answer";
    if (nowX + 46 + c.measureText(what).width + 12 < left) c.fillText(what, nowX + 46, y);
    c.globalAlpha = 1;
  }
}

let seen = true, frame = 0, last = 0, lastSpin = 0, drawnAt = -1;
function wake() {
  if (!frame) {
    last = performance.now();
    frame = requestAnimationFrame(tick);
  }
}
function tick(now) {
  frame = 0;
  if (now < fading) {
    readColors();
    drawDay();
  }
  const moved = seen && advance(Math.min((now - last) / 1000, .1));
  last = now;
  if (seen) demo(now);
  if (sentAt && now - sentAt > 4000) {
    $("sent").textContent = "";
    sentAt = 0;
  }
  if (now - lastSpin > 120) {
    lastSpin = now;
    for (const a of agents) if (working(a)) a.busy.textContent = `${calm.matches ? "✻" : "·✢✳✶✻✽✻✶✳✢"[Math.floor(now / 120) % 10]} Working… (${Math.max(1, Math.round(T - a.began))}s)`;
  }
  if (!$("app").hidden && (seen || now < fading) && (!calm.matches || now < fading || Math.floor(T) !== drawnAt)) {
    drawnAt = Math.floor(T);
    drawTimeline();
  }
  // Nothing moves, nothing is drawn.
  if (now < fading || sentAt || typing || (seen && (moved || (!mine && !calm.matches)))) frame = requestAnimationFrame(tick);
}

// ---------------------------------------------------------------- one line, and who gets it
const ROUTES = [
  ["bravo: use CSV instead", [null, "Use CSV instead"]],
  ["alpha, delta: check it on phones too", ["Check it on phones too", null, null, "Check it on phones too"]],
  ["run all tests on everyone", Array(4).fill("Run all tests.")],
  ["plan the new checkout and split it up", ["Plans it and hands out the parts", "The payment step", "The order email", "Tests for both"]],
];
for (const name of NAMES) $("gets").append(el("div"));
function route(n) {
  [...$("asks").children].forEach((b, i) => b.setAttribute("aria-pressed", i === n));
  [...$("gets").children].forEach((d, i) => {
    d.style.setProperty("--c", `var(--a${i + 1})`);
    d.replaceChildren(el("b", "", NAMES[i]), ROUTES[n][1][i] || "");
    d.classList.toggle("on", !!ROUTES[n][1][i]);
  });
}
ROUTES.forEach(([line], n) => {
  const b = el("button", "", line);
  b.type = "button";
  b.onclick = () => route(n);
  $("asks").append(b);
});

// ---------------------------------------------------------------- the review
const DIFF = [["", "fn is_valid(&self) -> bool {"], ["", "    let age = self.made.elapsed();"], ["minus", "    age.as_secs() < LIFETIME.as_secs()"], ["plus", "    age.as_millis() < LIFETIME.as_millis()"], ["", "}"],
  ["", ""], ["plus", "#[test]"], ["plus", "fn a_token_lives_its_whole_time() {"], ["plus", "    assert!(token_of(LIFETIME - ms(1)).is_valid());"], ["plus", "}"]];
$("diff").append(...DIFF.map(([cls, text]) => el("span", cls, `${{ plus: "+", minus: "-" }[cls] || " "} ${text}`)));
function verdict(text) {
  const foot = $("verdict"), button = (label, cls, act) => {
    const b = el("button", `button ${cls}`, label);
    b.type = "button";
    b.onclick = act;
    return b;
  };
  $("review").classList.toggle("gone", !!text);
  if (text) foot.replaceChildren(el("p", "", text), button("Show it again", "", () => verdict()));
  else foot.replaceChildren(
    button("yes", "main typed", () => verdict("It’s in your project now. Bravo can start on something new.")),
    button("no, test it on phones too", "typed", () => verdict("Bravo keeps working on it.")),
    button("no, throw it away", "typed", () => verdict("It’s gone. Your project never changed.")));
}

// ---------------------------------------------------------------- a day on the timeline
const OPEN = 9, CLOSE = 17.5, AWAY = 12.3, BACK = 13.5;
const dots = (text) => text.split(" ").map(d => ({ t: parseFloat(d), kind: { g: "good", r: "bad", d: "docs", c: "commit", e: "edit" }[d.at(-1)] || "tool" }));
const DAY = {
  main: [{ t: 8.2 }, { t: 9, label: "Round prices" }, { t: 11.6, label: "Export reports as CSV" }, { t: 13.9, label: "Fix the login test" }, { t: 14.5 }, { t: 16.3, label: "Faster product page" }],
  lanes: [
    [{ from: 9.15, to: 11.6, merged: true, dots: dots("9.7 9.9e 10.1r 10.4e 10.7g 10.9c 11.1d") }, { from: 11.9, to: null, dots: dots("12.4 12.6e 12.9e 13.1g 13.3c 14.2e 14.6r 14.9e 15.3g 15.6c 16.4e 17g") }],
    [{ from: 9.25, to: 13.9, merged: true, dots: dots("9.8r 10.2 10.6r 11 11.4r 11.8 12.3e 12.7g 12.9c") }, { from: 14.4, to: null, dots: dots("14.9 15.2e 15.6e 15.9g 16.2c 16.9d") }],
    [{ from: 9.35, to: 14.5, merged: true, dots: dots("9.9 10.3d 10.8 11.3d 11.7c 12.2 12.5d 12.8d 13.1c") }, { from: 15, to: null, dots: dots("15.5 15.9d 16.5d 17.1c") }],
    [{ from: 9.45, to: 16.3, merged: true, dots: dots("10 10.5 11 11.5e 12 12.4g 12.8c 13.2e 13.6 14g 14.4c 15 15.4g") }],
  ],
};
const SAYS = [[0, "You say what needs doing, and all four start."], [9.8, "A test fails for Bravo. It keeps looking."], [10.7, "Alpha’s tests pass and the export is nearly done."], [11.6, "You read Alpha’s changes and accept them."],
  [AWAY, "You close the window and go to lunch."], [12.7, "Bravo found the bug. The login test passes 400 times in a row."], [13.1, "Charlie finished the docs and waits for you."],
  [BACK, "You’re back, and everything you missed is right there."], [13.9, "Bravo’s fix is good, so you accept it. Then Charlie’s docs."], [15, "Charlie starts on the next thing."], [16.3, "The product page is fast now. In it goes."], [17.2, "Time to go home. They can finish without you."]];
const clockTime = () => OPEN + (CLOSE - OPEN) * $("clock").value / 1000;
function drawDay() {
  const canvas = $("day"), [c, w, h] = fit(canvas), now = clockTime(), x = t => 14 + (t - OPEN + .1) / (CLOSE - OPEN + .2) * (w - 28);
  c.font = "14px Inter, sans-serif";
  c.fillStyle = pal.text;
  c.globalAlpha = .06;
  c.fillRect(x(AWAY), 0, x(BACK) - x(AWAY), h);
  c.globalAlpha = .7;
  c.textAlign = "center";
  if (x(BACK) - x(AWAY) > 96) c.fillText("Window closed", (x(AWAY) + x(BACK)) / 2, h - 14);
  for (let t = OPEN + 1; t < CLOSE; t += w < 600 ? 2 : 1) c.fillText(`${t}:00`, x(t), 15);
  c.textAlign = "left";
  c.globalAlpha = 1;
  const top = 66, gap = drawPast(c, h - 14, x, now, top, DAY.main, DAY.lanes);
  dot(c, x(now), top, 6, pal.text);
  DAY.lanes.forEach((spans, i) => {
    const open = spans.some(s => s.from < now && (s.to == null || s.to > now));
    dot(c, x(now), top + gap * (i + 1), 6, pal["a" + (i + 1)], open);
  });
}
function sayDay() {
  const now = clockTime(), text = SAYS.findLast(([t]) => t <= now)[1];
  const minutes = Math.floor(now * 12) * 5;
  const clock = `${Math.floor(minutes / 60)}:${String(minutes % 60).padStart(2, "0")}`;
  $("then").replaceChildren(el("b", "", clock), text);
  $("clock").setAttribute("aria-valuetext", `${clock}. ${text}`);
  drawDay();
}
$("clock").oninput = sayDay;
{
  const canvas = $("day"), to = e => {
    const box = canvas.getBoundingClientRect(), t = (e.clientX - box.left - 14) / (box.width - 28) * (CLOSE - OPEN + .2) - .1;
    $("clock").value = Math.max(0, Math.min(1000, t / (CLOSE - OPEN) * 1000));
    sayDay();
  };
  canvas.onpointerdown = e => {
    canvas.setPointerCapture(e.pointerId);
    to(e);
  };
  canvas.onpointermove = e => e.buttons && to(e);
}

// ---------------------------------------------------------------- install
const SOURCE = "https://kc01-8.github.io/AIDE";
const WAYS = [
  ["Ubuntu and Debian", ["sudo apt install curl", `sudo curl -fsSLo /usr/share/keyrings/aide.gpg ${SOURCE}/aide.gpg`,
    `echo "deb [signed-by=/usr/share/keyrings/aide.gpg arch=amd64] ${SOURCE} stable main" | sudo tee /etc/apt/sources.list.d/aide.list`, "sudo apt update && sudo apt install aide-bin"], "Ubuntu 24.04 or newer, Debian 12 or newer. Updates come with the rest of your system."],
  ["Arch and Omarchy", ["yay -S aide-git"], "From the AUR. It builds AIDE on your computer, which takes a few minutes. Any other AUR helper works too."],
  ["Source", ["cargo install shpool --version 0.11.8 --locked", "git clone https://github.com/kc01-8/AIDE.git", "cd AIDE/aide && cargo build --release"], "Needs Rust, Git and the development files of libxkbcommon."],
];
function code(lines) {
  const box = el("div", "code"), pre = el("pre"), b = el("button", "", "Copy");
  b.type = "button";
  b.onclick = async () => {
    try {
      await navigator.clipboard.writeText(lines.join("\n"));
      b.textContent = "Copied";
    } catch {
      getSelection().selectAllChildren(pre);
      b.textContent = "Selected";
    }
    setTimeout(() => b.textContent = "Copy", 1600);
  };
  pre.tabIndex = 0;
  pre.append(el("code", "", lines.join("\n")));
  box.append(pre, b);
  return box;
}
function way(n, focus) {
  [...$("tabs").children].forEach((b, i) => {
    b.setAttribute("aria-selected", i === n);
    b.tabIndex = i === n ? 0 : -1;
    if (i === n && focus) b.focus();
  });
  const [name, lines, note] = WAYS[n];
  $("way").setAttribute("aria-label", name);
  $("way").replaceChildren(code(lines), el("p", "dim", note), el("p", "", "Then open any folder with it:"), code([name === "Source" ? "target/release/aide ~/my-project" : "aide ~/my-project"]));
}
WAYS.forEach(([name], n) => {
  const b = el("button", "", name);
  b.type = "button";
  b.setAttribute("role", "tab");
  b.setAttribute("aria-controls", "way");
  b.onclick = () => way(n);
  b.onkeydown = e => {
    const by = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    if (by) way((n + by + WAYS.length) % WAYS.length, true);
  };
  $("tabs").append(b);
});

// ---------------------------------------------------------------- start
{
  agents.forEach(build);
  JOBS.forEach(([text, steps], i) => {
    T = i * .7;
    give(agents[i], text, steps);
  });
  // Some of it has happened already.
  while (T < 15) advance(.1);
  focusOn(0);
  route(3);
  verdict();
  way(0);
  let style = "AIDE";
  try { style = localStorage.getItem("style") || style; } catch {}
  setStyle(style);
  readColors();
  sayDay();
  turn = performance.now() + 2500;
  const sees = new IntersectionObserver(([e]) => {
    seen = e.isIntersecting;
    if (seen) wake();
  });
  sees.observe(document.querySelector(".try"));
  const plays = new IntersectionObserver(([e]) => {
    if (calm.matches) return;
    e.isIntersecting ? e.target.play().catch(() => {}) : e.target.pause();
  }, { threshold: .4 });
  plays.observe($("video"));
  const sizes = new ResizeObserver(() => {
    drawDay();
    if (!$("app").hidden) drawTimeline();
  });
  sizes.observe($("day"));
  document.fonts?.ready.then(() => drawDay());
}
