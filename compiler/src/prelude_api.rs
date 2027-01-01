// ---- API: `when get "/hello/{name}"` blocks and `serve 8080` (only added when used) ----
struct ApiIn {
    path: Vec<(String, String)>,
    body: Option<J>,
}
struct Route {
    method: &'static str,
    path: &'static str,
    run: fn(&mut G, &ApiIn) -> Result<Out, String>,
    free: u8, // 1: it changes nothing that others can see, so it runs beside the others.  2: the same, and it reads the database
}
// everything the visitor sent, letter by letter: another program that signs what it sends signs exactly this
fn w_sent_text(_: usize) -> String { REQ.with(|q| q.borrow().as_ref().map_or(String::new(), |r| r.body.clone())) }
struct ApiReq {
    id: String, // a name for this visit, so its lines in every log can be found
    method: String,
    target: String,
    heads: Vec<(String, String)>,
    body: Vec<u8>,
    keep: bool,
    who: String, // the visitor's address on the network
}
// these two are the same for every visitor
static SEEN: std::sync::Mutex<Option<std::collections::HashMap<(usize, String), Vec<std::time::Instant>>>> = std::sync::Mutex::new(None);
static SHARED: std::sync::Mutex<Vec<(std::path::PathBuf, String, Vec<String>)>> = std::sync::Mutex::new(Vec::new());
thread_local! {
    static GIVEN: RefCell<Vec<(String, String, f64)>> = RefCell::new(Vec::new()); // cookies to send: name, value, days
    static JAR: RefCell<Vec<(String, String)>> = RefCell::new(Vec::new()); // what `visit` remembers, like a browser does
    static WHO: RefCell<String> = RefCell::new(String::new());
    static AS_HTML: Cell<bool> = Cell::new(false);
    static REFUSED: RefCell<Option<(u16, String)>> = RefCell::new(None);
    static HEADS: RefCell<Vec<(String, String)>> = RefCell::new(Vec::new());
}

impl ApiIn {
    // one input: from the address, then what was sent, then the ?question part
    fn get<T: Take>(&self, name: &str) -> Result<T, String> {
        let found = self.path.iter().find(|p| p.0 == name).map(|p| J::Str(p.1.clone())).or_else(|| match &self.body {
            Some(J::Obj(v)) => v.iter().find(|(k, _)| k.to_lowercase() == name).map(|x| x.1.clone()),
            _ => None,
        });
        let found = found.or_else(|| REQ.with(|q| q.borrow().as_ref().and_then(|r| form_field(&r.query, name))).map(J::Str));
        match found {
            Some(j) => T::take(&j).map_err(|e| format!("`{}` {}.", name, e)),
            None => Err(format!("`{}` is missing. Send it too: it's {}.", name, T::what())),
        }
    }
    // the whole message as one thing or list
    fn all<T: Take>(&self, name: &str) -> Result<T, String> {
        match &self.body {
            Some(J::Obj(v)) if v.len() == 1 && v[0].0.to_lowercase() == name && matches!(v[0].1, J::Obj(_) | J::Arr(_)) => T::take(&v[0].1).map_err(|e| format!("`{}` {}.", name, e)),
            Some(j) => T::take(j).map_err(|e| format!("`{}` {}.", name, e)),
            None => Err(format!("`{}` is missing. Send it as JSON: it's {}.", name, T::what())),
        }
    }
}
trait Reply {
    fn reply(&self) -> Out;
}
impl Reply for String {
    fn reply(&self) -> Out {
        let html = AS_HTML.with(|h| h.replace(false));
        if let Some((kind, data)) = self.strip_prefix("data:").filter(|_| html).and_then(|r| r.split_once(";base64,")) {
            return Out { code: 200, kind: kind.to_string(), body: from_b64(data) };
        }
        Out { code: 200, kind: String::from(if html { "text/html; charset=utf-8" } else { "text/plain; charset=utf-8" }), body: self.clone().into_bytes() }
    }
}
struct AsJson<'a, T: Js>(&'a T);
impl<'a, T: Js> AsJson<'a, T> {
    fn reply(&self) -> Out { Out { code: 200, kind: String::from("application/json; charset=utf-8"), body: self.0.js().into_bytes() } }
}
fn say_problem(code: u16, m: &str) -> Out {
    Out { code, kind: String::from("application/json; charset=utf-8"), body: format!("{{\"problem\":{}}}", jquote(m)).into_bytes() }
}
fn as_html(s: String) -> String {
    AS_HTML.with(|h| h.set(true));
    s
}
// return as_picture(words): what  photo_small  made in the page, sent back as a real picture
fn is_photo(s: &str) -> bool {
    ["data:image/jpeg;base64,", "data:image/png;base64,", "data:image/webp;base64,"].iter().find_map(|k| s.strip_prefix(k)).map_or(false, |d| !d.is_empty() && d.bytes().all(|c| c.is_ascii_alphanumeric() || b"+/=".contains(&c)))
}
fn as_photo(s: String, line: usize) -> String {
    if !is_photo(&s) {
        die(line, "That isn't a photo.".to_string(), "`as_picture` needs the text that  photo_small  gives in a page.");
    }
    as_html(s)
}
fn from_b64(t: &str) -> Vec<u8> {
    let (mut out, mut have, mut n) = (Vec::with_capacity(t.len() * 3 / 4), 0u32, 0);
    for c in t.bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => continue };
        have = have << 6 | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((have >> n) as u8);
            have &= (1 << n) - 1;
        }
    }
    out
}
// refuse 404 "No such player"
fn refuse(code: f64, m: String, line: usize) -> ! {
    if code.fract() != 0.0 || !(400.0..600.0).contains(&code) {
        die(line, format!("`refuse` can't use the number {}.", numtxt(code)), "use a number from 400 to 599, like: refuse 404 \"not found\"");
    }
    REFUSED.with(|r| *r.borrow_mut() = Some((code as u16, m.clone())));
    die(line, m, "")
}
// a visitor broke a  needs  line of a `when` block
fn api_needs(line: usize, m: String, _: &str) -> ! { refuse(400.0, m, line) }
fn web_header(n: &str) -> String {
    HEADS.with(|h| h.borrow().iter().find(|x| x.0.eq_ignore_ascii_case(n)).map(|x| x.1.clone())).unwrap_or_default()
}
fn web_cookie(n: &str) -> String {
    let c = web_header("Cookie");
    c.split(';').filter_map(|p| p.trim().split_once('=')).find(|p| p.0 == n).map(|p| urldecode(&p.1.replace('+', "%2B"))).unwrap_or_default()
}
// give_cookie "visit", key, 30   (0 days takes it away)
fn api_cookie(n: &str, v: &str, days: f64, line: usize) {
    if n.is_empty() || !n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
        die(line, format!("A cookie can't be called \"{}\".", n), "use letters, numbers, _ and - in its name, like: give_cookie \"visit\", key, 30");
    }
    let mut safe = String::new();
    for b in v.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { safe.push(b as char) } else { safe.push_str(&format!("%{:02X}", b)) }
    }
    if safe.len() > 3500 {
        die(line, "That's too long for a cookie.".into(), "keep the long part in a file, and only a short key in the cookie.");
    }
    GIVEN.with(|g| {
        let mut g = g.borrow_mut();
        g.retain(|c| c.0 != n);
        g.push((n.to_string(), safe, days.max(0.0)));
    });
}
// limit 5, 60: at most 5 from the same visitor in 60 seconds. A third part counts something else, like an email
fn api_limit(g: &mut G, most: f64, secs: f64, what: Option<String>, line: usize) {
    let _ = g;
    let key = (line, what.map(|w| format!("={}", w)).unwrap_or_else(|| WHO.with(|w| w.borrow().clone())));
    let now = std::time::Instant::now();
    let wait = (|| {
        let mut s = SEEN.lock().unwrap();
        let s = s.get_or_insert_with(Default::default);
        if s.len() > 20_000 {
            s.retain(|_, v| v.last().map_or(false, |t| now.duration_since(*t).as_secs() < 3600));
        }
        let v = s.entry(key).or_default();
        v.retain(|t| now.duration_since(*t).as_secs_f64() < secs);
        if (v.len() as f64) < most {
            v.push(now);
            return None;
        }
        Some(v.first().map_or(secs, |t| secs - now.duration_since(*t).as_secs_f64()).max(1.0).ceil())
    })();
    if let Some(w) = wait {
        refuse(429.0, format!("Slow down. Try again in {}.", if w > 90.0 { format!("{} minutes", (w / 60.0).ceil()) } else { format!("{} second{}", w, if w == 1.0 { "" } else { "s" }) }), line);
    }
}
// at: the start of the address its files get, like /photos
// not: names that stay private, like  *.psd, notes
fn api_share(p: &str, at: &str, not: &str, line: usize) {
    match std::fs::canonicalize(p) {
        Ok(d) if d.is_dir() || !at.trim_matches('/').is_empty() => {
            if d.is_dir() && std::env::current_dir().and_then(std::fs::canonicalize).map_or(false, |c| c.starts_with(&d)) {
                say("Careful: this shares the folder your program is in, with everything it saves there.\nWhat to do: put the files for visitors in a folder of their own, like:  share \"site\"\n".to_string());
            }
            let not = not.split(',').map(|x| x.trim().to_lowercase()).filter(|x| !x.is_empty()).collect();
            SHARED.lock().unwrap().push((d, at.trim_matches('/').to_string(), not))
        }
        Ok(_) => die(line, format!("\"{}\" is one file, so it needs an address.", p), "like: share(\"menu.pdf\", \"/menu.pdf\")"),
        _ => die(line, format!("I can't find \"{}\" to share.", p), "check the folder's name. It's looked for next to where the program runs."),
    }
}
// "*.psd" fits plan.psd, "draft*" fits draft 2.jpg
fn left_out(name: &str, not: &[String]) -> bool {
    let n = name.to_lowercase();
    not.iter().any(|x| match x.split_once('*') {
        Some((a, b)) => n.len() >= a.len() + b.len() && n.starts_with(a) && n.ends_with(b),
        None => n == *x,
    })
}
// a file from a shared folder. Never outside it, and never hidden files like .env, the program's own code or its passwords
fn shared_file(path: &str) -> Option<Out> {
    let rel = path.trim_start_matches('/');
    if rel.split(['/', '\\']).any(|p| p.starts_with(['.', '_']) || p.contains(':')) {
        return None;
    }
    let mine = |n: &str| { let n = n.trim_end_matches(['.', ' ']).to_lowercase(); n.ends_with(".lak") || n.ends_with("secrets.txt") || n == "settings.txt" || n.ends_with(".log") || n.ends_with("_saved.json") || n.ends_with(".before-fix.txt") };
    (|| {
        let s = SHARED.lock().unwrap();
        for (root, at, not) in s.iter() {
            if root.is_file() {
                if rel == at.as_str() {
                    return std::fs::read(root).ok().map(|d| Out { code: 200, kind: String::from(ctype_of(&root.to_string_lossy())), body: d });
                }
                continue;
            }
            let rel = if at.is_empty() { rel } else { match rel.strip_prefix(at.as_str()).and_then(|r| r.strip_prefix('/')) { Some(r) => r, None => continue } };
            if rel.split(['/', '\\']).any(|x| left_out(x, not)) {
                continue;
            }
            let mut p = root.join(rel);
            if p.is_dir() {
                p = p.join("index.html");
            }
            let Ok(p) = std::fs::canonicalize(&p) else { continue };
            if p.starts_with(root) && p.is_file() && !mine(&p.to_string_lossy()) {
                if let Ok(d) = std::fs::read(&p) {
                    return Some(Out { code: 200, kind: String::from(ctype_of(&p.to_string_lossy())), body: d });
                }
            }
        }
        None
    })()
}
fn fits(pattern: &str, path: &str) -> Option<Vec<(String, String)>> {
    let (a, b): (Vec<&str>, Vec<&str>) = (pattern.trim_matches('/').split('/').collect(), path.trim_matches('/').split('/').collect());
    if a.len() != b.len() {
        return None;
    }
    let mut got = Vec::new();
    for (x, y) in a.iter().zip(&b) {
        match x.strip_prefix('{').and_then(|x| x.strip_suffix('}')) {
            Some(n) if !y.is_empty() => got.push((n.to_string(), urldecode(&y.replace('+', "%2B")))),
            None if *x == urldecode(y) => {}
            _ => return None,
        }
    }
    Some(got)
}
fn form_json(b: &str) -> J {
    J::Obj(b.split('&').filter(|x| !x.is_empty()).map(|p| p.split_once('=').unwrap_or((p, ""))).map(|(k, v)| (urldecode(k), J::Str(urldecode(v)))).collect())
}
// ---- what the people who keep a server running need ----
static HEALTH: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None); // health_pages, and its key
static VISIT_LOG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static RUNNING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
#[derive(Default)]
struct Counts {
    asked: std::collections::BTreeMap<(String, String, u16), (u64, f64, [u64; 9])>,
    own: std::collections::BTreeMap<String, (bool, f64)>, // count_up: true, measure: false
}
static COUNTS: std::sync::Mutex<Option<Counts>> = std::sync::Mutex::new(None);
static BEGAN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
const STEPS: [f64; 8] = [0.005, 0.01, 0.05, 0.1, 0.5, 1.0, 5.0, 10.0];
fn w_health_pages(_: usize, key: &str) { *HEALTH.lock().unwrap_or_else(|e| e.into_inner()) = Some(key.trim().to_string()); }
fn w_log_visits(_: usize) { VISIT_LOG.store(true, std::sync::atomic::Ordering::Relaxed); }
fn own_count(name: &str, line: usize, f: impl FnOnce(&mut (bool, f64)), up: bool) {
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') || name.as_bytes()[0].is_ascii_digit() {
        die(line, format!("\"{}\" can't be the name of something you count.", name), "use letters, numbers and _ , like: count_up \"orders_paid\"");
    }
    f(COUNTS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).own.entry(name.to_string()).or_insert((up, 0.0)));
}
fn w_count_up(line: usize, name: &str, n: Option<f64>) { own_count(name, line, |c| c.1 += n.unwrap_or(1.0).max(0.0), true) }
fn w_measure(line: usize, name: &str, n: f64) { own_count(name, line, |c| c.1 = n, false) }
fn count_visit(how: &str, path: &str, code: u16, secs: f64) {
    let mut c = COUNTS.lock().unwrap_or_else(|e| e.into_inner());
    let e = c.get_or_insert_with(Default::default).asked.entry((how.to_string(), path.to_string(), code)).or_default();
    e.0 += 1;
    e.1 += secs;
    e.2[STEPS.iter().position(|s| secs <= *s).unwrap_or(8)] += 1;
}
// the way Prometheus reads numbers, and Grafana, Datadog and the clouds with it
fn metrics_text() -> String {
    let q = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ");
    let mut o = format!("# TYPE process_uptime_seconds gauge\nprocess_uptime_seconds {:.0}\n# TYPE http_requests_running gauge\nhttp_requests_running {}\n", BEGAN.get().map_or(0.0, |b| b.elapsed().as_secs_f64()), RUNNING.load(std::sync::atomic::Ordering::Relaxed));
    let c = COUNTS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(c) = c.as_ref() else { return o };
    o.push_str("# TYPE http_requests_total counter\n");
    for ((h, p, code), v) in &c.asked {
        o.push_str(&format!("http_requests_total{{method=\"{}\",path=\"{}\",code=\"{}\"}} {}\n", h, q(p), code, v.0));
    }
    o.push_str("# TYPE http_request_duration_seconds histogram\n");
    for ((h, p, code), v) in &c.asked {
        let who = format!("method=\"{}\",path=\"{}\",code=\"{}\"", h, q(p), code);
        let mut n = 0;
        for (i, x) in v.2.iter().enumerate() {
            n += x;
            o.push_str(&format!("http_request_duration_seconds_bucket{{{},le=\"{}\"}} {}\n", who, STEPS.get(i).map_or("+Inf".to_string(), |s| s.to_string()), n));
        }
        o.push_str(&format!("http_request_duration_seconds_sum{{{}}} {:.6}\nhttp_request_duration_seconds_count{{{}}} {}\n", who, v.1, who, v.0));
    }
    for (n, (up, v)) in &c.own {
        o.push_str(&format!("# TYPE {0}{1} {2}\n{0}{1} {3}\n", n, if *up && !n.ends_with("_total") { "_total" } else { "" }, if *up { "counter" } else { "gauge" }, numtxt(*v)));
    }
    o
}
// /health says if this copy can take visitors, and /metrics gives the numbers
fn health_page(path: &str, r: &ApiReq) -> Option<Out> {
    let key = HEALTH.lock().unwrap_or_else(|e| e.into_inner()).clone();
    // a cloud asks if the program is well, also when the program doesn't say  health_pages
    let key = if path == "/health" && in_cloud() { key.unwrap_or_default() } else { key? };
    let text = |code, kind: &str, b: String| Some(Out { code, kind: kind.to_string(), body: b.into_bytes() });
    match path {
        "/health" => {
            let well = *WELL.lock().unwrap_or_else(|e| e.into_inner());
            let (code, said) = if STOPPING.load(std::sync::atomic::Ordering::SeqCst) { (503, "stopping") } else if well.map_or(false, |f| !f()) { (503, "the database doesn't answer") } else { (200, "ok") };
            text(code, "application/json; charset=utf-8", format!("{{\"status\":{}}}", jquote(said)))
        }
        "/metrics" => {
            let given = r.heads.iter().find(|h| h.0.eq_ignore_ascii_case("authorization")).map_or("", |h| h.1.as_str());
            if !key.is_empty() && !same_bytes(given.as_bytes(), format!("Bearer {}", key).as_bytes()) {
                return Some(say_problem(401, "This page needs its key."));
            }
            text(200, "text/plain; version=0.0.4; charset=utf-8", metrics_text())
        }
        _ => None,
    }
}
fn find_route(method: &str, path: &str) -> (Option<(&'static Route, Vec<(String, String)>)>, bool) {
    let (mut hit, mut other) = (None, false);
    for x in API {
        if let Some(p) = fits(x.path, path) {
            if x.method != method {
                other = true;
            } else if hit.as_ref().map_or(true, |(_, q): &(&Route, Vec<(String, String)>)| p.len() < q.len()) {
                hit = Some((x, p));
            }
        }
    }
    (hit, other)
}
// finds the right `when` block, runs it, and turns what happened into a reply
fn api_answer(g: &mut G, r: &ApiReq, own: bool) -> Out {
    let (path, query) = r.target.split_once('?').unwrap_or((&r.target, ""));
    let method = if r.method == "HEAD" { "GET" } else { r.method.as_str() };
    let (hit, other) = find_route(method, path);
    let Some((route, params)) = hit else {
        if method == "GET" {
            if let Some(o) = health_page(path, r) {
                return o;
            }
            if let Some(o) = shared_file(&urldecode(&path.replace('+', "%2B"))) {
                return o;
            }
            if path != "/docs" && path != "/openapi.json" && r.heads.iter().any(|h| h.0.eq_ignore_ascii_case("accept") && h.1.contains("text/html")) {
                if let Some(o) = shared_file("404.html") {
                    return Out { code: 404, ..o };
                }
            }
            if path == "/docs" {
                return Out { code: 200, kind: String::from("text/html; charset=utf-8"), body: API_DOCS.as_bytes().to_vec() };
            }
            if path == "/openapi.json" {
                return Out { code: 200, kind: String::from("application/json; charset=utf-8"), body: API_SPEC.as_bytes().to_vec() };
            }
        }
        return if other { say_problem(405, &format!("{} doesn't work here. Try another way of asking, like GET or POST.", method)) } else { say_problem(404, &format!("There's nothing at {}", path)) };
    };
    let text = match std::str::from_utf8(&r.body) {
        Ok(t) => t.trim(),
        Err(_) => return say_problem(400, "What you sent isn't text I can read."),
    };
    let kind = r.heads.iter().find(|h| h.0.eq_ignore_ascii_case("content-type")).map(|h| h.1.to_lowercase()).unwrap_or_default();
    let body = if text.is_empty() {
        None
    } else if kind.contains("json") || (!kind.contains("form") && (text.starts_with('{') || text.starts_with('['))) {
        match jparse(text) {
            Some(j) => Some(j),
            None => return say_problem(400, "What you sent isn't correct JSON."),
        }
    } else {
        Some(form_json(text))
    };
    let old = REQ.with(|q| q.borrow_mut().replace(WebReq { s: None, method: r.method.clone(), path: path.to_string(), query: query.to_string(), body: String::from_utf8_lossy(&r.body).into_owned(), done: false, out: None }));
    let heads = HEADS.with(|h| h.replace(r.heads.clone()));
    let was = WHO.with(|w| w.replace(r.who.clone()));
    WHO_IS.with(|w| w.borrow_mut().clear());
    GIVEN.with(|g| g.borrow_mut().clear());
    AS_HTML.with(|h| h.set(false));
    REFUSED.with(|r| *r.borrow_mut() = None);
    let input = ApiIn { path: params, body };
    TRY_DEPTH.with(|d| d.set(d.get() + 1));
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (route.run)(g, &input)));
    TRY_DEPTH.with(|d| d.set(d.get() - 1));
    let sent = REQ.with(|q| std::mem::replace(&mut *q.borrow_mut(), old)).and_then(|q| q.out);
    HEADS.with(|h| *h.borrow_mut() = heads);
    WHO.with(|w| *w.borrow_mut() = was);
    match res {
        Ok(Ok(o)) => sent.unwrap_or(o),
        Ok(Err(m)) => say_problem(400, &m),
        Err(_) => {
            if let Some((c, m)) = REFUSED.with(|r| r.borrow_mut().take()) {
                return say_problem(c, &m);
            }
            let m = PROBLEM.with(|p| p.borrow().clone());
            if let Some(c) = kind_code(&problem_kind(&m)) {
                return say_problem(c, &m);
            }
            let l = PROBLEM_LINE.with(|p| p.get());
            let place = WHERE.get(l.wrapping_sub(1)).map(|s| s.to_string()).unwrap_or_else(|| format!("line {}", l));
            flush_out();
            eprintln!("Problem on {} while answering {} {}\n  {}", place, r.method, path, m);
            say_problem(500, &if own { format!("{} ({})", m, place) } else { "Something went wrong on the server.".to_string() })
        }
    }
}

// visit("/hello/Sam")  or  visit("POST /players", data): try a route without a server, for tests
fn api_visit(g: &mut G, what: &str, data: Option<String>, more: Vec<(String, String)>, line: usize) -> String {
    let (m, p) = match what.trim().split_once(' ') {
        Some((m, p)) => (m.to_uppercase(), p.trim().to_string()),
        None => (if data.is_some() { "POST".into() } else { "GET".to_string() }, what.trim().to_string()),
    };
    if !p.starts_with('/') {
        die(line, format!("\"{}\" isn't an address in this program.", what), "it starts with /  like: visit(\"/hello/Sam\")  or  visit(\"DELETE /players/2\")");
    }
    // JSON that's already written out goes as it is:  visit("/orders", '{"name": "Sam"}')
    let data = data.map(|d| match if d.starts_with("\"{") || d.starts_with("\"[") { jparse(&d) } else { None } {
        Some(J::Str(s)) if jparse(&s).is_some() => s,
        _ => d,
    });
    let mut heads = if data.is_some() { vec![("Content-Type".to_string(), "application/json".to_string())] } else { vec![] };
    let jar = JAR.with(|j| j.borrow().iter().map(|c| format!("{}={}", c.0, c.1)).collect::<Vec<_>>().join("; "));
    if !jar.is_empty() {
        heads.push(("Cookie".to_string(), jar));
    }
    for (k, v) in more {
        heads.retain(|h| !h.0.eq_ignore_ascii_case(&k));
        heads.push((k, v));
    }
    let o = api_answer(g, &ApiReq { id: String::new(), method: m, target: p, heads, body: data.unwrap_or_default().into_bytes(), keep: false, who: "this program".to_string() }, true);
    for (n, v, days) in GIVEN.with(|g| std::mem::take(&mut *g.borrow_mut())) {
        JAR.with(|j| {
            let mut j = j.borrow_mut();
            j.retain(|c| c.0 != n);
            if days > 0.0 {
                j.push((n, v));
            }
        });
    }
    String::from_utf8_lossy(&o.body).into_owned()
}

fn reason(c: u16) -> &'static str {
    match c {
        200 => "OK", 204 => "No Content", 206 => "Partial Content", 304 => "Not Modified", 400 => "Bad Request", 401 => "Unauthorized", 403 => "Forbidden", 404 => "Not Found", 405 => "Method Not Allowed",
        409 => "Conflict", 411 => "Length Required", 413 => "Content Too Large", 416 => "Range Not Satisfiable", 418 => "I'm a teapot", 422 => "Unprocessable Content", 429 => "Too Many Requests",
        431 => "Request Header Fields Too Large", 500 => "Internal Server Error", 501 => "Not Implemented", 503 => "Service Unavailable", _ => "Refused",
    }
}
// one line of a request, never longer than what's left
fn head_line(rd: &mut impl std::io::BufRead, left: &mut usize) -> Result<String, u16> {
    let mut v = Vec::new();
    let n = std::io::BufRead::read_until(&mut std::io::Read::take(&mut *rd, *left as u64 + 1), b'\n', &mut v).map_err(|_| 0u16)?;
    if n == 0 {
        return Err(0);
    }
    if n > *left {
        return Err(431);
    }
    *left -= n;
    if v.last() != Some(&b'\n') {
        return Err(0);
    }
    while matches!(v.last(), Some(b'\n' | b'\r')) {
        v.pop();
    }
    String::from_utf8(v).map_err(|_| 400)
}
fn read_req(rd: &mut std::io::BufReader<std::net::TcpStream>, w: &mut std::net::TcpStream) -> Result<ApiReq, u16> {
    let mut left = 64_000usize;
    let mut first = head_line(rd, &mut left)?;
    if first.is_empty() {
        first = head_line(rd, &mut left)?;
    }
    let ps: Vec<&str> = first.split(' ').collect();
    if ps.len() != 3 || !ps[2].starts_with("HTTP/1.") || !ps[1].starts_with('/') {
        return Err(400);
    }
    let mut heads: Vec<(String, String)> = Vec::new();
    loop {
        let l = head_line(rd, &mut left)?;
        if l.is_empty() {
            break;
        }
        let (k, v) = l.split_once(':').ok_or(400u16)?;
        if k.is_empty() || k.contains([' ', '\t']) {
            return Err(400);
        }
        heads.push((k.to_string(), v.trim().to_string()));
    }
    let all = |n: &str| heads.iter().filter(|h| h.0.eq_ignore_ascii_case(n)).map(|h| h.1.clone()).collect::<Vec<_>>();
    if !all("transfer-encoding").is_empty() {
        return Err(411);
    }
    let lens = all("content-length");
    let len = match lens.len() {
        0 => 0,
        1 if !lens[0].is_empty() && lens[0].bytes().all(|b| b.is_ascii_digit()) => lens[0].parse::<usize>().map_err(|_| 413u16)?,
        _ => return Err(400),
    };
    if len > 10_000_000 {
        return Err(413);
    }
    if all("expect").iter().any(|e| e.eq_ignore_ascii_case("100-continue")) {
        let _ = w.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
    }
    let mut body = Vec::new();
    std::io::Read::take(&mut *rd, len as u64).read_to_end(&mut body).map_err(|_| 0u16)?;
    if body.len() != len {
        return Err(0);
    }
    let conn = all("connection").join(",").to_lowercase();
    let keep = if ps[2] == "HTTP/1.0" { conn.contains("keep-alive") } else { !conn.contains("close") };
    // behind a front door everyone comes from the same address. The door writes the real one down, after what the visitor wrote
    let door: Vec<String> = if proxies() == 0 { vec![] } else { all("x-forwarded-for").iter().flat_map(|v| v.split(',').map(|x| x.trim().to_string()).collect::<Vec<_>>()).collect() };
    let who = door.len().checked_sub(proxies().max(1)).and_then(|k| door.get(k).cloned()).unwrap_or_else(|| w.peer_addr().map(|a| a.ip().to_string()).unwrap_or_default());
    // the one before us may have named it already
    let id = all("x-request-id").pop().filter(|i| (1..=64).contains(&i.len()) && i.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))).unwrap_or_else(|| {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        static START: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        format!("{}-{}", START.get_or_init(|| secret(8.0, 0)), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1)
    });
    Ok(ApiReq { id, method: ps[0].to_uppercase(), target: ps[1].to_string(), heads, body, keep, who })
}
fn local_name(h: &str) -> bool {
    let h = h.strip_prefix("http://").or_else(|| h.strip_prefix("https://")).unwrap_or(h).to_lowercase();
    let name = if h.starts_with('[') { h.split(']').next().unwrap_or("").to_string() + "]" } else { h.split(':').next().unwrap_or("").to_string() };
    ["localhost", "127.0.0.1", "[::1]"].contains(&name.as_str())
}
static API_CONNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
type ApiJob = (ApiReq, std::sync::mpsc::SyncSender<(Out, String)>);
fn api_client(s: std::net::TcpStream, tx: std::sync::mpsc::SyncSender<ApiJob>, everyone: bool, log: bool) {
    let _ = s.set_nodelay(true);
    let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(20)));
    let _ = s.set_write_timeout(Some(std::time::Duration::from_secs(20)));
    let Ok(s2) = s.try_clone() else { return };
    let (mut rd, mut w) = (std::io::BufReader::new(s2), s);
    loop {
        let mut keep = false;
        let mut head_only = false;
        let mut cross = String::new();
        let t = std::time::Instant::now();
        let mut shown = String::new();
        let (mut part, mut have, mut plain_get) = (None, None, false);
        let mut out = match read_req(&mut rd, &mut w) {
            Err(0) => return,
            Err(c) => say_problem(c, reason(c)),
            Ok(r) => {
                keep = r.keep;
                head_only = r.method == "HEAD";
                shown = format!("{} {}", r.method, r.target);
                cross = format!("X-Request-Id: {}\r\n", r.id);
                let h = |n: &str| r.heads.iter().find(|h| h.0.eq_ignore_ascii_case(n)).map(|h| h.1.clone());
                (part, have, plain_get) = (h("range").filter(|_| h("if-range").is_none()), h("if-none-match"), r.method == "GET" || head_only);
                let (host, origin) = (h("host").unwrap_or_default(), h("origin"));
                // only on this computer: other websites open in the browser can't reach in
                if !everyone && (!local_name(&host) || origin.as_ref().map_or(false, |o| !local_name(o))) {
                    say_problem(403, "This server only answers this computer.")
                } else {
                    if let Some(o) = origin.filter(|o| !o.contains(['\r', '\n'])) {
                        cross.push_str(&format!("Access-Control-Allow-Origin: {}\r\nVary: Origin\r\n", if everyone { "*" } else { &o }));
                    }
                    if r.method == "OPTIONS" {
                        cross.push_str("Access-Control-Allow-Methods: GET, POST, PUT, PATCH, DELETE\r\nAccess-Control-Allow-Headers: Content-Type, Authorization\r\nAccess-Control-Max-Age: 86400\r\n");
                        Out { code: 204, kind: String::from("text/plain"), body: vec![] }
                    } else {
                        let (rt, rr) = std::sync::mpsc::sync_channel(1);
                        if tx.send((r, rt)).is_err() {
                            return;
                        }
                        match rr.recv() {
                            Ok((o, more)) => {
                                cross.push_str(&more);
                                o
                            }
                            Err(_) => say_problem(500, "Something went wrong on the server."),
                        }
                    }
                }
            }
        };
        if plain_get && out.code == 200 && !cross.contains("Set-Cookie:") {
            again(&mut out, &mut cross, part, have);
        }
        let mut msg = format!(
            "HTTP/1.1 {} {}\r\n{}{}X-Content-Type-Options: nosniff\r\nX-Frame-Options: SAMEORIGIN\r\nReferrer-Policy: strict-origin-when-cross-origin\r\nCache-Control: no-cache\r\nConnection: {}\r\n\r\n",
            out.code, reason(out.code),
            if out.code == 204 || out.code == 304 { String::new() } else { format!("Content-Type: {}\r\nContent-Length: {}\r\n", out.kind, out.body.len()) },
            cross, if keep { "keep-alive" } else { "close" }
        ).into_bytes();
        if !head_only {
            msg.extend(&out.body);
        }
        if w.write_all(&msg).is_err() {
            return;
        }
        if log {
            eprintln!("{} {}  ({:.1} ms)", out.code, shown.chars().filter(|c| !c.is_control()).take(120).collect::<String>(), t.elapsed().as_secs_f64() * 1000.0);
        }
        if !keep {
            return;
        }
    }
}
// a browser that already has the same thing doesn't get it twice, and a video player can ask for one piece of a film
fn again(out: &mut Out, heads: &mut String, part: Option<String>, have: Option<String>) {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    out.body.hash(&mut h);
    let tag = format!("\"{:016x}\"", h.finish());
    heads.push_str(&format!("ETag: {}\r\n", tag));
    if have.map_or(false, |l| l.split(',').any(|x| x.trim().trim_start_matches("W/") == tag)) {
        out.code = 304;
        out.body.clear();
        return;
    }
    if !["video/", "audio/", "image/", "application/pdf", "application/zip", "application/octet-stream"].iter().any(|k| out.kind.starts_with(k)) {
        return;
    }
    heads.push_str("Accept-Ranges: bytes\r\n");
    let Some((a, z)) = part.as_deref().and_then(|p| p.trim().strip_prefix("bytes=")).filter(|p| !p.contains(',')).and_then(|p| p.split_once('-')) else { return };
    let all = out.body.len();
    // 0-99  is the first hundred,  100-  is everything after them, and  -100  is the last hundred
    let (from, to) = match (a.trim().parse::<usize>(), z.trim().parse::<usize>()) {
        (Ok(f), Ok(t)) if f <= t => (f, t.saturating_add(1).min(all)),
        (Ok(f), _) if z.trim().is_empty() => (f, all),
        (_, Ok(n)) if a.trim().is_empty() && n > 0 => (all.saturating_sub(n), all),
        _ => return,
    };
    if from >= all {
        out.code = 416;
        out.body.clear();
        heads.push_str(&format!("Content-Range: bytes */{}\r\n", all));
        return;
    }
    out.code = 206;
    out.body = out.body[from..to].to_vec();
    heads.push_str(&format!("Content-Range: bytes {}-{}/{}\r\n", from, to - 1, all));
}
// Most visitors are answered one at a time, so your variables never get mixed up. One that's waiting for the internet lets the
// next one in, and a `when` that only looks things up (Lakerek works that out when it builds the program) runs beside all the others
fn api_work(g: &mut G, rx: &std::sync::Mutex<std::sync::mpsc::Receiver<ApiJob>>, everyone: bool, over: &std::sync::atomic::AtomicBool) {
    use std::sync::atomic::Ordering::SeqCst;
    loop {
        let job = loop {
            if over.load(SeqCst) { return; }
            match rx.lock().unwrap().recv_timeout(std::time::Duration::from_millis(100)) {
                Ok(j) => break j,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => return,
            }
        };
        let (r, back) = job;
        RUNNING.fetch_add(1, SeqCst);
        let t = std::time::Instant::now();
        REQUEST_ID.with(|i| *i.borrow_mut() = r.id.clone());
        let path = r.target.split('?').next().unwrap_or("");
        let route = find_route(if r.method == "HEAD" { "GET" } else { &r.method }, path).0.map(|x| x.0);
        let mut answer = None;
        if path != "/health" { CAME.fetch_add(1, SeqCst); }
        let kind = route.map_or(if path == "/health" || path == "/metrics" { 1 } else { 0 }, |x| x.free);
        if kind > 0 {
            FREE.with(|f| f.set(true));
            AGAIN.with(|a| a.set(false));
            if kind == 1 || free_start() {
                let mut beside = g_beside(g);
                let o = api_answer(&mut beside, &r, !everyone);
                if kind == 2 { free_stop(); }
                if !AGAIN.with(|a| a.get()) { answer = Some(o); }
            }
            FREE.with(|f| f.set(false));
        }
        let mine = answer.is_none();
        let o = answer.unwrap_or_else(|| {
            visit_on();
            take_turn();
            let o = api_answer(g, &r, !everyone);
            keep(g);
            o
        });
        flush_out();
        // only this website gets its cookies back, and scripts can't read them
        let more: String = GIVEN.with(|g| std::mem::take(&mut *g.borrow_mut())).iter().map(|(n, v, days)| format!("Set-Cookie: {}={}; Path=/; Max-Age={}; HttpOnly; SameSite=Strict{}\r\n", n, v, (days * 86400.0) as u64, if r.heads.iter().any(|h| h.0.eq_ignore_ascii_case("x-forwarded-proto") && h.1 == "https") { "; Secure" } else { "" })).collect();
        if mine {
            gil_off();
            visit_off();
        }
        let secs = t.elapsed().as_secs_f64();
        count_visit(&r.method, route.map_or("(other)", |x| x.path), o.code, secs);
        if VISIT_LOG.load(SeqCst) {
            write_log("visit", &format!("{} {} {} {:.1} ms", r.method, path, o.code, secs * 1000.0));
        }
        REQUEST_ID.with(|i| i.borrow_mut().clear());
        let _ = back.send((o, more));
        RUNNING.fetch_sub(1, SeqCst);
    }
}
// Ctrl+C, or the computer that runs it says stop: no new visitors, and the ones inside get their answer first
#[cfg(windows)]
fn hear_stop() {
    #[link(name = "kernel32")]
    extern "system" { fn SetConsoleCtrlHandler(f: extern "system" fn(u32) -> i32, add: i32) -> i32; }
    extern "system" fn told(kind: u32) -> i32 {
        if STOPPING.swap(true, std::sync::atomic::Ordering::SeqCst) { return 0; } // a second time: right now
        if kind >= 2 { std::thread::sleep(std::time::Duration::from_secs(12)); } // the window closes when this returns
        1
    }
    unsafe { SetConsoleCtrlHandler(told, 1); }
}
#[cfg(unix)]
fn hear_stop() {
    extern "C" { fn signal(n: i32, f: usize) -> usize; }
    // a second time means right now. Within a second it's the same one: the computer told both this program and the one that started it
    static FIRST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    extern "C" fn told(_: i32) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        if !STOPPING.swap(true, std::sync::atomic::Ordering::SeqCst) { FIRST.store(now, std::sync::atomic::Ordering::SeqCst); }
        else if now.abs_diff(FIRST.load(std::sync::atomic::Ordering::SeqCst)) > 1000 { std::process::abort(); }
    }
    unsafe { signal(2, told as usize); signal(15, told as usize); }
}
// serve 8080: answers one visitor at a time, so your variables never get mixed up; slow readers wait on their own threads
// The same program as an AWS Lambda: it's only on, and only costs money, while somebody asks for something.
// Amazon hands it one visit at a time. Anything else that wakes it (a file, a job, a clock) goes to  when post "/event"
fn lambda(g: &mut G, at: &str, line: usize) -> ! {
    let ask = |how: &str, path: &str, body: &str| -> Option<(String, String)> {
        let mut s = std::net::TcpStream::connect(at).ok()?;
        s.write_all(format!("{} /2018-06-01/runtime/{} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}", how, path, at, body.len(), body).as_bytes()).ok()?;
        let mut all = Vec::new();
        std::io::Read::read_to_end(&mut s, &mut all).ok()?;
        let cut = all.windows(4).position(|w| w == b"\r\n\r\n")?;
        let head = String::from_utf8_lossy(&all[..cut]).into_owned();
        let mut body = all[cut + 4..].to_vec();
        if head.to_lowercase().contains("transfer-encoding: chunked") {
            let (mut out, mut i) = (Vec::new(), 0);
            while let Some(n) = body[i..].windows(2).position(|w| w == b"\r\n") {
                let size = usize::from_str_radix(std::str::from_utf8(&body[i..i + n]).ok()?.split(';').next()?.trim(), 16).ok()?;
                if size == 0 { break; }
                out.extend(body.get(i + n + 2..i + n + 2 + size)?);
                i += n + 4 + size;
            }
            body = out;
        }
        Some((head, String::from_utf8_lossy(&body).into_owned()))
    };
    loop {
        let Some((head, body)) = ask("GET", "invocation/next", "") else { die(line, "I couldn't reach Lambda.".into(), "") };
        let id = head.lines().find_map(|l| l.split_once(':').filter(|h| h.0.eq_ignore_ascii_case("lambda-runtime-aws-request-id")).map(|h| h.1.trim().to_string())).unwrap_or_default();
        let e = jparse(&body).unwrap_or(J::Null);
        let t = |p: &str| jdig(&e, p).filter(|x| !matches!(x, J::Null)).map_or(String::new(), |x| x.plain());
        let new = !t("requestContext.http.method").is_empty();
        let visit = new || !t("httpMethod").is_empty();
        let mut heads: Vec<(String, String)> = match jdig(&e, "headers") { Some(J::Obj(v)) if visit => v.iter().map(|(k, x)| (k.clone(), x.plain())).collect(), _ => vec![("content-type".into(), "application/json".into())] };
        if let Some(J::Arr(v)) = jdig(&e, "cookies") { heads.push(("cookie".into(), v.iter().map(|x| x.plain()).collect::<Vec<_>>().join("; "))); }
        let sent = if !visit { body.clone().into_bytes() } else if t("isBase64Encoded") == "true" { lambda_bytes(&t("body")) } else { t("body").into_bytes() };
        let code = |s: &str| s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{:02X}", b) }).collect::<String>();
        let query = if new { t("rawQueryString") } else { match jdig(&e, "queryStringParameters") { Some(J::Obj(v)) => v.iter().map(|(k, x)| format!("{}={}", code(k), code(&x.plain()))).collect::<Vec<_>>().join("&"), _ => String::new() } };
        let path = if new { t("rawPath") } else if visit { t("path") } else { "/event".into() };
        let who = if new { t("requestContext.http.sourceIp") } else { t("requestContext.identity.sourceIp") };
        let r = ApiReq { id: id.clone(), method: if new { t("requestContext.http.method") } else if visit { t("httpMethod") } else { "POST".into() }, target: if query.is_empty() { path } else { format!("{}?{}", path, query) }, heads, body: sent, keep: false, who };
        REQUEST_ID.with(|i| *i.borrow_mut() = id.clone());
        let began = std::time::Instant::now();
        let o = api_answer(g, &r, false);
        keep(g);
        if VISIT_LOG.load(std::sync::atomic::Ordering::Relaxed) {
            write_log("visit", &format!("{} {} {} {:.1} ms", r.method, r.target.split('?').next().unwrap_or(""), o.code, began.elapsed().as_secs_f64() * 1000.0));
        }
        flush_out();
        let cookies: Vec<String> = GIVEN.with(|g| std::mem::take(&mut *g.borrow_mut())).iter().map(|(n, v, days)| jquote(&format!("{}={}; Path=/; Max-Age={}; HttpOnly; SameSite=Strict; Secure", n, v, (days * 86400.0) as u64))).collect();
        let (body, coded) = match String::from_utf8(o.body) { Ok(t) => (t, false), Err(e) => (b64(e.as_bytes()), true) };
        let say = if visit {
            format!("{{\"statusCode\":{},\"headers\":{{\"Content-Type\":{},\"X-Request-Id\":{}}},{},\"isBase64Encoded\":{},\"body\":{}}}", o.code, jquote(&o.kind), jquote(&id), if new { format!("\"cookies\":[{}]", cookies.join(",")) } else { format!("\"multiValueHeaders\":{{\"Set-Cookie\":[{}]}}", cookies.join(",")) }, coded, jquote(&body))
        } else if o.code < 400 { if jparse(&body).is_some() { body } else { jquote(&body) } } else { String::new() };
        // a job that went wrong has to say so, or Amazon thinks it's done
        if !visit && o.code >= 400 {
            ask("POST", &format!("invocation/{}/error", id), &format!("{{\"errorType\":\"Problem\",\"errorMessage\":{}}}", jquote(&PROBLEM.with(|p| p.borrow().clone()))));
        } else {
            ask("POST", &format!("invocation/{}/response", id), &say);
        }
    }
}
fn lambda_bytes(t: &str) -> Vec<u8> {
    let (mut out, mut have, mut n) = (Vec::new(), 0u32, 0);
    for c in t.bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => continue };
        have = (have << 6 | v as u32) & 0xffffff;
        n += 6;
        if n >= 8 { n -= 8; out.push((have >> n) as u8); }
    }
    out
}
// In a container or a cloud the outside decides who can reach the server, and on which port:
//   LAKEREK_SERVER=everyone   open to everyone, on the port in PORT if there is one
//   LAKEREK_PROXIES=1         one front door stands before it, so a visitor's address is the last one in X-Forwarded-For
fn in_cloud() -> bool {
    static Y: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *Y.get_or_init(|| std::env::var("LAKEREK_SERVER").map_or(false, |v| v.trim() == "everyone"))
}
static CAME: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0); // visitors so far, without the ones that only ask if it's well
static CLOSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false); // nobody new comes in
fn proxies() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *N.get_or_init(|| std::env::var("LAKEREK_PROXIES").ok().and_then(|p| p.trim().parse().ok()).unwrap_or(0))
}
fn api_serve(g: &mut G, port: f64, who: &str, line: usize) {
    if let Ok(at) = std::env::var("AWS_LAMBDA_RUNTIME_API") {
        lambda(g, &at, line);
    }
    let cloud = in_cloud();
    let who = if cloud { "everyone" } else { who };
    let port = std::env::var("FUNCTIONS_CUSTOMHANDLER_PORT").or_else(|_| if cloud { std::env::var("PORT") } else { Err(std::env::VarError::NotPresent) }).ok().and_then(|p| p.trim().parse().ok()).unwrap_or(port);
    if port.fract() != 0.0 || !(0.0..65536.0).contains(&port) {
        die(line, format!("{} isn't a port number.", numtxt(port)), "use one like 8080:  serve 8080");
    }
    let everyone = who == "everyone";
    if !who.is_empty() && !everyone {
        die(line, format!("I don't know who \"{}\" is.", who), "write  serve 8080  for just this computer, or  serve 8080 everyone");
    }
    let first = match std::net::TcpListener::bind((if everyone { "0.0.0.0" } else { "127.0.0.1" }, port as u16)) {
        Ok(l) => l,
        Err(e) => die(line, format!("I couldn't start a server on port {} ({}).", numtxt(port), e), "another program may be using that port. Try another number, like: serve 8081"),
    };
    let port = first.local_addr().map(|a| a.port()).unwrap_or(port as u16);
    let mut all = vec![first];
    all.extend(std::net::TcpListener::bind((if everyone { "::" } else { "::1" }, port)));
    say(format!("Your server is on:  http://localhost:{}", port));
    if !API.is_empty() {
        say(format!("Try it out here:    http://localhost:{}/docs", port));
    }
    say(if everyone { "Everyone on your network can use it. Press Ctrl+C to stop.".to_string() } else { "Only this computer can use it. Press Ctrl+C to stop.".to_string() });
    flush_out();
    let log = std::io::IsTerminal::is_terminal(&std::io::stderr()) && !VISIT_LOG.load(std::sync::atomic::Ordering::Relaxed);
    let _ = BEGAN.set(std::time::Instant::now());
    hear_stop();
    let over = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    {
        let over = over.clone();
        std::thread::spawn(move || {
            use std::sync::atomic::Ordering::SeqCst;
            while !STOPPING.load(SeqCst) { std::thread::sleep(std::time::Duration::from_millis(50)); }
            // a cloud needs a moment to send the next visitors to another copy. Until then this one still answers
            if in_cloud() { std::thread::sleep(std::time::Duration::from_secs(5)); }
            // Kubernetes tells its computers one by one that this copy is leaving, and a busy one hears it late.
            // So it stays open until nobody has come for 2 seconds
            if std::env::var("KUBERNETES_SERVICE_HOST").is_ok() {
                let since = std::time::Instant::now();
                loop {
                    let n = CAME.load(SeqCst);
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    if CAME.load(SeqCst) == n || since.elapsed().as_secs() > 11 { break; }
                }
            }
            CLOSED.store(true, SeqCst);
            let t = std::time::Instant::now();
            std::thread::sleep(std::time::Duration::from_millis(150));
            while RUNNING.load(SeqCst) > 0 && t.elapsed().as_secs() < 10 { std::thread::sleep(std::time::Duration::from_millis(20)); }
            over.store(true, SeqCst);
            // something that never ends doesn't keep the program open
            std::thread::sleep(std::time::Duration::from_secs(5));
            flush_out();
            std::process::exit(0);
        });
    }
    let (tx, rx) = std::sync::mpsc::sync_channel::<ApiJob>(256);
    for l in all {
        let tx = tx.clone();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                use std::sync::atomic::Ordering::SeqCst;
                if CLOSED.load(SeqCst) { return; }
                // one visitor can't take every place and keep the others out
                static HERE: std::sync::Mutex<Vec<(std::net::IpAddr, usize)>> = std::sync::Mutex::new(Vec::new());
                let ip = s.peer_addr().map(|a| a.ip()).ok().filter(|i| !i.is_loopback() && proxies() == 0);
                if let Some(ip) = ip {
                    let mut all = HERE.lock().unwrap_or_else(|e| e.into_inner());
                    match all.iter_mut().find(|x| x.0 == ip) {
                        Some(x) if x.1 >= 100 => continue,
                        Some(x) => x.1 += 1,
                        None => all.push((ip, 1)),
                    }
                }
                let left = move || if let Some(ip) = ip {
                    let mut all = HERE.lock().unwrap_or_else(|e| e.into_inner());
                    all.iter_mut().filter(|x| x.0 == ip).for_each(|x| x.1 -= 1);
                    all.retain(|x| x.1 > 0);
                };
                if API_CONNS.load(SeqCst) >= if proxies() > 0 { 4000 } else { 500 } {
                    left();
                    continue; // too busy: drop it
                }
                API_CONNS.fetch_add(1, SeqCst);
                let tx = tx.clone();
                let ok = std::thread::Builder::new().stack_size(256 * 1024).spawn(move || {
                    api_client(s, tx, everyone, log);
                    API_CONNS.fetch_sub(1, SeqCst);
                    left();
                });
                if ok.is_err() {
                    left();
                    API_CONNS.fetch_sub(1, SeqCst);
                }
            }
        });
    }
    if !tasks_on() {
        tasks_begin();
    }
    let rx = std::sync::Arc::new(std::sync::Mutex::new(rx));
    let cores = if API.iter().any(|r| r.free > 0) { std::thread::available_parallelism().map_or(4, |n| n.get()) } else { 1 };
    for _ in 1..cores.clamp(12, 64) {
        let gp = SendBox(g as *mut G);
        let (rx, over) = (rx.clone(), over.clone());
        let _ = std::thread::Builder::new().stack_size(64 << 20).spawn(move || {
            stack_room(64 << 20);
            let gp = gp;
            let g = unsafe { &mut *gp.0 };
            api_work(g, &rx, everyone, &over);
        });
    }
    let away = Away::go(false);
    api_work(g, &rx, everyone, &over);
    away.back(g);
    say("Stopped. Everyone who was being answered got their answer.".to_string());
}
