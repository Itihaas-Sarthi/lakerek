// ---- page: the screen is worked out from your variables, and redrawn when they change ----
let $page = null, $pageEl = null, $vs = null, $drawing = false, $again = false;
const $LOOK = { big: 1, small: 1, bold: 1, center: 1, hidden: 1, button: 1, huge: 1, soft: 1, main: 1, badge: 1, glass: 1, outline: 1, round: 1, plain: 1, shadow: 1, glow: 1, dots: 1, lines: 1, wide: 1, lift: 1, grow: 1, shine: 1, tilt: 1, appear: 1, from_left: 1, from_right: 1, zoom_in: 1, blur_in: 1, letters: 1, float: 1, pulse: 1, spin: 1, sway: 1 };
const $COMES = { appear: 1, from_left: 1, from_right: 1, zoom_in: 1, blur_in: 1, letters: 1 };
// the ones further down wait until you get to them. Without this they'd have moved before anyone looked
let $comers = null;
function $hold(el) {
  if (!globalThis.IntersectionObserver) return;
  $comers ||= new IntersectionObserver(l => { for (const x of l) if (x.isIntersecting) { x.target.removeAttribute("data-wait"); $comers.unobserve(x.target); } });
  el.setAttribute("data-wait", "");
  $comers.observe(el);
}
// section "What we make"  is at  #what-we-make , and a link to "#What we make" finds it
const $placeId = t => t.toLowerCase().replace(/[^\p{L}\p{N}\p{M}]+/gu, "-").replace(/^-|-$/g, "");
const $placeLink = u => /^#.* /.test(u) ? "#" + $placeId(u.slice(1)) : u;
// "Hello" letter by letter. A word never breaks in two, and screen readers get it whole
function $byLetter(t) {
  let i = 0;
  return "<span aria-hidden=\"true\">" + t.split(/(\s+)/).map(w => /^\s*$/.test(w) ? w : "<span class=\"w\">" + [...w].map(c => "<span class=\"l\" style=\"--i:" + Math.min(i++, 60) + "\">" + $esc(c) + "</span>").join("") + "</span>").join("") + "</span>";
}
const $themeFirst = [];
function $ui(kind, props) {
  // a theme can stand above the page too
  if (!$vs && kind === "theme") { $themeFirst[0] = { kind, props, kids: null }; return; }
  if (!$vs) die(props.line, "`" + kind + "` only works inside a page.", "put it between  page  and  end page, or in a function the page uses.");
  const v = { kind, props, kids: null };
  $vs[$vs.length - 1].push(v);
  return v;
}
function $open(kind, props) { const v = $ui(kind, props); v.kids = []; $vs.push(v.kids); $tags.push(v); }
function $close() { $vs.pop(); $tags.pop(); }
const $TAG = { text: "p", title: "h1", button: "button", input: "label", checkbox: "label", slider: "label", choose: "label", textbox: "label", date: "label", photo: "label", popup: "div", fold: "details", stars: "p", rate: "fieldset", slides: "div", countdown: "p", video: "video", picture: "img", link: "a", row: "div", column: "div", card: "div", gap: "div", chart: "figure", pie_chart: "figure", line_chart: "figure", tracker: "ol", before_after: "div", qr_code: "figure", every: "span", progress: "div", grid: "div", table: "div", tabs: "nav", model: "div", theme: "div", hero: "header", section: "section", menu: "nav", footer: "footer", app: "div", robot_check: "div" };
async function $makePage(title, fn, about) {
  if (globalThis.$PRE) return $PRE.done(title, about, async () => { const root = [...$themeFirst]; $vs = [root]; $tags = []; await fn(); $vs = null; return root; });
  if (title) document.title = title;
  if (about) $head("<meta name=\"description\" content=\"" + $esc(about) + "\">");
  $pageEl = document.getElementById("page");
  if (!$pageEl) {
    if (!globalThis.$SITE) document.body.classList.add("lak-page");
    $pageEl = document.createElement("main");
    $pageEl.id = "page";
    document.body.insertBefore($pageEl, document.body.firstChild);
  }
  $page = fn;
  await $draw();
}
async function $draw() {
  if (!$page) return;
  if ($drawing) { $again = true; return; }
  $drawing = true;
  try {
    let n = 0;
    do {
      $again = false;
      const root = [...$themeFirst];
      $vs = [root];
      $tags = [];
      const d = $cs.length;
      await $page();
      $cs.length = d;
      $patch($pageEl, root);
    } while ($again && ++n < 50);
  } finally { $drawing = false; $vs = null; }
}
function $patch(parent, list) {
  list.forEach((v, i) => {
    let el = parent.childNodes[i];
    const kind = $key(v);
    // the page's HTML may already be there, made before anyone asked for it: keep it, and bring it to life
    if (el && el.$kind === undefined && (v.kind === "drawing" ? el.localName === "svg" : (v.kind === "tag" || v.kind === "field") && (el.nodeType === 3 ? "" : el.localName) === $sel(v.props.sel).tag)) { el.$kind = kind; el.$adopted = true; }
    if (!el || el.$kind !== kind) {
      const made = $make(v);
      if (el) parent.replaceChild(made, el); else parent.appendChild(made);
      el = made;
    }
    $update(el, v);
    if (v.kids) $patch(v.kind === "fold" || v.kind === "section" || v.kind === "menu" ? el.lastChild : el, v.kids);
  });
  while (parent.childNodes.length > list.length) parent.removeChild(parent.childNodes[parent.childNodes.length - 1]);
}
// runs your code after a click or typing, then redraws
async function $do(fn) {
  try { $last = performance.now(); if ($live) await $liveDo(fn); else { await fn(); await $draw(); } flushOut(); } catch (e) { if (e !== $HALT) showProblem(e); }
}
function $make(v) {
  if (v.kind === "tag" || v.kind === "field" || v.kind === "drawing") return Object.assign($siteMake(v), { $kind: $key(v) });
  const el = document.createElement($TAG[v.kind]);
  el.$kind = v.kind;
  const field = (tag, type) => {
    const words = document.createElement("span"), box = document.createElement(tag);
    if (type) box.type = type;
    if (v.kind === "checkbox") el.append(box, words); else el.append(words, box);
    el.$words = words; el.$box = box;
    return box;
  };
  const p = () => el.$p;
  if (v.kind === "table") el.addEventListener("click", e => {
    const b = e.target.closest("th button");
    if (!b) return;
    const at = [...b.closest("tr").children].indexOf(b.parentNode), was = el.$sort;
    el.$sort = was && was[0] === at ? (was[1] ? null : [at, true]) : [at, false];
    $update(el, { kind: "table", props: p() });
    const now = el.querySelectorAll("th button")[at];
    if (now) now.focus();
  });
  if (v.kind === "model") v.props.wire ? $wireMake(el) : $modelMake(el);
  else if (v.kind === "app") $appSetup(v.props);
  else if (v.kind === "tabs") el.addEventListener("click", e => {
    const i = [...el.childNodes].indexOf(e.target.closest("button"));
    if (i >= 0) { scrollTo(0, 0); $do(() => p().set(p().list[i])); }
  });
  else if (v.kind === "chart") {
    el.append(document.createElement("figcaption"), document.createElement("div"));
  } else if (v.kind === "progress") {
    el.append(document.createElement("span"), document.createElement("div"));
    const bar = el.lastChild;
    bar.setAttribute("role", "progressbar"); bar.setAttribute("aria-valuemin", "0");
    bar.append(document.createElement("i"));
  } else if (v.kind === "every") {
    el.hidden = true;
  } else if (v.kind === "button") {
    el.type = "button";
    el.addEventListener("click", async () => { if (el.$busy) return; el.$busy = true; audio(); const slow = setTimeout(() => el.setAttribute("aria-busy", "true"), 250); try { await $do(p().run); } finally { el.$busy = false; clearTimeout(slow); el.removeAttribute("aria-busy"); } });
  } else if (v.kind === "input") {
    const b = field("input", "text");
    b.addEventListener("input", () => {
      const old = p().get();
      if (typeof old === "number") {
        const ok = isnum(b.value);
        b.setAttribute("aria-invalid", ok || b.value.trim() === "" ? "false" : "true");
        if (!ok) return;
        $do(() => p().set(parseFloat(b.value)));
      } else $do(() => p().set(b.value));
    });
    b.addEventListener("blur", () => { b.value = show1(p().get()); b.setAttribute("aria-invalid", "false"); });
  } else if (v.kind === "textbox") { const b = field("textarea"); b.rows = 4; b.addEventListener("input", () => $do(() => p().set(b.value))); }
  else if (v.kind === "date") { const b = field("input", "date"); b.addEventListener("change", () => $do(() => p().set(b.value))); }
  else if (v.kind === "photo") {
    const b = field("input", "file");
    b.accept = "image/*";
    b.addEventListener("change", () => { const f = b.files[0]; if (f) $do(async () => { const small = await x_photo_small(p().line, $takeFile(f), 1200); await p().set(small); }); });
  } else if (v.kind === "popup") $popMake(el);
  else if (v.kind === "fold") el.append(document.createElement("summary"), document.createElement("div"));
  else if (v.kind === "section") el.append(document.createElement("h2"), document.createElement("div"));
  else if (v.kind === "menu") {
    const name = document.createElement("a"), b = Object.assign(document.createElement("button"), { type: "button", className: "ui-open" }), box = document.createElement("div");
    const open = on => { el.toggleAttribute("data-open", on); b.setAttribute("aria-expanded", on); };
    name.href = "/"; name.className = "ui-name"; b.setAttribute("aria-label", "Menu"); open(false);
    b.append(document.createElement("i"), document.createElement("i"));
    b.addEventListener("click", () => open(!el.hasAttribute("data-open")));
    el.addEventListener("keydown", e => { if (e.key === "Escape") open(false); });
    box.addEventListener("click", e => { if (e.target.closest("a")) open(false); });
    el.append(name, b, box);
  }
  else if (v.kind === "video") { el.controls = true; el.preload = "metadata"; el.playsInline = true; }
  else if (v.kind === "slides") {
    const box = document.createElement("div"), b = t => Object.assign(document.createElement("button"), { type: "button", textContent: t });
    const [back, next, dots] = [b("‹"), b("›"), document.createElement("span")];
    back.setAttribute("aria-label", "Picture before"); next.setAttribute("aria-label", "Next picture");
    el.append(box, back, next, dots);
    const at = () => Math.round(box.scrollLeft / (box.clientWidth || 1)), go = k => { const n = box.childNodes.length; box.scrollTo({ left: ((k % n + n) % n) * box.clientWidth, behavior: $still() ? "auto" : "smooth" }); };
    back.onclick = () => go(at() - 1); next.onclick = () => go(at() + 1);
    box.tabIndex = 0;
    box.addEventListener("scroll", () => { dots.textContent = (at() + 1) + " / " + box.childNodes.length; });
  } else if (v.kind === "rate") {
    el.append(document.createElement("legend"));
    for (let k = 1; k <= 5; k++) {
      const b = Object.assign(document.createElement("button"), { type: "button", textContent: "★" });
      b.setAttribute("aria-label", k + (k === 1 ? " star" : " stars"));
      b.onclick = () => $do(() => p().set(k));
      el.append(b);
    }
  }
  else if (v.kind === "checkbox") { const b = field("input", "checkbox"); b.addEventListener("change", () => $do(() => p().set(b.checked))); }
  else if (v.kind === "slider") { const b = field("input", "range"); b.step = "any"; b.addEventListener("input", () => $do(() => p().set(p().whole ? Math.round(parseFloat(b.value)) : parseFloat(b.value)))); }
  else if (v.kind === "choose") { const b = field("select"); b.addEventListener("change", () => $do(() => p().set(p().list[b.selectedIndex]))); }
  return el;
}
// table orders "name price": a row for each thing. A click on a heading sorts by it: smallest first, biggest first, as it was
function $table(p, sort) {
  const x = p.rows, dict = x instanceof Map, pick = p.pick.toLowerCase().split(/[\s,]+/).filter(Boolean);
  let rows = dict ? [...x] : x, heads = p.heads;
  if (!dict && rows.some(r => r instanceof Map)) heads = [...new Set(rows.flatMap(r => [...r.keys()]))].map(h => [h, h]);
  if (heads) {
    if (pick.length) heads = pick.map(w => heads.find(h => h[0].toLowerCase() === w)).filter(Boolean);
    rows = rows.map(r => heads.map(h => r instanceof Map ? r.get(h[0]) : r["f_" + h[1]]));
  } else rows = rows.map(r => Array.isArray(r) ? r : $isRow(r) && r.$t[1] === "o" ? Object.keys(r).filter(k => k !== "$t").map(k => r[k]) : [r]);
  const word = v => v === undefined || v === null ? "" : typeof v === "boolean" ? (v ? "Yes" : "No") : typeof v === "number" ? show1(round_to(v, 2)) : Array.isArray(v) ? v.map(word).join(", ") : show1(v);
  const wide = Math.max(0, ...rows.map(r => r.length), heads ? heads.length : 0), nums = [];
  for (let i = 0; i < wide; i++) nums.push(rows.length > 0 && rows.every(r => r[i] === undefined || typeof r[i] === "number"));
  if (sort && sort[0] < wide) {
    const [i, down] = sort;
    rows = [...rows].sort((a, b) => (nums[i] ? (a[i] ?? 0) - (b[i] ?? 0) : word(a[i]).localeCompare(word(b[i]), undefined, { numeric: true, sensitivity: "base" })) * (down ? -1 : 1));
  }
  const tidy = h => { h = h.replace(/_/g, " "); return h.charAt(0).toUpperCase() + h.slice(1); };
  const top = heads ? "<thead><tr>" + heads.map(([h], i) => "<th scope=\"col\"" + (nums[i] ? " class=\"num\"" : "") + (sort && sort[0] === i ? " aria-sort=\"" + (sort[1] ? "de" : "a") + "scending\"" : "") + "><button type=\"button\">" + $esc(tidy(h)) + "</button></th>").join("") + "</tr></thead>" : "";
  return "<table>" + top + "<tbody>" + rows.map(r => "<tr>" + Array.from({ length: wide }, (_, i) => "<td" + (nums[i] ? " class=\"num\"" : "") + ">" + $esc(word(r[i])) + "</td>").join("") + "</tr>").join("") + "</tbody></table>";
}
// how long until a day: 3 days 4 h 12 min
function $left(day, line) {
  const m = /^(\d{4})-(\d\d?)-(\d\d?)(?:[ T](\d\d?):(\d\d))?/.exec(day.trim());
  if (!m) die(line, "\"" + day + "\" isn't a day I can count down to.", "write the year, the month and the day, like \"2027-01-01\", or with a time: \"2027-01-01 18:00\"");
  const s = Math.max(0, Math.floor((new Date(+m[1], m[2] - 1, +m[3], +(m[4] || 0), +(m[5] || 0)) - Date.now()) / 1000));
  const d = Math.floor(s / 86400), h = Math.floor(s % 86400 / 3600), min = Math.floor(s % 3600 / 60);
  return d ? d + (d === 1 ? " day " : " days ") + h + " h " + min + " min" : h ? h + " h " + min + " min " + s % 60 + " s" : min + " min " + s % 60 + " s";
}
// popup show_cart "Your cart": open while the variable is yes. The cross, Escape or a click beside it closes it
function $popTop() {
  const v = $tags[$tags.length - 1], p = v.props;
  if (!p.get()) return false;
  $ui("text", { line: p.line, text: p.text, look: ["bold"] });
  $ui("button", { line: p.line, text: "✕", run: () => p.set(false) });
  return true;
}
function $popMake(el) {
  const shut = () => { if (!el.hidden) $do(() => el.$p.set(false)); };
  el.tabIndex = -1;
  el.setAttribute("role", "dialog"); el.setAttribute("aria-modal", "true");
  document.addEventListener("pointerdown", e => { if (el.isConnected && !el.hidden && !el.contains(e.target) && !(e.target.closest && e.target.closest("#lak-notice"))) { e.preventDefault(); shut(); } }, true);
  document.addEventListener("keydown", e => {
    if (!el.isConnected || el.hidden) return;
    if (e.key === "Escape") return shut();
    if (e.key !== "Tab") return;
    const all = [...el.querySelectorAll("button,a[href],input,select,textarea")], first = all[0], last = all[all.length - 1], now = document.activeElement;
    if (!first) e.preventDefault();
    else if (e.shiftKey ? now === first || now === el : now === last) { e.preventDefault(); (e.shiftKey ? last : first).focus(); }
  });
}
function $popShow(el, p) {
  const open = p.get();
  if (el.getAttribute("aria-label") !== p.text) el.setAttribute("aria-label", p.text);
  if (el.$open === open) return;
  el.$open = open;
  el.hidden = !open;
  if (open) { el.$from = document.activeElement; setTimeout(() => el.focus(), 0); }
  else if (el.$from && el.$from.isConnected) el.$from.focus();
}
const $BARS = { chart: 1, progress: 1, line_chart: 1 };
// a bar for each number: its name, the bar, then the number itself
function $chart(el, p) {
  const [cap, box] = el.childNodes, n = p.nums.length;
  $set(cap, "textContent", p.text);
  while (box.childNodes.length > n) box.removeChild(box.lastChild);
  while (box.childNodes.length < n) {
    const row = document.createElement("div"), track = document.createElement("span");
    track.append(document.createElement("i"));
    row.append(document.createElement("span"), track, document.createElement("b"));
    box.append(row);
  }
  const lo = Math.min(0, ...p.nums), hi = Math.max(0, ...p.nums), size = hi - lo || 1;
  p.nums.forEach((x, i) => {
    const [name, track, num] = box.childNodes[i].childNodes, bar = track.firstChild;
    $set(name, "textContent", p.names && i < p.names.length ? show1(p.names[i]) : String(i + 1));
    $set(num, "textContent", show1(round_to(x, 2)));
    $set(bar, "className", x < 0 ? "below" : "");
    bar.style.left = ((Math.min(x, 0) - lo) / size * 100).toFixed(2) + "%";
    bar.style.width = (Math.abs(x) / size * 100).toFixed(2) + "%";
  });
}
const $PARTS = ["#1d5fd1", "#e8a317", "#2f9e5b", "#d9483b", "#8a4fd0", "#1f9bb0", "#e76fa2", "#8b6a3e"];
// pie_chart and line_chart, as a drawing. Their numbers are in words too, for people who can't see them
function $graph(kind, p) {
  const name = i => $esc(p.names && i < p.names.length ? show1(p.names[i]) : String(i + 1)), num = x => $esc(show1(round_to(x, 2)));
  const say = $esc(p.text ? p.text + ": " : "") + p.nums.map((x, i) => name(i) + " " + num(x)).join(", "), top = "<figcaption>" + $esc(p.text) + "</figcaption>";
  if (kind === "pie_chart") {
    const nums = p.nums.map(x => Math.max(0, x)), all = nums.reduce((a, b) => a + b, 0) || 1;
    let at = 0;
    const rings = nums.map((x, i) => { const s = "<circle r=\"15.9155\" cx=\"21\" cy=\"21\" fill=\"none\" stroke-width=\"9\" pathLength=\"100\" stroke=\"" + $PARTS[i % 8] + "\" stroke-dasharray=\"" + (x / all * 100).toFixed(2) + " 100\" stroke-dashoffset=\"" + (-at).toFixed(2) + "\"/>"; at += x / all * 100; return s; });
    return top + "<div><svg viewBox=\"0 0 42 42\" role=\"img\" aria-label=\"" + say + "\"><g transform=\"rotate(-90 21 21)\">" + rings.join("") + "</g></svg><ul aria-hidden=\"true\">" + nums.map((x, i) => "<li><i style=\"background:" + $PARTS[i % 8] + "\"></i><span>" + name(i) + "</span><b>" + num(p.nums[i]) + "</b><small>" + Math.round(x / all * 100) + "%</small></li>").join("") + "</ul></div>";
  }
  const n = p.nums.length, lo = Math.min(0, ...p.nums), hi = Math.max(...p.nums, lo + 1e-9), W = 600, H = 200;
  const x = i => n < 2 ? W / 2 : 14 + i * (W - 28) / (n - 1), y = v => 24 + (hi - v) / (hi - lo) * (H - 34), pts = p.nums.map((v, i) => x(i).toFixed(1) + "," + y(v).toFixed(1)).join(" ");
  const step = Math.max(1, Math.ceil(n / 8)), big = p.nums.indexOf(Math.max(...p.nums)), side = i => i === 0 && n > 1 ? "start" : i === n - 1 && n > 1 ? "end" : "middle";
  return top + "<svg viewBox=\"0 0 600 226\" role=\"img\" aria-label=\"" + say + "\"><line x1=\"0\" x2=\"600\" y1=\"" + y(0).toFixed(1) + "\" y2=\"" + y(0).toFixed(1) + "\"/>" + (n ? "<polygon points=\"" + x(0).toFixed(1) + "," + y(0).toFixed(1) + " " + pts + " " + x(n - 1).toFixed(1) + "," + y(0).toFixed(1) + "\"/><polyline points=\"" + pts + "\"/>" : "") + p.nums.map((v, i) => (n <= 40 ? "<circle r=\"4\" cx=\"" + x(i).toFixed(1) + "\" cy=\"" + y(v).toFixed(1) + "\"><title>" + name(i) + ": " + num(v) + "</title></circle>" : "") + (i === big || i === n - 1 && y(v) > y(p.nums[big]) + 18 ? "<text class=\"num\" text-anchor=\"" + side(i) + "\" x=\"" + x(i).toFixed(1) + "\" y=\"" + (y(v) - 9).toFixed(1) + "\">" + num(v) + "</text>" : "") + (i % step === 0 ? "<text text-anchor=\"" + side(i) + "\" x=\"" + x(i).toFixed(1) + "\" y=\"220\">" + name(i) + "</text>" : "")).join("") + "</svg>";
}
// tracker ["Ordered", "Printing", "Delivered"] 2: the steps, with the ones that are done ticked
function $steps(p) {
  return p.steps.map((s, i) => "<li class=\"" + (i + 1 < p.now || i + 1 === p.steps.length && p.now >= i + 1 ? "done" : i + 1 === Math.floor(p.now) ? "now" : "") + "\"" + (i + 1 === Math.floor(p.now) ? " aria-current=\"step\"" : "") + "><i aria-hidden=\"true\">" + (i + 1 < p.now || i + 1 === p.steps.length && p.now >= i + 1 ? "✓" : i + 1) + "</i><span>" + $esc(show1(s)) + "</span></li>").join("");
}
// qr_code "https://..." "Point your camera here": black on white in the dark look too, so cameras can read it
function $qr(p) {
  const n = p.rows.length;
  if (!n) return "<figcaption>" + $esc("That's too long for a QR code: 134 letters fit.") + "</figcaption>";
  let d = "";
  p.rows.forEach((r, y) => { for (const m of r.matchAll(/#+/g)) d += "M" + m.index + " " + y + "h" + m[0].length + "v1h-" + m[0].length + "z"; });
  return "<svg viewBox=\"-4 -4 " + (n + 8) + " " + (n + 8) + "\" role=\"img\" aria-label=\"" + $esc(p.text || "QR code") + "\" shape-rendering=\"crispEdges\"><path fill=\"#fff\" d=\"M-4-4h" + (n + 8) + "v" + (n + 8) + "h-" + (n + 8) + "z\"/><path d=\"" + d + "\"/></svg><figcaption>" + $esc(p.text) + "</figcaption>";
}
// before_after "plain.jpg" "painted.jpg" "words": one picture over the other, with a line to drag
function $beforeAfter(p) {
  return "<img src=\"" + $esc(p.one) + "\" alt=\"" + $esc(p.text) + "\"><img src=\"" + $esc(p.two) + "\" alt=\"\"><i aria-hidden=\"true\"></i><input type=\"range\" min=\"0\" max=\"100\" value=\"50\" aria-label=\"" + $esc(p.text) + "\">";
}
// theme "dark" orange: light, dark or auto, and the colour of the buttons
const $THEMES = {
  midnight: ["dark", "#0b1020", "#151c33", "#eef1ff", "#9aa5cc", "#2a3557", "#7c9cff"],
  charcoal: ["dark", "#0a0a0c", "#141418", "#f5f4f2", "#9d9ba3", "#2a2a31", "#ff7a1a"],
  ocean: ["dark", "#06191f", "#0d272f", "#e8f7f8", "#8fb4ba", "#1d414b", "#3fd0c9"],
  forest: ["dark", "#0f1710", "#19241a", "#eef5ea", "#a0b29b", "#2d3d2d", "#8fd16a"],
  paper: ["light", "#f6f1e7", "#fffdf8", "#2a241c", "#6f6455", "#ddd2bf", "#a8401f"],
  candy: ["light", "#fff3f7", "#ffffff", "#3a1626", "#85566a", "#f3cfdc", "#d6246e"],
  lavender: ["light", "#f5f3fc", "#ffffff", "#221a3d", "#675e85", "#dbd5ee", "#6a45d6"]
};
const $brightOf = h => { const v = parseInt(h.slice(1), 16); return (v >> 16) * 0.299 + (v >> 8 & 255) * 0.587 + (v & 255) * 0.114; };
// what a theme puts on the page: dark or light, and its colours
function $themeOf(p, col) {
  let how = p.how.toLowerCase(), out = {};
  const t = $THEMES[how];
  if (!t && !["dark", "light", "auto"].includes(how)) die(p.line, "I don't know the theme \"" + p.how + "\".", "use dark, light, auto, " + Object.keys($THEMES).join(", ") + ", like: theme \"dark\" orange");
  for (const x of [p.main, p.back]) if (x !== undefined && !/^#[0-9a-f]{6}$/i.test(x)) die(p.line, "\"" + x + "\" isn't a colour I can use here.", "write it as a colour code with 6 letters and numbers, like: theme \"dark\" \"#ff6b00\"");
  if (t) { how = t[0]; ["bg", "card", "ink", "soft", "line", "go"].forEach((n, i) => out["--" + n] = t[i + 1]); }
  if (p.back) {
    const ink = $brightOf(p.back) > 140 ? "#1a1714" : "#f5f3f0", mix = n => "color-mix(in srgb," + ink + " " + n + "%," + p.back + ")";
    how = ink === "#f5f3f0" ? "dark" : "light";
    Object.assign(out, { "--bg": p.back, "--card": how === "dark" ? mix(6) : "color-mix(in srgb,#fff 70%," + p.back + ")", "--ink": ink, "--soft": mix(66), "--line": mix(16) });
  }
  const c = COLS[col];
  if (c) out["--go"] = "#" + c.map(x => x.toString(16).padStart(2, "0")).join("");
  if (p.main) out["--go"] = p.main;
  if (out["--go"]) out["--go-ink"] = $brightOf(out["--go"]) > 125 ? "#17110c" : "#fff";
  return { how, out };
}
function $theme(p, col) {
  const b = document.body, t = $themeOf(p, col);
  if (t.how === "auto") delete b.dataset.theme; else b.dataset.theme = t.how;
  for (const n of ["bg", "card", "ink", "soft", "line", "go", "go-ink"]) { const x = t.out["--" + n]; x ? b.style.setProperty("--" + n, x) : b.style.removeProperty("--" + n); }
}
const $set = (o, k, x) => { if (o[k] !== x) o[k] = x; };
// Cloudflare's robot check. Its answer works once, so setting the variable back to "" asks for a new one
let $robots = null;
function $robot(el, p) {
  const put = t => $do(() => el.$p.set(t));
  if (el.$id !== undefined && el.$id !== null) {
    if (el.$had && p.get() === "") { el.$had = false; turnstile.reset(el.$id); }
    return;
  }
  if (el.$id === null || !p.text) return;
  el.$id = null;
  $robots ||= new Promise((ok, no) => {
    const s = document.createElement("script");
    s.src = "https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit";
    s.onload = ok; s.onerror = no;
    document.head.appendChild(s);
  });
  $robots.then(() => {
    el.$id = turnstile.render(el, { sitekey: p.text, callback: t => { el.$had = true; put(t); }, "expired-callback": () => put("") });
  }, () => { el.textContent = "The robot check couldn't load. Check your internet, then reload the page."; });
}
function $update(el, v) {
  if (v.kind === "tag" || v.kind === "field" || v.kind === "drawing") return $siteUpdate(el, v);
  const p = el.$p = v.props;
  if (v.kind === "every") {
    if (el.$secs === p.secs) return;
    clearInterval(el.$tick);
    el.$secs = p.secs;
    el.$tick = setInterval(async () => {
      if (!el.isConnected) return clearInterval(el.$tick);
      if (el.$busy) return;
      el.$busy = true;
      try { await $do(el.$p.run); } finally { el.$busy = false; }
    }, Math.max(.02, p.secs) * 1000);
    return;
  }
  const look = p.look || [];
  $set(el, "className", ["ui-" + v.kind, ...look.filter(x => $LOOK[x]).map(x => "is-" + x)].join(" "));
  if (!el.$came && look.some(x => $COMES[x])) { el.$came = true; $hold(el); }
  const col = look.find(x => !$LOOK[x]), pill = v.kind === "button" || look.includes("button"), box = v.kids && v.kind !== "popup" && v.kind !== "fold";
  if (col && COLS[col]) el.style.setProperty("--tone", "rgb(" + COLS[col].join(",") + ")"); else if (el.style.getPropertyValue("--tone")) el.style.removeProperty("--tone");
  if (v.kind === "grid") p.across ? el.style.setProperty("--across", Math.max(1, Math.round(p.across))) : el.style.removeProperty("--across");
  if (v.kind === "section" || v.kind === "menu") { $set(el.firstChild, "textContent", p.text); el.firstChild.hidden = !p.text; if (v.kind === "section" && p.text) $set(el, "id", $placeId(p.text)); }
  $set(el.style, "color", col && !pill && !box && v.kind !== "button" && !$BARS[v.kind] && COLS[col] ? "rgb(" + COLS[col].join(",") + ")" : "");
  if (pill && look.includes("outline")) { $set(el.style, "background", ""); $set(el.style, "color", ""); }
  else if (pill) {
    const c = col && COLS[col];
    $set(el.style, "background", c ? "rgb(" + c.join(",") + ")" : "");
    $set(el.style, "color", c ? (c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114 > 140 ? "#111" : "#fff") : "");
  }
  if ($BARS[v.kind]) el.style.setProperty("--bar", col && COLS[col] ? "rgb(" + COLS[col].join(",") + ")" : "var(--go)");
  if (v.kind === "chart") $chart(el, p);
  else if (v.kind === "pie_chart" || v.kind === "line_chart" || v.kind === "tracker" || v.kind === "qr_code") { const html = v.kind === "tracker" ? $steps(p) : v.kind === "qr_code" ? $qr(p) : $graph(v.kind, p); if (el.$html !== html) { el.$html = html; el.innerHTML = html; } }
  if (v.kind === "tracker" && p.text) $set(el, "ariaLabel", p.text);
  if (v.kind === "before_after") {
    const html = $beforeAfter(p);
    if (el.$html !== html) { el.$html = html; el.innerHTML = html; const box = el.lastChild; box.oninput = () => el.style.setProperty("--at", box.value + "%"); }
  }
  else if (v.kind === "table") { const html = $table(p, el.$sort); if (el.$html !== html) { el.$html = html; el.innerHTML = html; } }
  else if (v.kind === "model") p.wire ? $wireShow(el, p) : $modelShow(el, p);
  else if (v.kind === "theme") $theme(p, col);
  else if (v.kind === "popup") $popShow(el, p);
  else if (v.kind === "fold") $set(el.firstChild, "textContent", p.text);
  else if (v.kind === "stars") {
    const n = Math.min(5, Math.max(0, p.now)), html = "<span role=\"img\" aria-label=\"" + numtxt(round_to(n, 1)) + " out of 5 stars\"><i style=\"width:" + (n * 20).toFixed(1) + "%\"></i></span> " + $esc(p.text);
    if (el.$html !== html) { el.$html = html; el.innerHTML = html; }
  } else if (v.kind === "rate") {
    const now = p.get();
    $set(el.firstChild, "textContent", p.text);
    for (let k = 1; k <= 5; k++) { const b = el.childNodes[k]; $set(b, "className", k <= now ? "lit" : ""); b.setAttribute("aria-pressed", k === now); }
  } else if (v.kind === "slides") {
    const box = el.firstChild, sig = p.pics.join("\n") + "\n" + p.text;
    if (el.$sig !== sig) {
      el.$sig = sig;
      box.replaceChildren(...p.pics.map((u, i) => { const m = document.createElement("img"); m.src = u; m.alt = p.text + (p.pics.length > 1 ? " " + (i + 1) : ""); if (i) m.loading = "lazy"; return m; }));
      const many = p.pics.length > 1;
      el.childNodes[1].hidden = el.childNodes[2].hidden = el.childNodes[3].hidden = !many;
      el.childNodes[3].textContent = "1 / " + p.pics.length;
    }
  } else if (v.kind === "video") {
    if (el.getAttribute("src") !== p.url) el.setAttribute("src", p.url);
    if (el.getAttribute("aria-label") !== p.text) el.setAttribute("aria-label", p.text);
  } else if (v.kind === "countdown") {
    clearInterval(el.$tick);
    const show = () => { $set(el, "textContent", (p.text ? p.text + " " : "") + $left(p.to, p.line)); if (!el.isConnected && el.$seen) clearInterval(el.$tick); el.$seen = el.isConnected; };
    show(); el.$tick = setInterval(show, 1000);
  }
  else if (v.kind === "robot_check") $robot(el, p);
  else if (v.kind === "app") { if (document.title !== p.name) document.title = p.name; }
  else if (v.kind === "tabs") {
    const now = p.get();
    while (el.childNodes.length > p.list.length) el.removeChild(el.lastChild);
    p.list.forEach((x, i) => {
      if (!el.childNodes[i]) el.appendChild(Object.assign(document.createElement("button"), { type: "button" }));
      const b = el.childNodes[i];
      $set(b, "textContent", show1(p.names && i < p.names.length ? p.names[i] : x));
      if (x === now) b.setAttribute("aria-current", "page"); else b.removeAttribute("aria-current");
    });
  } else if (v.kind === "progress") {
    const part = p.full > 0 ? Math.min(Math.max(p.now / p.full, 0), 1) : 0, bar = el.lastChild;
    $set(el.firstChild, "textContent", p.text);
    $set(bar.firstChild.style, "width", (part * 100).toFixed(2) + "%");
    bar.setAttribute("aria-valuemax", p.full); bar.setAttribute("aria-valuenow", p.now);
    bar.setAttribute("aria-label", p.text || "progress");
  } else if (v.kind === "text" || v.kind === "title" || v.kind === "button") {
    if (!look.includes("letters") || v.kind === "button") { if (el.$said !== undefined) { el.$said = undefined; el.removeAttribute("aria-label"); el.removeAttribute("role"); } $set(el, "textContent", p.text); }
    else if (el.$said !== p.text) { el.$said = p.text; if (v.kind === "text") el.setAttribute("role", "group"); el.setAttribute("aria-label", p.text); el.innerHTML = $byLetter(p.text); }
  }
  else if (v.kind === "link") {
    $set(el, "textContent", p.text);
    const ok = /^(https?:|mailto:|tel:)/i.test(p.url) || !/^[\s\u0000-\u001f]*[a-z][a-z0-9+.\-\s]*:/i.test(p.url);
    const url = ok ? $placeLink(p.url) : "#";
    if (el.getAttribute("href") !== url) el.setAttribute("href", url);
  } else if (v.kind === "picture") {
    if (el.getAttribute("src") !== p.url) el.setAttribute("src", p.url);
    if (el.getAttribute("alt") !== p.text) el.setAttribute("alt", p.text);
  } else if (el.$box) {
    const b = el.$box, now = p.get();
    $set(el.$words, "textContent", p.text);
    if (v.kind === "photo") return;
    if (v.kind === "textbox" || v.kind === "date") return $set(b, "value", now);
    if (v.kind === "checkbox") $set(b, "checked", now);
    else if (v.kind === "slider") { b.min = p.from; b.max = p.to; if (parseFloat(b.value) !== now) b.value = now; }
    else if (v.kind === "choose") {
      const names = p.list.map(show1);
      if (b.$names !== names.join("\u0001")) {
        b.$names = names.join("\u0001");
        b.replaceChildren(...names.map(n => { const o = document.createElement("option"); o.textContent = n; return o; }));
      }
      b.selectedIndex = p.list.indexOf(now);
    } else {
      if (typeof now === "number") b.inputMode = "decimal";
      const type = look.includes("hidden") ? "password" : "text";
      $set(b, "type", type);
      const same = document.activeElement === b && (typeof now === "number" ? !isnum(b.value) || parseFloat(b.value) === now : b.value === now);
      if (!same) $set(b, "value", show1(now));
    }
  }
}
