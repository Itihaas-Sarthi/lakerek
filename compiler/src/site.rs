// lakerek web <folder>: every page in the folder becomes part of one website, in  folder/ready
use super::*;

const READY: &str = include_str!("site_ready.mjs");

struct Page {
    name: String,
    js: String,
    styles: Vec<String>,
    looks: String, // look ".card" in the page itself, as CSS
}
// the program without its comments and spaces at the start of lines, so there's less to download
fn small(js: &str) -> String {
    let mut out = String::new();
    let mut ticks = false; // inside `...` spaces matter
    for l in js.lines() {
        let t = if ticks { l } else { l.trim() };
        if !ticks && (t.is_empty() || t.starts_with("// ")) {
            continue;
        }
        out.push_str(t);
        out.push('\n');
        if l.matches('`').count() % 2 == 1 {
            ticks = !ticks;
        }
    }
    out
}
fn one(path: &Path) -> Result<Option<Page>, ()> {
    let shown = path.display().to_string();
    let Ok(src) = std::fs::read_to_string(path) else { return Err(()) };
    let src = src.replace("\r\n", "\n").trim_start_matches('\u{feff}').to_string();
    // a file without a page line only holds parts for the others
    if !src.lines().any(|l| l.starts_with("page ") || l.trim_end() == "page") {
        return Ok(None);
    }
    STYLES.with(|s| s.borrow_mut().clear());
    DRAWINGS.with(|s| s.borrow_mut().clear());
    let joined = match join_files(path, &src) {
        Ok(j) => j,
        Err(d) => {
            show(&src, &[d], &shown);
            return Err(());
        }
    };
    let (diags, ok) = check_all(&joined.src);
    if ok.is_none() {
        show(&src, &remap(diags, &joined), &shown);
        return Err(());
    }
    STYLES.with(|s| s.borrow_mut().clear());
    DRAWINGS.with(|s| s.borrow_mut().clear());
    let mut js = match compile_to(&joined.src, true) {
        Ok((js, _)) => js,
        Err(d) => {
            show(&src, &remap(vec![d], &joined), &shown);
            return Err(());
        }
    };
    js = js.replacen("/*PROOF*/", &guards(true), 1);
    if joined.files.len() > 1 {
        js = js.replacen("const WHERE = [];", &where_table(&joined, true), 1);
    }
    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    js = js.replace("file: $FILE", &format!("file: {:?}", name));
    let mut art = String::new();
    for f in DRAWINGS.with(|d| d.borrow().clone()) {
        let at = path.parent().unwrap_or(Path::new(".")).join(f.trim_start_matches('/'));
        let Ok(svg) = std::fs::read_to_string(&at) else {
            println!("{}: I can't find the drawing \"{}\". It's looked for at {}", shown, f, at.display());
            return Err(());
        };
        let svg = match svg.find("<svg") { Some(k) => svg[k..].trim().to_string(), None => svg };
        art.push_str(&format!("{}: {}, ", json_str(&f), json_str(&svg)));
    }
    Ok(Some(Page { name, js: format!("globalThis.$ART = {{ {}}};\n{}", art, js), styles: STYLES.with(|s| s.borrow().clone()), looks: OWN_LOOKS.with(|l| std::mem::take(&mut *l.borrow_mut())) }))
}
// files that never belong on a website: the program itself, its passwords and what it saved
pub fn private(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with('.') || n.ends_with(".lak") || n.ends_with(".exe") || n.ends_with("secrets.txt") || n == "settings.txt" || n.ends_with("_saved.json") || n.ends_with(".before-fix.txt")
}
// links and pictures on the finished pages that lead nowhere
fn lost(ready: &Path) -> Vec<String> {
    let moved = std::fs::read_to_string(ready.join("_redirects")).unwrap_or_default();
    let moved: Vec<&str> = moved.lines().filter_map(|l| l.split_whitespace().next()).filter(|l| l.starts_with('/')).collect();
    let mut out: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    let mut names: Vec<PathBuf> = std::fs::read_dir(ready).map(|d| d.flatten().map(|f| f.path()).filter(|p| p.extension().map_or(false, |e| e == "html")).collect()).unwrap_or_default();
    names.sort();
    for page in names {
        let html = std::fs::read_to_string(&page).unwrap_or_default();
        let name = page.file_name().unwrap_or_default().to_string_lossy().to_string();
        for (i, _) in html.match_indices("=\"") {
            if !(html[..i].ends_with(" href") || html[..i].ends_with(" src")) {
                continue;
            }
            let to = html[i + 2..].split('"').next().unwrap_or("").split(['?', '#']).next().unwrap_or("");
            let end = to.rsplit('/').next().unwrap_or("").rsplit_once('.').map_or(String::new(), |x| x.1.to_lowercase());
            let ours = !to.contains(':') && !to.starts_with("//") && !to.contains('&') && !to.contains('%') && ["html", "png", "jpg", "jpeg", "webp", "avif", "svg", "gif", "glb", "pdf", "mp4"].contains(&end.as_str());
            let at = to.trim_start_matches('/');
            // a whole folder that isn't here at all comes from somewhere else, like the server
            let elsewhere = at.split_once('/').map_or(false, |x| !ready.join(x.0).is_dir());
            if !ours || elsewhere || ready.join(at).is_file() || moved.iter().any(|m| *m == to || m.strip_suffix('*').map_or(false, |m| to.starts_with(m))) {
                continue;
            }
            let on = out.entry(to.to_string()).or_default();
            if !on.contains(&name) {
                on.push(name.clone());
            }
        }
    }
    out.into_iter().map(|(to, on)| format!("{}   on {}{}", to, on[..on.len().min(3)].join(", "), if on.len() > 3 { format!(" and {} more", on.len() - 3) } else { String::new() })).collect()
}
fn copy(from: &Path, to: &Path, top: bool) -> std::io::Result<()> {
    for f in std::fs::read_dir(from)? {
        let f = f?;
        let name = f.file_name().to_string_lossy().to_string();
        if private(&name) || (top && name == "ready") {
            continue;
        }
        if f.path().is_dir() {
            std::fs::create_dir_all(to.join(&name))?;
            copy(&f.path(), &to.join(&name), false)?;
        } else {
            std::fs::copy(f.path(), to.join(&name))?;
        }
    }
    Ok(())
}
thread_local! { static WRONG: std::cell::RefCell<Vec<PathBuf>> = const { std::cell::RefCell::new(Vec::new()) }; }
// offers to put the pages with mistakes right. Yes: they're all right now
fn offer() -> Result<bool, String> {
    let mut pages = WRONG.with(|w| w.borrow().clone());
    pages.sort();
    if !fix::someone() {
        pages.iter().for_each(|p| eprintln!("To have it fixed for you:  lakerek fix {}", p.display()));
        return Ok(false);
    }
    if !fix::wants("\nDo you want me to fix the mistakes for you? It all happens on this computer.") {
        return Ok(false);
    }
    let mut all = true;
    for p in pages {
        let src = read_code(&p).unwrap_or_default();
        let (clean, guess) = fix::put_right(&p, &src)?;
        if guess {
            println!("One of the changes is a guess, so read it.");
        }
        all &= clean;
    }
    Ok(all)
}
// makes the whole website in `ready`. False when a page has a mistake, and then nothing there changes
fn make(dir: &Path, ready: &Path) -> Result<bool, String> {
    let bad = |e: std::io::Error| format!("I couldn't make the website: {}", e);
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).map_err(bad)?.filter_map(|f| f.ok()).map(|f| f.path()).filter(|p| p.extension().map_or(false, |e| e == "lak")).collect();
    files.sort();
    // a few pages at the same time
    let next = std::sync::atomic::AtomicUsize::new(0);
    let made = std::sync::Mutex::new((Vec::new(), Vec::new()));
    let many = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 6);
    std::thread::scope(|s| {
        for _ in 0..many {
            let go = || loop {
                let Some(f) = files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) else { break };
                match one(f) {
                    Ok(Some(p)) => made.lock().unwrap().0.push(p),
                    Ok(None) => {}
                    Err(()) => made.lock().unwrap().1.push(f.clone()),
                }
            };
            std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, go).unwrap();
        }
    });
    let (mut pages, wrong) = made.into_inner().unwrap();
    if !wrong.is_empty() {
        println!("{} page{} with mistakes, so the website wasn't made.", wrong.len(), if wrong.len() == 1 { "" } else { "s" });
        WRONG.with(|w| *w.borrow_mut() = wrong);
        return Ok(false);
    }
    if pages.is_empty() {
        return Err(format!("There are no pages in {}.\nWhat to do: make a file like index.lak with  page \"My website\"  in it.", dir.display()));
    }
    pages.sort_by(|a, b| a.name.cmp(&b.name));
    let _ = std::fs::remove_dir_all(ready);
    std::fs::create_dir_all(ready.join("lak")).map_err(bad)?;
    copy(dir, ready, true).map_err(bad)?;
    // a website with a manifest.json can be put on a phone like an app, and opens without internet
    let app = dir.join("manifest.json").is_file();
    let run = format!("globalThis.$SITE = {};\nglobalThis.$SERVER = \"\";\n{}", if app { 2 } else { 1 }, small(&runtime_for(&pages.iter().map(|p| p.js.as_str()).collect::<Vec<_>>())));
    let mark = |t: &str| format!("{:08x}", hash(t) as u32);
    std::fs::write(ready.join("lak/lakerek.js"), &run).map_err(bad)?;
    for p in &pages {
        let js = small(&p.js);
        std::fs::write(ready.join("lak").join(format!("{}.js", p.name)), &js).map_err(bad)?;
        let mut css = String::new();
        for f in &p.styles {
            // a look in Lakerek:  css/card.lak  becomes  css/card.css
            let made = f.strip_suffix(".lak").map(|x| format!("/{}.css", x.trim_start_matches('/')));
            if let Some(m) = &made {
                let to = ready.join(m.trim_start_matches('/'));
                if !to.exists() {
                    let css = crate::looks::read(&dir.join(f.trim_start_matches('/')))?;
                    std::fs::create_dir_all(to.parent().unwrap()).map_err(bad)?;
                    std::fs::write(&to, css).map_err(bad)?;
                }
            }
            let f = made.as_ref().unwrap_or(f);
            // the ending changes when the file does, so nobody keeps an old one
            let v = std::fs::read_to_string(ready.join(f.split('?').next().unwrap().trim_start_matches('/'))).map(|t| format!("?v={}", mark(&t))).unwrap_or_default();
            css.push_str(&format!("<link rel=\"stylesheet\" href=\"{}{}\">\n", f, if f.contains('?') { "" } else { &v }));
        }
        if !p.looks.is_empty() {
            std::fs::write(ready.join("lak").join(format!("{}.css", p.name)), &p.looks).map_err(bad)?;
            css.push_str(&format!("<link rel=\"stylesheet\" href=\"/lak/{}.css?v={}\">\n", p.name, mark(&p.looks)));
        }
        // a page of easy blocks with no style of its own gets Lakerek's
        let parts = ["hero", "section", "menu", "footer"].iter().any(|k| p.js.contains(&format!("$open(\"{}\"", k)));
        let easy = parts || p.styles.is_empty() && p.js.contains("$ui(\"") | p.js.contains("$open(\"") && ["title", "text", "row", "column", "card", "grid", "button", "input", "table", "chart", "tabs", "picture", "link", "popup", "textbox", "date", "photo", "stars", "rate", "slides", "countdown", "video", "fold", "pie_chart", "line_chart", "tracker", "before_after", "qr_code"].iter().any(|k| p.js.contains(&format!("$ui(\"{}\"", k)) || p.js.contains(&format!("$open(\"{}\"", k)));
        if easy {
            let look = format!("body{{margin:0;min-height:100vh}}\n{}", crate::PAGE_CSS);
            std::fs::write(ready.join("lak/page.css"), &look).map_err(bad)?;
            css.push_str(&format!("<link rel=\"stylesheet\" href=\"/lak/page.css?v={}\">\n", mark(&look)));
        }
        let html = format!(
            "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<!--HEAD-->\n{}<script defer src=\"/lak/lakerek.js?v={}\"></script>\n<script defer src=\"/lak/{}.js?v={}\"></script>\n</head>\n<body{}>\n<div id=\"page\"></div>\n<div id=\"out\" hidden></div>\n<canvas id=\"lak-canvas\" hidden tabindex=\"0\"></canvas>\n</body>\n</html>\n",
            css, mark(&run), p.name, mark(&js), if easy { " class=\"lak-page\"" } else { "" }
        );
        std::fs::write(ready.join(format!("{}.html", p.name)), html).map_err(bad)?;
    }
    // who may run code on these pages: only the website itself, and the two helpers it asked for
    let has = |w: &str| pages.iter().any(|p| p.js.contains(w));
    let (g, r) = (has("x_analytics("), has("robot_check"));
    let rules = format!(
        "/*\n  Content-Security-Policy: default-src 'self'; script-src 'self'{}{}; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; media-src 'self' data: blob:; connect-src 'self' data: blob: https:;{} worker-src 'self' blob:; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'self'\n  Permissions-Policy: camera=(), microphone=(), geolocation=(), payment=(), usb=()\n  Cross-Origin-Opener-Policy: same-origin-allow-popups\n/lak/*\n  Cache-Control: public, max-age=31536000, immutable\n",
        if g { " https://www.googletagmanager.com" } else { "" },
        if r { " https://challenges.cloudflare.com" } else { "" },
        if r { " frame-src https://challenges.cloudflare.com;" } else { "" }
    );
    let own = std::fs::read_to_string(dir.join("_headers")).unwrap_or_default();
    std::fs::write(ready.join("_headers"), rules + &own).map_err(bad)?;
    println!("Made {} page{}.", pages.len(), if pages.len() == 1 { "" } else { "s" });
    Ok(true)
}
pub fn run(dir: &Path, from: Option<&str>) -> Result<i32, String> {
    let ready = dir.join("ready");
    if !make(dir, &ready)? && !(offer()? && make(dir, &ready)?) {
        return Ok(1);
    }
    println!("The website is in {}", ready.display());
    let bad = |e: std::io::Error| format!("I couldn't make the website: {}", e);
    // fill every page in now, so search engines and slow phones don't have to wait for the program
    let tool = std::env::temp_dir().join("lakerek-site-ready.mjs");
    std::fs::write(&tool, READY).map_err(bad)?;
    match Command::new("node").arg(&tool).arg(&ready).arg(from.unwrap_or("")).status() {
        Ok(s) => {
            let lost = lost(&ready);
            if !lost.is_empty() {
                println!("{} that your pages point to {} in the website:", if lost.len() == 1 { "1 page or picture".into() } else { format!("{} pages or pictures", lost.len()) }, if lost.len() == 1 { "isn't" } else { "aren't" });
                lost.iter().take(12).for_each(|l| println!("  {}", l));
                if lost.len() > 12 {
                    println!("  ... and {} more", lost.len() - 12);
                }
                println!("What to do: check the spelling, or add the missing file. If your server gives that file out, it's fine.");
            }
            Ok(if s.success() { 0 } else { 1 })
        }
        Err(_) => {
            println!("The pages work, but they start empty until they load. To fill them in already, get Node.js from https://nodejs.org and do this again.");
            Ok(0)
        }
    }
}

// ---- lakerek run folder: the whole website on this computer only, made again whenever you save ----
fn marks(dir: &Path, top: bool, out: &mut Vec<(PathBuf, u64, Option<std::time::SystemTime>)>) {
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().to_string();
        if (private(&name) && !name.ends_with(".lak")) || (top && name == "ready") {
            continue;
        }
        let p = f.path();
        if p.is_dir() {
            marks(&p, false, out);
        } else if let Ok(m) = p.metadata() {
            out.push((p, m.len(), m.modified().ok()));
        }
    }
}
fn kind(end: &str) -> &'static str {
    match end {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "webmanifest" => "application/json; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        "xml" => "application/xml; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "gif" => "image/gif",
        "ico" => "image/x-icon",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "pdf" => "application/pdf",
        "wasm" => "application/wasm",
        "glb" => "model/gltf-binary",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}
// the file for an address: /cart is cart.html, and nothing outside the website
fn file_for(ready: &Path, at: &str) -> Option<PathBuf> {
    let at = at.trim_matches('/');
    if at.split('/').any(|p| p.starts_with('.') || p.contains(['\\', ':', '\0'])) {
        return None;
    }
    let p = if at.is_empty() { ready.to_path_buf() } else { ready.join(at) };
    if p.is_file() {
        return Some(p);
    }
    [ready.join(format!("{}.html", if at.is_empty() { "index" } else { at })), p.join("index.html")].into_iter().find(|p| p.is_file())
}
const AGAIN: &str = r#"<script>(() => { let was; setInterval(async () => { let now; try { now = await (await fetch("/lak/again", { cache: "no-store" })).text(); } catch (e) { return; }
const wrong = now.endsWith("!"), n = now.replace("!", ""); if (was === undefined) was = n; if (n !== was) return location.reload();
let b = document.getElementById("lak-wrong"); if (wrong && !b) { b = document.createElement("div"); b.id = "lak-wrong"; b.setAttribute("role", "alert"); b.textContent = "There's a mistake in what you saved. The black window says where. This is the page from before it."; b.style.cssText = "position:fixed;left:0;right:0;top:0;padding:12px 20px;background:#a11;color:#fff;font:600 16px/1.4 system-ui,sans-serif;z-index:99999"; document.body.append(b); } else if (!wrong && b) b.remove(); }, 1000); })();</script>"#;
struct Shown {
    ready: PathBuf,
    names: [String; 2],
    turn: std::sync::Mutex<(u64, bool)>, // how many times it was made, and whether the newest save has a mistake
}
fn answer(site: &Shown, mut s: std::net::TcpStream) -> std::io::Result<()> {
    use std::io::{Read, Write};
    s.set_read_timeout(Some(std::time::Duration::from_secs(10)))?;
    s.set_write_timeout(Some(std::time::Duration::from_secs(30)))?;
    let mut all = Vec::new();
    let mut b = [0u8; 4096];
    while !all.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = s.read(&mut b)?;
        if n == 0 || all.len() > 32 << 10 {
            return Ok(());
        }
        all.extend_from_slice(&b[..n]);
    }
    let ask = String::from_utf8_lossy(&all).to_string();
    let head = |k: &str| ask.lines().skip(1).take_while(|l| !l.is_empty()).filter_map(|l| l.split_once(':')).find(|x| x.0.eq_ignore_ascii_case(k)).map(|x| x.1.trim().to_string());
    let mut first = ask.split_whitespace();
    let (how, to) = (first.next().unwrap_or(""), first.next().unwrap_or("/"));
    let mut say = |code: &str, more: &str, body: &[u8]| -> std::io::Result<()> {
        write!(s, "HTTP/1.1 {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n{}\r\n", code, body.len(), more)?;
        if how != "HEAD" {
            s.write_all(body)?;
        }
        s.flush()
    };
    // another website can't pretend to be this one
    if !head("host").map_or(false, |h| site.names.contains(&h)) {
        return say("403 Forbidden", "", b"");
    }
    if how != "GET" && how != "HEAD" {
        return say("405 Method Not Allowed", "", b"");
    }
    let at = crate::live::decode(to.split(['?', '#']).next().unwrap_or("/"));
    if at == "/lak/again" {
        let t = *site.turn.lock().unwrap_or_else(|e| e.into_inner());
        return say("200 OK", "Content-Type: text/plain\r\n", format!("{}{}", t.0, if t.1 { "!" } else { "" }).as_bytes());
    }
    let hidden = matches!(at.trim_start_matches('/'), "_headers" | "_redirects");
    let mut found = if hidden { None } else { file_for(&site.ready, &at) };
    if found.is_none() {
        // _redirects:  /old /new 301
        for l in std::fs::read_to_string(site.ready.join("_redirects")).unwrap_or_default().lines() {
            let w: Vec<&str> = l.split('#').next().unwrap_or("").split_whitespace().collect();
            let [from, to, code @ ..] = w.as_slice() else { continue };
            let rest = if *from == at { "" } else { match from.strip_suffix('*').and_then(|f| at.strip_prefix(f)) { Some(r) => r, None => continue } };
            let to = to.replace(":splat", rest);
            if code.first() == Some(&"200") {
                found = file_for(&site.ready, &to);
            } else if !to.contains(['\r', '\n']) {
                return say("302 Found", &format!("Location: {}\r\n", to), b"");
            }
            break;
        }
    }
    let (code, p) = match found {
        Some(p) => ("200 OK", p),
        None => ("404 Not Found", site.ready.join("404.html")),
    };
    let end = p.extension().map_or(String::new(), |e| e.to_string_lossy().to_lowercase());
    let Ok(mut body) = std::fs::read(&p) else {
        return say("404 Not Found", "Content-Type: text/plain; charset=utf-8\r\n", format!("There's no page or file at {}", at).as_bytes());
    };
    if end == "html" {
        body.extend_from_slice(AGAIN.as_bytes());
    }
    let kind = format!("Content-Type: {}\r\nAccept-Ranges: bytes\r\n", kind(&end));
    // videos ask for a piece at a time
    if let Some((a, b)) = head("range").as_deref().and_then(|r| r.strip_prefix("bytes=")).and_then(|r| r.split_once('-')) {
        let (n, last) = (body.len(), b.parse::<usize>().ok());
        let (a, b) = match (a.parse::<usize>().ok(), last) {
            (Some(a), l) => (a, l.unwrap_or(n).min(n.saturating_sub(1))),
            (None, Some(l)) => (n.saturating_sub(l), n.saturating_sub(1)),
            _ => (1, 0),
        };
        if code == "200 OK" && a <= b && b < n {
            return say("206 Partial Content", &format!("{}Content-Range: bytes {}-{}/{}\r\n", kind, a, b, n), &body[a..=b]);
        }
    }
    say(code, &kind, &body)
}
pub fn host(dir: &Path, show_page: &dyn Fn(&str)) -> Result<i32, String> {
    let full = dir.canonicalize().map_err(|e| format!("I couldn't open {}: {}", dir.display(), e))?;
    let ready = std::env::temp_dir().join(format!("lakerek-site-{:016x}", hash(&full.to_string_lossy())));
    let look = || {
        let mut m = Vec::new();
        marks(dir, true, &mut m);
        m.sort();
        m
    };
    let mut was = look();
    let mut ok = make(dir, &ready)?;
    if !ok && offer()? {
        was = look();
        ok = make(dir, &ready)?;
    }
    let first: u16 = std::env::var("LAKEREK_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080);
    let wait = std::time::Duration::from_millis(40);
    // on Windows a port can look free while another program has it
    let (net, port) = (first..first.saturating_add(40))
        .filter(|p| std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], *p).into(), wait).is_err())
        .find_map(|p| std::net::TcpListener::bind(("127.0.0.1", p)).ok().map(|l| (l, p)))
        .ok_or("Every port from 8080 up is busy. Close another server first.")?;
    let site = std::sync::Arc::new(Shown { ready: ready.clone(), names: [format!("localhost:{}", port), format!("127.0.0.1:{}", port)], turn: std::sync::Mutex::new((0, !ok)) });
    let here = format!("http://localhost:{}/", port);
    println!("Your website is at {}   Only this computer can open it.", here);
    println!("Save a file and the page changes by itself. Press Ctrl+C to stop. When you're happy with it:  lakerek web {}", dir.display());
    let s = site.clone();
    std::thread::spawn(move || {
        for c in net.incoming().flatten() {
            let s = s.clone();
            let _ = std::thread::Builder::new().stack_size(256 << 10).spawn(move || { let _ = answer(&s, c); });
        }
    });
    if ok {
        show_page(&here);
    }
    let mut opened = ok;
    loop {
        std::thread::sleep(std::time::Duration::from_millis(500));
        let now = look();
        if now == was {
            continue;
        }
        was = now;
        println!("\nSaved. Making it again...");
        ok = make(dir, &ready).unwrap_or_else(|e| { println!("{}", e); false });
        let mut t = site.turn.lock().unwrap_or_else(|e| e.into_inner());
        *t = (t.0 + ok as u64, !ok);
        drop(t);
        if ok && !opened {
            opened = true;
            show_page(&here);
        }
    }
}
