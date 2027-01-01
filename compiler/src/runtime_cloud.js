// ---- the cloud: what a server program needs when it runs on Cloudflare (made with  lakerek cloud) ----
// One copy of the program answers everybody, one visitor at a time, like  serve  does on a computer.
// Its files are kept in the storage that comes with it, so nothing is lost when it goes to sleep.
const $sql = $ctx.storage.sql;
$sql.exec("CREATE TABLE IF NOT EXISTS files (name TEXT, part INTEGER, body TEXT, PRIMARY KEY (name, part))");
$sql.exec("CREATE TABLE IF NOT EXISTS mail (id INTEGER PRIMARY KEY, person TEXT, subject TEXT, body TEXT, tries INTEGER, at INTEGER)");
$sql.exec("CREATE TABLE IF NOT EXISTS seen (who TEXT, at INTEGER)");
const $page = null, $drawing = false;
function flush3d() { }

// print goes to the program's log
function say(s) { console.log(s.replace(/\x1b\[\d+m/g, "")); }
function flushOut() { }
function term_clear() { }
function colour(code, s) { return s; }
function speak() { }
function beep() { }
async function sound() { }
function ask(p, line) { die(line || 0, "There's nobody to ask in the cloud.", "get answers from a page or an address instead, like: when post \"/hello\" name"); }
const askInt = ask;
async function dbg_pause() { }

// ---- files ----
const $files = new Map();
const $SIZE = 400000; // letters in one piece, so a small change to a big file only saves the last piece
// small files stay in memory, big ones (photos, 3D files) are only read when somebody asks for them
const $BIG = 150000;
for (const r of [...$sql.exec("SELECT name, SUM(LENGTH(body)) AS n FROM files GROUP BY name")]) $files.set(r.name, r.n > $BIG ? null : $whole(r.name));
function $whole(name) { let s = ""; for (const r of $sql.exec("SELECT body FROM files WHERE name = ? ORDER BY part", name)) s += r.body; return s; }
const $kept = name => { const s = $files.get(name); return s === null ? $whole(name) : s; };
function $path(p) {
  const out = [];
  for (const x of p.replace(/\\/g, "/").split("/")) if (x === "..") out.pop(); else if (x && x !== ".") out.push(x);
  return out.join("/");
}
function $pieces(s) {
  const out = [];
  for (let i = 0; i < s.length;) {
    let e = Math.min(i + $SIZE, s.length);
    const c = s.charCodeAt(e - 1);
    if (e < s.length && c >= 0xd800 && c < 0xdc00) e--; // never cut one letter in half
    out.push(s.slice(i, e));
    i = e;
  }
  return out.length ? out : [""];
}
const $read = p => {
  p = $path(p);
  if ($files.has(p)) return $kept(p);
  // the same file can be asked for from another folder:  public/x  and  shop/public/x
  const k = Object.keys($PACKED).filter(k => p === k || p.endsWith("/" + k)).sort((a, b) => b.length - a.length)[0];
  return k === undefined ? null : $PACKED[k];
};
function fsave(p, s, line) {
  const name = $path(p), old = $kept(name);
  if (!name) die(line, "A file needs a name.", "like: save(\"score.txt\", 120)");
  if (old === s) return;
  const now = $pieces(s), was = old === undefined ? [] : $pieces(old);
  now.forEach((x, i) => { if (x !== was[i]) $sql.exec("INSERT OR REPLACE INTO files (name, part, body) VALUES (?, ?, ?)", name, i, x); });
  if (was.length > now.length) $sql.exec("DELETE FROM files WHERE name = ? AND part >= ?", name, now.length);
  $files.set(name, s.length > $BIG ? null : s);
}
function fload(p) { return ($read(p) || "").replace(/[\r\n]+$/, ""); }
function fappend(p, s, line) { fsave(p, ($read(p) || "") + s + "\n", line); }
function freadlines(p) { return ($read(p) || "").split(/\r?\n/).filter(l => l.trim() !== ""); }
function file_exists(p) {
  const n = $path(p);
  if ($read(p) !== null) return true;
  return [...$files.keys(), ...Object.keys($PACKED)].some(f => f.startsWith(n + "/"));
}
function files_in(p) {
  const n = $path(p), at = n ? n + "/" : "", out = new Set();
  for (const f of [...$files.keys(), ...Object.keys($PACKED)]) if (f.startsWith(at) && f !== "$salt") out.add(f.slice(at.length).split("/")[0]);
  return [...out].sort();
}
function setting(n, ready, line) { const v = $env[n]; return typeof v === "string" ? v : ready !== "\u0001" ? ready : die(line, `There's no setting called "${n}".`, `add it once with:  lakerek secret yourfile.lak ${n}`); }
function log_to() {}
function env_get(n) { const v = $env[n]; return typeof v === "string" ? v : ""; }

// ---- time: clocks in the cloud are set to London without summer time, so use yours ----
const $local = () => new Date(Date.now() + $ZONE * 60000).toISOString();
function today_txt() { return $local().slice(0, 10); }
function time_txt() { return $local().slice(11, 16); }

// ---- waiting, and jobs made with  start ----
const $HALT = { halt: true };
let $waits = [];
function $job(p) { p.catch(e => { if (e !== $HALT) $report(e, "in a job made with `start`"); }); }
async function $waitJobs() { }
async function tick() { $n = 2000; }
function $stuck() {
  $n = 0;
  throw new LakErr(0, "A loop has gone round a billion times without stopping.", "check its `loopend if` line can really happen.");
}
async function wait(sec) {
  if (!(sec > 0)) return;
  if (sec <= 20) return new Promise(r => setTimeout(r, sec * 1000));
  // a long wait lets the program sleep; an alarm wakes it up
  await new Promise(go => { $waits.push({ at: Date.now() + sec * 1000, go }); $wake(); });
}
function $wake() {
  const m = [...$sql.exec("SELECT MIN(at) AS at FROM mail")][0].at;
  const at = Math.min(m === null ? Infinity : m, ...$waits.map(w => w.at));
  if (at < Infinity) $ctx.storage.setAlarm(Math.max(at, Date.now()));
}
async function $alarm() {
  await $post();
  const now = Date.now(), due = $waits.filter(w => w.at <= now + 500);
  $waits = $waits.filter(w => !due.includes(w));
  for (const w of due) w.go();
  await new Promise(r => setTimeout(r, 0));
  $wake();
}

// ---- passwords: the same steps as on a computer, done by the machine's own fast code ----
const $same = (a, b) => { let d = a.length ^ b.length; for (let i = 0; i < a.length; i++) d |= a.charCodeAt(i) ^ b.charCodeAt(i); return d === 0; };
async function lock_pass(p, line) { const salt = secret(22, line); return "lock2.6." + salt + "." + await $slow(p, salt, 6); }
async function unlocks(p, locked) {
  const [kind, n, salt, mark] = locked.trim().split(".");
  if (kind !== "lock2" || !(n > 0 && n <= 50) || !mark) return false;
  return $same(await $slow(p, salt, +n), mark);
}

// ---- the robot check (Cloudflare Turnstile) ----
async function is_human(token, line) {
  const key = env_get("ROBOT_SECRET");
  if (!key) die(line, "The robot check needs its secret.", "add it once with:  lakerek secret yourfile.lak ROBOT_SECRET");
  if (!token || token.length > 2048) return false;
  try {
    const r = await $letIn(() => fetch("https://challenges.cloudflare.com/turnstile/v0/siteverify", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ secret: key, response: token, remoteip: $ip || undefined }), signal: AbortSignal.timeout(8000) }));
    return (await r.json()).success === true;
  } catch (e) { console.error("The robot check didn't answer: " + e); return false; }
}

// ---- emails: written down first, then sent in the background, and tried again if that fails ----
function send_mail(to, subject, body, line) {
  to = to.trim();
  if (!/^[^\s@<>(),;:\\"]+@[^\s@<>(),;:\\"]+\.[^\s@<>(),;:\\"]+$/.test(to) || to.length > 254) die(line, "\"" + to + "\" isn't an email address.", "it looks like: sam@example.com");
  if (!env_get("EMAIL_USER") || !env_get("EMAIL_PASS")) die(line, "There's no email account to send from.", "add yours once with:  lakerek secret yourfile.lak EMAIL_USER   and   EMAIL_PASS");
  $sql.exec("INSERT INTO mail (person, subject, body, tries, at) VALUES (?, ?, ?, 0, ?)", to, subject, body, Date.now());
  $wake();
}
let $posting = false;
async function $post() {
  if ($posting) return;
  $posting = true;
  try {
    for (const m of [...$sql.exec("SELECT * FROM mail WHERE at <= ? ORDER BY id LIMIT 20", Date.now() + 500)]) {
      try {
        await $smtp(m.person, m.subject, m.body);
        $sql.exec("DELETE FROM mail WHERE id = ?", m.id);
      } catch (e) {
        const n = m.tries + 1;
        console.error("An email didn't go out (try " + n + " of 6): " + e.message);
        if (n >= 6) $sql.exec("DELETE FROM mail WHERE id = ?", m.id);
        else $sql.exec("UPDATE mail SET tries = ?, at = ? WHERE id = ?", n, Date.now() + 60000 * 4 ** n, m.id);
      }
    }
  } finally { $posting = false; }
}
const $b64 = s => { let o = ""; for (const b of new TextEncoder().encode(s)) o += String.fromCharCode(b); return btoa(o); };
const $head = s => { s = s.replace(/[\r\n]+/g, " ").trim(); return /^[\x20-\x7e]*$/.test(s) ? s : "=?UTF-8?B?" + $b64(s) + "?="; };
async function $smtp(to, subject, body) {
  const user = env_get("EMAIL_USER").trim(), pass = env_get("EMAIL_PASS").trim(), server = env_get("EMAIL_SERVER").trim() || "smtp.gmail.com";
  const { connect } = await import("cloudflare:sockets");
  // a pretend mail server on this computer, for trying things out:  EMAIL_SERVER=localhost:2525
  const here = /^(?:localhost|127\.0\.0\.1):(\d+)$/.exec(server);
  const s = connect(here ? { hostname: "127.0.0.1", port: +here[1] } : { hostname: server, port: 465 }, { secureTransport: here ? "off" : "on", allowHalfOpen: false });
  const rd = s.readable.getReader(), wr = s.writable.getWriter(), te = new TextEncoder(), td = new TextDecoder();
  const late = setTimeout(() => s.close().catch(() => { }), 25000);
  let buf = "";
  const step = async (name, line, ...good) => {
    if (line !== null) await wr.write(te.encode(line + "\r\n"));
    for (;;) {
      const m = /^(?:\d{3}-.*\r\n)*(\d{3}) .*\r\n/.exec(buf);
      if (m) { buf = buf.slice(m[0].length); if (!good.includes(+m[1])) throw new Error("the mail server said no at \"" + name + "\" (" + m[1] + ")"); return; }
      const { value, done } = await rd.read();
      if (done) throw new Error("the mail server hung up at \"" + name + "\"");
      buf += td.decode(value, { stream: true });
    }
  };
  try {
    await step("hello", null, 220);
    await step("hello", "EHLO lakerek", 250);
    await step("password", "AUTH PLAIN " + $b64("\0" + user + "\0" + pass), 235);
    await step("from", "MAIL FROM:<" + user + ">", 250);
    await step("to", "RCPT TO:<" + to + ">", 250, 251);
    await step("message", "DATA", 354);
    const name = env_get("EMAIL_NAME");
    await step("message", ["From: " + (name ? $head(name) + " " : "") + "<" + user + ">", "To: <" + to + ">", "Subject: " + $head(subject), "Date: " + new Date().toUTCString().replace("GMT", "+0000"), "Message-ID: <" + crypto.randomUUID() + "@" + user.split("@").pop() + ">", "MIME-Version: 1.0", "Content-Type: text/plain; charset=UTF-8", "Content-Transfer-Encoding: base64", "", $b64(body.replace(/\r?\n/g, "\r\n")).replace(/.{1,76}/g, "$&\r\n") + "."].join("\r\n"), 250);
    await wr.write(te.encode("QUIT\r\n")).catch(() => { });
  } finally { clearTimeout(late); s.close().catch(() => { }); }
}

// ---- answering:  when get "/hello/{name}" ----
class $No extends Error { constructor(code, m) { super(m); this.code = code; } }
let $heads = new Headers(), $given = new Map(), $ip = "", $who = "", $asHtml = false;
const $jar = new Map(), $JSON = "application/json; charset=utf-8";
const $say = (code, m) => ({ code, kind: $JSON, body: JSON.stringify({ problem: m }) });
function refuse(code, m, line) {
  if (!Number.isInteger(code) || code < 400 || code > 599) die(line, "`refuse` can't use the number " + numtxt(code) + ".", "use a number from 400 to 599, like: refuse 404 \"not found\"");
  const e = new LakErr(line, m, "");
  e.code = code;
  throw e;
}
let $q = null;
function web_posted(n) {
  if (!$q) return "";
  let v = $q.body && typeof $q.body === "object" && !Array.isArray($q.body) && Object.hasOwn($q.body, n) ? $q.body[n] : $q.query.get(n);
  if (v === null || v === undefined) return "";
  return (typeof v === "string" ? v : jshow(v)).replace(/[\r\n\t]/g, " ").trim();
}
function w_sent_text() { return $q ? $q.text : ""; }
function web_header(n) { try { return $heads.get(n) || ""; } catch (e) { return ""; } }
function as_html(s) { $asHtml = true; return s; }
// return as_picture(words): what  photo_small  made in the page, sent back as a real picture
const is_photo = s => /^data:image\/(jpeg|png|webp);base64,[A-Za-z0-9+/=]+$/.test(s);
function as_photo(s, line) {
  if (!is_photo(s)) die(line, "That isn't a photo.", "`as_picture` needs the text that  photo_small  gives in a page.");
  return as_html(s);
}
function web_cookie(n) {
  for (const p of web_header("Cookie").split(";")) {
    const i = p.indexOf("=");
    if (i > 0 && p.slice(0, i).trim() === n) try { return decodeURIComponent(p.slice(i + 1).trim()); } catch (e) { return ""; }
  }
  return "";
}
function api_cookie(n, v, days, line) {
  if (!/^[A-Za-z0-9_-]+$/.test(n)) die(line, "A cookie can't be called \"" + n + "\".", "use letters, numbers, _ and - in its name, like: give_cookie \"visit\", key, 30");
  const safe = encodeURIComponent(v).replace(/[!'()*]/g, c => "%" + c.charCodeAt(0).toString(16).toUpperCase());
  if (safe.length > 3500) die(line, "That's too long for a cookie.", "keep the long part in a file, and only a short key in the cookie.");
  $given.set(n, [safe, Math.max(days, 0)]);
}
// counted for each real visitor. What's kept is a scrambled mark, not the visitor's address
let $salt = null;
function api_limit(most, secs, what, line) {
  if (!$salt) {
    $salt = $kept("$salt");
    if (!$salt) { $salt = secret(24, line); fsave("$salt", $salt, line); }
  }
  const now = Date.now(), who = sha256($salt + line + "|" + (what === null ? $who : "=" + what)).slice(0, 32);
  const at = [...$sql.exec("SELECT at FROM seen WHERE who = ? AND at > ? ORDER BY at", who, now - secs * 1000)].map(r => r.at);
  if (at.length < most) {
    $sql.exec("INSERT INTO seen (who, at) VALUES (?, ?)", who, now);
    if (Math.random() < 0.02) $sql.exec("DELETE FROM seen WHERE at < ?", now - 86400000);
    return;
  }
  const w = Math.max(1, Math.ceil(((at[0] === undefined ? now : at[0]) + secs * 1000 - now) / 1000));
  refuse(429, "Slow down. Try again in " + (w > 90 ? Math.ceil(w / 60) + " minutes" : w + " second" + (w === 1 ? "" : "s")) + ".", line);
}
function api_share() { } // those folders went along when the program was put online
const $WHAT = { n: "a number", s: "some text", b: "true or false", l: "a list", d: "a dictionary" };
const $kind = d => d[0] === "t" ? "a " + $THINGS[d[1]][0] + " with " + $THINGS[d[1]][1].map(p => p[0]).join(", ") : $WHAT[d[0]];
// turns what was sent into the kind of value the program expects
function $take(j, d) {
  const no = m => { throw new $No(400, m + ", but it was " + (typeof j === "string" ? JSON.stringify(j) : j === null || j === undefined ? "nothing" : jshow(j))); };
  const inside = (what, f) => { try { return f(); } catch (e) { if (e instanceof $No) e.message = "has a mistake: " + what + " " + e.message; throw e; } };
  const obj = j && typeof j === "object" && !Array.isArray(j);
  switch (d[0]) {
    case "n": {
      if (typeof j === "number") return j;
      const x = typeof j === "string" && NUM_RE.test(j.trim()) ? parseFloat(j) : NaN;
      return Number.isFinite(x) ? x : no("needs to be a number, like 5");
    }
    case "s": return typeof j === "string" ? j : typeof j === "number" || typeof j === "boolean" ? jshow(j) : no("needs to be text");
    case "b": {
      if (typeof j === "boolean") return j;
      const t = typeof j === "string" ? j.toLowerCase() : "?";
      return ["true", "yes", "on", "1"].includes(t) ? true : ["false", "no", "off", "0", ""].includes(t) ? false : no("needs to be true or false");
    }
    case "l": return Array.isArray(j) ? j.map((x, i) => inside("number " + i, () => $take(x, d[1]))) : no("needs to be a list");
    case "d": return obj ? new Map(Object.entries(j).map(([k, x]) => [k, inside("\"" + k + "\"", () => $take(x, d[1]))])) : no("needs to be a dictionary");
    default: {
      const [name, parts] = $THINGS[d[1]], o = { $t: name }, row = Array.isArray(j) && name.startsWith("row__");
      if (row) j = { ...[null, ...j] };
      for (const [p, id, kind, ready, can] of parts) {
        if (!obj && !row) no("needs to look like {\"" + p + "\": ...}");
        const k = Object.keys(j).find(k => k.toLowerCase() === p);
        if (k === undefined && can) { o["f_" + id] = ready; continue; }
        if (k === undefined) throw new $No(400, "is missing \"" + p + "\" (" + $kind(kind) + ")");
        o["f_" + id] = inside("\"" + p + "\"", () => $take(j[k], kind));
      }
      return o;
    }
  }
}
function $input(q, name, d, whole) {
  let j;
  const b = q.body, obj = b && typeof b === "object" && !Array.isArray(b);
  if (whole) {
    if (b === undefined) throw new $No(400, "`" + name + "` is missing. Send it as JSON: it's " + $kind(d) + ".");
    const ks = obj ? Object.keys(b) : [];
    j = ks.length === 1 && ks[0].toLowerCase() === name && b[ks[0]] && typeof b[ks[0]] === "object" ? b[ks[0]] : b;
  } else {
    j = q.path[name];
    if (j === undefined && obj) { const k = Object.keys(b).find(k => k.toLowerCase() === name); if (k !== undefined) j = b[k]; }
    if (j === undefined) for (const [k, v] of q.query) if (k.toLowerCase() === name) { j = v; break; }
    if (j === undefined) throw new $No(400, "`" + name + "` is missing. Send it too: it's " + $kind(d) + ".");
  }
  try { return $take(j, d); } catch (e) { if (e instanceof $No) e.message = "`" + name + "` " + e.message + "."; throw e; }
}
const $clean = s => { try { return decodeURIComponent(s); } catch (e) { return s; } };
function $fits(pattern, path) {
  const cut = s => s.replace(/^\/+|\/+$/g, "").split("/"), a = cut(pattern), b = cut(path), got = {};
  if (a.length !== b.length) return null;
  for (let i = 0; i < a.length; i++) {
    if (a[i][0] === "{" && a[i].endsWith("}")) { if (!b[i]) return null; got[a[i].slice(1, -1)] = $clean(b[i]); }
    else if (a[i] !== $clean(b[i])) return null;
  }
  return got;
}
function $report(e, where) {
  if (e instanceof LakErr) {
    while (e.line > SRC.length && $cs.length) e.line = $cs.pop();
    console.error("Problem on " + (WHERE[e.line - 1] || "line " + e.line) + " " + where + "\n  " + e.message);
    return " (" + (WHERE[e.line - 1] || "line " + e.line) + ")";
  }
  console.error("Lakerek had a problem " + where + " (a Lakerek bug, not yours): " + (e && e.stack || e));
  return "";
}
async function $route(method, path, query, heads, text, own) {
  const m = method === "HEAD" ? "GET" : method;
  let hit = null, other = false;
  for (const r of API) {
    const p = $fits(r.path, path);
    if (!p) continue;
    if (r.method !== m) other = true;
    else if (!hit || Object.keys(p).length < Object.keys(hit[1]).length) hit = [r, p];
  }
  if (!hit) {
    if (m === "GET" && path === "/docs") return { code: 200, kind: "text/html; charset=utf-8", body: API_DOCS };
    if (m === "GET" && path === "/openapi.json") return { code: 200, kind: $JSON, body: API_SPEC };
    return other ? $say(405, method + " doesn't work here. Try another way of asking, like GET or POST.") : $say(404, "There's nothing at " + path);
  }
  const sent = text;
  text = text.trim();
  const kind = (heads.get("content-type") || "").toLowerCase(), q = { path: hit[1], query: new URLSearchParams(query), body: undefined, text: sent };
  if (text) {
    if (kind.includes("json") || (!kind.includes("form") && /^[{[]/.test(text))) { try { q.body = JSON.parse(text); } catch (e) { return $say(400, "What you sent isn't correct JSON."); } }
    else q.body = Object.fromEntries(new URLSearchParams(text));
  }
  const was = $heads, wasq = $q, depth = $cs.length;
  $heads = heads; $q = q; $given = new Map(); $asHtml = false;
  try {
    const r = await hit[0].run((name, d, whole) => $input(q, name, d, whole));
    if (r === undefined) return { code: 200, kind: $JSON, body: "{\"ok\":true}" };
    const pic = $asHtml && hit[0].text && /^data:(image\/\w+);base64,/.exec(r);
    if (pic) return { code: 200, kind: pic[1], body: Uint8Array.from(atob(r.slice(pic[0].length)), c => c.charCodeAt(0)) };
    if (hit[0].text) return { code: 200, kind: $asHtml ? "text/html; charset=utf-8" : "text/plain; charset=utf-8", body: r };
    return { code: 200, kind: $JSON, body: tojson(r) };
  } catch (e) {
    if (e instanceof $No || e.code) return $say(e.code, e.message);
    const code = e instanceof LakErr ? $kindCode(problem_kind(e.message)) : 0;
    if (code) return $say(code, e.message);
    const place = $report(e, "while answering " + method + " " + path);
    return $say(500, own && e instanceof LakErr ? e.message + place : "Something went wrong on the server.");
  } finally { $heads = was; $q = wasq; $cs.length = depth; }
}
function $kindCode(kind) {
  const k = kind.trim().toLowerCase(), n = +k;
  if (k === "missing" || k === "not found") return 404;
  if (k === "not allowed") return 403;
  if (k === "not signed in") return 401;
  if (k === "taken") return 409;
  if (/^(bad|wrong)( |$)/.test(k)) return 400;
  return n >= 400 && n < 500 ? n : 0;
}
async function api_visit(what, data, line, more) {
  const m = /^(\S+)\s+(\S.*)$/.exec(what.trim()), method = m ? m[1].toUpperCase() : data === null ? "GET" : "POST", at = m ? m[2] : what.trim();
  if (at[0] !== "/") die(line, "\"" + what + "\" isn't an address in this program.", "it starts with /  like: visit(\"/hello/Sam\")  or  visit(\"DELETE /players/2\")");
  if (data !== null && /^"[{[]/.test(data)) try { const s = JSON.parse(data); JSON.parse(s); data = s; } catch (e) { }
  const heads = new Headers(data === null ? {} : { "Content-Type": "application/json" }), [path, query] = at.split(/\?(.*)/s);
  if ($jar.size) heads.set("Cookie", [...$jar].map(c => c.join("=")).join("; "));
  if (more) for (const [k, v] of more) heads.set(k, v);
  const old = $who, given = $given, html = $asHtml;
  $who = "this program";
  const o = await $route(method, path, query || "", heads, data === null ? "" : data, true);
  $who = old;
  for (const [n, [v, days]] of $given) if (days > 0) $jar.set(n, v); else $jar.delete(n);
  $given = given; $asHtml = html;
  return o.body;
}
// one visitor's address. A whole home shares the first half of the long kind, so that's what counts
function $visitor(ip) {
  if (!ip.includes(":")) return ip;
  const [a, b] = ip.split("::"), left = a ? a.split(":") : [], right = b ? b.split(":") : [];
  const all = b === undefined ? left : [...left, ...Array(Math.max(0, 8 - left.length - right.length)).fill("0"), ...right];
  return all.slice(0, 4).join(":");
}
let $line = Promise.resolve();
// one visitor at a time. This waits for your turn, and gives you what ends it
function $turn() {
  const before = $line;
  let end;
  $line = new Promise(r => end = r);
  return before.then(() => end);
}
const $mine = new AsyncLocalStorage(); // which visitor this is for (nothing in a job made with  start)
// while a visitor waits for another server (the AI, the robot check), the next ones get their turn
async function $letIn(work) {
  const me = $mine.getStore();
  if (!me) return work();
  const all = [$heads, $q, $given, $asHtml, $ip, $who, $cs];
  $given = new Map(); $cs = [];
  me.end();
  try { return await work(); } finally {
    me.end = await $turn();
    [$heads, $q, $given, $asHtml, $ip, $who, $cs] = all;
  }
}
async function $answer(req) {
  // what was sent is read before it's this visitor's turn, so a slow one doesn't hold up the rest
  const data = +(req.headers.get("content-length") || 0) > 10000000 ? null : await req.arrayBuffer();
  const me = { end: await $turn() };
  try { return await $mine.run(me, () => $one(req, data)); } finally { me.end(); }
}
async function $one(req, data) {
  const u = new URL(req.url), h = new Headers({ "X-Content-Type-Options": "nosniff", "X-Frame-Options": "SAMEORIGIN", "Referrer-Policy": "strict-origin-when-cross-origin", "Cache-Control": "no-cache" });
  if (u.protocol === "https:") h.set("Strict-Transport-Security", "max-age=31536000");
  if (req.headers.has("origin")) h.set("Access-Control-Allow-Origin", "*");
  if (req.method === "OPTIONS") {
    h.set("Access-Control-Allow-Methods", "GET, POST, PUT, PATCH, DELETE"); h.set("Access-Control-Allow-Headers", "Content-Type, Authorization"); h.set("Access-Control-Max-Age", "86400");
    return new Response(null, { status: 204, headers: h });
  }
  let o = null;
  if ($broken) o = $say(500, "Something went wrong on the server.");
  else {
    if (!data || data.byteLength > 10000000) o = $say(413, "That's too big.");
    else {
      $ip = req.headers.get("cf-connecting-ip") || "";
      $who = $visitor($ip);
      let text = null;
      try { text = new TextDecoder("utf-8", { fatal: true }).decode(data); } catch (e) { o = $say(400, "What you sent isn't text I can read."); }
      if (text !== null) o = await $route(req.method, u.pathname, u.search.slice(1), req.headers, text, false);
      $keep();
      for (const [n, [v, days]] of $given) h.append("Set-Cookie", n + "=" + v + "; Path=/; Max-Age=" + Math.floor(days * 86400) + "; HttpOnly; SameSite=Strict" + (u.protocol === "https:" ? "; Secure" : ""));
      $given = new Map();
    }
  }
  h.set("Content-Type", o.kind);
  return new Response(req.method === "HEAD" ? null : o.body, { status: o.code, headers: h });
}

// ---- starting: the program runs up to its  serve  line, and then visitors can come in ----
let $broken = false, $go = null;
const $ready = new Promise(r => $go = r);
async function api_serve() { $go(); await new Promise(() => { }); }
function lakStart(run) {
  run().catch(e => { if (e !== $HALT) { $report(e, "while starting"); $broken = true; } }).then(() => { $keep(); $go(); });
}

// ---- the database: online it's the storage that comes with the program ----
const $dbReady = new Set();
const $dbName = n => '"' + n.replace(/"/g, '""') + '"';
function $dbGo(sql, args, line) {
  const want = (sql.replace(/'(?:[^']|'')*'/g, "").match(/\?/g) || []).length;
  if (want !== args.length) die(line, "This SQL has " + want + " `?` in it, but got " + args.length + " value" + (args.length === 1 ? "" : "s") + ".", "give one value for each ? , in the same order.");
  try { const c = $sql.exec(sql, ...args); return [c.toArray(), c]; } catch (e) { die(line, "The database said no: " + e.message + ".", "check the SQL, and that the table and its columns are there."); }
}
function $dbTable(thing, parts, line) {
  if ($dbReady.has(thing)) return;
  const col = ([n, k]) => n === "id" ? '"id" INTEGER PRIMARY KEY' : $dbName(n) + " " + k;
  $dbGo("CREATE TABLE IF NOT EXISTS " + $dbName(thing) + " (" + parts.map(col).join(", ") + ")", [], line);
  const have = $dbGo("PRAGMA table_info(" + $dbName(thing) + ")", [], line)[0].map(r => r.name.toLowerCase());
  for (const [n, k] of parts) if (!have.includes(n.toLowerCase())) $dbGo("ALTER TABLE " + $dbName(thing) + " ADD COLUMN " + $dbName(n) + " " + k, [], line);
  $dbReady.add(thing);
}
const $dbValues = o => Object.entries(JSON.parse(tojson(o))).map(([k, v]) => [k, typeof v === "boolean" ? +v : v !== null && typeof v === "object" ? JSON.stringify(v) : v]);
function dbRows(thing, parts, sql, args, line) {
  $dbTable(thing, parts, line);
  const first = sql.trim().split(/\s+/)[0].toLowerCase();
  return JSON.stringify($dbGo(["", "where", "order", "limit", "group"].includes(first) ? "SELECT * FROM " + $dbName(thing) + " " + sql : sql, args, line)[0]);
}
function dbRun(sql, args, line) { const r = $dbGo(sql, args, line); return /^\s*(insert|update|delete|replace)/i.test(sql) ? $dbGo("SELECT changes() AS n", [], line)[0][0].n : 0; }
const $dbOne = (sql, args, line) => { const r = $dbGo(sql, args, line)[0][0]; return r === undefined ? null : Object.values(r)[0]; };
function dbNumber(sql, args, line) { const v = $dbOne(sql, args, line); if (v === null) return 0; const n = Number(v); if (Number.isNaN(n)) die(line, "The database gave the text \"" + v + "\" here, not a number.", "use db_text for text."); return n; }
function dbText(sql, args, line) { const v = $dbOne(sql, args, line); return v === null ? "" : show1(v); }
function dbAdd(thing, parts, o, hasId, line) {
  $dbTable(thing, parts, line);
  const v = $dbValues(thf(o, line) && o).filter(([k, x]) => k !== "id" || x);
  $dbGo("INSERT INTO " + $dbName(thing) + " (" + v.map(x => $dbName(x[0])).join(", ") + ") VALUES (" + v.map(() => "?").join(", ") + ")", v.map(x => x[1]), line);
  const id = $dbGo("SELECT last_insert_rowid() AS n", [], line)[0][0].n;
  if (hasId) o.f_id = id;
  return id;
}
function dbChange(thing, parts, o, line) {
  $dbTable(thing, parts, line);
  const v = $dbValues(thf(o, line) && o).filter(x => x[0] !== "id");
  $dbGo("UPDATE " + $dbName(thing) + " SET " + v.map(x => $dbName(x[0]) + " = ?").join(", ") + ' WHERE "id" = ?', [...v.map(x => x[1]), o.f_id], line);
  if (!$dbGo("SELECT changes() AS n", [], line)[0][0].n) die(line, "The database has no " + thing + " with the id " + numtxt(o.f_id) + ".", "add it first, with  db_add");
}
function dbRemove(thing, parts, o, line) { $dbTable(thing, parts, line); $dbGo("DELETE FROM " + $dbName(thing) + ' WHERE "id" = ?', [thf(o, line).f_id], line); }
