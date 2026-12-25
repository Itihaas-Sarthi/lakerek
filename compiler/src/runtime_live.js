// ---- live: variables shared by everyone who has the page open ----
// Every list, dictionary and thing reachable from a live variable gets a name. After your code changes something,
// only the changed ones are sent. If two people change the same thing at the same moment, the server takes the first,
// and the second one's click runs again on the new values. So  score += 1  is never lost.
let $ws = null, $ver = 0, $crowd = 1, $me = "p", $made = 0, $puts = 0, $sent = 0;
let $busy = false, $rest = false, $done = false, $waited = false, $moved = false, $pend = null, $turn = Promise.resolve();
let $inbox = [], $byes = [];
const $names = new WeakMap(), $objs = new Map(), $base = new Map(), $ready = new Set();
const $people = () => $crowd;

function $pack() {
  const out = new Map(), todo = [];
  const val = v => {
    if (typeof v === "number") return Number.isFinite(v) ? JSON.stringify(v) : "{\"n\":\"" + v + "\"}";
    if (typeof v === "string" || typeof v === "boolean") return JSON.stringify(v);
    if (!v || typeof v !== "object" || !(Array.isArray(v) || v instanceof Map || v.$t)) return "null";
    let id = $names.get(v);
    if (!id) { id = $me + "." + (++$made); $names.set(v, id); $objs.set(id, v); }
    if (!out.has(id)) { out.set(id, ""); todo.push([id, v]); }
    return "{\"r\":\"" + id + "\"}";
  };
  for (const n of LIVE) if ($ready.has(n)) out.set("v:" + n, val(g[n]));
  while (todo.length) {
    const [id, o] = todo.pop(), ps = [];
    if (Array.isArray(o)) { ps.push("\"l\""); for (const x of o) ps.push(val(x)); }
    else if (o instanceof Map) { ps.push("\"d\""); for (const [k, x] of o) ps.push(JSON.stringify(k), val(x)); }
    else { ps.push("\"t\"", JSON.stringify(o.$t)); for (const k in o) if (k !== "$t") ps.push(JSON.stringify(k), val(o[k])); }
    out.set(id, "[" + ps.join(",") + "]");
  }
  return out;
}
const $real = v => v !== null && typeof v === "object" ? ("r" in v ? $objs.get(v.r) ?? null : Number(v.n)) : v;
// puts values from the server into the lists and things this page already has, so your variables keep pointing at them
function $unpack(pairs) {
  const parsed = [];
  for (const [k, s] of pairs) {
    let j;
    try { j = JSON.parse(s); } catch (e) { continue; }
    parsed.push([k, j]);
    if (!k.startsWith("v:") && !$objs.has(k)) {
      const o = j[0] === "l" ? [] : j[0] === "d" ? new Map() : { $t: String(j[1]) };
      $objs.set(k, o); $names.set(o, k);
    }
  }
  for (const [k, j] of parsed) {
    if (k.startsWith("v:")) { const n = k.slice(2); if (LIVE.includes(n)) { g[n] = $real(j); $ready.add(n); } continue; }
    const o = $objs.get(k);
    if (Array.isArray(o)) { o.length = 0; for (let i = 1; i < j.length; i++) o.push($real(j[i])); }
    else if (o instanceof Map) { o.clear(); for (let i = 1; i < j.length; i += 2) o.set(j[i], $real(j[i + 1])); }
    else {
      const parts = Object.hasOwn(THINGS, o.$t) ? THINGS[o.$t] : {}, has = f => Object.hasOwn(parts, f);
      for (const f in parts) if (!(f in o)) o[f] = parts[f]();
      for (let i = 2; i < j.length; i += 2) if (has(j[i])) o[j[i]] = $real(j[i + 1]);
    }
  }
}
// both sides changed the same thing: keep their version, and put this page's own changes on top
function $merge3(k, was, mine, theirs) {
  let a, b, c;
  try { a = JSON.parse(was); b = JSON.parse(mine); c = JSON.parse(theirs); } catch (e) { return theirs; }
  const S = JSON.stringify;
  // one value. If the program counts with it (+= or -=), both changes count. If not, this page's own change stays
  const one = (what, a, b, c) => S(a) === S(b) ? c : typeof a === "number" && typeof b === "number" && typeof c === "number" && SUMS.has(what) ? c + b - a : b;
  if (!Array.isArray(b) || !Array.isArray(c)) return S(one(k, a, b, c));
  if (!Array.isArray(a) || a[0] !== b[0] || b[0] !== c[0]) return theirs;
  if (b[0] === "l" && a.length === b.length && b.length === c.length) return S(b.map((x, i) => one("[]", a[i], x, c[i]))); // nothing came or went, so go place by place
  if (b[0] === "l") {
    const left = a.slice(1).map(x => S(x)), added = [];
    for (const x of b.slice(1)) { const s = S(x), i = left.indexOf(s); if (i >= 0) left.splice(i, 1); else added.push(x); }
    const out = c.slice(1);
    for (const s of left) { const i = out.findIndex(x => S(x) === s); if (i >= 0) out.splice(i, 1); }
    return S(["l", ...out, ...added]);
  }
  const from = b[0] === "d" ? 1 : 2, map = x => { const m = new Map(); for (let i = from; i < x.length; i += 2) m.set(x[i], x[i + 1]); return m; };
  const A = map(a), B = map(b), C = map(c);
  for (const [k, v] of B) {
    if (A.has(k) && S(A.get(k)) === S(v)) continue;
    C.set(k, A.has(k) && C.has(k) ? one(b[0] === "t" ? b[1] + "." + k : "[]", A.get(k), v, C.get(k)) : v);
  }
  for (const k of A.keys()) if (!B.has(k)) C.delete(k);
  return S([...c.slice(0, from), ...[...C].flat()]);
}
// takes in what the others changed. Only called at safe moments, never in the middle of your code
function $pump() {
  if (!$inbox.length) return false;
  const mine = $pack(), todo = new Map();
  for (const [v, pairs] of $inbox) {
    $ver = Math.max($ver, v);
    for (const [k, s] of pairs) todo.set(k, s);
  }
  $inbox = [];
  const put = [];
  for (const [k, s] of todo) {
    const was = $base.get(k), now = mine.get(k);
    $base.set(k, s);
    put.push([k, was === undefined || now === undefined || now === was ? s : $merge3(k, was, now, s)]);
  }
  $unpack(put);
  $moved = true; // the page has to be drawn again
  return true;
}
function $send() { // resolves to "same" (nothing to send), "ok" or "no"
  const now = $pack(), ch = [];
  for (const [k, s] of now) if ($base.get(k) !== s) ch.push(k, s);
  if (!ch.length) return Promise.resolve("same");
  const n = ++$puts;
  $sent = performance.now();
  $ws.send(["put", n, $ver, ...ch].join("\x01"));
  return new Promise(res => { $pend = { n, ch, res }; });
}
async function $sendAll() { // until everything this page changed is on the server
  while ($pend) await $heard();
  for (let i = 0; i < 30; i++) { $pump(); if (await $send() !== "no") break; }
  $byeNow();
}
function $step() { // from the main program, after every picture
  if (!$live || $busy || $pend) return;
  $pump();
  if (performance.now() - $sent >= 33) $send().then($byeNow);
}
function $byeNow() {
  $byes = $byes.filter(([x, l]) => {
    const id = $names.get(l);
    if (!id || !$base.has(id)) return true;
    const item = typeof x === "object" && x !== null ? ($names.get(x) ? "{\"r\":\"" + $names.get(x) + "\"}" : null) : JSON.stringify(x);
    if (item === null) return true;
    $ws.send(["bye", id, item].join("\x01"));
    return false;
  });
}
function $liveLeave(x, l) { if ($live) { $byes.push([x, l]); $byeNow(); } }

// every variable and everything in it, to go back to if the click has to run again
function $undoer() {
  const seen = new Map();
  const go = v => {
    if (!v || typeof v !== "object" || seen.has(v)) return;
    if (Array.isArray(v)) { seen.set(v, v.slice()); v.forEach(go); }
    else if (v instanceof Map) { seen.set(v, new Map(v)); v.forEach(go); }
    else if (v.$t) { seen.set(v, { ...v }); for (const k in v) go(v[k]); }
  };
  const vars = { ...g };
  for (const k in g) go(g[k]);
  return () => {
    Object.assign(g, vars);
    for (const [o, c] of seen) {
      if (Array.isArray(o)) { o.length = 0; for (const x of c) o.push(x); }
      else if (o instanceof Map) { o.clear(); for (const [k, x] of c) o.set(k, x); }
      else Object.assign(o, c);
    }
  };
}
// wait(2): what you changed so far goes out first, and the others' changes come in meanwhile
async function $liveRest(sec) {
  const mine = $busy;
  $waited = true; $busy = false;
  await $sendAll();
  if (sec > 0 && isFinite(sec)) { $rest = true; await sleep(sec * 1000); $rest = false; }
  $pump();
  $busy = mine;
}
// a click: run it, show it, send it. One at a time, so two quick clicks can't mix
function $liveDo(fn) { const p = $turn.then(() => $liveDo1(fn)); $turn = p.catch(() => {}); return p; }
async function $liveDo1(fn) {
  while ($pend) await $heard();
  // busy until the server has answered: taking in someone else's change half-way would hide that the two clash
  $busy = true;
  try {
    for (let tries = 0; ; tries++) {
      $pump();
      const back = $undoer();
      $waited = false;
      await fn();
      $moved = false;
      await $draw();
      const r = await $send();
      if (r === "no" && !$waited && tries < 200) {
        back();
        if (tries > 4) await sleep(Math.random() * 20); // a crowd is clicking: take turns
        continue;
      }
      if (r === "no") await $sendAll();
      break;
    }
  } finally { $busy = false; }
  $byeNow();
  $pump();
  if ($moved) { $moved = false; await $draw(); }
}
// live scores = []   the first page to arrive makes it, everyone after that gets what's there
async function $liveInit(n, make) {
  if (!$live) { await make(); return; }
  while ($pend) await $heard();
  $pump();
  const there = $ready.has(n), old = g[n];
  if (there) {
    await make();
    if ($shape(g[n]) === $shape(old)) { g[n] = old; return; }
    await $sendAll(); // the program changed and this holds another kind of value now, so start it again
    return;
  }
  await make();
  $ready.add(n);
  if (await $send() === "no") {
    // someone else made it a moment before: use theirs
    $base.delete("v:" + n);
    $pump();
  }
}
const $shape = v => Array.isArray(v) ? "list" : v instanceof Map ? "dictionary" : v && v.$t || typeof v;

function $liveBoot() {
  if (!LIVE.length || !window.LAK_ROOM) return;
  $live = true;
  return new Promise(ready => {
    let first = true;
    const open = () => {
      const at = new URL("ws", location.href);
      at.protocol = "ws:"; at.search = ""; at.hash = "";
      const ws = $ws = new WebSocket(at);
      ws.onmessage = e => {
        const p = e.data.split("\x01"), pairs = i => { const o = []; for (; i + 1 < p.length; i += 2) o.push([p[i], p[i + 1]]); return o; };
        switch (p[0]) {
          case "hi":
            if (!first) { location.reload(); return; }
            first = false;
            $me = p[1]; $ver = Number(p[2]); $crowd = Number(p[3]);
            for (const [k, s] of pairs(4)) $base.set(k, s);
            $unpack(pairs(4));
            ready();
            return;
          case "set": $inbox.push([Number(p[1]), pairs(2)]); break;
          case "ok": {
            const q = $pend;
            if (!q || String(q.n) !== p[1]) return;
            for (let i = 0; i < q.ch.length; i += 2) $base.set(q.ch[i], q.ch[i + 1]);
            $ver = Math.max($ver, Number(p[2]));
            $answer("ok");
            break;
          }
          case "no": for (const k of p.slice(2)) $base.delete(k); $answer("no"); break;
          case "gone": for (const k of p.slice(1)) $base.delete(k); return;
          case "n": $crowd = Number(p[1]); if ($page && $done) { if ($busy) $moved = true; else $draw(); } return;
          case "reload": location.reload(); return;
        }
        $calm();
      };
      ws.onclose = () => {
        if (!document.getElementById("lak-off")) {
          const b = document.createElement("div");
          b.id = "lak-off"; b.setAttribute("role", "status");
          b.textContent = "Lost the connection. Trying again...";
          document.body.appendChild(b);
        }
        setTimeout(open, 1000);
      };
    };
    open();
  });
}
const $heard = () => new Promise(r => ($pend.after ||= []).push(r)); // until the server has answered
function $answer(r) { const q = $pend; $pend = null; if (q) { q.res(r); (q.after || []).forEach(f => f()); } }
// nothing of yours is running, so it's safe to take in changes right away
function $calm() {
  if (!($done || $rest) || $busy || $pend) return;
  $pump();
  if ($moved) { $moved = false; if ($page) $draw(); $step(); }
}
