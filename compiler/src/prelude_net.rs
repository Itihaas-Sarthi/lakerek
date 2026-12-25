// ---- JSON, fetch, and words for files and programs (only added when used) ----
#[derive(Clone, Debug)]
enum J {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}
struct JRead<'a> {
    b: &'a [u8],
    i: usize,
    depth: u32,
}
impl<'a> JRead<'a> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\n' | b'\r' | b'\t') {
            self.i += 1;
        }
    }
    fn eat(&mut self, w: &str) -> Option<()> {
        if self.b[self.i..].starts_with(w.as_bytes()) {
            self.i += w.len();
            Some(())
        } else {
            None
        }
    }
    fn hex4(&mut self) -> Option<u32> {
        let h = std::str::from_utf8(self.b.get(self.i..self.i + 4)?).ok()?;
        self.i += 4;
        u32::from_str_radix(h, 16).ok()
    }
    fn string(&mut self) -> Option<String> {
        self.eat("\"")?;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let c = *self.b.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => {
                    let e = *self.b.get(self.i)?;
                    self.i += 1;
                    let ch = match e {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'u' => {
                            let mut v = self.hex4()?;
                            if (0xD800..0xDC00).contains(&v) {
                                self.eat("\\u")?;
                                let lo = self.hex4()?;
                                if !(0xDC00..0xE000).contains(&lo) {
                                    return None;
                                }
                                v = 0x10000 + ((v - 0xD800) << 10) + (lo - 0xDC00);
                            }
                            char::from_u32(v)?
                        }
                        b'"' | b'\\' | b'/' => e as char,
                        _ => return None,
                    };
                    out.extend(ch.to_string().as_bytes());
                }
                c if c < 0x20 => return None,
                c => out.push(c),
            }
        }
    }
    fn value(&mut self) -> Option<J> {
        self.ws();
        self.depth += 1;
        if self.depth > 200 {
            return None;
        }
        let v = match *self.b.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut v = Vec::new();
                self.ws();
                if self.eat("}").is_none() {
                    loop {
                        self.ws();
                        let k = self.string()?;
                        self.ws();
                        self.eat(":")?;
                        v.push((k, self.value()?));
                        self.ws();
                        if self.eat(",").is_none() {
                            self.eat("}")?;
                            break;
                        }
                    }
                }
                J::Obj(v)
            }
            b'[' => {
                self.i += 1;
                let mut v = Vec::new();
                self.ws();
                if self.eat("]").is_none() {
                    loop {
                        v.push(self.value()?);
                        self.ws();
                        if self.eat(",").is_none() {
                            self.eat("]")?;
                            break;
                        }
                    }
                }
                J::Arr(v)
            }
            b'"' => J::Str(self.string()?),
            b't' => self.eat("true").map(|_| J::Bool(true))?,
            b'f' => self.eat("false").map(|_| J::Bool(false))?,
            b'n' => self.eat("null").map(|_| J::Null)?,
            _ => {
                let st = self.i;
                while self.i < self.b.len() && matches!(self.b[self.i], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E') {
                    self.i += 1;
                }
                J::Num(std::str::from_utf8(&self.b[st..self.i]).ok()?.parse().ok().filter(|x: &f64| x.is_finite())?)
            }
        };
        self.depth -= 1;
        Some(v)
    }
}
fn jparse(s: &str) -> Option<J> {
    let mut r = JRead { b: s.trim_start_matches('\u{feff}').as_bytes(), i: 0, depth: 0 };
    let v = r.value()?;
    r.ws();
    if r.i == r.b.len() { Some(v) } else { None }
}
fn jquote(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}
impl J {
    fn text(&self) -> String {
        match self {
            J::Null => "null".into(),
            J::Bool(b) => b.to_string(),
            J::Num(n) => numtxt(*n),
            J::Str(s) => jquote(s),
            J::Arr(v) => format!("[{}]", v.iter().map(|x| x.text()).collect::<Vec<_>>().join(",")),
            J::Obj(v) => format!("{{{}}}", v.iter().map(|(k, x)| format!("{}:{}", jquote(k), x.text())).collect::<Vec<_>>().join(",")),
        }
    }
}

// any Lakerek value as JSON
trait Js {
    fn js(&self) -> String;
}
thread_local! {
    static JS_DEPTH: Cell<u32> = Cell::new(0);
}
impl Js for f64 {
    fn js(&self) -> String { if self.is_finite() { numtxt(*self) } else { "null".into() } }
}
impl Js for String {
    fn js(&self) -> String { jquote(self) }
}
impl Js for bool {
    fn js(&self) -> String { booltxt(*self) }
}
impl<T: Js> Js for std::rc::Rc<RefCell<Vec<T>>> {
    fn js(&self) -> String { format!("[{}]", self.borrow().iter().map(|x| x.js()).collect::<Vec<_>>().join(",")) }
}
impl<T: Js> Js for Dct<T> {
    fn js(&self) -> String { format!("{{{}}}", self.borrow().0.iter().map(|(k, v)| format!("{}:{}", jquote(k), v.js())).collect::<Vec<_>>().join(",")) }
}
impl<T: Js> Js for Th<T> {
    fn js(&self) -> String {
        let d = JS_DEPTH.with(|d| d.replace(d.get() + 1));
        let s = match &self.0 {
            Some(r) if d < 60 => r.borrow().js(), // a thing that holds itself would never end
            _ => "null".into(),
        };
        JS_DEPTH.with(|x| x.set(d));
        s
    }
}

// a value that came from outside (JSON, a form, the address) as a Lakerek value
trait Take: Sized {
    fn take(j: &J) -> Result<Self, String>;
    fn what() -> String;
}
impl Take for f64 {
    fn take(j: &J) -> Result<f64, String> {
        match j {
            J::Num(n) => Ok(*n),
            J::Str(s) => s.trim().parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("needs to be a number, like 5, but it was {}", jquote(s))),
            x => Err(format!("needs to be a number, like 5, but it was {}", x.text())),
        }
    }
    fn what() -> String { "a number".into() }
}
impl Take for String {
    fn take(j: &J) -> Result<String, String> {
        match j {
            J::Str(s) => Ok(s.clone()),
            J::Num(_) | J::Bool(_) => Ok(j.text()),
            x => Err(format!("needs to be text, but it was {}", x.text())),
        }
    }
    fn what() -> String { "some text".into() }
}
impl Take for bool {
    fn take(j: &J) -> Result<bool, String> {
        match j {
            J::Bool(b) => Ok(*b),
            J::Str(s) if ["true", "yes", "on", "1"].contains(&s.to_lowercase().as_str()) => Ok(true),
            J::Str(s) if ["false", "no", "off", "0", ""].contains(&s.to_lowercase().as_str()) => Ok(false),
            x => Err(format!("needs to be true or false, but it was {}", x.text())),
        }
    }
    fn what() -> String { "true or false".into() }
}
impl<T: Take> Take for std::rc::Rc<RefCell<Vec<T>>> {
    fn take(j: &J) -> Result<Self, String> {
        match j {
            J::Arr(v) => {
                let mut o = Vec::new();
                for (i, x) in v.iter().enumerate() {
                    o.push(T::take(x).map_err(|e| format!("has a mistake: number {} {}", i + 1, e))?);
                }
                Ok(newlst(o))
            }
            x => Err(format!("needs to be a list, but it was {}", x.text())),
        }
    }
    fn what() -> String { "a list".into() }
}
impl<T: Take> Take for Dct<T> {
    fn take(j: &J) -> Result<Self, String> {
        match j {
            J::Obj(v) => {
                let mut o = Vec::new();
                for (k, x) in v {
                    o.push((k.clone(), T::take(x).map_err(|e| format!("has a mistake: \"{}\" {}", k, e))?));
                }
                Ok(newdct(o))
            }
            x => Err(format!("needs to be a dictionary, but it was {}", x.text())),
        }
    }
    fn what() -> String { "a dictionary".into() }
}
impl<T: Take> Take for Th<T> {
    fn take(j: &J) -> Result<Self, String> { T::take(j).map(mkth) }
    fn what() -> String { T::what() }
}
fn part_of<T: Take>(j: &J, name: &str) -> Result<T, String> {
    let J::Obj(v) = j else { return Err(format!("needs to look like {{\"{}\": ...}}, but it was {}", name, j.text())) };
    match v.iter().find(|(k, _)| k.to_lowercase() == name) {
        Some((_, x)) => T::take(x).map_err(|e| format!("has a mistake: \"{}\" {}", name, e)),
        None => Err(format!("is missing \"{}\" ({})", name, T::what())),
    }
}

// dig(answer, "main.temp")   dig(answer, "players.1.name")   -> text ("" if it isn't there)
fn jdig<'a>(mut j: &'a J, path: &str) -> Option<&'a J> {
    for p in path.split('.').map(|p| p.trim()).filter(|p| !p.is_empty()) {
        j = match j {
            J::Obj(v) => &v.iter().find(|(k, _)| k == p).or_else(|| v.iter().find(|(k, _)| k.eq_ignore_ascii_case(p)))?.1,
            J::Arr(v) => v.get(p.parse::<usize>().ok()?.checked_sub(1)?)?,
            _ => return None,
        };
    }
    Some(j)
}
// text that's already JSON goes out as it is
fn as_json(s: String) -> String {
    if s.trim_start().starts_with(['[', '{']) && jparse(&s).is_some() { s } else { jquote(&s) }
}
fn json_or_die(s: &str, line: usize) -> J {
    jparse(s).unwrap_or_else(|| {
        let start: String = s.chars().take(60).collect();
        die(line, format!("This isn't JSON, so I can't look inside it: {}", if start.is_empty() { "(empty)" } else { &start }), "print it first to see what it really is.")
    })
}
fn jshow(j: &J) -> String {
    match j {
        J::Str(s) => s.clone(),
        J::Null => String::new(),
        x => x.text(),
    }
}
fn dig(s: &str, path: &str, line: usize) -> String {
    jdig(&json_or_die(s, line), path).map(jshow).unwrap_or_default()
}
// keys(answer): the names inside some JSON
fn jkeys(s: &str, line: usize) -> Lst<String> {
    newlst(match json_or_die(s, line) { J::Obj(v) => v.into_iter().map(|x| x.0).collect(), _ => Vec::new() })
}
// dig_all(answer, "players.name") -> a list with every player's name
fn dig_all(s: &str, path: &str, line: usize) -> Lst<String> {
    fn go(j: &J, ps: &[&str], out: &mut Vec<String>) {
        match (j, ps.first()) {
            (J::Arr(v), Some(p)) if p.parse::<usize>().is_err() => v.iter().for_each(|x| go(x, ps, out)),
            (J::Arr(v), None) => out.extend(v.iter().map(jshow)),
            (_, None) => out.push(jshow(j)),
            (_, Some(p)) => if let Some(x) = jdig(j, p) { go(x, &ps[1..], out) },
        }
    }
    let mut out = Vec::new();
    let ps: Vec<&str> = path.split('.').map(|p| p.trim()).filter(|p| !p.is_empty()).collect();
    go(&json_or_die(s, line), &ps, &mut out);
    newlst(out)
}

// fetch("https://...")  and  send("https://...", data).  curl comes with Windows, Mac and Linux, and does https.
fn web_get(url: &str, data: Option<String>, key: &str, line: usize) -> String {
    let url = url.trim();
    let low = url.to_lowercase();
    if !(low.starts_with("http://") || low.starts_with("https://")) || url.chars().any(|c| c.is_control()) {
        die(line, format!("\"{}\" isn't a web address.", url), "web addresses start with https://  like: fetch(\"https://example.com\")");
    }
    let mut c = std::process::Command::new("curl");
    c.args(["-q", "-sS", "-L", "--max-time", "30", "--max-redirs", "5", "--proto", "=http,https", "--proto-redir", "=http,https", "-A", "Lakerek", "-w", "\n%{http_code}"]);
    // a secret key goes in quietly, so other programs on this computer can't see it in the command
    let data = if key.trim().is_empty() {
        if data.is_some() {
            c.args(["-H", "Content-Type: application/json", "--data-binary", "@-"]);
        }
        data
    } else {
        c.args(["-K", "-"]);
        let mut s = format!("header = {}\n", curl_quote(&format!("Authorization: Bearer {}", key.trim())));
        if let Some(d) = data {
            s.push_str(&format!("header = \"Content-Type: application/json\"\ndata-raw = {}\n", curl_quote(&d)));
        }
        Some(s)
    };
    c.arg("--").arg(url).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    let mut p = match c.spawn() {
        Ok(p) => p,
        Err(_) => die(line, "I need the program `curl` to open web addresses, and it isn't on this computer.".to_string(), "install curl, then try again."),
    };
    let mut inp = p.stdin.take().unwrap();
    let w = std::thread::spawn(move || {
        if let Some(d) = data {
            let _ = inp.write_all(d.as_bytes());
        }
    });
    let out = p.wait_with_output();
    let _ = w.join();
    let Ok(out) = out else { die(line, "I couldn't open that address.".to_string(), "check your internet, and the address.") };
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let (body, code) = text.rsplit_once('\n').unwrap_or((&text, "0"));
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        let why = why.trim().splitn(2, ") ").last().unwrap_or("").to_string();
        die(line, format!("I couldn't open {} ({}).", url, why), "check your internet, and the address.");
    }
    let code: u32 = code.trim().parse().unwrap_or(0);
    if code >= 400 {
        let start: String = body.chars().take(200).collect();
        die(line, format!("{} answered with mistake {}{}", url, code, if start.trim().is_empty() { ".".to_string() } else { format!(": {}", start.trim()) }), "check the address, or put it inside  try ... if it fails.");
    }
    body.to_string()
}

fn env_get(n: &str) -> String { std::env::var(n).unwrap_or_default() }
fn args_list() -> Lst<String> { newlst(std::env::args().skip(1).collect()) }
fn file_exists(p: &str) -> bool { std::path::Path::new(p).exists() }
fn files_in(p: &str, line: usize) -> Lst<String> {
    let Ok(d) = std::fs::read_dir(if p.is_empty() { "." } else { p }) else { die(line, format!("I can't open the folder \"{}\".", p), "check the folder's name.") };
    let mut v: Vec<String> = d.flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    newlst(v)
}
// command("git status"): runs another program and gives back what it printed
fn run_program(s: &str, line: usize) -> String {
    let mut c = if cfg!(windows) { std::process::Command::new("cmd") } else { std::process::Command::new("sh") };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.raw_arg("/d /s /c \"").raw_arg(s).raw_arg("\"");
    }
    #[cfg(not(windows))]
    c.arg("-c").arg(s);
    flush_out();
    match c.stdin(std::process::Stdio::null()).output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim_end().replace("\r\n", "\n"),
        Ok(o) => {
            let e = String::from_utf8_lossy(&o.stderr).trim().to_string();
            die(line, format!("That command failed: {}", if e.is_empty() { s } else { &e }), "try it in a terminal first, to see what's wrong.")
        }
        Err(e) => die(line, format!("I couldn't run that command ({}).", e), "try it in a terminal first."),
    }
}
fn html_safe(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

// ---- the robot check and emails ----
fn curl_with(settings: &str, args: &[&str], line: usize) -> (bool, String, String) {
    let mut c = std::process::Command::new("curl");
    // passwords go in quietly, so other programs on this computer can't see them in the command
    c.args(["-q", "-sS", "--max-time", "30", "-K", "-"]).args(args).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    let Ok(mut p) = c.spawn() else { die(line, "I need the program `curl` for this, and it isn't on this computer.".to_string(), "install curl, then try again.") };
    let _ = p.stdin.take().unwrap().write_all(settings.as_bytes());
    match p.wait_with_output() {
        Ok(o) => (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned()),
        Err(_) => (false, String::new(), String::new()),
    }
}
fn curl_quote(s: &str) -> String { format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace(['\r', '\n'], "")) }
fn is_human(token: &str, line: usize) -> bool {
    let key = env_get("ROBOT_SECRET");
    if key.is_empty() {
        die(line, "The robot check needs its secret.".to_string(), "put it in the computer's setting ROBOT_SECRET, or online with:  lakerek secret yourfile.lak ROBOT_SECRET");
    }
    if token.is_empty() || token.len() > 2048 {
        return false;
    }
    let body = format!("{{\"secret\":{},\"response\":{}}}", jquote(&key), jquote(token));
    let (ok, out, _) = curl_with(&format!("url = \"https://challenges.cloudflare.com/turnstile/v0/siteverify\"\nheader = \"Content-Type: application/json\"\ndata-raw = {}\n", curl_quote(&body)), &[], line);
    ok && matches!(jparse(&out), Some(J::Obj(v)) if v.iter().any(|(k, x)| k == "success" && matches!(x, J::Bool(true))))
}
fn b64(d: &[u8]) -> String {
    let set = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::new();
    for c in d.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            o.push(if i <= c.len() { set[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    o
}
fn mail_head(s: &str) -> String {
    let s = s.split(['\r', '\n']).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
    if s.bytes().all(|b| (32..127).contains(&b)) { s } else { format!("=?UTF-8?B?{}?=", b64(s.as_bytes())) }
}
fn send_mail(to: &str, subject: &str, body: &str, line: usize) {
    let to = to.trim();
    let bad = |c: char| c.is_whitespace() || c.is_control() || "@<>(),;:\\\"".contains(c);
    let ok = to.len() <= 254 && to.split_once('@').map_or(false, |(a, b)| !a.is_empty() && !a.contains(bad) && !b.contains(bad) && b.split('.').count() > 1 && b.split('.').all(|x| !x.is_empty()));
    if !ok {
        die(line, format!("\"{}\" isn't an email address.", to), "it looks like: sam@example.com");
    }
    let (user, pass) = (env_get("EMAIL_USER").trim().to_string(), env_get("EMAIL_PASS").trim().to_string());
    if user.is_empty() || pass.is_empty() {
        die(line, "There's no email account to send from.".to_string(), "put yours in the computer's settings EMAIL_USER and EMAIL_PASS, or online with:  lakerek secret yourfile.lak EMAIL_USER");
    }
    let server = Some(env_get("EMAIL_SERVER").trim().to_string()).filter(|s| !s.is_empty()).unwrap_or("smtp.gmail.com".into());
    let name = env_get("EMAIL_NAME");
    let words = b64(body.replace("\r\n", "\n").replace('\n', "\r\n").as_bytes());
    let words: Vec<&str> = words.as_bytes().chunks(76).map(|c| std::str::from_utf8(c).unwrap()).collect();
    let id = secret(24.0, line);
    let msg = format!("From: {}<{}>\r\nTo: <{}>\r\nSubject: {}\r\nMessage-ID: <{}@{}>\r\nMIME-Version: 1.0\r\nContent-Type: text/plain; charset=UTF-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n", if name.is_empty() { String::new() } else { mail_head(&name) + " " }, user, to, mail_head(subject), id, user.rsplit('@').next().unwrap_or("lakerek"), words.join("\r\n"));
    let f = std::env::temp_dir().join(format!("lakerek-mail-{}.txt", id));
    if std::fs::write(&f, msg).is_err() {
        die(line, "I couldn't get the email ready.".to_string(), "check that this computer has space left.");
    }
    let (ok, _, why) = curl_with(&format!("url = {}\nuser = {}\nmail-from = {}\nmail-rcpt = {}\nupload-file = {}\n", curl_quote(&if server.starts_with("localhost:") || server.starts_with("127.0.0.1:") { format!("smtp://{}", server) } else { format!("smtps://{}:465", server) }), curl_quote(&format!("{}:{}", user, pass)), curl_quote(&user), curl_quote(to), curl_quote(&f.to_string_lossy())), &[], line);
    let _ = std::fs::remove_file(&f);
    if !ok {
        die(line, format!("The email didn't go out ({}).", why.trim().splitn(2, ") ").last().unwrap_or("").trim()), "check your internet, and EMAIL_USER and EMAIL_PASS. Gmail needs an app password.");
    }
}
