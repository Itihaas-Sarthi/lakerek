// ---- Lakerek browser runtime (added to every page made with  lakerek web) ----
"use strict";
const $outEl = document.getElementById("out");
let $n = 2000, $last = performance.now();

class LakErr extends Error {
  constructor(line, msg, fix) { super(msg); this.line = line; this.fix = fix || ""; }
}
function die(line, msg, fix) { throw new LakErr(line, msg, fix); }
// the chain of calls, shown when there's a problem
let $cs = [];
function $csPop(v) { $cs.pop(); return v; }
function leq(a, b) { return a.length === b.length && a.every((x, i) => $eq(x, b[i])); }
// the same value: lists and dictionaries by what's inside, things only when they're the same thing
function $eq(a, b) {
  if (a === b) return true;
  if (Array.isArray(a)) return Array.isArray(b) && leq(a, b);
  if (a instanceof Map) { if (!(b instanceof Map) || a.size !== b.size) return false; const y = [...b]; return [...a].every(([k, v], i) => k === y[i][0] && $eq(v, y[i][1])); }
  return false;
}
const $where = (l, x) => x === null || typeof x !== "object" || x.$t ? l.indexOf(x) : l.findIndex(y => $eq(y, x));

// ---- text output (print) ----
const $letIn = work => work(); // the cloud does more here: it lets the next visitor in
let $buf = [];
const ANSI = { "91": "#ff6b6b", "92": "#4ade80", "93": "#facc15", "94": "#60a5fa", "95": "#c084fc", "96": "#22d3ee" };
function say(s) {
  $buf.push(s);
  if ($buf.length > 400) flushOut();
}
function flushOut() {
  if (!$buf.length) return;
  const text = $buf.join("\n") + "\n";
  $buf = [];
  const parts = text.split(/\x1b\[(\d+)m/);
  for (let i = 0; i < parts.length; i++) {
    if (i % 2 === 1) continue;
    if (!parts[i]) continue;
    const code = i > 0 ? parts[i - 1] : "0";
    const sp = document.createElement("span");
    sp.textContent = parts[i];
    if (ANSI[code]) sp.style.color = ANSI[code];
    $outEl.appendChild(sp);
  }
  while ($outEl.childNodes.length > 3000) $outEl.removeChild($outEl.firstChild);
  if ($canvas.hidden && !$page) window.scrollTo(0, document.body.scrollHeight);
}
function term_clear() { $buf = []; $outEl.textContent = ""; }
function colour(code, s) { return "\x1b[" + code + "m" + s + "\x1b[0m"; }

// lets the page breathe during long loops, so it never freezes
// ---- start: functions running at the same time ----
const $HALT = { halt: true };
let $live = false; // true when this page shares things with others (runtime_live.js)
let $halt = false;
const $jobs = [];
function $job(p) {
  $jobs.push(p.catch(e => { if (e !== $HALT && !$halt) showProblem(e); $halt = true; }));
}
async function $waitJobs() {
  while ($jobs.length) await Promise.all($jobs.splice(0));
  if ($halt) throw $HALT;
}

async function tick() {
  if ($halt) throw $HALT;
  $n = 2000;
  if (performance.now() - $last < 30) return;
  flushOut();
  if ($page && !$drawing) await $draw();
  await new Promise(r => setTimeout(r, 0));
  $last = performance.now();
}
function sleep(ms) { return new Promise(r => setTimeout(r, ms)); }
async function wait(sec) {
  flushOut();
  if ($page && !$drawing) await $draw();
  if ($live) await $liveRest(sec);
  else if (sec > 0 && isFinite(sec)) await sleep(sec * 1000);
  $last = performance.now();
}
function ask(p) {
  flushOut();
  return new Promise(res => {
    const line = document.createElement("span");
    line.textContent = p;
    const box = document.createElement("input");
    $outEl.appendChild(line);
    $outEl.appendChild(box);
    box.focus();
    box.addEventListener("keydown", e => {
      if (e.key !== "Enter") return;
      const v = box.value;
      box.remove();
      line.textContent = p + v + "\n";
      $last = performance.now();
      res(v);
    });
  });
}

async function askInt(p) {
  for (;;) {
    const s = await ask(p);
    if (isnum(s) && Number.isInteger(parseFloat(s.trim()))) return parseFloat(s.trim());
    say("That's not a whole number, try again.");
  }
}

// ---- numbers + text ----
function numtxt(x) {
  if (isFinite(x) && Number.isInteger(x) && Math.abs(x) < 1e15) return String(x);
  if (x === Infinity) return "inf";
  if (x === -Infinity) return "-inf";
  return String(x);
}
function booltxt(b) { return b ? "true" : "false"; }
const NUM_RE = /^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$|^[+-]?(inf|infinity|nan)$/i;
function tonum(s, line) {
  const t = s.trim();
  if (!NUM_RE.test(t)) die(line, "\"" + s + "\" is not a number.", "make sure it's a number, like 42. If someone typed it, type digits only.");
  const l = t.toLowerCase().replace(/^[+-]/, "");
  if (l === "nan") return NaN;
  if (l.startsWith("inf")) return t[0] === "-" ? -Infinity : Infinity;
  return parseFloat(t);
}
function isnum(s) { const t = s.trim(); return NUM_RE.test(t) && isFinite(parseFloat(t)); }
function div(a, b, line) {
  if (b === 0) die(line, "You can't divide by zero.", "check the number you divide by isn't 0 first, like: if b != 0, print(a / b)");
  return a / b;
}
function rem(a, b, line) {
  if (b === 0) die(line, "You can't use % with zero.", "check the number after % isn't 0 first.");
  return a % b;
}
const min2 = (a, b) => a <= b ? a : b, max2 = (a, b) => a >= b ? a : b;
function power(a, b) {
  if (Number.isInteger(b) && b >= 0 && b <= 1100) {
    let r = 1, x = a, n = b;
    while (n > 0) { if (n & 1) r *= x; x *= x; n >>= 1; }
    return r;
  }
  return Math.pow(a, b);
}
function lw_math(k, x, line) {
  const up = v => v * 180 / Math.PI;
  const v = k === 1 ? Math.log(x) : k === 2 ? Math.exp(x) : k === 3 ? Math.log10(x) : k === 4 ? Math.log2(x) : k === 5 ? Math.tan(x % 180 * Math.PI / 180) : k === 6 ? up(Math.asin(x)) : k === 7 ? up(Math.acos(x)) : up(Math.atan(x));
  if (!Number.isFinite(v)) die(line, k === 2 ? "That answer is too big to write down." : k < 5 ? "There's no logarithm of " + numtxt(x) + "." : "No angle gives " + numtxt(x) + ".", k === 2 ? "use a smaller number." : k < 5 ? "use a number above 0." : "use a number from -1 to 1.");
  return v;
}
const lw_code = t => t ? t.codePointAt(0) : 0, lw_char = n => n >= 1 && n <= 0x10ffff && !(n >= 0xd800 && n <= 0xdfff) ? String.fromCodePoint(Math.floor(n)) : "";
const lw_bytes = t => [...new TextEncoder().encode(t)], lw_unbytes = l => new TextDecoder("utf-8", { ignoreBOM: true }).decode(Uint8Array.from(l, x => x & 255));
const ceiling = a => Math.ceil(a) + 0, seconds = () => (performance.timeOrigin + performance.now()) / 1000;
const tupper = s => s.toUpperCase(), tlower = s => s.toLowerCase(), ttrim = s => s.trim();
const lfind = (l, x) => $where(l, x) + 1;
function no_numbers(what, line) { die(line, "There's nothing in this list, so it has no " + what + " number.", "check it isn't empty first, like: if length(scores) > 0"); }
function lsum(l) { let t = 0; for (const x of l) t += x; return t; }
function laverage(l, line) { return l.length ? lsum(l) / l.length : no_numbers("average", line); }
function lbiggest(l, line) { return l.length ? l.reduce(max2) : no_numbers("biggest", line); }
function lsmallest(l, line) { return l.length ? l.reduce(min2) : no_numbers("smallest", line); }
function lunique(l) { const out = []; for (const x of l) if ($where(out, x) < 0) out.push(x); return out; }
function lshuffle(l) { for (let i = l.length - 1; i > 0; i--) { const j = Math.floor(Math.random() * (i + 1)); [l[i], l[j]] = [l[j], l[i]]; } }
function tfind(s, x) { const p = s.indexOf(x); return p < 0 ? 0 : [...s.slice(0, p)].length + 1; }
// import "proof": whole numbers below 2^53 are exact, so stop before that instead of giving a wrong answer
const BIG = 9007199254740992;
const is_whole = x => Number.isInteger(x) && Math.abs(x) < BIG;
function exact_or_stop(v, line) {
  if (Math.abs(v) < BIG) return v;
  die(line, "A number got too big to be exact (over 9 quadrillion), so I stopped instead of giving a wrong answer.", "use smaller numbers here.");
}
// ---- JSON and fetch ----
function tojson(x) {
  const go = (v, d) => {
    if (typeof v === "number") return Number.isFinite(v) ? numtxt(v) : "null";
    if (typeof v === "boolean" || typeof v === "string") return JSON.stringify(v);
    if (v === null || v === undefined || d > 60) return "null";
    if (Array.isArray(v)) return "[" + v.map(y => go(y, d + 1)).join(",") + "]";
    if (v instanceof Map) return "{" + [...v].map(([k, y]) => JSON.stringify(k) + ":" + go(y, d + 1)).join(",") + "}";
    if (v.$t) return "{" + Object.keys(v).filter(k => k !== "$t").map(k => JSON.stringify(k.slice(2)) + ":" + go(v[k], d + 1)).join(",") + "}";
    return JSON.stringify(String(v));
  };
  return go(x, 0);
}
// text that's already JSON goes out as it is
function as_json(s) {
  if (/^\s*[\[{]/.test(s)) try { JSON.parse(s); return s; } catch (e) { }
  return JSON.stringify(s);
}
function jsonOf(s, line) {
  try { return JSON.parse(s); } catch (e) { die(line, "This isn't JSON, so I can't look inside it: " + ([...s].slice(0, 60).join("") || "(empty)"), "print it first to see what it really is."); }
}
const jpath = p => p.split(".").map(x => x.trim()).filter(x => x);
function jstep(j, p) {
  if (Array.isArray(j)) return /^\d+$/.test(p) ? j[parseInt(p) - 1] : undefined;
  if (j === null || typeof j !== "object") return undefined;
  if (Object.hasOwn(j, p)) return j[p];
  const k = Object.keys(j).find(k => k.toLowerCase() === p.toLowerCase());
  return k === undefined ? undefined : j[k];
}
const jshow = j => j === null || j === undefined ? "" : typeof j === "string" ? j : typeof j === "number" ? numtxt(j) : JSON.stringify(j);
function dig(s, path, line) { return jshow(jpath(path).reduce(jstep, jsonOf(s, line))); }
function jkeys(s, line) { const j = jsonOf(s, line); return j && typeof j === "object" && !Array.isArray(j) ? Object.keys(j) : []; }
function dig_all(s, path, line) {
  const out = [];
  const go = (j, ps) => {
    if (Array.isArray(j) && !(ps.length && /^\d+$/.test(ps[0]))) { if (ps.length) j.forEach(x => go(x, ps)); else j.forEach(x => out.push(jshow(x))); }
    else if (!ps.length) out.push(jshow(j));
    else { const x = jstep(j, ps[0]); if (x !== undefined) go(x, ps.slice(1)); }
  };
  go(jsonOf(s, line), jpath(path));
  return out;
}
async function web_get(url, data, line, key) {
  let r, t = "";
  flushOut();
  const how = { headers: {} };
  if (data !== null) { how.method = "POST"; how.headers["Content-Type"] = "application/json"; how.body = data; }
  // only in the cloud: a page can't have a secret key
  if (key && key.trim()) { how.headers.Authorization = "Bearer " + key.trim(); how.signal = AbortSignal.timeout(30000); }
  try {
    await $letIn(async () => { r = await fetch(url.trim(), how); t = await r.text(); });
  } catch (e) { die(line, "I couldn't open " + url + ".", "check your internet and the address. Some websites don't let other pages read them."); }
  $last = performance.now();
  if (!r.ok) { let why = null; try { why = JSON.parse(t).problem; } catch (e) { } if (typeof why === "string" && why) die(line, why, "that's the answer from " + url + ". Put it inside  try ... if it fails  to show it nicely."); }
  if (!r.ok) die(line, url + " answered with mistake " + r.status + (t.trim() ? ": " + t.trim().slice(0, 200) : "."), "check the address, or put it inside  try ... if it fails.");
  return t;
}
function file_exists(p) { return localStorage.getItem(FKEY + p) !== null; }
function rround(x) { return x < 0 ? -Math.round(-x) : Math.round(x); }
function rnd(a, b) {
  const lo = Math.ceil(Math.min(a, b)), hi = Math.floor(Math.max(a, b));
  if (hi <= lo) return lo;
  return lo + Math.floor(Math.random() * (hi - lo + 1));
}
function tlen(s) { let n = 0; for (const _ of s) n++; return n; }
function thas(a, b) { return a.includes(b); }
function tsplit(s, sep) { return sep === "" ? Array.from(s) : s.split(sep); }
function treplace(s, a, b) { return a === "" ? s : s.split(a).join(b); }
function tsafe(s) { return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;"); }
function round_to(x, n) { const m = 10 ** Math.trunc(n), y = rround(x * m * (n > 0 ? 1 + 1e-15 : 1)) / m; return Number.isFinite(y) ? y : x; }
const $two = n => String(n).padStart(2, "0");
function today_txt() { const d = new Date(); return String(d.getFullYear()).padStart(4, "0") + "-" + $two(d.getMonth() + 1) + "-" + $two(d.getDate()); }
function time_txt() { const d = new Date(); return $two(d.getHours()) + ":" + $two(d.getMinutes()); }
function speak(t) {
  if (!t.trim() || !globalThis.speechSynthesis) return;
  const u = new SpeechSynthesisUtterance(t);
  if (/[\u0900-\u097f]/.test(t)) u.lang = "hi-IN"; // Hindi letters need a Hindi voice
  speechSynthesis.speak(u);
}
function secret(n, line) {
  const set = "ABCDEFGHJKMNPQRSTUVWXYZabcdefghjkmnpqrstuvwxyz23456789", b = new Uint8Array(64);
  n = Math.trunc(Math.min(Math.max(n, 0), 10000));
  let out = "";
  while (out.length < n) {
    crypto.getRandomValues(b);
    for (const x of b) if (out.length < n && x < Math.floor(256 / set.length) * set.length) out += set[x % set.length];
  }
  return out;
}
let $sha = null;
function sha256(t) {
  if (!$sha) {
    const root = (p, cube) => {
      let lo = 0n, hi = 1n << 36n;
      while (lo + 1n < hi) { const m = (lo + hi) / 2n; if (cube ? m * m * m <= p << 96n : m * m <= p << 64n) lo = m; else hi = m; }
      return Number(lo & 0xffffffffn) | 0;
    };
    $sha = { k: [], h: [] };
    for (let p = 2; $sha.k.length < 64; p++) {
      let ok = true;
      for (let d = 2; d * d <= p; d++) if (p % d === 0) ok = false;
      if (ok) { if ($sha.h.length < 8) $sha.h.push(root(BigInt(p), false)); $sha.k.push(root(BigInt(p), true)); }
    }
  }
  const b = typeof t === "string" ? new TextEncoder().encode(t) : t, size = (b.length + 72 >> 6) << 6, m = new Uint8Array(size), dv = new DataView(m.buffer);
  m.set(b); m[b.length] = 0x80;
  dv.setUint32(size - 8, Math.floor(b.length / 0x20000000)); dv.setUint32(size - 4, b.length * 8 >>> 0);
  const h = [...$sha.h], w = new Int32Array(64), rr = (x, n) => x >>> n | x << 32 - n;
  for (let at = 0; at < size; at += 64) {
    for (let i = 0; i < 16; i++) w[i] = dv.getInt32(at + i * 4);
    for (let i = 16; i < 64; i++) {
      const p = w[i - 15], q = w[i - 2];
      w[i] = w[i - 16] + (rr(p, 7) ^ rr(p, 18) ^ p >>> 3) + w[i - 7] + (rr(q, 17) ^ rr(q, 19) ^ q >>> 10) | 0;
    }
    let v = [...h];
    for (let i = 0; i < 64; i++) {
      const x = v[7] + (rr(v[4], 6) ^ rr(v[4], 11) ^ rr(v[4], 25)) + (v[4] & v[5] ^ ~v[4] & v[6]) + $sha.k[i] + w[i] | 0;
      const y = (rr(v[0], 2) ^ rr(v[0], 13) ^ rr(v[0], 22)) + (v[0] & v[1] ^ v[0] & v[2] ^ v[1] & v[2]) | 0;
      v = [x + y | 0, v[0], v[1], v[2], v[3] + x | 0, v[4], v[5], v[6]];
    }
    for (let i = 0; i < 8; i++) h[i] = h[i] + v[i] | 0;
  }
  return h.map(x => (x >>> 0).toString(16).padStart(8, "0")).join("");
}
const $unhex = h => Uint8Array.from(h.match(/../g), x => parseInt(x, 16));
function sign_txt(m, key, line) {
  if (!key) die(line, "`seal` needs a secret key, but this one is empty.", "make one once with  secret(40)  and keep it somewhere safe.");
  let k = new TextEncoder().encode(key);
  if (k.length > 64) k = $unhex(sha256(k));
  const half = (x, more) => { const o = new Uint8Array(64 + more.length).fill(x, 0, 64); k.forEach((b, i) => o[i] ^= b); o.set(more, 64); return sha256(o); };
  return half(0x5c, $unhex(half(0x36, new TextEncoder().encode(m))));
}
function signed_ok(m, key, mark, line) {
  const a = sign_txt(m, key, line), b = mark.trim().toLowerCase();
  let d = a.length ^ b.length;
  for (let i = 0; i < a.length; i++) d |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return d === 0;
}
function now_txt() { return new Date().toISOString().slice(0, 19).replace("T", " ") + " UTC"; }

// ---- lists ----
function show1(x) {
  if (typeof x === "number") return numtxt(x);
  if (typeof x === "boolean") return booltxt(x);
  if (typeof x === "string") return x;
  if (x === null || x === undefined) return "nothing";
  if (Array.isArray(x)) return ltxt(x);
  if (x instanceof Map) return dtxt(x);
  if (x.$t) return x.$t + "(" + Object.keys(x).filter(k => k !== "$t").map(k => k.slice(2) + ": " + show1(x[k])).join(", ") + ")";
  return String(x);
}
function lsort(l) { l.sort((a, b) => a < b ? -1 : a > b ? 1 : 0); }
function lreverse(l) { l.reverse(); }
function ljoin(l, sep) { return l.map(show1).join(sep); }
function crange(n, a, b) {
  a = isNaN(a) ? 1 : Math.min(n + 1, Math.floor(Math.max(1, a)));
  b = isNaN(b) ? n : Math.max(0, Math.floor(Math.min(n, b)));
  return a > b ? [0, 0] : [a - 1, b];
}
// ---- small helpers for the shorter ways to write things ----
// passwords, slow on purpose: 6 rounds of 100,000, each starting from the last one's answer
async function $slow(p, salt, rounds) {
  const te = new TextEncoder();
  let k = te.encode(p);
  for (let i = 0; i < rounds; i++) {
    const key = await crypto.subtle.importKey("raw", k, "PBKDF2", false, ["deriveBits"]);
    k = new Uint8Array(await crypto.subtle.deriveBits({ name: "PBKDF2", hash: "SHA-256", salt: te.encode(salt), iterations: 100000 }, key, 256));
  }
  return [...k].map(b => b.toString(16).padStart(2, "0")).join("");
}
async function stretch(p, salt, line) {
  if (!globalThis.crypto || !crypto.subtle) die(line, "`stretch` only works on a safe address.", "open the page with https://  or on this computer with http://localhost");
  return $slow(p, salt, 6);
}
function times_text(t, n) { return t.repeat(Math.max(0, Math.min(1e7, Math.floor(n)))); }
function lplaces(l) { return l.map((_, i) => i + 1); }
function lw_pull(l, i, line) { lget(l, i, line); return l.splice(i - 1, 1)[0]; }
function lw_put(l, i, x) { l.splice(Math.min(Math.max(i, 1) - 1, l.length), 0, x); }
function seed(n) {
  let s = Math.floor(n * 2654435761) >>> 0;
  Math.random = () => { s = (s + 0x6D2B79F5) >>> 0; let t = Math.imul(s ^ (s >>> 15), 1 | s); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
}
const $was = new Map();
function lw_changed(id, now) { const was = $was.get(id); $was.set(id, now); return was !== undefined && was !== now; }
const $pipes = new Map();
function lw_pipe_put(n, x) { if (!$pipes.has(n)) $pipes.set(n, []); $pipes.get(n).push(x); }
function lw_pipe_next(n) { return ($pipes.get(n) || []).shift() ?? ""; }
function lw_pipe_size(n) { return ($pipes.get(n) || []).length; }
function lw_show(t, look) {
  const kind = look[0], rest = look.slice(1), size = Number(rest) || 0, len = [...t].length, gap = Math.max(0, size - len);
  if (kind === ">") return " ".repeat(gap) + t;
  if (kind === "<") return t + " ".repeat(gap);
  if (kind === "^") return " ".repeat(Math.floor(gap / 2)) + t + " ".repeat(gap - Math.floor(gap / 2));
  const x = Number(t);
  if (t.trim() === "" || Number.isNaN(x)) return t;
  const fixed = (x, d) => round_to(x, d).toFixed(d);
  if (kind === ",") return (rest === "" ? numtxt(x) : fixed(x, size)).replace(/^(-?)(\d+)/, (_, s, d) => s + d.replace(/\B(?=(\d{3})+$)/g, ","));
  if (kind === "%") return fixed(x * 100, size) + "%";
  if (kind === "x") return Math.trunc(x).toString(16);
  if (kind === "b") return Math.trunc(x).toString(2);
  if (kind === "o") return Math.trunc(x).toString(8);
  if (kind === "0" && rest !== "") { const s = numtxt(x), m = s.startsWith("-"); return (m ? "-" : "") + (m ? s.slice(1) : s).padStart(Number(look) - (m ? 1 : 0), "0"); }
  return fixed(x, Number(look));
}
function lpart(l, a, b) { const [s, e] = crange(l.length, a, b); return l.slice(s, e); }
function tpart(t, a, b) { const c = Array.from(t); const [x, y] = crange(c.length, a, b); return c.slice(x, y).join(""); }

// ---- dictionaries ----
function dget(d, k, line) {
  if (!d.has(k)) die(line, "This dictionary has nothing called \"" + k + "\".", "check first, like: if ages has \"" + k + "\"");
  return d.get(k);
}
function dset(d, k, v) { d.set(k, v); }
function dhas(d, k) { return d.has(k); }
function dremove(d, k) { d.delete(k); }
function dkeys(d) { return [...d.keys()]; }
function dtxt(d) { return "{" + [...d].map(([k, v]) => k + ": " + show1(v)).join(", ") + "}"; }

// ---- things + try ----
function thf(o, line) {
  if (!o) die(line, "This thing was never made.", "make it first, like: p = player(\"Sam\", 100)");
  return o;
}
function problemText(e) { return e instanceof LakErr ? e.message : String(e && e.message || e || "something went wrong"); }
function ltxt(l) { return "[" + l.map(show1).join(", ") + "]"; }
function spot(i, n, line, what) {
  if (!Number.isInteger(i) || i < 1 || i > n) {
    if (n === 0) die(line, "This " + what + " is empty, so there's no number " + numtxt(i) + ".", "put something in it first.");
    die(line, "This " + what + " has " + n + " thing" + (n === 1 ? "" : "s") + ", so there's no number " + numtxt(i) + ".", "use a whole number from 1 up to " + n + ".");
  }
  return i - 1;
}
function lget(l, i, line) { return l[spot(i, l.length, line, "list")]; }
function lset(l, i, x, line) { l[spot(i, l.length, line, "list")] = x; }
function lpush(l, x) { l.push(x); }
function lremove(l, x) { const p = $where(l, x); if (p >= 0) l.splice(p, 1); }
function lhas(l, x) { return $where(l, x) >= 0; }
function ltake(l, i, line) { return l.splice(spot(i, l.length, line, "list"), 1)[0]; }
function linsert(l, i, x, line) { l.splice(spot(i, l.length + 1, line, "list"), 0, x); }
function lsort_by(l, keys, down) {
  const o = keys.map((k, i) => i).sort((a, b) => (keys[a] < keys[b] ? -1 : keys[a] > keys[b] ? 1 : 0) * (down ? -1 : 1));
  const old = l.slice();
  o.forEach((i, n) => l[n] = old[i]);
}
// copy(x): lists inside are copied too, things inside stay the same things
const dup = x => Array.isArray(x) ? x.map(dup) : x instanceof Map ? new Map([...x].map(([k, v]) => [k, dup(v)])) : x;
function dup_thing(o, line) { thf(o, line); const c = {}; for (const k of Object.keys(o)) c[k] = dup(o[k]); return c; }
function lgrid(w, h, v, line) {
  if (!(w >= 0 && h >= 0 && w * h <= 1e8)) die(line, "`grid` needs how many across and how many down.", "like: grid(8, 8, 0)");
  return Array.from({ length: Math.trunc(w) }, () => Array.from({ length: Math.trunc(h) }, () => dup(v)));
}
const tan_deg = a => Math.tan(a * Math.PI / 180);
function code_of(s, line) { return s.length ? s.codePointAt(0) : die(line, "This text is empty, so it has no first letter.", "check it first, like: if length(word) > 0"); }
function letter_of(n, line) {
  if (!Number.isInteger(n) || n < 0 || n > 0x10ffff || (n >= 0xd800 && n < 0xe000)) die(line, "There's no letter number " + numtxt(n) + ".", "use a whole number, like: letter(65)");
  return String.fromCodePoint(n);
}
function lpick(l, line) {
  if (!l.length) die(line, "You can't pick from an empty list.", "add something to it first, like: add \"Sam\" to names");
  return l[rnd(0, l.length - 1)];
}
function tget(s, i, line) { const c = Array.from(s); return c[spot(i, c.length, line, "text")]; }

// ---- files: kept in the browser's storage ----
const FKEY = "lakerek:" + (globalThis.$SITE ? "" : location.pathname) + ":"; // the pages of one website share what they save
function fsave(p, s, line) {
  try { localStorage.setItem(FKEY + p, s); }
  catch (e) { die(line, "I couldn't save to \"" + p + "\" (the browser said no).", "the browser's storage may be full or turned off."); }
}
function fload(p) { return (localStorage.getItem(FKEY + p) || "").replace(/[\r\n]+$/, ""); }
function fappend(p, s, line) { fsave(p, (localStorage.getItem(FKEY + p) || "") + s + "\n", line); }
function freadlines(p) { return (localStorage.getItem(FKEY + p) || "").split(/\r?\n/).filter(l => l.trim() !== ""); }

// ---- sounds ----
let $ac = null;
function audio() {
  if (!$ac) { try { $ac = new (window.AudioContext || window.webkitAudioContext)(); } catch (e) { return null; } }
  if ($ac.state === "suspended") $ac.resume();
  return $ac;
}
async function sound(freq, secs) {
  flushOut();
  if (!(freq >= 37 && freq <= 32767 && secs > 0)) return;
  const ac = audio();
  if (ac) {
    const o = ac.createOscillator(), gn = ac.createGain();
    o.type = "triangle";
    o.frequency.value = freq;
    gn.gain.value = 0.15;
    gn.gain.setTargetAtTime(0, ac.currentTime + secs - 0.02, 0.01);
    o.connect(gn).connect(ac.destination);
    o.start();
    o.stop(ac.currentTime + secs);
  }
  await sleep(secs * 1000);
  $last = performance.now();
}
function beep() { return sound(880, 0.15); }

// ---- game window: a canvas ----
const $canvas = document.getElementById("lak-canvas");
let $ctx = null, $W = 0, $H = 0;
let $pen = [255, 255, 255];
const KEYS = new Set();
let $mx = 0, $my = 0, $lb = false, $rb = false;

function w_window(w, h, title, line) {
  if ($ctx) die(line, "A window is already open.", "only use window(...) once, before your loop.");
  $W = Math.floor(Math.max(50, w)); $H = Math.floor(Math.max(50, h));
  $canvas.width = $W; $canvas.height = $H;
  $canvas.hidden = false;
  document.title = title;
  $ctx = $canvas.getContext("2d", { willReadFrequently: true });
  $ctx.textBaseline = "top";
  $ctx.lineCap = "round";
  $ctx.font = "600 22px 'Segoe UI', system-ui, sans-serif";
  $ctx.fillStyle = "#000";
  $ctx.fillRect(0, 0, $W, $H);
  $inputs();
}
// keys and mouse, for window and bigscreen
function $inputs() {
  $canvas.focus();
  const key = e => {
    const k = e.key;
    if (k === "ArrowLeft") return "left";
    if (k === "ArrowRight") return "right";
    if (k === "ArrowUp") return "up";
    if (k === "ArrowDown") return "down";
    if (k === " " || k === "Spacebar") return "space";
    if (k === "Enter") return "enter";
    if (k === "Escape") return "escape";
    if (k === "Shift") return "shift";
    if (k === "Control") return "ctrl";
    if (k === "Alt" || k === "Tab" || k === "Backspace") return k.toLowerCase();
    if (e.code && /^Key[A-Z]$/.test(e.code)) return e.code.slice(3).toLowerCase();
    if (e.code && /^Digit[0-9]$/.test(e.code)) return e.code.slice(5);
    return k.length === 1 ? k.toLowerCase() : k;
  };
  window.addEventListener("keydown", e => {
    if (e.target && e.target.tagName === "INPUT") return;
    audio();
    const k = key(e);
    KEYS.add(k);
    if (!e.repeat || k === "backspace") $taps.add(k);
    if (e.key.length === 1 && !e.ctrlKey && !e.metaKey) $typing += e.key;
    if (["left", "right", "up", "down", "space"].includes(k) || $big && (["tab", "alt", "backspace", "/", "'"].includes(k) || e.ctrlKey && /^[adsefqzr]$/.test(k))) e.preventDefault();
  });
  window.addEventListener("keyup", e => KEYS.delete(key(e)));
  window.addEventListener("blur", () => { KEYS.clear(); $lb = $rb = false; });
  const pos = e => {
    const r = $canvas.getBoundingClientRect();
    $mx = (e.clientX - r.left) * ($W / r.width);
    $my = (e.clientY - r.top) * ($H / r.height);
  };
  $canvas.addEventListener("pointermove", pos);
  $canvas.addEventListener("pointerdown", e => {
    pos(e); audio(); $canvas.focus();
    if (e.button === 2) $rb = true; else if (e.button === 0) $lb = true;
    $taps.add($clicks[e.button] || "");
    e.preventDefault();
  });
  window.addEventListener("pointerup", e => { if (e.button === 2) $rb = false; else if (e.button === 0) $lb = false; });
  $canvas.addEventListener("contextmenu", e => e.preventDefault());
}
function needWin(line) {
  if (!$ctx) die(line, "There's no window yet.", "open one first, near the top of your program, like: window(400, 300)");
}
const COLS = {
  red: [235, 60, 60], green: [60, 200, 90], blue: [60, 120, 240], yellow: [250, 220, 60], orange: [250, 150, 40],
  purple: [160, 90, 230], pink: [250, 130, 190], white: [255, 255, 255], black: [0, 0, 0], gray: [140, 140, 140],
  grey: [140, 140, 140], cyan: [60, 220, 230], brown: [140, 90, 50], darkgreen: [30, 120, 50], darkgray: [80, 80, 85],
  darkgrey: [80, 80, 85], sky: [120, 190, 250], sand: [230, 210, 140],
};
function w_color(name, line) {
  const n = name.trim().toLowerCase();
  if (COLS[n]) { $pen = COLS[n]; return; }
  if (/^#[0-9a-f]{6}$/.test(n)) { const v = parseInt(n.slice(1), 16); $pen = [v >> 16, (v >> 8) & 255, v & 255]; return; }
  die(line, "I don't know the colour \"" + name + "\".", "use one of: red, green, darkgreen, blue, sky, yellow, orange, purple, pink, white, black, gray, darkgray, cyan, brown, sand. Or a colour code like \"#ff8800\".");
}
function css() { return "rgb(" + $pen[0] + "," + $pen[1] + "," + $pen[2] + ")"; }
function w_circle(x, y, r, line) {
  needWin(line); flush3d();
  $ctx.fillStyle = css();
  $ctx.beginPath(); $ctx.arc(x, y, Math.max(0, r), 0, Math.PI * 2); $ctx.fill();
}
function w_box(x, y, w, h, line) { needWin(line); flush3d(); $ctx.fillStyle = css(); $ctx.fillRect(x, y, w, h); }
function w_line(x1, y1, x2, y2, line) {
  needWin(line); flush3d();
  $ctx.strokeStyle = css(); $ctx.lineWidth = 3;
  $ctx.beginPath(); $ctx.moveTo(x1, y1); $ctx.lineTo(x2, y2); $ctx.stroke();
}
function w_write(x, y, s, line) { needWin(line); flush3d(); $ctx.fillStyle = css(); $ctx.fillText(s, x, y); }
function w_clear() {
  if (!$ctx) { term_clear(); return; }
  CUBES.length = SHAPES.length = 0; $spin = [0, 0];
  $ctx.fillStyle = "#000";
  $ctx.fillRect(0, 0, $W, $H);
}
async function w_show(line) {
  flushOut();
  needWin(line);
  flush3d();
  $newTurn();
  if ($big) { // a big game counts real time itself, so it can use every picture the screen can show
    const at = await new Promise(r => requestAnimationFrame(r));
    if ($picAt) $picGap = Math.max(at - $picAt, 0) / 1000;
    $picAt = at;
    $shown = $last = performance.now();
    if ($live) $step();
    return;
  }
  // at most 60 pictures a second, like the exe (fast screens would make games run too fast)
  do { await new Promise(r => requestAnimationFrame(r)); } while (performance.now() - $shown < 15);
  $shown = $last = performance.now();
  if ($live) $step();
}
let $shown = 0, $picAt = 0, $picGap = 1 / 60;
async function w_frame(line) {
  if ($ctx) { await w_show(line); w_clear(); }
  else await tick();
}
const KEYNAMES = ["left", "right", "up", "down", "space", "enter", "escape", "esc", "shift", "tab", "ctrl", "alt", "backspace"];
function w_key(name, line) {
  let n = name.trim().toLowerCase();
  if (!(KEYNAMES.includes(n) || /^[a-z0-9]$/.test(n))) die(line, "I don't know the key \"" + name + "\".", "use a letter like \"a\", a digit, or: left, right, up, down, space, enter, escape, shift, tab, ctrl, alt, backspace");
  if (n === "esc") n = "escape";
  needWin(line);
  return KEYS.has(n);
}
function w_mousex(line) { needWin(line); return Math.floor($mx); }
function w_mousey(line) { needWin(line); return Math.floor($my); }
function w_click(line) { needWin(line); return $lb; }
function w_rclick(line) { needWin(line); return $rb; }

// ---- 3D: camera + cubes, drawn all at once with a depth buffer ----
const CUBES = [];
let CAM = [0, 0, 0, 0, 0];
let $zb = null, $img = null, $px = null, $near = 8, $far = 16;
function w_camera(x, y, z, turn, look, line) { needWin(line); CAM = [x, y, z, turn, Math.max(-89, Math.min(89, look))]; }
function w_cube(x, y, z, line) { needWin(line); CUBES.push([Math.floor(x), Math.floor(y), Math.floor(z), $pen[0], $pen[1], $pen[2]]); }
const ckey = (x, y, z) => ((x + 512) * 1024 + (y + 512)) * 1024 + (z + 512);
const DIRS = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
const SHADE = [0.80, 0.80, 1.0, 0.5, 0.64, 0.64];
const QUAD = [[0, 0], [1, 0], [1, 1], [0, 1]];
function flush3d() {
  if (!$ctx || !(CUBES.length || SHAPES.length)) return;
  if (drawGl()) { CUBES.length = SHAPES.length = 0; return; }
  const [FOG_NEAR, FOG_FAR] = [$near, $far] = fogNow();
  const sw = $W, sh = $H, n = sw * sh;
  if (!$zb || $zb.length !== n) $zb = new Float32Array(n); else $zb.fill(0);
  $img = $ctx.getImageData(0, 0, sw, sh);
  $px = new Uint32Array($img.data.buffer);
  const set = new Set();
  for (const c of CUBES) set.add(ckey(c[0], c[1], c[2]));
  const [cx, cy, cz, turn, look] = CAM;
  const syw = Math.sin(turn * Math.PI / 180), cyw = Math.cos(turn * Math.PI / 180);
  const sp = Math.sin(look * Math.PI / 180), cp = Math.cos(look * Math.PI / 180);
  const f = (sh / 2) / Math.tan(35 * Math.PI / 180);
  const hw = sw / 2, hh = sh / 2, tanx = hw / f, tany = hh / f;
  const tr = (x, y, z, o) => {
    x -= cx; y -= cy; z -= cz;
    const x2 = x * cyw - z * syw, z2 = x * syw + z * cyw;
    o[0] = x2; o[1] = y * cp - z2 * sp; o[2] = y * sp + z2 * cp;
  };
  const m = [0, 0, 0], t = [0, 0, 0];
  const NEAR = 0.05;
  for (const cube of CUBES) {
    const [bx, by, bz, r0, g0, b0] = cube;
    tr(bx + 0.5, by + 0.5, bz + 0.5, m);
    if (m[2] < -0.9 || m[2] > FOG_FAR + 1) continue;
    if (Math.abs(m[0]) > (m[2] + 1.8) * tanx || Math.abs(m[1]) > (m[2] + 1.8) * tany) continue;
    for (let k = 0; k < 6; k++) {
      const d = DIRS[k];
      if (set.has(ckey(bx + d[0], by + d[1], bz + d[2]))) continue;
      const facing = k === 0 ? cx > bx + 1 : k === 1 ? cx < bx : k === 2 ? cy > by + 1 : k === 3 ? cy < by : k === 4 ? cz > bz + 1 : cz < bz;
      if (!facing) continue;
      const side = k % 2 === 0 ? 1 : 0, ax = k >> 1;
      const poly = [];
      for (const [u, v] of QUAD) {
        if (ax === 0) tr(bx + side, by + u, bz + v, t);
        else if (ax === 1) tr(bx + u, by + side, bz + v, t);
        else tr(bx + u, by + v, bz + side, t);
        poly.push([t[0], t[1], t[2], u, v]);
      }
      const out = [];
      for (let i = 0; i < 4; i++) {
        const a = poly[i], b = poly[(i + 1) % 4];
        if (a[2] >= NEAR) out.push(a);
        if ((a[2] >= NEAR) !== (b[2] >= NEAR)) {
          const s = (NEAR - a[2]) / (b[2] - a[2]);
          out.push([a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s, NEAR, a[3] + (b[3] - a[3]) * s, a[4] + (b[4] - a[4]) * s]);
        }
      }
      if (out.length < 3) continue;
      const sh2 = SHADE[k];
      const base = [r0 * sh2, g0 * sh2, b0 * sh2];
      const pts = out.map(p => { const iz = 1 / p[2]; return [hw + p[0] * iz * f, hh - p[1] * iz * f, iz, p[3] * iz, p[4] * iz]; });
      for (let i = 1; i < pts.length - 1; i++) raster(sw, sh, pts[0], pts[i], pts[i + 1], base);
    }
  }
  shapesByHand(sw, sh, tr, f);
  CUBES.length = SHAPES.length = 0;
  $ctx.putImageData($img, 0, 0);
}
function raster(sw, sh, a, b, c, base) {
  const area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
  if (Math.abs(area) < 1e-9) return;
  const minx = Math.max(0, Math.floor(Math.min(a[0], b[0], c[0])));
  const maxx = Math.min(sw - 1, Math.ceil(Math.max(a[0], b[0], c[0])));
  const miny = Math.max(0, Math.floor(Math.min(a[1], b[1], c[1])));
  const maxy = Math.min(sh - 1, Math.ceil(Math.max(a[1], b[1], c[1])));
  if (maxx < minx || maxy < miny) return;
  const inv = 1 / area, zb = $zb, px = $px;
  const FOG_NEAR = $near, span = 1 / ($far - $near);
  for (let y = miny; y <= maxy; y++) {
    const py = y + 0.5;
    for (let x = minx; x <= maxx; x++) {
      const pxf = x + 0.5;
      const w0 = ((c[0] - b[0]) * (py - b[1]) - (c[1] - b[1]) * (pxf - b[0])) * inv;
      const w1 = ((a[0] - c[0]) * (py - c[1]) - (a[1] - c[1]) * (pxf - c[0])) * inv;
      const w2 = 1 - w0 - w1;
      if (w0 < 0 || w1 < 0 || w2 < 0) continue;
      const iz = w0 * a[2] + w1 * b[2] + w2 * c[2];
      const i = y * sw + x;
      if (iz <= zb[i]) continue;
      zb[i] = iz;
      const z = 1 / iz;
      const u = (w0 * a[3] + w1 * b[3] + w2 * c[3]) * z;
      const v = (w0 * a[4] + w1 * b[4] + w2 * c[4]) * z;
      const e = Math.min(u, 1 - u, v, 1 - v);
      const edge = e < 0.04 ? 0.72 : 1;
      let fog = (z - FOG_NEAR) * span;
      fog = fog < 0 ? 0 : fog > 1 ? 1 : fog;
      const k = edge * (1 - fog);
      const r = Math.min(255, base[0] * k + 120 * fog) | 0;
      const g = Math.min(255, base[1] * k + 190 * fog) | 0;
      const bl = Math.min(255, base[2] * k + 250 * fog) | 0;
      px[i] = 0xff000000 | (bl << 16) | (g << 8) | r;
    }
  }
}

// ---- Python, running in the page (Pyodide) ----
let PYO = null, PB = null, POP = null;
const PIP = { cv2: "opencv-python", PIL: "pillow", sklearn: "scikit-learn", yaml: "pyyaml", bs4: "beautifulsoup4", dateutil: "python-dateutil", skimage: "scikit-image" };
async function pyBoot(mods) {
  const note = document.createElement("div");
  note.className = "dim";
  note.textContent = "Loading Python...";
  $outEl.appendChild(note);
  await new Promise((res, rej) => {
    const s = document.createElement("script");
    s.src = "https://cdn.jsdelivr.net/pyodide/v0.29.3/full/pyodide.js";
    s.onload = res;
    s.onerror = () => rej(new LakErr(0, "I couldn't load Python. This page needs internet the first time, to load it.", "check your internet, then reload the page."));
    document.head.appendChild(s);
  });
  PYO = await loadPyodide({ stdout: s => say(s), stderr: s => say(s) });
  const roots = [...new Set(mods.map(m => m.split(".")[0]))];
  note.textContent = "Loading " + roots.join(", ") + "...";
  const quiet = { messageCallback: () => {} };
  try { await PYO.loadPackagesFromImports(roots.map(m => "import " + m).join("\n"), quiet); } catch (e) {}
  const find = PYO.runPython("import importlib.util\nlambda m: importlib.util.find_spec(m) is not None");
  const missing = roots.filter(m => !find(m));
  if (missing.length) {
    try {
      await PYO.loadPackage("micropip", quiet);
      const mp = PYO.pyimport("micropip");
      for (const m of missing) { try { await mp.install(PIP[m] || m); } catch (e) {} }
    } catch (e) {}
  }
  PB = PYO.pyimport("builtins");
  POP = PYO.pyimport("operator");
  note.remove();
}
function pyFail(e, line) {
  if (e instanceof LakErr) throw e;
  const lines = String(e && e.message || e).trim().split("\n");
  const last = lines[lines.length - 1];
  const name = (e && e.type) || (last.split(":")[0] || "Error");
  const fixes = {
    ModuleNotFoundError: "this library can't run in a browser page. Libraries made only of Python code, and the big ones like numpy and pandas, work. For the rest, make an exe instead:  lakerek build file.lak",
    AttributeError: "check the spelling of the word after the dot. Capital letters matter in Python names.",
    TypeError: "check the inputs you gave it: how many there are, and what kind they are.",
    ValueError: "one of the inputs is the right kind of thing, but a value it can't use.",
    ZeroDivisionError: "make sure you never divide by 0.",
  };
  die(line, "Python said: " + last, fixes[name] || "");
}
function toPy(x) {
  if (Array.isArray(x)) return PYO.toPy(x);
  return x === null ? undefined : x;
}
function py_import(name, line) { try { return PYO.pyimport(name); } catch (e) { pyFail(e, line); } }
function py_get(o, name, line) { try { return PB.getattr(toPy(o), name); } catch (e) { pyFail(e, line); } }
function py_call(f, args, line) {
  flushOut();
  try {
    if (typeof f !== "function") die(line, "Python said: TypeError: this can't be called", "only use ( ) after a Python function.");
    return f(...args.map(toPy));
  } catch (e) { pyFail(e, line); }
}
function py_num(x) { return x; }
function py_txt(s) { return s; }
function py_bool(b) { return b; }
function py_lst(l) { return PYO.toPy(l); }
function py_f(o, line) { if (typeof o === "number") return o; try { return PB.float(toPy(o)); } catch (e) { pyFail(e, line); } }
function py_s(o) {
  if (o === null || o === undefined) return "nothing";
  if (typeof o === "string") return o;
  try { return PB.str(toPy(o)); } catch (e) { return "?"; }
}
function py_truth(o, line) { if (o === null || o === undefined) return false; try { return PB.bool(toPy(o)); } catch (e) { pyFail(e, line); } }
const PYOPS = { "+": "add", "-": "sub", "*": "mul", "/": "truediv", "%": "mod" };
function py_op(op, x, y, line) { try { return POP[PYOPS[op]](toPy(x), toPy(y)); } catch (e) { pyFail(e, line); } }
function py_neg(x, line) { try { return POP.neg(toPy(x)); } catch (e) { pyFail(e, line); } }
function py_cmp(k, x, y, line) { try { return POP[["lt", "le", "eq", "ne", "gt", "ge"][k]](toPy(x), toPy(y)); } catch (e) { pyFail(e, line); } }

// ---- pause: show every variable, wait for the Continue button ----
async function dbg_pause(line, locals) {
  flushOut();
  const add = (cls, text) => { const s = document.createElement("span"); if (cls) s.className = cls; s.textContent = text; $outEl.appendChild(s); };
  add("fix", "-- paused at " + (WHERE[line - 1] || "line " + line) + " --\n");
  if (locals.length) { add("dim", "  in this function:\n"); for (const [n, v] of locals) add("", "    " + n + " = " + v + "\n"); }
  add("dim", "  shared:\n");
  for (const [k, v] of Object.entries(g)) add("", "    " + k.slice(2) + " = " + (typeof v === "string" ? JSON.stringify(v) : show1(v)) + "\n");
  const b = document.createElement("button");
  b.textContent = "Continue";
  $outEl.appendChild(b);
  b.focus();
  await new Promise(r => b.addEventListener("click", r));
  b.remove();
  $last = performance.now();
}

// ---- starting + mistakes while running ----
let showProblem = $showProblem;
function $showProblem(e) {
  if (globalThis.$SITE) {
    // visitors of a website get a short note; the details are for whoever makes it
    console.error(e instanceof LakErr ? e.message + (e.fix ? " " + e.fix : "") + " (" + (WHERE[e.line - 1] || "line " + e.line) + ")" : e);
    return;
  }
  flushOut();
  const add = (cls, text) => { const s = document.createElement("span"); if (cls) s.className = cls; s.textContent = text; $outEl.appendChild(s); };
  if (e instanceof LakErr) {
    // inside one of Lakerek's own words, the line to show is the one that used it
    while (e.line > SRC.length && SRC.length && $cs.length) e.line = $cs.pop();
    add("err", "\nProblem while running" + (e.line ? ", " + (WHERE[e.line - 1] || "line " + e.line) : "") + "\n");
    const src = SRC[e.line - 1];
    if (src !== undefined) { add("dim", "  " + (WHERE.length ? "   " : String(e.line).padStart(3)) + " | "); add("err", src.trim() + "\n"); }
    add("", "  " + e.message + "\n");
    if (e.fix) { add("fix", "  What to do: "); add("", e.fix + "\n"); }
    if ($cs.length) {
      add("dim", "  How it got there:\n");
      $cs.slice().reverse().slice(0, 6).forEach(l => { add("dim", "    " + (WHERE[l - 1] || "line " + l).padEnd(9) + "| "); add("", (SRC[l - 1] || "").trim() + "\n"); });
      if ($cs.length > 6) add("dim", "    ... and " + ($cs.length - 6) + " more\n");
    }
  } else {
    add("err", "\nLakerek had a problem running this page (a Lakerek bug, not yours):\n");
    add("", "  " + (e && e.stack || e) + "\n");
  }
  window.scrollTo(0, document.body.scrollHeight);
}
async function lakStart(run, mods) {
  try {
    if (mods.length) await pyBoot(mods);
    if (LIVE.length) await $liveBoot();
    $last = performance.now();
    await run();
    if ($live) { await $sendAll(); $done = true; $calm(); }
    if ($page) await $draw();
  } catch (e) {
    if (e !== $HALT) showProblem(e);
  }
  flushOut();
  flush3d();
}
