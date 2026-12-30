// ---- page: the screen is worked out from your variables, and redrawn when they change ----
let $page = null, $pageEl = null, $vs = null, $drawing = false, $again = false;
const $LOOK = { big: 1, small: 1, bold: 1, center: 1, hidden: 1 };
function $ui(kind, props) {
  if (!$vs) die(props.line, "`" + kind + "` only works inside a page.", "put it between  page  and  end page, or in a function the page uses.");
  const v = { kind, props, kids: null };
  $vs[$vs.length - 1].push(v);
  return v;
}
function $open(kind, props) { const v = $ui(kind, props); v.kids = []; $vs.push(v.kids); $tags.push(v); }
function $close() { $vs.pop(); $tags.pop(); }
const $TAG = { text: "p", title: "h1", button: "button", input: "label", checkbox: "label", slider: "label", choose: "label", textbox: "label", date: "label", photo: "label", popup: "div", fold: "details", stars: "p", rate: "fieldset", slides: "div", countdown: "p", video: "video", picture: "img", link: "a", row: "div", column: "div", card: "div", gap: "div", chart: "figure", progress: "div", grid: "div", table: "div", tabs: "nav", model: "div", theme: "div", app: "div", robot_check: "div" };
async function $makePage(title, fn, about) {
  if (globalThis.$PRE) return $PRE.done(title, about, async () => { const root = []; $vs = [root]; $tags = []; await fn(); $vs = null; return root; });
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
      const root = [];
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
    if (v.kids) $patch(v.kind === "fold" ? el.lastChild : el, v.kids);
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
  } else rows = rows.map(r => Array.isArray(r) ? r : [r]);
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
const $BARS = { chart: 1, progress: 1 };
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
// theme "dark" orange: light, dark or auto, and the colour of the buttons
function $theme(p, col) {
  const b = document.body, how = p.how.toLowerCase();
  if (!["dark", "light", "auto"].includes(how)) die(p.line, "I don't know the theme \"" + p.how + "\".", "use dark, light or auto, like: theme \"dark\" orange");
  if (how === "auto") delete b.dataset.theme; else b.dataset.theme = how;
  const c = COLS[col];
  if (c) { b.style.setProperty("--go", "rgb(" + c.join(",") + ")"); b.style.setProperty("--go-ink", c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114 > 125 ? "#17110c" : "#fff"); }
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
  const look = p.look || [];
  $set(el, "className", ["ui-" + v.kind, ...look.filter(x => $LOOK[x]).map(x => "is-" + x)].join(" "));
  const col = look.find(x => !$LOOK[x]);
  $set(el.style, "color", col && v.kind !== "button" && !$BARS[v.kind] && COLS[col] ? "rgb(" + COLS[col].join(",") + ")" : "");
  if (v.kind === "button") {
    const c = col && COLS[col];
    $set(el.style, "background", c ? "rgb(" + c.join(",") + ")" : "");
    $set(el.style, "color", c ? (c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114 > 140 ? "#111" : "#fff") : "");
  }
  if ($BARS[v.kind]) el.style.setProperty("--bar", col && COLS[col] ? "rgb(" + COLS[col].join(",") + ")" : "var(--go)");
  if (v.kind === "chart") $chart(el, p);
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
  } else if (v.kind === "text" || v.kind === "title" || v.kind === "button") $set(el, "textContent", p.text);
  else if (v.kind === "link") {
    $set(el, "textContent", p.text);
    const ok = /^(https?:|mailto:|tel:)/i.test(p.url) || !/^[\s\u0000-\u001f]*[a-z][a-z0-9+.\-\s]*:/i.test(p.url);
    const url = ok ? p.url : "#";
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
