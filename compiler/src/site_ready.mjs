// Runs every page of a website once, without a browser, and writes what it shows into its .html file.
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
const [dir, from] = process.argv.slice(2);
const run = fs.readFileSync(path.join(dir, "lak/lakerek.js"), "utf8");
const esc = t => t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
// stands in for everything a browser has. It says yes to anything and does nothing
const nothing = new Proxy(function () { }, {
  get: (t, k) => k === Symbol.toPrimitive ? () => "" : k === "then" ? undefined : k === "length" ? 0 : k === Symbol.iterator ? function* () { } : nothing,
  set: () => true, apply: () => nothing, construct: () => nothing, has: () => true
});
let bad = 0;
async function one(name) {
  const js = fs.readFileSync(path.join(dir, "lak", name + ".js"), "utf8"), file = path.join(dir, name + ".html");
  let told;
  const answer = new Promise(ok => told = ok), head = [], wrong = [];
  const box = {
    $PRE: { head, done: async (title, about, draw) => { const root = draw && await draw(); told({ title, about, root }); return new Promise(() => { }); } },
    console: { log() { }, warn() { }, error: (...a) => wrong.push(a.map(String).join(" ")) },
    location: { pathname: "/" + (name === "index" ? "" : name + ".html"), search: "", hash: "", href: "", hostname: "ready" },
    localStorage: { getItem: () => null, setItem() { }, removeItem() { } }, matchMedia: () => ({ matches: false, addEventListener() { } }),
    fetch: async (u, o) => {
      if (o && o.method === "POST") throw new Error("nothing is sent while the pages are being made");
      const f = path.join(dir, decodeURIComponent(u.split("?")[0]));
      if (u.startsWith("/") && fs.existsSync(f) && fs.statSync(f).isFile()) return new Response(fs.readFileSync(f));
      if (from && u.startsWith("/")) return fetch(from.replace(/\/$/, "") + u);
      return new Response("{}", { status: 404 });
    },
    document: nothing, navigator: nothing, addEventListener() { }, scrollTo() { }, requestAnimationFrame() { }, setTimeout, clearTimeout, setInterval() { }, queueMicrotask,
    performance, URL, URLSearchParams, TextDecoder, TextEncoder, Response, Blob, crypto, Intl, innerWidth: 1280, innerHeight: 800, scrollY: 0, devicePixelRatio: 1
  };
  box.window = box.self = box;
  vm.createContext(box);
  try {
    vm.runInContext(run + "\nshowProblem = e => { console.error(e && e.fix ? e.message + ' ' + e.fix + ' (line ' + (WHERE[e.line - 1] || e.line) + ')' : e && e.stack || e); $PRE.done(null); };", box, { filename: "lakerek.js" });
    vm.runInContext(js, box, { filename: name + ".js" });
    const got = await Promise.race([answer, new Promise(ok => setTimeout(ok, 20000))]);
    if (!got || !got.root || wrong.length) throw new Error(wrong[0] || "it took too long");
    box.$ROOT = got.root;
    const body = vm.runInContext("$html($ROOT)", box);
    // the page opens in its own colours, not in the plain ones first
    const look = vm.runInContext("(() => { const t = $ROOT.find(v => v.kind === 'theme'); if (!t || typeof $themeOf === 'undefined') return null; const r = $themeOf(t.props, (t.props.look || []).find(x => !$LOOK[x])); return { how: r.how, css: Object.entries(r.out).map(x => x.join(':')).join(';') }; })()", box);
    let top = "<title>" + esc(got.title || name) + "</title>\n" + (got.about ? "<meta name=\"description\" content=\"" + esc(got.about) + "\">\n" : "");
    top += head.join("\n");
    let html = fs.readFileSync(file, "utf8");
    html = html.replace("<!--HEAD-->", () => top).replace("<div id=\"page\"></div>", () => "<div id=\"page\">" + body + "</div>");
    if (look) html = html.replace("<body class=\"lak-page\"", m => m + (look.how === "auto" ? "" : " data-theme=\"" + look.how + "\"") + (look.css ? " style=\"" + look.css + "\"" : ""));
    fs.writeFileSync(file, html);
    return body.length;
  } catch (e) { bad++; console.log("  " + name + ".html couldn't be filled in: " + String(e && e.message || e).split("\n").slice(0, 3).join(" ")); return 0; }
}
const names = fs.readdirSync(path.join(dir, "lak")).filter(f => f.endsWith(".js") && f !== "lakerek.js").map(f => f.slice(0, -3));
let size = 0;
for (const n of names) size += await one(n);
// sw.js keeps a copy of the pages, so the website opens without internet. Pages hidden from search engines aren't named in it
if (fs.existsSync(path.join(dir, "manifest.json"))) {
  const keep = new Set(["/"]);
  for (const n of names) {
    const html = fs.readFileSync(path.join(dir, n + ".html"), "utf8");
    if (html.includes("<!--HEAD-->") || /name=.robots. content=.noindex/.test(html)) continue;
    keep.add("/" + n + ".html");
    for (const m of html.split("</head>")[0].matchAll(/(?:src|href)="(\/(?:lak|css)\/[^"]+)"/g)) keep.add(m[1]);
  }
  fs.writeFileSync(path.join(dir, "sw.js"), `// Made by Lakerek. New pages come from the internet when there is some, and from the copy when there isn't.
const KEEP = "lakerek-site", FILES = ${JSON.stringify([...keep])};
self.addEventListener("install", e => { self.skipWaiting(); e.waitUntil(caches.open(KEEP).then(c => Promise.all(FILES.map(f => c.add(f).catch(() => { }))))); });
self.addEventListener("activate", e => e.waitUntil((async () => {
  // what a website that was here before kept
  for (const k of await caches.keys()) if (k !== KEEP) { const c = await caches.open(k); if (await c.match("/") || await c.match("/index.html")) await caches.delete(k); }
  const c = await caches.open(KEEP);
  for (const r of await c.keys()) { const u = new URL(r.url); if (/^\\/(lak|css)\\//.test(u.pathname) && !FILES.includes(u.pathname + u.search)) await c.delete(r); }
  await self.clients.claim();
})()));
self.addEventListener("fetch", e => {
  const r = e.request, u = new URL(r.url);
  if (r.method !== "GET" || u.origin !== location.origin || u.pathname.startsWith("/api/") || r.headers.has("range")) return;
  const page = r.mode === "navigate", mine = page ? FILES.includes(u.pathname) : ["image", "font", "style", "script"].includes(r.destination);
  if (!mine) return;
  // files whose address changes with them never get old
  const same = u.search && /^\\/(lak|css)\\//.test(u.pathname), as = page ? u.pathname : r;
  e.respondWith((async () => {
    const c = await caches.open(KEEP), old = await c.match(as);
    if (same && old) return old;
    const fresh = fetch(r).then(async x => { if (x.ok && x.status === 200) await c.put(as, x.clone()); return x; });
    if (old && !page) { e.waitUntil(fresh.catch(() => { })); return old; }
    return fresh.catch(() => old || Response.error());
  })());
});
`);
}
console.log("Filled in " + (names.length - bad) + " of " + names.length + " pages (" + Math.round(size / 1024) + " KB of words and pictures search engines can read)");
process.exit(bad ? 1 : 0);
