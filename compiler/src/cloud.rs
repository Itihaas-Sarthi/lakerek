// `lakerek cloud`, `lakerek publish` and `lakerek secret`: a server program on Cloudflare, so no computer has to stay on.
// It's the browser code (runtime.js) with the parts about screens taken out and runtime_cloud.js put in.
use super::*;
use std::io::Write;

const RUNTIME: &str = include_str!("runtime.js");
const RUNTIME_CLOUD: &str = include_str!("runtime_cloud.js");
const KEEP: &[&str] = &["numbers + text", "JSON and fetch", "lists", "small helpers", "dictionaries", "things + try", "saved"];
const TOO_BIG: u64 = 25 * 1024 * 1024; // Cloudflare's limit for one file

pub fn core() -> String {
    let mut parts = RUNTIME.split("\n// ---- ");
    let mut out: String = parts.next().unwrap_or("").lines().filter(|l| !l.starts_with("const $outEl")).map(|l| format!("{}\n", l)).collect();
    for p in parts {
        if KEEP.iter().any(|k| p.starts_with(k)) {
            out.push_str(&format!("// ---- {}\n", p));
        }
    }
    out
}
// what kind of value an input is, for the code that reads what visitors send
pub fn kind_of(t: Ty) -> String {
    match t {
        Ty::Num => "[\"n\"]".into(),
        Ty::Bool => "[\"b\"]".into(),
        Ty::List(e) => format!("[\"l\", {}]", kind_of(elem(e))),
        Ty::Dict(e) => format!("[\"d\", {}]", kind_of(elem(e))),
        Ty::Thing(i) => format!("[\"t\", {}]", i),
        _ => "[\"s\"]".into(),
    }
}
pub fn routes(c: &C, routes: &[RouteDef], raw: &[String]) -> String {
    let (_, table, spec) = api_parts(c, routes, raw, None);
    format!("{}const API = [\n{}];\nconst API_SPEC = {};\nconst API_DOCS = {};\n", things(c), table, text(&spec), text(API_DOCS))
}
// the parts of each thing and what kind of value they are
pub fn things(c: &C) -> String {
    let things: Vec<String> = c.things.iter().zip(&c.tf).map(|(t, f)| {
        let said = c.said.contains(&format!("thing {}", plain(&t.0)));
        let parts: Vec<String> = t.1.iter().zip(f).map(|(p, k)| {
            let ready = match crate::sugar::ready(plain(&t.0), p) {
                Some(crate::sugar::Ready::Num(n)) if *k == Some(Ty::Num) => format!(", {}", n),
                Some(crate::sugar::Ready::Text(s)) if *k == Some(Ty::Text) => format!(", {}", text(&s)),
                Some(crate::sugar::Ready::Bool(b)) if *k == Some(Ty::Bool) => format!(", {}", b),
                _ => String::new(),
            };
            // a part that says its kind and has a ready-made value can be left out by a visitor
            let can = if said && !ready.is_empty() { ", true" } else { "" };
            format!("[{:?}, {:?}, {}{}{}]", p, rid(p), kind_of(k.unwrap_or(Ty::Text)), ready, can)
        }).collect();
        format!("[{:?}, [{}]]", plain(&t.0), parts.join(", "))
    }).collect();
    format!("const $THINGS = [{}];\n", things.join(", "))
}
fn text(s: &str) -> String {
    let mut o = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            c if (c as u32) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o + "\""
}
fn tidy(p: &str) -> String {
    let mut o: Vec<&str> = Vec::new();
    for x in p.split(['/', '\\']) {
        match x {
            "" | "." => {}
            ".." => {
                o.pop();
            }
            x => o.push(x),
        }
    }
    o.join("/")
}
// the program names its files in many ways, so look from here and from its own folder, and then further up
fn look(name: &str, here: &Path, folder: bool) -> Option<PathBuf> {
    let n = tidy(name);
    if n.is_empty() || n.contains(':') || n.split('/').any(|p| p.starts_with('.')) {
        return None;
    }
    let cwd = std::env::current_dir().ok()?;
    let mine = std::fs::canonicalize(here).ok()?;
    let near = [cwd.join(&n), mine.join(&n)];
    let up = cwd.ancestors().skip(1).take(3).chain(mine.ancestors().skip(1).take(4)).map(|a| a.join(&n)).collect::<Vec<_>>();
    near.into_iter().chain(up).find(|p| if folder { p.is_dir() } else { p.is_file() })
}
struct Takes {
    texts: Vec<(String, PathBuf)>,
    folders: Vec<(String, PathBuf, String, Vec<String>)>, // its name, where it is, the start of its address, what stays private
    port: u32,
}
fn takes(src: &str, here: &Path) -> Result<Takes, String> {
    let mut t = Takes { texts: vec![], folders: vec![], port: 8787 };
    let mut saved: Vec<String> = Vec::new();
    let mut named: Vec<String> = Vec::new();
    for (i, l) in src.lines().enumerate() {
        let Ok(toks) = lex(l, i + 1) else { continue };
        let words: Vec<&str> = toks.iter().filter_map(|x| x.id()).collect();
        let strs: Vec<String> = toks.iter().filter_map(|x| if let Tok::Str(s) = x { Some(s.clone()) } else { None }).collect();
        if let (Some("serve"), Some(Tok::Num(n))) = (toks.first().and_then(|x| x.id()), toks.get(1)) {
            t.port = *n as u32;
        }
        if words.contains(&"share") {
            let before = t.folders.len();
            let at = strs.iter().find(|s| s.starts_with('/')).map(|s| s.trim_matches('/').to_string()).unwrap_or_default();
            // what comes after the address are the names that stay private
            let cut = strs.iter().position(|s| s.starts_with('/')).unwrap_or(strs.len());
            let not: Vec<String> = strs.iter().skip(cut + 1).flat_map(|s| s.split(',')).map(|x| x.trim().to_lowercase()).filter(|x| !x.is_empty()).collect();
            for s in &strs[..cut] {
                if let Some(p) = look(s, here, true).or_else(|| if at.is_empty() { None } else { look(s, here, false) }) {
                    t.folders.push((tidy(s), p, at.clone(), not.clone()));
                }
            }
            if t.folders.len() == before && words.first() == Some(&"share") {
                return Err(format!("I can't find the folder to share on this line, so I can't take it along:\n  {}\nWhat to do: write the folder's name in quotes, like: share \"web\"", l.trim()));
            }
        } else if words.iter().any(|w| ["save", "append"].contains(w)) {
            saved.extend(strs);
        } else {
            named.extend(strs);
        }
    }
    for s in named {
        // only files it reads. What it saves stays on this computer, and so do other programs
        if saved.contains(&s) || s.len() > 200 || !s.contains('.') || s.ends_with(".lak") || t.texts.iter().any(|x| x.0 == tidy(&s)) {
            continue;
        }
        if let Some(p) = look(&s, here, false) {
            if std::fs::metadata(&p).map_or(false, |m| m.len() < 2_000_000) && std::fs::read_to_string(&p).is_ok() {
                t.texts.push((tidy(&s), p));
            }
        }
    }
    Ok(t)
}
// the fingerprint of a piece of code (SHA-256, in base64), the way a browser wants it in a Content-Security-Policy
fn code_mark(text: &str) -> String {
    let frac = |x: f64, by: u32| ((if by == 2 { x.sqrt() } else { x.cbrt() }).fract() * 4294967296.0) as u32;
    let primes: Vec<f64> = (2..312u32).filter(|n| (2..*n).all(|d| n % d != 0)).map(f64::from).collect();
    let k: Vec<u32> = primes.iter().take(64).map(|p| frac(*p, 3)).collect();
    let mut h: Vec<u32> = primes.iter().take(8).map(|p| frac(*p, 2)).collect();
    let mut m = text.as_bytes().to_vec();
    let bits = m.len() as u64 * 8;
    m.push(0x80);
    while m.len() % 64 != 56 {
        m.push(0);
    }
    m.extend(bits.to_be_bytes());
    for c in m.chunks(64) {
        let mut w: Vec<u32> = c.chunks(4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]])).collect();
        for i in 16..64 {
            let (a, b) = (w[i - 15], w[i - 2]);
            let s0 = a.rotate_right(7) ^ a.rotate_right(18) ^ (a >> 3);
            let s1 = b.rotate_right(17) ^ b.rotate_right(19) ^ (b >> 10);
            w.push(w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1));
        }
        let mut v = h.clone();
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let t1 = v[7].wrapping_add(s1).wrapping_add((v[4] & v[5]) ^ (!v[4] & v[6])).wrapping_add(k[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let t2 = s0.wrapping_add((v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]));
            v.rotate_right(1);
            v[4] = v[4].wrapping_add(t1);
            v[0] = t1.wrapping_add(t2);
        }
        for (a, b) in h.iter_mut().zip(v) {
            *a = a.wrapping_add(b);
        }
    }
    let d: Vec<u8> = h.iter().flat_map(|x| x.to_be_bytes()).collect();
    let abc = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    d.chunks(3)
        .flat_map(|c| {
            let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            (0..4).map(move |i| if i <= c.len() { abc[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' })
        })
        .collect()
}
// {code in /game/index.html} in a _headers file becomes the fingerprints of the scripts written inside that page
fn fill_marks(rules: &str, site: &Path) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = rules;
    while let Some(i) = rest.find("{code in ") {
        let Some(j) = rest[i..].find('}') else { break };
        let page = rest[i + 9..i + j].trim();
        let html = std::fs::read_to_string(site.join(page.trim_start_matches('/'))).map_err(|_| format!("_headers names the page {}, but the website doesn't have it.", page))?.replace("\r\n", "\n");
        let mut marks = Vec::new();
        for s in html.split("<script").skip(1) {
            if let Some((tag, code)) = s.split_once('>') {
                if !tag.contains(" src=") {
                    marks.push(format!("'sha256-{}'", code_mark(code.split("</script").next().unwrap_or(""))));
                }
            }
        }
        out.push_str(&rest[..i]);
        out.push_str(&marks.join(" "));
        rest = &rest[i + j + 1..];
    }
    Ok(out + rest)
}
fn left_out(name: &str, not: &[String]) -> bool {
    let n = name.to_lowercase();
    not.iter().any(|x| match x.split_once('*') {
        Some((a, b)) => n.len() >= a.len() + b.len() && n.starts_with(a) && n.ends_with(b),
        None => n == *x,
    })
}
fn copy_in(from: &Path, to: &Path, not: &[String], n: &mut usize, big: &mut Vec<String>) -> std::io::Result<()> {
    if from.is_file() {
        if let Some(d) = to.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::copy(from, to)?;
        *n += 1;
        return Ok(());
    }
    std::fs::create_dir_all(to)?;
    for f in std::fs::read_dir(from)?.flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        if name.starts_with('_') || crate::site::private(&name) || left_out(&name, not) {
            continue;
        }
        let (a, b) = (f.path(), to.join(&name));
        if a.is_dir() {
            copy_in(&a, &b, not, n, big)?;
        } else if !b.exists() {
            if f.metadata()?.len() > TOO_BIG {
                big.push(name);
                continue;
            }
            std::fs::copy(&a, &b)?;
            *n += 1;
        }
    }
    Ok(())
}
#[cfg(windows)]
fn zone() -> i64 {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(t: *mut [u16; 8]);
        fn GetSystemTime(t: *mut [u16; 8]);
    }
    let (mut a, mut b) = ([0u16; 8], [0u16; 8]);
    unsafe {
        GetSystemTime(&mut b);
        GetLocalTime(&mut a);
    }
    let m = |t: [u16; 8]| t[4] as i64 * 60 + t[5] as i64;
    let day = if a[3] == b[3] { 0 } else if a[3] == b[3] + 1 || (a[3] == 1 && b[3] > 1) { 1440 } else { -1440 };
    ((m(a) + day - m(b)) as f64 / 15.0).round() as i64 * 15
}
#[cfg(not(windows))]
fn zone() -> i64 {
    let s = Command::new("date").arg("+%z").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let n: i64 = s.get(1..).and_then(|x| x.parse().ok()).unwrap_or(0);
    (n / 100 * 60 + n % 100) * if s.starts_with('-') { -1 } else { 1 }
}
const HEADERS: &str = "/*\n  X-Content-Type-Options: nosniff\n  X-Frame-Options: SAMEORIGIN\n  Referrer-Policy: strict-origin-when-cross-origin\n  Strict-Transport-Security: max-age=31536000\n";
const SHELL: &str = r#"
export class Program {
  constructor(ctx, env) { this.p = $program(ctx, env); ctx.blockConcurrencyWhile(() => this.p.ready); }
  fetch(req) { return this.p.answer(req); }
  alarm() { return this.p.alarm(); }
}
const $parts = s => s.replace(/^\/+|\/+$/g, "").split("/");
function $known(path) {
  const b = $parts(path);
  return $PATHS.some(p => { const a = $parts(p); return a.length === b.length && a.every((x, i) => x[0] === "{" || x === b[i] || x === decodeURIComponent(b[i])); });
}
const $no = (code, m) => new Response(JSON.stringify({ problem: m }), { status: code, headers: { "Content-Type": "application/json; charset=utf-8", "X-Content-Type-Options": "nosniff" } });
export default {
  async fetch(req, env) {
    const u = new URL(req.url);
    if (u.protocol === "http:" && !/^(localhost|127\.0\.0\.1|\[::1\])$/.test(u.hostname)) { u.protocol = "https:"; return Response.redirect(u, 301); }
    // only wake the program for addresses it has
    let known = false;
    try { known = $known(u.pathname); } catch (e) { return $no(400, "That address isn't right."); }
    if (!known && env.ASSETS && (req.method === "GET" || req.method === "HEAD")) {
      const file = p => env.ASSETS.fetch(new Request(new URL(p, u), { method: req.method, headers: req.headers }));
      if (u.pathname.endsWith("/")) { const r = await file(u.pathname + "index.html"); if (r.status !== 404) return r; }
      if ((req.headers.get("Accept") || "").includes("text/html")) { const r = await file("/404.html"); if (r.ok) return new Response(r.body, { status: 404, headers: r.headers }); }
    }
    if (!known) return $no(404, "There's nothing at " + u.pathname);
    try { return await env.PROGRAM.get(env.PROGRAM.idFromName("main")).fetch(req); }
    catch (e) { console.error(e); return $no(503, "The server is busy. Try again in a moment."); }
  }
};
"#;

struct Made {
    dir: PathBuf,
    port: u32,
}
fn build(path: &Path, main_src: &str, name: &str) -> Result<Option<Made>, String> {
    CLOUD.store(true, std::sync::atomic::Ordering::Relaxed);
    let shown = path.display().to_string();
    let joined = match join_files(path, main_src) {
        Ok(j) => j,
        Err(d) => {
            show(main_src, &[d], &shown);
            return Ok(None);
        }
    };
    let (diags, ok) = check_all(&joined.src);
    if ok.is_none() {
        show(main_src, &remap(diags, &joined), &shown);
        return Ok(None);
    }
    let (mut js, uses_py) = match compile_to(&joined.src, true) {
        Ok(c) => c,
        Err(d) => {
            show(main_src, &remap(vec![d], &joined), &shown);
            return Ok(None);
        }
    };
    if uses_py {
        return Err("This program uses Python, and the cloud can't run that.\nWhat to do: write that part in Lakerek, or run it on a computer with  lakerek run".into());
    }
    if !js.contains("const API = [\n  {") {
        return Err("This program has no `when` blocks, so there's nothing for anyone to visit.\nWhat to do: add one, like:\n  when get \"/hello\"\n    return \"Hello!\"\n  end when\nA page on its own doesn't need the cloud: put the html file from  lakerek web  on any website.".into());
    }
    js = js.replacen("/*PROOF*/", &guards(true), 1);
    if joined.files.len() > 1 {
        js = js.replacen("const WHERE = [];", &where_table(&joined, true), 1);
    }
    let here = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let t = takes(&joined.src, here)?;
    let dir = std::env::temp_dir().join("lakerek-cloud").join(name);
    let site = dir.join("site");
    let _ = std::fs::remove_dir_all(&site);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let (mut n, mut big) = (0, Vec::new());
    for (_, f, at, not) in &t.folders {
        for rules in ["_headers", "_redirects"] {
            if at.is_empty() && f.join(rules).is_file() {
                std::fs::create_dir_all(&site).map_err(|e| e.to_string())?;
                std::fs::copy(f.join(rules), site.join(rules)).map_err(|e| e.to_string())?;
            }
        }
        copy_in(f, &site.join(at), not, &mut n, &mut big).map_err(|e| format!("I couldn't copy {}: {}", f.display(), e))?;
    }
    if !big.is_empty() {
        println!("Left out, because one file can be 25 MB at most: {}", big.join(", "));
    }
    let put = |f: &str, s: &str| std::fs::write(dir.join(f), s).map_err(|e| format!("Couldn't write {}: {}", dir.join(f).display(), e));
    if n > 0 {
        // a website can bring its own rules too
        let own = std::fs::read_to_string(site.join("_headers")).unwrap_or_default();
        std::fs::write(site.join("_headers"), fill_marks(&format!("{}\n{}", HEADERS, own), &site)?).map_err(|e| e.to_string())?;
    }
    let mut packed = String::new();
    for (k, p) in &t.texts {
        packed.push_str(&format!("  {}: {},\n", text(k), text(&std::fs::read_to_string(p).map_err(|e| e.to_string())?)));
    }
    let paths: Vec<String> = js.split("const API = [\n").nth(1).unwrap_or("").lines().take_while(|l| *l != "];").filter_map(|l| l.split("path: \"").nth(1)?.split('"').next().map(|p| format!("{:?}", p))).collect();
    put(
        "worker.js",
        &format!(
            "// Made by Lakerek from {}. Change that file, not this one.\nimport {{ AsyncLocalStorage }} from \"node:async_hooks\";\nconst $PATHS = [{}, \"/docs\", \"/openapi.json\"];\nfunction $program($ctx, $env) {{\n\"use strict\";\nconst $ZONE = {};\nconst $PACKED = {{\n{}}};\n{}\n{}\n{}\nreturn {{ answer: $answer, alarm: $alarm, ready: $ready }};\n}}\n{}",
            path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
            paths.join(", "),
            zone(),
            packed,
            core(),
            RUNTIME_CLOUD,
            js,
            SHELL
        ),
    )?;
    put(
        "wrangler.jsonc",
        &format!(
            "{{\n  \"name\": \"{}\",\n  \"main\": \"worker.js\",\n  \"no_bundle\": true,\n  \"find_additional_modules\": false,\n  \"compatibility_date\": \"2026-07-02\",\n  \"compatibility_flags\": [\"nodejs_als\"],\n  \"workers_dev\": true,\n  \"preview_urls\": false,\n{}  \"durable_objects\": {{ \"bindings\": [{{ \"name\": \"PROGRAM\", \"class_name\": \"Program\" }}] }},\n  \"migrations\": [{{ \"tag\": \"v1\", \"new_sqlite_classes\": [\"Program\"] }}],\n  \"observability\": {{ \"enabled\": true }}\n}}\n",
            name,
            if n > 0 { "  \"assets\": { \"directory\": \"./site\", \"binding\": \"ASSETS\", \"html_handling\": \"none\" },\n" } else { "" }
        ),
    )?;
    if n > 0 {
        println!("Files anyone can open: {} from {}", n, t.folders.iter().map(|f| f.0.clone()).collect::<Vec<_>>().join(" and "));
    }
    if !t.texts.is_empty() {
        println!("Files only the program can read: {}", t.texts.iter().map(|f| f.0.clone()).collect::<Vec<_>>().join(", "));
    }
    Ok(Some(Made { dir, port: t.port }))
}
// everything anyone can open, in a folder of its own, for a web host that only has files (Firebase, GitHub Pages...).
// The program itself stays in the cloud, and the pages ask it at --server
fn to_files(made: &Made, folder: &Path, server: &str, hidden: bool) -> Result<i32, String> {
    let bad = |e: std::io::Error| format!("I couldn't make {}: {}", folder.display(), e);
    let (site, out, note) = (made.dir.join("site"), folder.join("public"), folder.join("made-by-lakerek.txt"));
    if !site.is_dir() {
        return Err("This program doesn't share any files.\nWhat to do: add a line like  share \"site/ready\"".into());
    }
    if folder.exists() && !note.is_file() && std::fs::read_dir(folder).map_err(bad)?.next().is_some() {
        return Err(format!("{} already has other things in it, and I won't write over them.\nWhat to do: pick a new folder.", folder.display()));
    }
    std::fs::create_dir_all(folder).map_err(bad)?;
    std::fs::write(&note, "Made by  lakerek files.  Doing that again replaces everything in here.\n").map_err(bad)?;
    let _ = std::fs::remove_dir_all(&out);
    let (mut n, mut big) = (0, Vec::new());
    copy_in(&site, &out, &["_headers".into(), "_redirects".into()], &mut n, &mut big).map_err(bad)?;
    // the pages learn where the server is, and get a new ending so nobody keeps an old one
    let run = out.join("lak/lakerek.js");
    if let Ok(t) = std::fs::read_to_string(&run) {
        let old = "globalThis.$SERVER = \"\";";
        if !t.contains(old) {
            return Err("These pages were made by an older Lakerek.\nWhat to do: make them again with  lakerek web".into());
        }
        std::fs::write(&run, t.replacen(old, &format!("globalThis.$SERVER = {};", text(server)), 1)).map_err(bad)?;
        let end = format!("-{}", &code_mark(server).replace(['+', '/', '='], "")[..6]);
        for f in std::fs::read_dir(&out).map_err(bad)?.flatten().map(|f| f.path()).filter(|p| p.extension().map_or(false, |e| e == "html" || e == "js")) {
            let t = std::fs::read_to_string(&f).map_err(bad)?;
            let mut new = String::new();
            let mut rest = t.as_str();
            while let Some(i) = rest.find("lakerek.js?v=") {
                let j = i + 13 + rest[i + 13..].find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len() - i - 13);
                new.push_str(&rest[..j]);
                new.push_str(&end);
                rest = &rest[j..];
            }
            if !new.is_empty() {
                std::fs::write(&f, new + rest).map_err(bad)?;
            }
        }
    }
    // the same rules, the way Firebase writes them
    let own = std::fs::read_to_string(site.join("_headers")).unwrap_or_default();
    let mut rules: Vec<(String, Vec<(String, String)>)> = vec![("/**".into(), vec![("Cache-Control".into(), "public, max-age=0, must-revalidate".into())])];
    if hidden {
        rules[0].1.push(("X-Robots-Tag".into(), "noindex".into()));
    }
    for l in own.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        if !l.starts_with([' ', '\t']) {
            rules.push((if l.trim().ends_with('*') { l.trim().to_string() + "*" } else { l.trim().to_string() }, vec![]));
        } else if let (Some((k, v)), Some(r)) = (l.trim().split_once(": "), rules.last_mut()) {
            // the pages may ask the server, wherever it is
            let v = if server.is_empty() { v.to_string() } else { ["connect-src 'self'", "img-src 'self'"].iter().fold(v.to_string(), |v, w| v.replace(w, &format!("{} {}", w, server))) };
            r.1.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    let heads: Vec<String> = rules.iter().filter(|r| r.0.starts_with('/') && !r.1.is_empty()).map(|(p, h)| format!("      {{ \"source\": {}, \"headers\": [{}] }}", json_str(p), h.iter().map(|(k, v)| format!("{{ \"key\": {}, \"value\": {} }}", json_str(k), json_str(v))).collect::<Vec<_>>().join(", "))).collect();
    let moved: Vec<String> = std::fs::read_to_string(site.join("_redirects")).unwrap_or_default().lines().filter_map(|l| {
        let p: Vec<&str> = l.split_whitespace().collect();
        // to Firebase /game and /game/ are one address: sending one to the other would go round forever, and it adds the / by itself
        (p.len() >= 2 && p[0].starts_with('/') && p[0].trim_end_matches('/') != p[1].trim_end_matches('/')).then(|| format!("      {{ \"source\": {}, \"destination\": {}, \"type\": {} }}", json_str(p[0]), json_str(p[1]), p.get(2).unwrap_or(&"302")))
    }).collect();
    std::fs::write(folder.join("firebase.json"), format!("{{\n  \"hosting\": {{\n    \"public\": \"public\",\n    \"redirects\": [\n{}\n    ],\n    \"headers\": [\n{}\n    ]\n  }}\n}}\n", moved.join(",\n"), heads.join(",\n"))).map_err(bad)?;
    println!("Made {} files in {}. They ask {} for everything else.", n, out.display(), if server.is_empty() { "the address they're on" } else { server });
    println!("For Firebase, from that folder:  firebase hosting:channel:deploy test --project YOUR-PROJECT");
    Ok(0)
}
fn wrangler(dir: &Path) -> Command {
    let mut c = Command::new(if cfg!(windows) { "npx.cmd" } else { "npx" });
    c.args(["--yes", "wrangler@4"]).current_dir(dir).env("WRANGLER_SEND_METRICS", "false").env("WRANGLER_HIDE_BANNER", "true");
    c
}
const NO_NODE: &str = "I need Node.js to talk to Cloudflare, and it isn't on this computer.\nWhat to do: get it from https://nodejs.org, then try again.";
fn good_name(n: &str) -> bool {
    !n.is_empty() && n.len() <= 54 && n.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') && !n.starts_with('-') && !n.ends_with('-')
}
fn own_name(path: &Path) -> String {
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    let folder = std::fs::canonicalize(path).ok().and_then(|p| p.parent().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().to_lowercase())).unwrap_or_default();
    let base = if ["server", "main", "index", "backend"].contains(&stem.as_str()) && !folder.is_empty() { folder } else { stem };
    let mut n: String = base.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect::<String>().split('-').filter(|x| !x.is_empty()).collect::<Vec<_>>().join("-");
    n.truncate(40);
    format!("{}-lakerek", if n.is_empty() { "my" } else { n.trim_end_matches('-') })
}
pub fn run(cmd: &str, path: &Path, main_src: &str, extra: Vec<String>) -> Result<i32, String> {
    let sure = extra.iter().any(|x| x == "--yes");
    if cmd == "files" {
        let at = extra.iter().position(|x| x == "--server");
        let server = at.and_then(|i| extra.get(i + 1)).map_or("", |s| s.trim_end_matches('/'));
        let Some(folder) = extra.first().filter(|x| !x.starts_with("--")) else { return Err("Say which folder to put them in, like:  lakerek files server.lak web-files --server https://my-shop.me.workers.dev".into()) };
        if at.is_some() && !(server.starts_with("https://") || server.starts_with("http://localhost:")) || server.contains(['"', ' ', '<']) {
            return Err("After --server comes the program's address, like  https://my-shop.me.workers.dev".into());
        }
        let Some(made) = build(path, main_src, &format!("{}-files", own_name(path)))? else { return Ok(1) };
        return to_files(&made, Path::new(folder), server, extra.iter().any(|x| x == "--hidden"));
    }
    let extra: Vec<&String> = extra.iter().filter(|x| !x.starts_with("--")).collect();
    let note = path.with_extension("online.txt");
    let known = std::fs::read_to_string(&note).ok().map(|s| s.trim().to_string()).filter(|s| good_name(s));
    if cmd == "secret" {
        let [name] = extra[..] else { return Err("Say which secret, like:  lakerek secret server.lak EMAIL_PASS".into()) };
        if !name.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_') || name.is_empty() {
            return Err("A secret's name is in capital letters, like EMAIL_PASS. Its value isn't part of the command: you're asked for it next.".into());
        }
        let Some(k) = known else { return Err("Put the program online first:  lakerek publish ".to_string() + &path.display().to_string()) };
        let st = wrangler(&std::env::temp_dir()).args(["secret", "put", name, "--name", &k]).status().map_err(|_| NO_NODE.to_string())?;
        return Ok(st.code().unwrap_or(1));
    }
    let name = match (extra.first(), &known) {
        (Some(n), Some(k)) if *n != k => return Err(format!("This program is already online as \"{}\". To start a second one, move {} somewhere else first.", k, note.display())),
        (Some(n), _) => n.to_string(),
        (None, Some(k)) => k.clone(),
        (None, None) => own_name(path),
    };
    if !good_name(&name) {
        return Err(format!("\"{}\" can't be part of a web address.\nWhat to do: use small letters, numbers and - like: my-shop", name));
    }
    let Some(made) = build(path, main_src, &name)? else { return Ok(1) };
    if cmd == "cloud" {
        if std::env::var("LAKEREK_ONLY_MAKE").is_ok() {
            println!("Made {}", made.dir.display());
            return Ok(0);
        }
        // secrets for trying it here: NAME=value lines in a file next to the program
        let vars = std::fs::read_to_string(path.with_extension("secrets.txt")).unwrap_or_default();
        std::fs::write(made.dir.join(".dev.vars"), vars).map_err(|e| e.to_string())?;
        println!("Trying it in a pretend cloud: http://localhost:{}  (Ctrl+C stops it)", made.port);
        let st = wrangler(&made.dir).args(["dev", "--port", &made.port.to_string(), "--show-interactive-dev-session=false"]).status().map_err(|_| NO_NODE.to_string())?;
        return Ok(st.code().unwrap_or(1));
    }
    if known.is_none() {
        // never put it over something else that's already online with this name
        let o = wrangler(&made.dir).args(["deployments", "list", "--name", &name]).output().map_err(|_| NO_NODE.to_string())?;
        if o.status.success() {
            return Err(format!("You already have something online called \"{}\", and I won't replace it.\nWhat to do: pick another name, like:  lakerek publish {} {}-2", name, path.display(), name));
        }
        let why = String::from_utf8_lossy(&o.stderr).to_string() + &String::from_utf8_lossy(&o.stdout);
        if !(why.contains("does not exist") || why.contains("10007")) {
            return Err(format!("I couldn't ask Cloudflare whether the name \"{}\" is free, so I stopped.\nWhat to do: log in once with  npx wrangler login  and try again.\n\n{}", name, why.trim()));
        }
    }
    if !sure {
        print!("Anyone on the internet will be able to visit it, as \"{}\". Put it online? (y/n) ", name);
        let _ = std::io::stdout().flush();
        let mut a = String::new();
        let _ = std::io::stdin().read_line(&mut a);
        if !a.trim().to_lowercase().starts_with('y') {
            println!("OK, nothing was put online.");
            return Ok(1);
        }
    }
    let st = wrangler(&made.dir).arg("deploy").status().map_err(|_| NO_NODE.to_string())?;
    if st.success() {
        let _ = std::fs::write(&note, format!("{}\n", name));
        println!("It's online, and stays online when your computer is off. Its address is the workers.dev one above.");
    }
    Ok(st.code().unwrap_or(1))
}
