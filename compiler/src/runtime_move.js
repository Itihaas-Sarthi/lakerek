// ---- websites: what moves with the mouse, the wheel and the scroll bar, and what the browser itself knows ----
// None of it changes what the page says. With "less movement" switched on, only page_progress does something.
// A page is drawn again and again, so each of these remembers what it was told already.
const $quiet = () => globalThis.$PRE || !globalThis.document || matchMedia("(prefers-reduced-motion: reduce)").matches;
const $told = new Map();
// the first time a word is used it starts listening. After that it only gets one more kind of tag to look after
const $also = (word, q, start) => {
  if (!$told.has(word)) { $told.set(word, new Set()); if (!$quiet()) start(() => [...$told.get(word)].join(", ")); }
  $told.get(word).add(q);
};
const $under = (e, q) => e.target.closest && q ? e.target.closest(q) : null;
// calls f at most once for every picture the screen draws
const $perPicture = f => { let last = null; return e => { if (!last) requestAnimationFrame(() => { const now = last; last = null; f(now); }); last = e; }; };

// page_progress(".bar"): a bar that grows from 0 to its full width while you go down the page
const $bars = new Set();
function x_page_progress(line, q) {
  if (globalThis.$PRE || !globalThis.document || $bars.has(q)) return;
  $bars.add(q);
  let drawn = false;
  const draw = () => {
    drawn = false;
    const all = document.documentElement.scrollHeight - innerHeight, el = document.querySelector(q);
    if (el) el.style.transform = "scaleX(" + (all > 0 ? Math.min(1, scrollY / all) : 0).toFixed(4) + ")";
  };
  for (const when of ["scroll", "resize"]) addEventListener(when, () => { if (!drawn) { drawn = true; requestAnimationFrame(draw); } }, { passive: true });
}
// come_in("h2", "rise, blur"): how headings made of letters come in, one way after another. The tag gets data-way="rise",
// and data-coming while it comes in. Things that arrive together get a little later each time (--late)
const $comes = new Map();
function x_come_in(line, q, ways) {
  if ($comes.has(q) || $quiet()) return;
  $comes.set(q, { ways: ways.split(",").map(w => w.trim()).filter(Boolean), n: 0 });
  document.querySelectorAll(".waiting").forEach($pickWay);
}
function $pickWay(el) {
  if (!$comes.size || el.dataset.way || !el.querySelector(".lak-letter")) return;
  for (const [q, o] of $comes) if (el.matches(q)) { if (o.ways.length) el.dataset.way = o.ways[o.n++ % o.ways.length]; return; }
}
function $arrive(list) {
  if (!$comes.size) return;
  let late = 0;
  for (const el of list) {
    el.dataset.coming = "";
    el.style.setProperty("--late", Math.min(late, 6) * 70 + "ms");
    if (!el.dataset.way) late++;
    // then it's an ordinary part of the page again, with its own hover effects
    setTimeout(() => { delete el.dataset.coming; el.style.removeProperty("--late"); if (!el.getAttribute("style")) el.removeAttribute("style"); }, 2100);
  }
}
// press_rings("button"): a soft ring spreads from where you press. It lies on top of the button, not inside it
function x_press_rings(line, q) {
  $also("rings", q, all => document.addEventListener("pointerdown", e => {
    const b = $under(e, all());
    if (!b || b.disabled || b.closest("dialog")) return;
    const r = b.getBoundingClientRect(), big = Math.max(r.width, r.height), box = document.createElement("span"), ring = document.createElement("i");
    box.setAttribute("aria-hidden", "true");
    box.style.cssText = `position:fixed;z-index:99990;overflow:hidden;pointer-events:none;left:${r.left}px;top:${r.top}px;width:${r.width}px;height:${r.height}px;border-radius:${getComputedStyle(b).borderRadius}`;
    ring.style.cssText = `position:absolute;border-radius:50%;background:var(--ring, rgba(255, 255, 255, .3));width:${big}px;height:${big}px;left:${e.clientX - r.left - big / 2}px;top:${e.clientY - r.top - big / 2}px`;
    box.append(ring); document.body.append(box);
    ring.animate([{ transform: "scale(0)" }, { transform: "scale(4)", opacity: 0 }], { duration: 600, easing: "ease-out", fill: "both" });
    const away = () => { box.remove(); removeEventListener("scroll", away); };
    addEventListener("scroll", away, { passive: true, once: true });
    setTimeout(away, 650);
  }, { passive: true }));
}
// lean(".big-button"): it leans a little towards the mouse
function x_lean(line, q) {
  $also("lean", q, all => {
    const pulled = new Map();
    let on = false;
    const step = () => {
      for (const [b, m] of pulled) {
        m.x += (m.toX - m.x) * 0.2; m.y += (m.toY - m.y) * 0.2;
        const rest = !m.toX && !m.toY && Math.abs(m.x) + Math.abs(m.y) < 0.2;
        b.style.translate = rest ? "" : m.x.toFixed(2) + "px " + m.y.toFixed(2) + "px";
        if (rest || !b.isConnected) pulled.delete(b);
      }
      on = pulled.size > 0;
      if (on) requestAnimationFrame(step);
    };
    document.addEventListener("pointermove", e => {
      if (e.pointerType === "touch") return;
      const b = $under(e, all());
      for (const [other, m] of pulled) if (other !== b) { m.toX = 0; m.toY = 0; }
      if (b) {
        const m = pulled.get(b) || { x: 0, y: 0 }, r = b.getBoundingClientRect();
        m.toX = (e.clientX - (r.left - m.x + r.width / 2)) * 0.28; m.toY = (e.clientY - (r.top - m.y + r.height / 2)) * 0.28;
        pulled.set(b, m);
      }
      if (pulled.size && !on) { on = true; requestAnimationFrame(step); }
    }, { passive: true });
  });
}
// tilt(".photo"): it turns towards the mouse. Its --shine and --shine-on say where the light falls, for your style sheet
function x_tilt(line, q) {
  $also("tilt", q, all => {
    let photo = null, box = null;
    const flat = () => { if (photo) { for (const k of ["transform", "--shine", "--shine-on"]) photo.style.removeProperty(k); photo = null; } };
    document.addEventListener("pointermove", $perPicture(e => {
      const p = e.pointerType === "touch" ? null : $under(e, all());
      if (p !== photo) flat();
      if (!p) return;
      // measured while it's flat: a turned photo is a different size, and would shake
      if (!photo) { const r = p.getBoundingClientRect(); box = { left: r.left + scrollX, top: r.top + scrollY, width: r.width, height: r.height }; }
      photo = p;
      const x = Math.min(1, Math.max(0, (e.pageX - box.left) / box.width)), y = Math.min(1, Math.max(0, (e.pageY - box.top) / box.height));
      p.style.transform = `perspective(1000px) rotateX(${(8 - y * 16).toFixed(2)}deg) rotateY(${(x * 16 - 8).toFixed(2)}deg)`;
      p.style.setProperty("--shine", (Math.atan2(x - 0.5, 0.5 - y) * 180 / Math.PI + 180).toFixed(0) + "deg");
      p.style.setProperty("--shine-on", (y * 0.2).toFixed(3));
    }), { passive: true });
    document.documentElement.addEventListener("pointerleave", flat);
  });
}
// scroll_move(".card", "img", "move 0 -6% to 0 6%", "top 100%", "bottom 0%"): the picture in every card moves while you scroll.
// It starts when the top of the card is 100% down the screen, and ends when its bottom is 0% down. "page 45%" is how far you scrolled.
// Ways: move 0 0 to 0 -70px, across 0 to 1, up 0 to 1, size 1 to 1.2, turn 0 to 90, fade 1 to 0. Put a comma between two. "at once" doesn't wait softly
const $scenes = new Map();
let $sceneGo = null;
function $sceneWay(line, t) {
  const m = /^(move|across|up|size|turn|fade)\s+(.+?)\s+to\s+(.+)$/.exec(t), bad = () => die(line, "I don't know how to move like \"" + t + "\".", "write it like: move 0 0 to 0 -70px   or: fade 1 to 0");
  if (!m) bad();
  const read = x => x.trim().split(/\s+/).map(w => { const k = /^(-?[\d.]+)(px|%|vh|vw|em|rem)?$/.exec(w); if (!k) bad(); return [+k[1], k[2] || ""]; });
  const a = read(m[2]), b = read(m[3]), two = m[1] === "move";
  if (a.length !== (two ? 2 : 1) || b.length !== a.length) bad();
  const mix = (i, p) => a[i][0] + (b[i][0] - a[i][0]) * p, n = i => a[i][1] || b[i][1] || "px", none = two || m[1] === "turn" ? 0 : m[1] === "fade" || m[1] === "size" ? 1 : NaN;
  const plain = p => p === 0 && a.every(x => x[0] === none);   // where it was already: then there's nothing to say
  const show = { across: "scaleX(", up: "scaleY(", size: "scale(", turn: "rotate(" }[m[1]];
  if (two) return (el, p) => { el.style.translate = plain(p) ? "" : mix(0, p).toFixed(3) + n(0) + " " + mix(1, p).toFixed(3) + n(1); };
  if (show) return (el, p) => { el.style.transform = plain(p) ? "" : show + mix(0, p).toFixed(4) + (m[1] === "turn" ? "deg)" : ")"); };
  return (el, p) => { el.style.opacity = plain(p) ? "" : mix(0, p).toFixed(3); if (b[0][0] === 0) el.style.visibility = p > 0.98 ? "hidden" : ""; };
}
function $scenePlace(line, t) {
  const m = /^(top|middle|bottom|page|[\d.]+%)\s+(-?[\d.]+)%$/.exec(t.trim());
  if (!m) die(line, "I don't know the place \"" + t + "\".", "write it like: top 100%   bottom 0%   or: page 45%");
  const far = m[2] / 100, edge = { top: 0, middle: 0.5, bottom: 1 }[m[1]] ?? parseFloat(m[1]) / 100;
  return m[1] === "page" ? (r, h) => far * h - scrollY : (r, h) => r.top + edge * r.height - far * h;
}
function x_scroll_move(line, place, part, how, from, to) {
  const key = [place, part, how, from, to].join("\u0001");
  if ($scenes.has(key)) return;
  const ways = how.split(",").map(x => x.trim()).filter(Boolean), tight = ways.includes("at once");
  $scenes.set(key, { place, part, tight, ways: ways.filter(x => x !== "at once").map(x => $sceneWay(line, x)), a: $scenePlace(line, from), b: $scenePlace(line, to), at: new WeakMap() });
  if ($quiet()) return;
  if (!$sceneGo) {
    let on = false, last = 0;
    const step = now => {
      const k = 1 - Math.exp((last ? last - now : -16) / 200), h = innerHeight || 1, todo = [];
      let more = false;
      last = now;
      for (const s of $scenes.values()) for (const box of document.querySelectorAll(s.place)) {
        const el = s.part ? box.querySelector(s.part) : box;
        if (!el) continue;
        const r = box.getBoundingClientRect(), a = s.a(r, h), b = s.b(r, h), to = b === a ? 0 : Math.min(1, Math.max(0, -a / (b - a))), was = s.at.get(el);
        // out of sight, or the first time: go straight there
        let p = was === undefined || s.tight || r.bottom < -200 || r.top > h + 200 ? to : was + (to - was) * k;
        if (Math.abs(to - p) < 0.0006) p = to; else more = true;
        if (p !== was) { s.at.set(el, p); todo.push([s.ways, el, p]); }
      }
      for (const [ways, el, p] of todo) for (const show of ways) show(el, p);
      on = more;
      if (more) requestAnimationFrame(step); else last = 0;
    };
    $sceneGo = () => { if (!on) { on = true; last = 0; requestAnimationFrame(step); } };
    addEventListener("scroll", $sceneGo, { passive: true });
    addEventListener("resize", $sceneGo, { passive: true });
  }
  $sceneGo();
}
// soft_wheel(): the mouse wheel glides instead of jumping. Keys, touch, the scroll bar and boxes that scroll by themselves stay as they are
let $glides = false;
function x_soft_wheel(line) {
  if ($glides || $quiet()) return;
  $glides = true;
  let to = 0, now = 0, on = false, last = 0;
  const room = () => document.documentElement.scrollHeight - innerHeight;
  const inside = el => {
    for (; el && el !== document.body && el.nodeType === 1; el = el.parentElement) if (el.scrollHeight > el.clientHeight + 1 && /auto|scroll/.test(getComputedStyle(el).overflowY)) return true;
    return false;
  };
  const step = t => {
    if (!on) return;
    // somebody used the keys or the scroll bar meanwhile: they win
    if (Math.abs(scrollY - now) > 3) { on = false; return; }
    const dt = last ? Math.min(t - last, 50) : 16.7;
    last = t;
    now += (to - now) * (1 - Math.pow(1 - 0.16, dt / 16.7));
    if (Math.abs(to - now) < 0.6) { now = to; on = false; }
    scrollTo({ top: now, behavior: "instant" });
    if (on) requestAnimationFrame(step);
  };
  // a key or a click stops the glide, so whatever it does isn't held back
  for (const stop of ["keydown", "pointerdown"]) addEventListener(stop, () => { on = false; }, { passive: true, capture: true });
  addEventListener("wheel", e => {
    if (e.defaultPrevented || e.ctrlKey || e.shiftKey || e.metaKey || Math.abs(e.deltaX) > Math.abs(e.deltaY) || !e.deltaY) return;
    if (inside(e.target) || /hidden|clip/.test(getComputedStyle(document.body).overflowY)) return;
    e.preventDefault();
    if (!on) { to = now = scrollY; last = 0; }
    to = Math.min(room(), Math.max(0, to + e.deltaY * (e.deltaMode === 1 ? 100 / 6 : e.deltaMode === 2 ? innerHeight : 1)));
    if (!on) { on = true; requestAnimationFrame(step); }
  }, { passive: false });
}

// ---- what the browser itself knows and keeps ----
const x_has_mouse = () => !globalThis.$PRE && matchMedia("(hover: hover) and (pointer: fine)").matches;
const x_no_tracking = () => !globalThis.$PRE && navigator.globalPrivacyControl === true;
const x_this_page = () => globalThis.$PRE ? "" : location.pathname;
const x_this_site = () => globalThis.$PRE ? "" : location.origin;
const x_world_time = () => new Date().toISOString();
// mark_page("mood", "calm") puts data-mood="calm" on the whole page, for your style sheet
function x_mark_page(line, name, words) { if (!globalThis.$PRE && globalThis.document) document.documentElement.setAttribute("data-" + name.toLowerCase().replace(/[^a-z0-9-]/g, "-"), words); }
// something kept under exactly this name, where other programs on the same site can read it too. browser_save keeps it until it's
// taken away, tab_save until the tab is closed. It's only ever in one of the two
const $keepIn = (here, other, name, words) => { try { globalThis[here].setItem(name, words); globalThis[other].removeItem(name); } catch (e) { } };
function x_browser_save(line, name, words) { if (!globalThis.$PRE) $keepIn("localStorage", "sessionStorage", name, words); }
function x_tab_save(line, name, words) { if (!globalThis.$PRE) $keepIn("sessionStorage", "localStorage", name, words); }
function x_browser_load(line, name) { if (globalThis.$PRE) return ""; try { return localStorage.getItem(name) ?? sessionStorage.getItem(name) ?? ""; } catch (e) { return ""; } }
function x_browser_forget(line, name) { if (globalThis.$PRE) return; try { localStorage.removeItem(name); sessionStorage.removeItem(name); } catch (e) { } }
// the parts after the # of the address, as JSON:  #token=abc&type=login  is  {"token":"abc","type":"login"}
function x_hash_parts(line) {
  const h = globalThis.$PRE ? "" : location.hash.slice(1);
  return h.includes("=") ? JSON.stringify(Object.fromEntries(new URLSearchParams(h))) : "";
}
// takes them out of the address, so a secret in it can't be copied or shared by accident
function x_hide_hash(line) { if (!globalThis.$PRE) history.replaceState(null, "", location.pathname + location.search); }
// the phone's own share window (WhatsApp, Instagram...). Where there isn't one, the link is copied. Says "shared", "copied" or "shown"
function x_share_link(line, called, link) {
  if (navigator.share && matchMedia("(pointer: coarse)").matches) { navigator.share({ title: called, url: link }).catch(() => { }); return "shared"; }
  if (!navigator.clipboard) { prompt("Copy this link:", link); return "shown"; }
  navigator.clipboard.writeText(link).catch(() => { }); return "copied";
}
// on "saved_elsewhere": something was saved in another tab, or somebody came back to this page. on "saved_elsewhere cart" only looks at names with cart in them
function $elsewhere(el, what) {
  const only = what.slice(15).trim(), stops = [];
  const tell = () => { if (!el.isConnected) return stops.forEach(f => f()); const run = el.$on && el.$on[what]; if (run) $do(run); };
  const hear = (on, name, f) => { on.addEventListener(name, f); stops.push(() => on.removeEventListener(name, f)); };
  hear(globalThis, "pageshow", e => { if (e.persisted) tell(); });
  hear(globalThis, "storage", e => { if (e.key === null || e.key.includes(only)) tell(); });
  hear(document, "prerenderingchange", tell);
}
