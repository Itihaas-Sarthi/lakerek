// ---- websites: any HTML tag, in your own design. Used by  tag, set, on, field, head, drawing ----
const $sels = new Map();
const $SVG = new Set(["svg", "path", "g", "circle", "rect", "line", "polyline", "polygon", "ellipse", "defs", "use"]);
// "a.btn.big#go[href=/shop.html][data-x=1]" -> what to make
function $sel(s) {
  let o = $sels.get(s);
  if (o) return o;
  o = { tag: "", id: "", cls: [], at: [] };
  let i = 0;
  const word = () => { const a = i; while (i < s.length && !".#[".includes(s[i])) i++; return s.slice(a, i).trim(); };
  o.tag = word().toLowerCase();
  while (i < s.length) {
    const c = s[i++];
    if (c === ".") { const w = word(); if (w) o.cls.push(w); }
    else if (c === "#") o.id = word();
    else {
      let e = s.indexOf("]", i);
      if (e < 0) e = s.length;
      const t = s.slice(i, e), k = t.indexOf("=");
      o.at.push(k < 0 ? [t.trim(), ""] : [t.slice(0, k).trim(), t.slice(k + 1).replace(/^(["'])(.*)\1$/, "$2")]);
      i = e + 1;
    }
  }
  if (!o.tag && s.trim()) o.tag = "div";
  if (o.id) o.at.unshift(["id", o.id]);
  if ($sels.size > 4000) $sels.clear();
  $sels.set(s, o);
  return o;
}
const $plain = t => String(t).replace(/[\\*[\]\x60]/g, "\\$&");
const $esc = t => t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const $okUrl = u => /^(https?:|mailto:|tel:|upi:|blob:|data:image\/)/i.test(u) || !/^[\s\u0000-\u001f]*[a-z][a-z0-9+.\-\s]*:/i.test(u);
const $away = u => /^https?:/i.test(u);
// **bold**, *slanted*, [words](/address), [words](.a-class), [br]. A \ in front of a sign shows the sign itself
function $rich(s) {
  let i = 0;
  const run = end => {
    let out = "";
    while (i < s.length) {
      if (end && s.startsWith(end, i)) { i += end.length; return out; }
      const c = s[i];
      if (c === "\\" && i + 1 < s.length) { out += $esc(s[i + 1]); i += 2; }
      else if (s.startsWith("**", i) && s.indexOf("**", i + 2) > 0) { i += 2; out += "<strong>" + run("**") + "</strong>"; }
      else if (c === "*" && /\S/.test(s[i + 1] || "") && s.indexOf("*", i + 1) > 0) { i++; out += "<em>" + run("*") + "</em>"; }
      else if (s.startsWith("[br]", i)) { i += 4; out += "<br>"; }
      else if (c === "[" && $linkEnd(s, i)) {
        i++;
        const words = run("](");
        let e = i, d = 1;
        while (e < s.length) { if (s[e] === "\\") e++; else if (s[e] === "(") d++; else if (s[e] === ")" && !--d) break; e++; }
        const to = s.slice(i, e).replace(/\\(.)/g, "$1");
        i = e + 1;
        if (/^[.#][\w.#-]*$/.test(to) && to[0] === ".") out += "<span class=\"" + $esc(to.slice(1).replace(/\./g, " ")) + "\">" + words + "</span>";
        else out += "<a href=\"" + $esc($okUrl(to) ? to : "#") + "\"" + ($away(to) ? " target=\"_blank\" rel=\"noopener\"" : "") + ">" + words + "</a>";
      } else { out += $esc(c); i++; }
    }
    return out;
  };
  return run("");
}
// is this [ the start of [words](somewhere)?
function $linkEnd(s, i) {
  let d = 0;
  for (let k = i; k < s.length; k++) {
    if (s[k] === "\\") k++;
    else if (s[k] === "[") d++;
    else if (s[k] === "]" && !--d) return s[k + 1] === "(" && s.indexOf(")", k) > 0;
  }
  return false;
}
let $tags = []; // the tags that are open right now
function $attr(name, x, line) {
  const v = $tags[$tags.length - 1];
  if (!v) die(line, "`set` only works inside a tag.", "put it between  tag  and  end tag.");
  (v.more ||= []).push([name, x]);
}
function $on(what, run, line) {
  const v = $tags[$tags.length - 1];
  if (!v) die(line, "`on` only works inside a tag.", "put it between  tag  and  end tag.");
  (v.on ||= {})[what] = run;
}
const $key = v => v.kind === "tag" ? "tag " + $sel(v.props.sel).tag : v.kind === "field" ? "field " + v.props.sel.split(/[.#[]/)[0] + ($sel(v.props.sel).at.find(a => a[0] === "type") || [])[1] : v.kind === "drawing" ? "drawing " + v.props.text : v.kind;
// every attribute a tag has now, with the ones from `set`
function $attrs(v) {
  const o = $sel(v.props.sel), out = {}, cls = [...o.cls];
  for (const [k, x] of [...o.at, ...(v.more || [])]) {
    if (k === "class") { if (x) cls.push(x); continue; }
    if (typeof x === "boolean") { if (k.startsWith("aria-")) out[k] = String(x); else if (x) out[k] = ""; else delete out[k]; continue; }
    out[k] = (k === "href" || k === "src" || k === "action") && !$okUrl(String(x)) ? "#" : String(x);
  }
  if (cls.length) out.class = cls.join(" ");
  if (v.kind === "field" && v.props.text) out.placeholder = v.props.text;
  if (v.kind === "tag" && o.tag === "a" && $away(out.href || "") && !out.target) { out.target = "_blank"; out.rel = "noopener"; }
  return out;
}
const $drawn = n => (globalThis.$ART || {})[n] || "";
function $siteMake(v) {
  if (v.kind === "drawing") {
    const t = document.createElement("template");
    t.innerHTML = $drawn(v.props.text);
    return t.content.firstElementChild || document.createElement("span");
  }
  const o = $sel(v.props.sel);
  if (!o.tag) return document.createTextNode("");
  return $SVG.has(o.tag) ? document.createElementNS("http://www.w3.org/2000/svg", o.tag) : document.createElement(o.tag);
}
const $seen = globalThis.IntersectionObserver ? new IntersectionObserver(list => {
  const came = [];
  for (const e of list) if (e.isIntersecting || e.boundingClientRect.top < 0) { $seen.unobserve(e.target); $gain(e.target, e.target.$seenAs, true); $gain(e.target, "waiting", false); came.push(e.target); }
  $arrive(came);
}, { rootMargin: "0px 0px -8% 0px" }) : null;
// something further down the page waits (class "waiting") until you get to it. What's on the screen already has been seen
const $fresh = [];
function $below(el) {
  if (!$fresh.length) requestAnimationFrame(() => {
    const list = $fresh.splice(0), far = list.map(e => e.isConnected && e.getBoundingClientRect().top > innerHeight);
    list.forEach((e, i) => { if (far[i]) { if (e.$letters) $spell(e); $gain(e, "waiting", true); $pickWay(e); $seen.observe(e); } else $gain(e, e.$seenAs, true); });
  });
  $fresh.push(el);
}
// [counts]: a number counts up to where it is the first time you see it
const $tallies = globalThis.IntersectionObserver ? new IntersectionObserver(list => {
  for (const e of list) if (e.isIntersecting) {
    const el = e.target, all = el.textContent, m = /\d+/.exec(all), from = performance.now();
    $tallies.unobserve(el);
    if (!m || el.childNodes.length !== 1) continue;
    const words = el.firstChild;
    const step = now => {
      const t = Math.min(1, Math.max(0, now - from) / 1500);
      words.data = t < 1 ? all.slice(0, m.index) + Math.round((1 - (1 - t) ** 3) * m[0]) + all.slice(m.index + m[0].length) : all;
      if (t < 1) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  }
}, { threshold: 0.5 }) : null;
// [letters]: a heading comes in letter by letter
function $spell(el) {
  let n = 0;
  const walk = node => {
    if (node.nodeType !== 3) return node.localName !== "svg" && [...node.childNodes].forEach(walk);
    if (!node.data.trim()) return;
    const f = document.createDocumentFragment();
    for (const bit of node.data.split(/(\s+)/)) {
      if (!bit.trim()) { f.append(bit); continue; }
      const w = document.createElement("span");
      w.className = "lak-word";
      for (const c of bit) { const s = document.createElement("span"); s.className = "lak-letter"; s.textContent = c; s.style.setProperty("--n", n++); w.append(s); }
      f.append(w);
    }
    node.replaceWith(f);
  };
  if (el.textContent.length > 320) return;
  el.setAttribute("aria-label", el.textContent.trim().replace(/\s+/g, " "));
  walk(el);
}
// classes the page gives a tag by itself (seen, scrolled) stay when the tag is redrawn
function $gain(el, name, on) {
  if (!name || !!(el.$own && el.$own.has(name)) === on) return;
  (el.$own ||= new Set())[on ? "add" : "delete"](name);
  el.classList.toggle(name, on);
}
const $scrollers = new Set();
let $scrolling = false, $wasY = 0;
function $scrolled() {
  $scrolling = false;
  const y = scrollY, tall = innerHeight || 1;
  for (const el of $scrollers) {
    if (!el.isConnected) { $scrollers.delete(el); continue; }
    for (const [name, far] of el.$far) if (far === "down") { if (Math.abs(y - $wasY) > 4) $gain(el, name, y > $wasY && y > 200); } else $gain(el, name, y > (far.endsWith("%") ? tall * parseFloat(far) / 100 : parseFloat(far)));
  }
  $wasY = y;
}
if (globalThis.$SITE) addEventListener("scroll", () => { if (!$scrolling) { $scrolling = true; requestAnimationFrame($scrolled); } }, { passive: true });
const $KEYS = { enter: "Enter", escape: "Escape" };
function $listen(el, what) {
  if (what === "outside" || what === "escape") {
    // while the tag is on the page: a click somewhere else, or the Escape key
    const f = e => {
      if (!el.isConnected) return document.removeEventListener(what === "outside" ? "click" : "keydown", f);
      const run = el.$on && el.$on[what];
      if (run && (what === "escape" ? e.key === "Escape" : !el.contains(e.target))) $do(run);
    };
    return setTimeout(() => document.addEventListener(what === "outside" ? "click" : "keydown", f), 0);
  }
  if (what.startsWith("saved_elsewhere")) return $elsewhere(el, what);
  const name = what === "enter" ? "keydown" : what === "seen" ? "lak-seen" : what;
  el.addEventListener(name, async e => {
    const run = el.$on && el.$on[what];
    if (!run) return;
    if (what === "enter") { if (e.key !== "Enter" || e.isComposing) return; e.preventDefault(); }
    if (what === "submit" || what === "drop" || what === "dragover") e.preventDefault();
    // typed() is what's in the box this happened in
    if (e.target && e.target.value !== undefined && what !== "click") { $typing = e.target.type === "checkbox" ? String(e.target.checked) : e.target.value; if (what === "change") $changed = e.target; }
    // a normal click on a link only does what the link's code says. Ctrl + click still opens a new tab
    if (what === "click" && el.localName === "a") { if (e.ctrlKey || e.metaKey || e.shiftKey) return; if (/^#?$/.test(el.getAttribute("href") || "")) e.preventDefault(); }
    if (what === "drop" && e.dataTransfer && e.dataTransfer.files.length) { const box = el.querySelector("input[type=file]"); if (box && box.$take) box.$take(e.dataTransfer.files); }
    if (what === "click" || what === "submit") {
      if (el.$busy) return;
      el.$busy = true;
      try { await $do(run); } finally { el.$busy = false; }
    } else await $do(run);
  });
  if (what === "dragover" || what === "drop") el.addEventListener("dragover", e => e.preventDefault());
}
function $siteUpdate(el, v) {
  if (v.kind === "drawing") return;
  if (el.nodeType === 3) return $set(el, "data", v.props.rich !== undefined ? v.props.rich : v.props.text || "");
  const now = $attrs(v), was = el.$attrs || {};
  for (const k in was) if (!(k in now)) el.removeAttribute(k);
  for (const k in now) {
    if (k === "class") continue;
    if (was[k] !== now[k] && (!el.$adopted || el.getAttribute(k) !== now[k])) el.setAttribute(k, now[k]);
  }
  const cls = [now.class || "", ...(el.$own || [])].join(" ").trim();
  if (el.$cls !== cls) { el.$cls = cls; if (cls) el.setAttribute("class", cls); else el.removeAttribute("class"); }
  el.$attrs = now;
  el.$adopted = false;
  // a box shows what the program says, unless somebody is typing in it
  if (now.value !== undefined && ["input", "textarea", "select"].includes(el.localName) && now.type !== "radio" && now.type !== "checkbox") queueMicrotask(() => {
    if (el.$attrs === now && el.value !== now.value && (document.activeElement !== el || $changed === el || el.localName === "select")) el.value = now.value;
    if ($changed === el) $changed = null;
  });
  if (!el.$met && $reveals.size) {
    el.$met = 1;
    for (const [q, how] of $reveals) if (!now.seen && el.matches(q)) { now.seen = "seen"; if (how === "letters") now.letters = ""; break; }
  }
  if ("letters" in now && !now.seen) now.seen = "seen";
  if ("letters" in now) el.$letters = true;
  if (now.seen && !el.$seenAs) { el.$seenAs = now.seen; const low = $seen && !$still() && el.isConnected !== false; if (low) $below(el); else if (!globalThis.$PRE) $gain(el, now.seen, true); }
  if ("counts" in now && !el.$tally && $tallies && !$still()) { el.$tally = 1; $tallies.observe(el); }
  if (now.scrolled && !el.$far) { el.$far = now.scrolled.split(",").map(x => x.trim().split(/\s+/)); $scrollers.add(el); $scrolled(); }
  const on = { ...(v.on || {}) };
  // a button does it when it's clicked, a box when somebody changed what's in it
  if (v.props.run) on[["input", "textarea", "select"].includes(el.localName) && !["button", "submit", "reset", "image"].includes(el.type) ? "change" : "click"] = v.props.run;
  for (const k in on) if (!(el.$heard ||= {})[k]) { el.$heard[k] = 1; $listen(el, k); }
  el.$on = on;
  if (el.localName === "dialog") {
    const open = "modal" in now;
    if (open && !el.open) { el.removeAttribute("open"); el.showModal(); }
    if (!open && el.open) el.close();
  }
  if (v.kind === "field") return $fieldUpdate(el, v.props);
  if (v.kids) return;
  if (v.props.rich !== undefined) {
    const html = $rich(v.props.rich);
    if (el.$html !== html) { el.$html = html; if (el.innerHTML !== html) el.innerHTML = html; }
  } else if (v.props.text !== undefined) { el.$html = undefined; $set(el, "textContent", v.props.text); }
}
// chosen files are known to the program by a short name, like  file:1:cat.jpg
const $files = new Map();
function $file(t, line) {
  const f = $files.get(t);
  if (!f) die(line, t ? "That file isn't here any more." : "Nobody has chosen a file yet.", "check it isn't empty first, like: if photo != \"\"");
  return f;
}
function $takeFile(f) { const t = "file:" + ($files.size + 1) + ":" + f.name; $files.set(t, f); return t; }
function $fieldMake(el) {
  const p = () => el.$p, type = el.type;
  if (type === "file") {
    // with [multiple], every file goes on its own line
    const take = l => { if (l[0]) $do(() => p().set(el.multiple ? l.map($takeFile).join("\n") : $takeFile(l[0]))); };
    el.addEventListener("change", () => { const l = [...el.files]; el.value = ""; take(l); });
    el.$take = take;
  } else if (type === "checkbox") el.addEventListener("change", () => $do(() => p().set(el.checked)));
  else if (type === "radio") el.addEventListener("change", () => $do(() => p().set(el.value)));
  else if (el.localName === "select") el.addEventListener("change", () => $do(() => p().set(p().list ? p().list[el.selectedIndex] : el.value)));
  else {
    el.addEventListener("input", () => {
      if (typeof p().get() !== "number") return $do(() => p().set(el.value));
      const ok = isnum(el.value);
      if (ok) $do(() => p().set(parseFloat(el.value)));
    });
    el.addEventListener("blur", () => { if (typeof p().get() === "number") el.value = show1(p().get()); });
  }
}
function $fieldUpdate(el, p) {
  el.$p = p;
  if (!el.$wired) { el.$wired = 1; $fieldMake(el); }
  const now = p.get();
  if (el.type === "file") return;
  if (el.type === "checkbox") return $set(el, "checked", now);
  if (el.type === "radio") return $set(el, "checked", show1(now) === el.value);
  if (p.list) {
    const names = (p.names || p.list).map(show1);
    if (el.$names !== names.join("\u0001")) {
      el.$names = names.join("\u0001");
      el.replaceChildren(...names.map((n, i) => { const o = document.createElement("option"); o.textContent = n; if (p.names) o.value = p.list[i]; return o; }));
    }
    $set(el, "selectedIndex", p.list.indexOf(now));
    return;
  }
  const same = document.activeElement === el && (typeof now === "number" ? !isnum(el.value) || parseFloat(el.value) === now : el.value === now);
  if (!same) $set(el, "value", show1(now));
}
// something for the top of the page: search engines, link previews
function $head(html) {
  if (globalThis.$PRE) return $PRE.head.push(html);
  const t = document.createElement("template");
  t.innerHTML = html;
  for (const n of [...t.content.children]) {
    const k = ["name", "property", "rel", "type"].find(a => n.hasAttribute(a)), q = n.localName + (k ? "[" + k + "=\"" + n.getAttribute(k) + "\"]" : "");
    const old = document.head.querySelector(q);
    if (old && old.outerHTML === n.outerHTML) continue;
    if (old && n.localName !== "script") old.replaceWith(n);
    else if (old) old.textContent = n.textContent;
    else document.head.append(n);
  }
}
// the same for the easy blocks: row, card, link, picture...
function $easyHtml(v, at) {
  const p = v.props, tag = $TAG[v.kind], cls = ["ui-" + v.kind, ...(p.look || []).filter(x => $LOOK[x]).map(x => "is-" + x)].join(" ");
  if (["theme", "app"].includes(v.kind)) return "";
  if (v.kind === "every") return "<span hidden></span>";
  if (v.kind === "fold") return "<details class=\"ui-fold\"><summary>" + $esc(p.text) + "</summary><div>" + $html(v.kids || []) + "</div></details>";
  if (v.kind === "video") return "<video class=\"ui-video\" controls src=\"" + $esc(p.url) + "\"></video>";
  if (v.kind === "slides") return "<div class=\"ui-slides\"><div>" + p.pics.map(u => "<img src=\"" + $esc(u) + "\" alt=\"" + $esc(p.text) + "\">").join("") + "</div></div>";
  if (v.kind === "popup") return "<div class=\"ui-popup\" hidden></div>";
  if (v.kind === "picture") return "<img" + at({ class: cls, src: p.url, alt: p.text }) + ">";
  const o = { class: cls }, col = (p.look || []).find(x => !$LOOK[x]);
  if (col && COLS[col]) o.style = "--tone:rgb(" + COLS[col].join(",") + ")" + (v.kind === "button" || (p.look || []).includes("button") ? ";background:var(--tone)" : v.kids ? "" : ";color:var(--tone)");
  if (v.kind === "grid" && p.across) o.style = "--across:" + Math.max(1, Math.round(p.across));
  if (v.kind === "section" && p.text) o.id = $placeId(p.text);
  if (v.kind === "section") return "<section" + at(o) + "><h2" + (p.text ? "" : " hidden") + ">" + $esc(p.text) + "</h2><div>" + $html(v.kids || []) + "</div></section>";
  if (v.kind === "menu") return "<nav" + at(o) + "><a class=\"ui-name\" href=\"/\"" + (p.text ? "" : " hidden") + ">" + $esc(p.text) + "</a><button type=\"button\" class=\"ui-open\" aria-label=\"Menu\"><i></i><i></i></button><div>" + $html(v.kids || []) + "</div></nav>";
  if ((v.kind === "title" || v.kind === "text") && (p.look || []).includes("letters")) { o["aria-label"] = p.text; if (v.kind === "text") o.role = "group"; return "<" + tag + at(o) + ">" + $byLetter(p.text) + "</" + tag + ">"; }
  let inner = v.kids ? $html(v.kids) : "";
  if (v.kind === "link") o.href = $okUrl(p.url) ? $placeLink(p.url) : "#";
  if (["text", "title", "button", "link", "stars", "countdown"].includes(v.kind)) inner = $esc(p.text);
  else if (v.kind === "tabs") inner = p.list.map((x, i) => "<button type=\"button\">" + $esc(show1(p.names && i < p.names.length ? p.names[i] : x)) + "</button>").join("");
  else if (["input", "checkbox", "slider", "choose", "textbox", "date", "photo", "progress"].includes(v.kind)) inner = "<span>" + $esc(p.text) + "</span>";
  else if (v.kind === "table") inner = $table(p);
  else if (v.kind === "tracker") inner = $steps(p);
  else if (v.kind === "qr_code") inner = $qr(p);
  else if (v.kind === "before_after") inner = $beforeAfter(p);
  else if (v.kind === "pie_chart" || v.kind === "line_chart") inner = $graph(v.kind, p);
  else if (v.kind === "chart") inner = "<figcaption>" + $esc(p.text) + "</figcaption>";
  return "<" + tag + at(o) + ">" + inner + "</" + tag + ">";
}
// the page as HTML, for the file search engines and slow phones read first
function $html(list) {
  const VOID = /^(area|base|br|col|embed|hr|img|input|link|meta|source|track|wbr)$/;
  const at = o => Object.entries(o).map(([k, x]) => " " + k + (x === "" ? "" : "=\"" + $esc(x) + "\"")).join("");
  return list.map(v => {
    const p = v.props;
    if (v.kind === "drawing") return $drawn(p.text);
    if (v.kind === "field") {
      const o = $sel(p.sel), a = $attrs(v), now = p.get();
      if (o.tag === "textarea") return "<textarea" + at(a) + ">" + $esc(show1(now)) + "</textarea>";
      if (o.tag === "select") return "<select" + at(a) + ">" + (p.list || []).map((x, i) => "<option" + (p.names ? " value=\"" + $esc(x) + "\"" : "") + (x === now ? " selected" : "") + ">" + $esc(show1((p.names || p.list)[i])) + "</option>").join("") + "</select>";
      if (a.type === "checkbox" ? now : a.type === "radio" && show1(now) === a.value) a.checked = "";
      if (!["checkbox", "radio", "file"].includes(a.type) && show1(now) !== "") a.value = show1(now);
      return "<input" + at(a) + ">";
    }
    if (v.kind !== "tag") return $easyHtml(v, at);
    const o = $sel(p.sel), inner = v.kids ? $html(v.kids) : p.rich !== undefined ? $rich(p.rich) : $esc(p.text || "");
    return !o.tag ? inner : VOID.test(o.tag) ? "<" + o.tag + at($attrs(v)) + ">" : "<" + o.tag + at($attrs(v)) + ">" + inner + "</" + o.tag + ">";
  }).join("");
}

// ---- small jobs a website needs ----
const x_rich = (line, t) => t;
// where the server is, when these pages live somewhere else:  lakerek files server.lak folder --server https://...
function x_server_address() { return globalThis.$PRE ? "" : globalThis.$SERVER || ""; }
function x_address_part(line, name) { return name === "#" ? decodeURIComponent(location.hash.slice(1)) : new URLSearchParams(location.search).get(name) || ""; }
function x_go_to(line, url) {
  if (!$okUrl(url)) die(line, "I can't go to " + url + ".", "use an address like /cart.html or https://example.com");
  if (url.startsWith("?") || url.startsWith("#")) history.replaceState(null, "", url === "?" ? location.pathname : url); else location.href = url;
}
const $after = f => setTimeout(f, 30);
function x_scroll_to(line, q) { $after(() => { const el = q === "" || q === "#" ? document.body : document.querySelector(q); if (el) el.scrollIntoView({ behavior: $still() ? "auto" : "smooth", block: "start" }); }); }
function x_scroll_down(line, q) { $after(() => { const el = document.querySelector(q); if (el) el.scrollTop = el.scrollHeight; }); }
// reveal("h2, .card", "rise"): these come in softly when you get to them. "letters" does it letter by letter
const $reveals = new Map();
function x_reveal(line, q, how) { $reveals.set(q, how); }
function x_focus_on(line, q) { $after(() => { const el = document.querySelector(q); if (el) el.focus(); }); }
// confetti(): little papers rain over the page for a moment. Nothing moves for people who asked for less movement
function x_confetti(line) {
  if (globalThis.$PRE || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const c = document.createElement("canvas"), g = c.getContext && c.getContext("2d");
  if (!g) return;
  c.style.cssText = "position:fixed;inset:0;width:100%;height:100%;pointer-events:none;z-index:99"; c.setAttribute("aria-hidden", "true");
  const W = c.width = innerWidth, H = c.height = innerHeight, cols = ["#e8a317", "#1d5fd1", "#d9483b", "#2f9e5b", "#8a4fd0", "#e76fa2"];
  const bits = Array.from({ length: 140 }, (_, i) => ({ x: W * (.5 + (Math.random() - .5) * .3), y: H * .35, a: (Math.random() - .5) * 14, b: -6 - Math.random() * 11, t: Math.random() * 6, s: 5 + Math.random() * 6, c: cols[i % cols.length] }));
  document.body.append(c);
  let n = 0;
  const go = () => {
    g.clearRect(0, 0, W, H);
    for (const b of bits) { b.x += b.a; b.y += b.b; b.b += .32; b.a *= .985; b.t += .16; g.save(); g.translate(b.x, b.y); g.rotate(b.t); g.scale(1, Math.cos(b.t * 1.7)); g.fillStyle = b.c; g.fillRect(-b.s / 2, -b.s / 3, b.s, b.s * .66); g.restore(); }
    if (++n < 170) requestAnimationFrame(go); else c.remove();
  };
  requestAnimationFrame(go);
}
// share_it "Look at this mug!": the phone's own share sheet, with this page's address. Elsewhere it copies them
function x_share_it(line, words) {
  if (globalThis.$PRE) return;
  const url = location.href.split("#")[0];
  if (navigator.share) navigator.share({ title: document.title, text: words, url }).catch(() => { });
  else { x_copy_text(line, words + " " + url); x_notice(line, "Copied. Paste it anywhere to share it."); }
}
function x_confirm(line, words) { return globalThis.$PRE ? false : window.confirm(words); }
function x_print_page() { if (!globalThis.$PRE) window.print(); }
// notice "Added to your cart": a short message at the bottom that goes away by itself
let $noticeEl = null, $noticeOff = 0;
function x_notice(line, words, col = "") {
  if (globalThis.$PRE || typeof document === "undefined") return;
  const c = COLS[col.trim().toLowerCase()];
  if (col && !c) die(line, "I don't know the colour \"" + col + "\".", "like: notice(\"Sold out\", \"red\")");
  if (!$noticeEl) {
    const st = document.createElement("style");
    st.textContent = "#lak-notice{position:fixed;left:50%;bottom:calc(20px + env(safe-area-inset-bottom));transform:translateX(-50%);max-width:min(480px,calc(100vw - 32px));box-sizing:border-box;padding:12px 20px;border-radius:12px;background:#222;color:#fff;font:600 16px/1.4 system-ui,sans-serif;box-shadow:0 6px 24px #0005;z-index:9999;opacity:0;visibility:hidden;transition:opacity .2s,visibility .2s;overflow-wrap:anywhere}#lak-notice.on{opacity:1;visibility:visible}@media(prefers-reduced-motion:reduce){#lak-notice{transition:none}}";
    $noticeEl = document.createElement("div");
    $noticeEl.id = "lak-notice";
    $noticeEl.setAttribute("role", "status");
    document.head.append(st);
    document.body.append($noticeEl);
    $noticeEl.addEventListener("click", () => $noticeEl.classList.remove("on"));
  }
  $noticeEl.style.background = c ? "rgb(" + c.join(",") + ")" : "";
  $noticeEl.style.color = c && c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114 > 140 ? "#111" : "#fff";
  $noticeEl.textContent = words;
  $noticeEl.classList.add("on");
  clearTimeout($noticeOff);
  $noticeOff = setTimeout(() => $noticeEl.classList.remove("on"), Math.min(9000, 2500 + words.length * 60));
}
function x_copy_text(line, t) {
  const old = () => { const a = document.createElement("textarea"); a.value = t; a.style.position = "fixed"; a.style.opacity = 0; document.body.append(a); a.select(); document.execCommand("copy"); a.remove(); };
  if (navigator.clipboard) navigator.clipboard.writeText(t).catch(old); else old();
}
// counts something for Google Analytics, if the page uses it and the visitor said yes
function x_track(line, name, info = "{}") { if (typeof gtag === "function") { try { gtag("event", name, JSON.parse(info)); } catch (e) { } } }
// Google Analytics, but only for visitors who said yes. It never runs on your own computer
let $counting = "";
function x_analytics(line, id, yes) {
  if (globalThis.$PRE || /^(localhost|127\.|\[::1\]|ready$)/.test(location.hostname)) return;
  window.dataLayer ||= [];
  window.gtag ||= function () { dataLayer.push(arguments); };
  if (yes && !$counting) {
    $counting = id;
    const all = x => ({ analytics_storage: x, ad_storage: "denied", ad_user_data: "denied", ad_personalization: "denied" });
    gtag("consent", "default", all("granted")); gtag("js", new Date());
    const c = { page_location: location.origin + location.pathname + location.search.replace(/([?&])(code|token|access_token|refresh_token)=[^&]*/g, "$1") };
    try { if (localStorage.getItem("cc_internal_v1") === "1" && localStorage.getItem("lakerek::lakerek dont count me") !== "no" || localStorage.getItem("lakerek::lakerek dont count me") === "yes") c.traffic_type = "internal"; } catch (e) { }
    gtag("config", id, c);
    document.head.append(Object.assign(document.createElement("script"), { async: true, src: "https://www.googletagmanager.com/gtag/js?id=" + id }));
  }
  if (!yes) for (const c of document.cookie.split(";")) if (/^\s*_ga/.test(c)) {
    const h = location.hostname.split("."), n = c.split("=")[0].trim();
    for (const d of ["", ...h.map((_, i) => "; domain=." + h.slice(i).join("."))]) document.cookie = n + "=; expires=Thu, 01 Jan 1970 00:00:00 GMT; path=/" + d;
  }
}
function x_to_base64(line, t) { let s = ""; for (const b of new TextEncoder().encode(t)) s += String.fromCharCode(b); return btoa(s); }
// gives "" when it isn't base64
function x_from_base64(line, t) { try { return new TextDecoder("utf-8", { fatal: true }).decode(Uint8Array.from(atob(t), c => c.charCodeAt(0))); } catch (e) { return ""; } }
let $changed = null;
// a website you can put on your phone or desktop like an app: "button" when the browser can do it, "share" on an iPhone, or ""
let $offer = null, $offers = false;
if (globalThis.$SITE && !globalThis.$PRE && globalThis.addEventListener) {
  addEventListener("beforeinstallprompt", e => { if ($offers) { e.preventDefault(); $offer = e; $do(() => { }); } });
  addEventListener("appinstalled", () => { $offer = null; $do(() => { }); });
  if ($SITE === 2 && navigator.serviceWorker && isSecureContext) addEventListener("load", () => navigator.serviceWorker.register("/sw.js").then(r => r.update()).catch(() => { }));   // update: a website that was here before lets go at once
}
function x_can_install(line) {
  $offers = true;
  if (globalThis.$PRE || matchMedia("(display-mode: standalone)").matches || navigator.standalone) return "";
  if ($offer) return "button";
  const a = navigator.userAgent, i = /iPad|iPhone|iPod/.test(a) || (/Macintosh/.test(a) && navigator.maxTouchPoints > 1);
  return i && /Safari/.test(a) && !/CriOS|FxiOS|EdgiOS|OPiOS/.test(a) ? "share" : "";
}
function x_install_it(line) { if ($offer) { $offer.prompt(); $offer = null; } }
const x_online = () => globalThis.$PRE || navigator.onLine;
if (globalThis.$SITE && !globalThis.$PRE) for (const k of ["online", "offline"]) addEventListener(k, () => $do(() => {}));
// what the website that was here before Lakerek kept in this browser, like a half-full cart
function x_from_old_site(line, k) { try { return localStorage.getItem(k) || ""; } catch (e) { return ""; } }
// standing a 3D model in your own room: iPhones open a .usdz file, Android phones a .glb file
const $iar = () => { const a = document.createElement("a"); return !!(a.relList && a.relList.supports && a.relList.supports("ar")); };
const $aar = () => /android/i.test(navigator.userAgent) && !/firefox|oculus/i.test(navigator.userAgent);
const x_can_place = () => !globalThis.$PRE && ($iar() || $aar());
function x_place_it(line, glb, usdz, called) {
  const a = document.createElement("a"), full = u => new URL(u, location.href).href;
  if ($iar()) { a.rel = "ar"; a.append(document.createElement("img")); a.href = full(usdz) + "#allowsContentScaling=0"; }
  else a.href = "intent://arvr.googleapis.com/scene-viewer/1.2?" + new URLSearchParams({ file: full(glb), mode: "ar_preferred", resizable: "false", title: called }) +
    "#Intent;scheme=https;package=com.google.android.googlequicksearchbox;action=android.intent.action.VIEW;S.browser_fallback_url=" + encodeURIComponent(location.href) + ";end;";
  a.click();
}
// a QR code, as the address of a picture:  tag "img[src={qr(link)}][alt=QR code]"
function x_qr(line, text) {
  const data = [...new TextEncoder().encode(text)];
  const EC = [10,16,26,18,24,16,18,22,22,26,30,22,22,24,24,28,28,26,26,26], PARTS = [1,1,1,2,2,4,4,4,5,5,5,8,9,9,10,10,11,13,14,16];
  const room = v => { let r = (16 * v + 128) * v + 64; if (v > 1) { const n = (v / 7 | 0) + 2; r -= (25 * n - 10) * n - 55; if (v > 6) r -= 36; } return r >> 3; };
  let v = 1;
  while (v < 21 && (room(v) - EC[v - 1] * PARTS[v - 1]) * 8 < 4 + (v < 10 ? 8 : 16) + data.length * 8) v++;
  if (v > 20) die(line, "That's too long for a QR code.", "keep it under 600 letters.");
  const ec = EC[v - 1], parts = PARTS[v - 1], all = room(v), hold = all - ec * parts, size = v * 4 + 17;
  // the words as bits, filled up to the size of this code
  const bits = [], put = (n, len) => { for (let i = len - 1; i >= 0; i--) bits.push(n >> i & 1); };
  put(4, 4); put(data.length, v < 10 ? 8 : 16); data.forEach(b => put(b, 8));
  put(0, Math.min(4, hold * 8 - bits.length)); while (bits.length % 8) bits.push(0);
  for (let p = 236; bits.length < hold * 8; p ^= 253) put(p, 8);
  const bytes = []; for (let i = 0; i < bits.length; i += 8) bytes.push(parseInt(bits.slice(i, i + 8).join(""), 2));
  // spare numbers, so a scratched code still reads
  const mul = (a, b) => { let z = 0; for (let i = 7; i >= 0; i--) { z = z << 1 ^ (z >> 7) * 285; z ^= (b >> i & 1) * a; } return z; };
  const div = Array(ec).fill(0); div[ec - 1] = 1;
  for (let i = 0, r = 1; i < ec; i++, r = mul(r, 2)) for (let j = 0; j < ec; j++) { div[j] = mul(div[j], r); if (j + 1 < ec) div[j] ^= div[j + 1]; }
  const small = parts - all % parts, short = all / parts | 0, blocks = [];
  for (let i = 0, k = 0; i < parts; i++) {
    const d = bytes.slice(k, k += short - ec + (i < small ? 0 : 1)), left = Array(ec).fill(0);
    for (const b of d) { const f = b ^ left.shift(); left.push(0); div.forEach((c, j) => left[j] ^= mul(c, f)); }
    blocks.push([d, left]);
  }
  const out = [];
  for (let i = 0; i <= short - ec; i++) for (const b of blocks) if (i < b[0].length) out.push(b[0][i]);
  for (let i = 0; i < ec; i++) for (const b of blocks) out.push(b[1][i]);
  // the drawing: corners, timing lines, small squares, then the words in a zigzag
  const on = Array.from({ length: size }, () => Array(size).fill(false)), kept = on.map(r => r.slice());
  const dot = (x, y, b) => { if (x >= 0 && y >= 0 && x < size && y < size) { on[y][x] = b; kept[y][x] = true; } };
  for (let i = 0; i < size; i++) { dot(6, i, i % 2 === 0); dot(i, 6, i % 2 === 0); }
  for (const [cx, cy] of [[3, 3], [size - 4, 3], [3, size - 4]]) for (let y = -4; y <= 4; y++) for (let x = -4; x <= 4; x++) { const d = Math.max(Math.abs(x), Math.abs(y)); dot(cx + x, cy + y, d !== 2 && d !== 4); }
  const at = [];
  if (v > 1) { const n = (v / 7 | 0) + 2, step = Math.ceil((v * 4 + 4) / (n * 2 - 2)) * 2; for (let p = size - 7; at.length < n - 1; p -= step) at.unshift(p); at.unshift(6); }
  at.forEach((cx, i) => at.forEach((cy, j) => { const e = at.length - 1; if (!(i === 0 && j === 0 || i === 0 && j === e || i === e && j === 0)) for (let y = -2; y <= 2; y++) for (let x = -2; x <= 2; x++) dot(cx + x, cy + y, Math.max(Math.abs(x), Math.abs(y)) !== 1); }));
  if (v > 6) { let r = v; for (let i = 0; i < 12; i++) r = r << 1 ^ (r >> 11) * 0x1f25; const b = v << 12 | r; for (let i = 0; i < 18; i++) { const a = size - 11 + i % 3, c = i / 3 | 0; dot(a, c, b >> i & 1); dot(c, a, b >> i & 1); } }
  const format = m => {
    let r = m; for (let i = 0; i < 10; i++) r = r << 1 ^ (r >> 9) * 0x537;
    const b = (m << 10 | r) ^ 0x5412, g = i => (b >> i & 1) === 1;
    for (let i = 0; i < 6; i++) dot(8, i, g(i));
    dot(8, 7, g(6)); dot(8, 8, g(7)); dot(7, 8, g(8));
    for (let i = 9; i < 15; i++) dot(14 - i, 8, g(i));
    for (let i = 0; i < 8; i++) dot(size - 1 - i, 8, g(i));
    for (let i = 8; i < 15; i++) dot(8, size - 15 + i, g(i));
    dot(8, size - 8, true);
  };
  format(0);
  let i = 0;
  for (let right = size - 1; right > 0; right -= 2) {
    if (right === 6) right = 5;
    for (let s = 0; s < size; s++) for (let j = 0; j < 2; j++) { const x = right - j, y = (right + 1 & 2) === 0 ? size - 1 - s : s; if (!kept[y][x] && i < out.length * 8) { on[y][x] = (out[i >> 3] >> 7 - (i & 7) & 1) === 1; i++; } }
  }
  // pattern 0 (a chessboard) keeps it easy to read
  for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) if (!kept[y][x] && (x + y) % 2 === 0) on[y][x] = !on[y][x];
  let d = "";
  on.forEach((r, y) => r.forEach((b, x) => { if (b) d += "M" + (x + 4) + " " + (y + 4) + "h1v1h-1z"; }));
  return "data:image/svg+xml," + encodeURIComponent("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 " + (size + 8) + " " + (size + 8) + "' shape-rendering='crispEdges'><rect width='100%' height='100%' fill='#fff'/><path d='" + d + "'/></svg>");
}
const x_on_phone = () => matchMedia("(pointer: coarse)").matches;
function $save(name, data, type) {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([data], { type }));
  a.download = name;
  document.body.append(a); a.click(); a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 60000);
}
function x_save_file(line, name, t) { $save(name, t, /\.csv$/i.test(name) ? "text/csv" : /\.json$/i.test(name) ? "application/json" : "text/plain"); }
function x_save_stl(line, name, l) { $save(name, $stl(line, l), "model/stl"); }
function $stl(line, l) {
  if (!l.length || l.length % 9) die(line, "A 3D shape needs 9 numbers for each triangle.", "add x, y and z for all 3 corners.");
  const n = l.length / 9, v = new DataView(new ArrayBuffer(84 + n * 50));
  v.setUint32(80, n, true);
  for (let i = 0; i < n; i++) {
    const a = i * 9, at = 84 + i * 50, u = [0, 1, 2].map(k => l[a + 3 + k] - l[a + k]), w = [0, 1, 2].map(k => l[a + 6 + k] - l[a + k]);
    const c = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]], s = Math.hypot(...c) || 1;
    for (let k = 0; k < 3; k++) v.setFloat32(at + k * 4, c[k] / s, true);
    for (let k = 0; k < 9; k++) v.setFloat32(at + 12 + k * 4, l[a + k], true);
  }
  return v.buffer;
}
const x_for_address = (line, t) => encodeURIComponent(t);
const x_file_size = (line, t) => $file(t, line).size;
const $urls = new Map();
function x_file_url(line, t) { if (!t) return ""; if (!$urls.has(t)) $urls.set(t, URL.createObjectURL($file(t, line))); return $urls.get(t); }
async function $photo(line, t, wide) {
  // a photo somebody chose, or one of the page's own:  photo_dots("/pictures/cat.jpg", 100)
  const own = !$files.has(t) && /^[\w./-]+\.(jpe?g|png|webp)$/i.test(t), f = own ? { name: t } : $file(t, line);
  let pic;
  try { pic = await createImageBitmap(own ? await (await fetch(t)).blob() : f); } catch (e) { die(line, "I can't open " + f.name + " as a photo.", "use a .jpg, .png or .webp picture."); }
  const w = Math.max(1, Math.round(Math.min(wide, 4000))), h = Math.max(1, Math.round(w * pic.height / pic.width));
  const cv = Object.assign(document.createElement("canvas"), { width: w, height: h }), c = cv.getContext("2d", { willReadFrequently: true });
  c.fillStyle = "#fff"; c.fillRect(0, 0, w, h);
  c.imageSmoothingQuality = "high";
  c.drawImage(pic, 0, 0, w, h);
  $last = performance.now();
  return { cv, c, w, h };
}
// how light every dot of a photo is, 0 to 1, row by row from the top
async function x_photo_dots(line, t, wide) {
  const { c, w, h } = await $photo(line, t, wide), d = c.getImageData(0, 0, w, h).data, out = new Array(w * h);
  for (let i = 0; i < out.length; i++) out[i] = (d[i * 4] * 0.299 + d[i * 4 + 1] * 0.587 + d[i * 4 + 2] * 0.114) / 255;
  return out;
}
// a smaller copy of a photo, as text you can save or send
async function x_photo_small(line, t, wide) { return (await $photo(line, t, wide)).cv.toDataURL("image/jpeg", 0.85); }

// a whole file as text, in pieces small enough to send one by one, and back into a file again
const x_file_pieces = (line, t) => $cut($file(t, line));
const x_stl_pieces = (line, l) => $cut(new Blob([$stl(line, l)]));
async function $cut(f) {
  const out = [];
  for (let i = 0; i < f.size; i += 750000) {
    out.push(await new Promise((ok, no) => {
      const r = new FileReader();
      r.onload = () => ok(r.result.slice(r.result.indexOf(",") + 1)); r.onerror = () => no(r.error);
      r.readAsDataURL(f.slice(i, i + 750000));
    }));
  }
  $last = performance.now();
  return out;
}
function x_save_pieces(line, name, l) {
  let parts;
  try { parts = l.map(s => Uint8Array.from(atob(s.replace(/\s+/g, "")), c => c.charCodeAt(0))); } catch (e) { die(line, "Those pieces don't make a file.", "use the pieces that file_pieces gave you."); }
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob(parts, { type: "application/octet-stream" }));
  a.download = name;
  document.body.append(a); a.click(); a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 60000);
}
// 3D printing counts up as the third number, a model on a page counts it as the second
async function x_stand_up(line, l) {
  const out = new Array(l.length);
  for (let i = 0; i + 2 < l.length; i += 3) { if (i % 600000 === 0) await tick(); out[i] = l[i]; out[i + 1] = l[i + 2]; out[i + 2] = -l[i + 1]; }
  return out;
}
// how much is in a 3D shape: [volume, surface, wide, deep, tall, closed]. closed is 1 when it has no holes in its skin
async function x_measure_shape(line, l) {
  if (!l.length || l.length % 9) die(line, "A 3D shape needs 9 numbers for each triangle.", "use what read_shape gives you.");
  let vol = 0, skin = 0;
  const lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity], ids = new Map(), edges = new Map(), id = [0, 0, 0];
  const n = l.length / 9, span = n * 3 + 1, whole = n <= 600000;
  for (let i = 0; i < l.length; i += 9) {
    if (i % 450000 === 0) await tick();
    const [ax, ay, az, bx, by, bz, cx, cy, cz] = [l[i], l[i + 1], l[i + 2], l[i + 3], l[i + 4], l[i + 5], l[i + 6], l[i + 7], l[i + 8]];
    vol += (ax * (by * cz - bz * cy) + ay * (bz * cx - bx * cz) + az * (bx * cy - by * cx)) / 6;
    const ux = bx - ax, uy = by - ay, uz = bz - az, vx = cx - ax, vy = cy - ay, vz = cz - az;
    skin += Math.hypot(uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx) / 2;
    for (let c = 0; c < 3; c++) {
      for (let k = 0; k < 3; k++) { const x = l[i + c * 3 + k]; if (x < lo[k]) lo[k] = x; if (x > hi[k]) hi[k] = x; }
      if (whole) { const k = l[i + c * 3] + "," + l[i + c * 3 + 1] + "," + l[i + c * 3 + 2]; let v = ids.get(k); if (v === undefined) ids.set(k, v = ids.size); id[c] = v; }
    }
    if (whole) for (let c = 0; c < 3; c++) { const p = id[c], q = id[(c + 1) % 3]; const k = p < q ? p * span + q : q * span + p; edges.set(k, (edges.get(k) || 0) + 1); }
  }
  let closed = whole ? 1 : 0;
  for (const e of edges.values()) if (e !== 2) { closed = 0; break; }
  return [Math.abs(vol), skin, hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2], closed];
}

// ---- 3D files: .stl, .obj, .3mf and .glb all turn into the same list of triangles, 9 numbers each ----
async function x_read_shape(line, t) {
  const f = $file(t, line), end = f.name.split(".").pop().toLowerCase();
  const read = { stl: $stlRead, obj: $objRead, "3mf": $mfRead, glb: $glbShape }[end];
  if (!read) die(line, "I can't open ." + end + " files as a 3D shape.", "use a .stl, .obj, .3mf or .glb file.");
  let l;
  try { l = await read(await f.arrayBuffer()); } catch (e) { if (e instanceof LakErr) throw e; die(line, "I couldn't read " + f.name + ": " + (e && e.message || "it looks broken") + ".", "try saving it again from the program that made it."); }
  if (!l.length) die(line, "There's no 3D shape in " + f.name + ".", "check the file opens in another 3D program.");
  if (l.some(x => !Number.isFinite(x))) die(line, f.name + " has numbers in it that make no sense.", "try saving it again from the program that made it.");
  $last = performance.now();
  return l;
}
function $stlRead(buf) {
  const v = new DataView(buf), out = [], n = buf.byteLength > 84 ? v.getUint32(80, true) : 0;
  if (n && 84 + n * 50 <= buf.byteLength) {
    for (let i = 0; i < n; i++) for (let k = 0; k < 9; k++) out.push(v.getFloat32(96 + i * 50 + k * 4, true));
    return out;
  }
  const t = new TextDecoder().decode(buf), re = /vertex\s+(\S+)\s+(\S+)\s+(\S+)/g;
  for (let m; (m = re.exec(t));) out.push(+m[1], +m[2], +m[3]);
  out.length -= out.length % 9;
  return out;
}
function $objRead(buf) {
  const p = [], out = [];
  for (const l of new TextDecoder().decode(buf).split("\n")) {
    const w = l.trim().split(/\s+/);
    if (w[0] === "v") p.push([+w[1], +w[2], +w[3]]);
    else if (w[0] === "f") {
      const c = w.slice(1).map(x => { const i = parseInt(x); return p[i < 0 ? p.length + i : i - 1]; });
      if (c.some(x => !x)) throw new Error("a face uses a corner that isn't there");
      for (let k = 1; k + 1 < c.length; k++) out.push(...c[0], ...c[k], ...c[k + 1]);
    }
  }
  return out;
}
const $mul = (a, b) => { const o = []; for (let r = 0; r < 4; r++) for (let c = 0; c < 3; c++) o.push(a[r * 3] * b[c] + a[r * 3 + 1] * b[3 + c] + a[r * 3 + 2] * b[6 + c] + (r === 3 ? b[9 + c] : 0)); return o; };
async function $unzip(buf) {
  const v = new DataView(buf), files = {};
  let e = buf.byteLength - 22;
  while (e >= 0 && v.getUint32(e, true) !== 0x06054b50) e--;
  if (e < 0) throw new Error("it isn't a real .3mf file");
  let at = v.getUint32(e + 16, true);
  for (let i = v.getUint16(e + 10, true); i > 0; i--) {
    const how = v.getUint16(at + 10, true), size = v.getUint32(at + 20, true), a = v.getUint16(at + 28, true), b = v.getUint16(at + 30, true), c = v.getUint16(at + 32, true), from = v.getUint32(at + 42, true);
    const name = new TextDecoder().decode(new Uint8Array(buf, at + 46, a)), start = from + 30 + v.getUint16(from + 26, true) + v.getUint16(from + 28, true);
    const raw = new Uint8Array(buf, start, size);
    files[name.replace(/^\//, "")] = async () => how === 0 ? new TextDecoder().decode(raw) : new Response(new Blob([raw]).stream().pipeThrough(new DecompressionStream("deflate-raw"))).text();
    at += 46 + a + b + c;
  }
  return files;
}
async function $mfRead(buf) {
  const files = await $unzip(buf), docs = {}, out = [], ONE = [1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0];
  for (const n of Object.keys(files)) if (/\.model$/i.test(n)) docs[n] = new DOMParser().parseFromString(await files[n](), "text/xml");
  const main = Object.keys(docs).find(n => /3dmodel\.model$/i.test(n) && !/objects\//i.test(n)) || Object.keys(docs)[0];
  if (!main) throw new Error("there's no model inside");
  const all = (n, tag) => [...n.getElementsByTagNameNS("*", tag)], move = e => { const t = (e.getAttribute("transform") || "").trim().split(/\s+/).map(Number); return t.length === 12 ? t : ONE; };
  const SIZE = { micron: 0.001, millimeter: 1, centimeter: 10, inch: 25.4, foot: 304.8, meter: 1000 }[docs[main].documentElement.getAttribute("unit") || "millimeter"] || 1;
  const put = (file, id, m, deep) => {
    if (deep > 20) return;
    const o = all(docs[file], "object").find(x => x.getAttribute("id") === id);
    if (!o) return;
    const mesh = all(o, "mesh")[0];
    if (mesh) {
      const p = all(mesh, "vertex").map(e => { const [x, y, z] = ["x", "y", "z"].map(k => +e.getAttribute(k)); return [0, 1, 2].map(c => (x * m[c] + y * m[3 + c] + z * m[6 + c] + m[9 + c]) * SIZE); });
      for (const t of all(mesh, "triangle")) for (const k of ["v1", "v2", "v3"]) out.push(...p[+t.getAttribute(k)]);
    } else for (const c of all(o, "component")) {
      const path = [...c.attributes].find(a => a.localName === "path"), f = path ? path.value.replace(/^\//, "") : file;
      if (docs[f]) put(f, c.getAttribute("objectid"), $mul(move(c), m), deep + 1);
    }
  };
  const items = all(docs[main], "item");
  for (const i of items) { const path = [...i.attributes].find(a => a.localName === "path"); put(path ? path.value.replace(/^\//, "") : main, i.getAttribute("objectid"), move(i), 0); }
  return out;
}
function $glbShape(buf) {
  const out = [];
  // .glb files use metres with y up; 3D printing uses millimetres with z up
  for (const p of $glbRead(buf)) {
    const n = p.order ? p.order.length : p.at.length / 3;
    for (let i = 0; i < n; i++) { const k = (p.order ? p.order[i] : i) * 3; out.push(p.at[k], -p.at[k + 2], p.at[k + 1]); }
  }
  let big = 0;
  for (const x of out) big = Math.max(big, Math.abs(x));
  return big < 5 ? out.map(x => x * 1000) : out;
}
