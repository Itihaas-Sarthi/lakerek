// lakerek play: a page to write programs in. This little server hands out the page and turns programs into web pages.
// Programs run in the browser, shut in a frame of their own, never on this computer.
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

const BIG_PROGRAM: usize = 2 << 20;

struct Play {
    page: String,
    file: Option<PathBuf>, // lakerek play game.lak
    names: [String; 2],
}

// the examples beside Lakerek that a browser can run: file name, then its text
fn examples() -> Vec<(String, String)> {
    let mut out = Vec::new();
    let near = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("examples")));
    for f in near.and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().to_string();
        let Some(short) = name.strip_suffix(".lak") else { continue };
        // these need Python, a server or files, or are full of mistakes on purpose
        if ["python", "api", "mistakes", "new_stuff", "speed"].contains(&short) {
            continue;
        }
        if let Ok(t) = std::fs::read_to_string(f.path()) {
            out.push((short.replace('_', " "), t.replace("\r\n", "\n")));
        }
    }
    out.sort();
    out
}

// Runs Lakerek again for one program, so a slow or broken program can't stop the page from working
fn ask(cmd: &str, src: &[u8]) -> Option<Vec<u8>> {
    let mut p = Command::new(std::env::current_exe().ok()?).args([cmd, "-"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut i = p.stdin.take()?;
    let src = src.to_vec();
    std::thread::spawn(move || {
        let _ = i.write_all(&src);
    });
    let mut o = p.stdout.take()?;
    let read = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = o.read_to_end(&mut b);
        b
    });
    let start = Instant::now();
    loop {
        match p.try_wait() {
            Ok(Some(_)) => return read.join().ok(),
            Ok(None) if start.elapsed() < Duration::from_secs(10) => std::thread::sleep(Duration::from_millis(4)),
            _ => {
                let _ = p.kill();
                let _ = p.wait();
                return None;
            }
        }
    }
}

fn answer(s: &mut TcpStream, code: &str, kind: &str, body: &[u8]) {
    let h = format!("HTTP/1.1 {}\r\nContent-Type: {}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n", code, kind, body.len());
    let _ = s.write_all(h.as_bytes()).and_then(|_| s.write_all(body));
}

fn visitor(play: &Play, mut s: TcpStream) -> Option<()> {
    let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(10)));
    let mut head = Vec::new();
    let mut b = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() > 16_384 {
            return None;
        }
        s.read_exact(&mut b).ok()?;
        head.push(b[0]);
    }
    let head = String::from_utf8_lossy(&head).to_string();
    let mut lines = head.lines();
    let first: Vec<String> = lines.next()?.split(' ').map(String::from).collect();
    let headers: HashMap<String, String> = lines.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_lowercase())).collect();
    let get = |k: &str| headers.get(k).cloned().unwrap_or_default();
    let host = get("host");
    if !play.names.contains(&host) {
        answer(&mut s, "403 Forbidden", "text/plain", b"Open the playground with the link Lakerek printed.");
        return None;
    }
    let path = first.get(1)?.split('?').next()?;
    if first[0] == "GET" {
        match path {
            "/" => answer(&mut s, "200 OK", "text/html", play.page.as_bytes()),
            _ => answer(&mut s, "404 Not Found", "text/plain", b"There's nothing here."),
        }
        return None;
    }
    // only the playground's own page may ask for work, never another website that happens to be open
    if first[0] != "POST" || get("origin") != format!("http://{}", host) {
        answer(&mut s, "403 Forbidden", "text/plain", b"Only the playground's own page can use this.");
        return None;
    }
    let n: usize = get("content-length").parse().ok()?;
    if n > BIG_PROGRAM {
        answer(&mut s, "413 Too Large", "text/plain", b"That program is too big for the playground.");
        return None;
    }
    let mut body = vec![0u8; n];
    s.read_exact(&mut body).ok()?;
    let done = match path {
        "/make" => ask("play-make", &body),
        "/tidy" => ask("format", &body),
        "/fix" => ask("fix", &body),
        "/explain" => ask("explain", &body),
        "/watch" => ask("play-watch", &body),
        "/save" => play.file.as_ref().and_then(|f| {
            let tmp = f.with_extension("saving");
            std::fs::write(&tmp, &body).and_then(|_| std::fs::rename(&tmp, f)).ok().map(|_| b"saved".to_vec())
        }),
        _ => None,
    };
    match done {
        Some(b) => answer(&mut s, "200 OK", "text/plain", &b),
        None => answer(&mut s, "500 Server Error", "text/plain", b"That didn't work. Try again."),
    }
    None
}

pub fn host(file: Option<PathBuf>, words: &str, js: &dyn Fn(&str) -> String, show_page: &dyn Fn(&str)) -> Result<i32, String> {
    let first: u16 = std::env::var("LAKEREK_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8100);
    let (net, port) = (first..first.saturating_add(40))
        .find_map(|p| {
            if TcpStream::connect_timeout(&([127, 0, 0, 1], p).into(), Duration::from_millis(40)).is_ok() {
                return None;
            }
            TcpListener::bind(("127.0.0.1", p)).ok().map(|l| (l, p))
        })
        .ok_or("Every port from 8100 up is busy. Close another playground first.")?;
    let ex: Vec<String> = examples().iter().map(|(n, t)| format!("[{},{}]", js(n), js(t))).collect();
    let mine = match &file {
        Some(f) => format!("{{\"name\":{},\"code\":{}}}", js(&f.file_name().unwrap_or_default().to_string_lossy()), js(&std::fs::read_to_string(f).unwrap_or_default().replace("\r\n", "\n"))),
        None => "null".into(),
    };
    // < is written \u003c so nothing in a program can end the page's <script> early
    let data = format!("const WORDS = {}, EXAMPLES = [{}], FILE = {};", words, ex.join(","), mine).replace('<', "\\u003c");
    let page = include_str!("play.html").replacen("/*DATA*/", &data, 1).replacen("/*LESSONS*/", include_str!("lessons.js"), 1).replacen("/*PLAY*/", include_str!("play.js"), 1);
    let play = Arc::new(Play { page, file, names: [format!("localhost:{}", port), format!("127.0.0.1:{}", port)] });
    let here = format!("http://localhost:{}/", port);
    println!("The playground is open at {}\nPress Ctrl+C to stop it.", here);
    show_page(&here);
    for s in net.incoming().flatten() {
        let p = play.clone();
        std::thread::spawn(move || visitor(&p, s));
    }
    Ok(0)
}
