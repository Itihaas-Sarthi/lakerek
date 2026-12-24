// ---- web server (only added when a program uses listen) ----
use std::io::Read as _;

struct Out {
    code: u16,
    kind: String,
    body: Vec<u8>,
}
struct WebReq {
    s: Option<std::net::TcpStream>, // None = inside a `when` block, which sends the reply itself
    method: String,
    path: String,
    query: String,
    body: String,
    done: bool,
    out: Option<Out>,
}

thread_local! {
    static SRV: RefCell<Option<std::net::TcpListener>> = RefCell::new(None);
    static REQ: RefCell<Option<WebReq>> = RefCell::new(None);
}

fn web_listen(port: f64, line: usize) {
    let port = port as u16;
    match std::net::TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => SRV.with(|s| *s.borrow_mut() = Some(l)),
        Err(e) => die(line, format!("I couldn't start a server on port {} ({}).", port, e), "another program may be using that port. Try another number, like listen(8081)."),
    }
}

fn urldecode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                match u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16) {
                    Ok(v) => {
                        out.push(v);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn web_read(s: std::net::TcpStream) -> Option<WebReq> {
    s.set_read_timeout(Some(std::time::Duration::from_secs(5))).ok()?;
    let mut rd = std::io::BufReader::new(s.try_clone().ok()?);
    let mut first = String::new();
    rd.read_line(&mut first).ok()?;
    let mut parts = first.split_whitespace();
    let method = parts.next()?.to_uppercase();
    let target = parts.next()?.to_string();
    let mut len = 0usize;
    loop {
        let mut h = String::new();
        if rd.read_line(&mut h).ok()? == 0 {
            break;
        }
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    if len > 1_000_000 {
        return None;
    }
    let mut buf = vec![0u8; len];
    rd.read_exact(&mut buf).ok()?;
    let (path, query) = match target.split_once('?') {
        Some((a, b)) => (a.to_string(), b.to_string()),
        None => (target.clone(), String::new()),
    };
    Some(WebReq { s: Some(s), method, path: urldecode(&path), query, body: String::from_utf8_lossy(&buf).into_owned(), done: false, out: None })
}

fn web_send(code: u16, ctype: &str, body: &[u8]) {
    REQ.with(|q| {
        if let Some(r) = q.borrow_mut().as_mut() {
            if r.done {
                return;
            }
            r.done = true;
            let Some(s) = r.s.as_mut() else {
                r.out = Some(Out { code, kind: ctype.to_string(), body: body.to_vec() });
                return;
            };
            let reason = match code { 400 => "Bad Request", 403 => "Forbidden", 404 => "Not Found", _ => "OK" };
            let head = format!(
                "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\nCache-Control: no-cache\r\n\r\n",
                code, reason, ctype, body.len()
            );
            let _ = s.write_all(head.as_bytes());
            let _ = s.write_all(body);
            let _ = s.flush();
        }
    });
}

// a visitor that got no reply gets "not found"
fn web_finish() {
    web_send(404, "text/plain; charset=utf-8", b"Not found");
    REQ.with(|q| *q.borrow_mut() = None);
}

fn web_next(line: usize) -> String {
    web_finish();
    flush_out();
    loop {
        let got = SRV.with(|s| s.borrow().as_ref().map(|l| l.accept()));
        let stream = match got {
            None => die(line, "The server isn't started yet.".to_string(), "start it first, like: listen(8080)"),
            Some(Ok((st, _))) => st,
            Some(Err(_)) => continue,
        };
        if let Some(req) = web_read(stream) {
            let p = req.path.clone();
            REQ.with(|q| *q.borrow_mut() = Some(req));
            return p;
        }
    }
}

fn need_req(line: usize) {
    if REQ.with(|q| q.borrow().is_none()) {
        die(line, "There's no visitor yet.".to_string(), "get one first, like: page = visitor()");
    }
}

fn web_method(line: usize) -> String {
    need_req(line);
    REQ.with(|q| q.borrow().as_ref().unwrap().method.clone())
}

fn form_field(s: &str, name: &str) -> Option<String> {
    for pair in s.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        if urldecode(k) == name {
            return Some(urldecode(v));
        }
    }
    None
}

fn json_field(s: &str, name: &str) -> Option<String> {
    let key = format!("\"{}\"", name);
    let i = s.find(&key)? + key.len();
    let rest = s[i..].trim_start().strip_prefix(':')?.trim_start();
    if let Some(r) = rest.strip_prefix('"') {
        let mut out = String::new();
        let mut esc = false;
        for c in r.chars() {
            if esc {
                out.push(match c { 'n' | 't' | 'r' => ' ', c => c });
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                return Some(out);
            } else {
                out.push(c);
            }
        }
        None
    } else {
        Some(rest.chars().take_while(|c| !matches!(c, ',' | '}')).collect::<String>().trim().to_string())
    }
}

// a field the visitor sent: from a form, JSON, or the ?query. Always one line.
fn web_posted(name: &str, line: usize) -> String {
    need_req(line);
    let v = REQ.with(|q| {
        let q = q.borrow();
        let r = q.as_ref().unwrap();
        let b = r.body.trim();
        let from_body = if b.starts_with('{') { json_field(b, name) } else { form_field(b, name) };
        from_body.or_else(|| form_field(&r.query, name)).unwrap_or_default()
    });
    v.replace(['\r', '\n', '\t'], " ").trim().to_string()
}

fn web_reply_text(s: String, line: usize) {
    need_req(line);
    let t = s.trim_start();
    let ct = if t.starts_with('<') {
        "text/html; charset=utf-8"
    } else if t.starts_with('{') || t.starts_with('[') {
        "application/json; charset=utf-8"
    } else {
        "text/plain; charset=utf-8"
    };
    web_send(200, ct, s.as_bytes());
}

fn ctype_of(p: &str) -> &'static str {
    let ext = p.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "gif" => "image/gif",
        "glb" => "model/gltf-binary",
        "webmanifest" => "application/manifest+json",
        "woff2" => "font/woff2",
        "mp4" => "video/mp4",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

// sends a file; paths that try to leave the folder (.. or C:\) are refused
fn web_reply_file(p: &str, line: usize) {
    need_req(line);
    let bad = p.contains("..") || p.starts_with('/') || p.starts_with('\\') || p.contains(':');
    match if bad { None } else { std::fs::read(p).ok() } {
        Some(d) => web_send(200, ctype_of(p), &d),
        None => web_send(404, "text/plain; charset=utf-8", b"Not found"),
    }
}

fn web_notfound(line: usize) {
    need_req(line);
    web_send(404, "text/plain; charset=utf-8", b"Not found");
}
