// lakerek web <folder>: every page in the folder becomes part of one website, in  folder/ready
use super::*;

const READY: &str = include_str!("site_ready.mjs");

struct Page {
    name: String,
    js: String,
    styles: Vec<String>,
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
    Ok(Some(Page { name, js: format!("globalThis.$ART = {{ {}}};\n{}", art, js), styles: STYLES.with(|s| s.borrow().clone()) }))
}
fn copy(from: &Path, to: &Path, top: bool) -> std::io::Result<()> {
    for f in std::fs::read_dir(from)? {
        let f = f?;
        let name = f.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name.ends_with(".lak") || (top && name == "ready") {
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
pub fn run(dir: &Path, from: Option<&str>) -> Result<i32, String> {
    let bad = |e: std::io::Error| format!("I couldn't make the website: {}", e);
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).map_err(bad)?.filter_map(|f| f.ok()).map(|f| f.path()).filter(|p| p.extension().map_or(false, |e| e == "lak")).collect();
    files.sort();
    // a few pages at the same time
    let next = std::sync::atomic::AtomicUsize::new(0);
    let made = std::sync::Mutex::new((Vec::new(), 0));
    let many = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 6);
    std::thread::scope(|s| {
        for _ in 0..many {
            let go = || loop {
                let Some(f) = files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) else { break };
                match one(f) {
                    Ok(Some(p)) => made.lock().unwrap().0.push(p),
                    Ok(None) => {}
                    Err(()) => made.lock().unwrap().1 += 1,
                }
            };
            std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, go).unwrap();
        }
    });
    let (mut pages, wrong) = made.into_inner().unwrap();
    if wrong > 0 {
        println!("{} page{} with mistakes, so the website wasn't made.", wrong, if wrong == 1 { "" } else { "s" });
        return Ok(1);
    }
    if pages.is_empty() {
        return Err(format!("There are no pages in {}.\nWhat to do: make a file like index.lak with  page \"My website\"  in it.", dir.display()));
    }
    pages.sort_by(|a, b| a.name.cmp(&b.name));
    let ready = dir.join("ready");
    let _ = std::fs::remove_dir_all(&ready);
    std::fs::create_dir_all(ready.join("lak")).map_err(bad)?;
    copy(dir, &ready, true).map_err(bad)?;
    // a website with a manifest.json can be put on a phone like an app, and opens without internet
    let app = dir.join("manifest.json").is_file();
    let run = format!("globalThis.$SITE = {};\n{}", if app { 2 } else { 1 }, small(runtime_for(&pages.iter().map(|p| p.js.as_str()).collect::<Vec<_>>())));
    let mark = |t: &str| format!("{:08x}", hash(t) as u32);
    std::fs::write(ready.join("lak/lakerek.js"), &run).map_err(bad)?;
    for p in &pages {
        let js = small(&p.js);
        std::fs::write(ready.join("lak").join(format!("{}.js", p.name)), &js).map_err(bad)?;
        let mut css = String::new();
        for f in &p.styles {
            // the ending changes when the file does, so nobody keeps an old one
            let v = std::fs::read_to_string(ready.join(f.split('?').next().unwrap().trim_start_matches('/'))).map(|t| format!("?v={}", mark(&t))).unwrap_or_default();
            css.push_str(&format!("<link rel=\"stylesheet\" href=\"{}{}\">\n", f, if f.contains('?') { "" } else { &v }));
        }
        let html = format!(
            "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<!--HEAD-->\n{}<script defer src=\"/lak/lakerek.js?v={}\"></script>\n<script defer src=\"/lak/{}.js?v={}\"></script>\n</head>\n<body>\n<div id=\"page\"></div>\n<div id=\"out\" hidden></div>\n<canvas id=\"lak-canvas\" hidden tabindex=\"0\"></canvas>\n</body>\n</html>\n",
            css, mark(&run), p.name, mark(&js)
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
    println!("Made {} pages in {}", pages.len(), ready.display());
    // fill every page in now, so search engines and slow phones don't have to wait for the program
    let tool = std::env::temp_dir().join("lakerek-site-ready.mjs");
    std::fs::write(&tool, READY).map_err(bad)?;
    match Command::new("node").arg(&tool).arg(&ready).arg(from.unwrap_or("")).status() {
        Ok(s) if s.success() => Ok(0),
        Ok(_) => Ok(1),
        Err(_) => {
            println!("The pages work, but they start empty until they load. To fill them in already, get Node.js from https://nodejs.org and do this again.");
            Ok(0)
        }
    }
}
