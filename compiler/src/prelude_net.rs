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
                _ => {
                    // everything up to the next sign that means something, in one go
                    let from = self.i - 1;
                    while self.b.get(self.i).map_or(false, |c| *c != b'"' && *c != b'\\' && *c >= 0x20) {
                        self.i += 1;
                    }
                    out.extend_from_slice(&self.b[from..self.i]);
                }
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
fn jquote(s: &str) -> String { let mut o = String::with_capacity(s.len() + 2); put_quoted(&mut o, s); o }
impl J {
    // the words themselves, without the quote marks JSON puts around them
    fn plain(&self) -> String { if let J::Str(s) = self { s.clone() } else { self.text() } }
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

// a value that came from outside (JSON, a form, the address) as a Lakerek value
trait Take: Sized {
    fn take(j: &J) -> Result<Self, String>;
    fn what() -> String;
    fn blank() -> Option<Self> { None } // when a part isn't there
    fn quick(_r: &mut JRead) -> Option<Self> { None } // straight from the text, when it's all in order (see prelude_json.rs)
}
thread_local! {
    static TAKE_SOFT: Cell<bool> = Cell::new(false); // a missing part is fine: it starts blank
}
impl Take for f64 {
    fn take(j: &J) -> Result<f64, String> {
        match j {
            J::Num(n) => Ok(*n),
            J::Str(s) if s.trim().is_empty() && TAKE_SOFT.with(|s| s.get()) => Ok(0.0),
            J::Str(s) if s.contains(',') && TAKE_SOFT.with(|s| s.get()) && s.trim().split(['.']).next().unwrap().trim_start_matches('-').split(',').enumerate().all(|(i, p)| p.bytes().all(|b| b.is_ascii_digit()) && if i == 0 { (1..=3).contains(&p.len()) } else { (2..=3).contains(&p.len()) }) => s.trim().replace(',', "").parse().map_err(|_| format!("needs to be a number, like 5, but it was {}", jquote(s))),
            J::Str(s) => s.trim().parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("needs to be a number, like 5, but it was {}", jquote(s))),
            x => Err(format!("needs to be a number, like 5, but it was {}", x.text())),
        }
    }
    fn what() -> String { "a number".into() }
    fn quick(r: &mut JRead) -> Option<f64> { r.number_here() }
    fn blank() -> Option<f64> { Some(0.0) }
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
    fn quick(r: &mut JRead) -> Option<String> { r.ws(); r.string() }
    fn blank() -> Option<String> { Some(String::new()) }
}
impl Take for bool {
    fn take(j: &J) -> Result<bool, String> {
        match j {
            J::Bool(b) => Ok(*b),
            J::Str(s) if ["true", "yes", "on", "1"].contains(&s.to_lowercase().as_str()) => Ok(true),
            J::Num(n) if TAKE_SOFT.with(|t| t.get()) && (*n == 0.0 || *n == 1.0) => Ok(*n == 1.0),
            J::Str(s) if ["false", "no", "off", "0", ""].contains(&s.to_lowercase().as_str()) => Ok(false),
            x => Err(format!("needs to be true or false, but it was {}", x.text())),
        }
    }
    fn what() -> String { "true or false".into() }
    fn quick(r: &mut JRead) -> Option<bool> { r.ws(); if r.eat("true").is_some() { Some(true) } else { r.eat("false").map(|_| false) } }
    fn blank() -> Option<bool> { Some(false) }
}
impl<T: Take> Take for std::rc::Rc<RefCell<Vec<T>>> {
    fn take(j: &J) -> Result<Self, String> {
        match j {
            J::Arr(v) => {
                let mut o = Vec::new();
                for (i, x) in v.iter().enumerate() {
                    o.push(take_in(x).map_err(|e| format!("has a mistake: number {} {}", i, e))?);
                }
                Ok(newlst(o))
            }
            J::Str(s) if TAKE_SOFT.with(|t| t.get()) && s.trim_start().starts_with('[') && matches!(jparse(s), Some(J::Arr(_))) => Self::take(&jparse(s).unwrap()),
            x => Err(format!("needs to be a list, but it was {}", x.text())),
        }
    }
    fn what() -> String { "a list".into() }
    fn quick(r: &mut JRead) -> Option<Self> {
        r.open(b'[')?;
        let mut o = Vec::new();
        if !r.shut(b']') {
            loop {
                o.push(T::quick(r)?);
                if !r.more(b']')? { break }
            }
        }
        Some(newlst(o))
    }
    fn blank() -> Option<Self> { Some(newlst(Vec::new())) }
}
impl<T: Take> Take for Dct<T> {
    fn take(j: &J) -> Result<Self, String> {
        match j {
            J::Obj(v) => {
                let mut o = Vec::new();
                for (k, x) in v {
                    o.push((k.clone(), take_in(x).map_err(|e| format!("has a mistake: \"{}\" {}", k, e))?));
                }
                Ok(newdct(o))
            }
            J::Str(s) if TAKE_SOFT.with(|t| t.get()) && s.trim_start().starts_with('{') && matches!(jparse(s), Some(J::Obj(_))) => Self::take(&jparse(s).unwrap()),
            x => Err(format!("needs to be a dictionary, but it was {}", x.text())),
        }
    }
    fn what() -> String { "a dictionary".into() }
    fn quick(r: &mut JRead) -> Option<Self> {
        r.open(b'{')?;
        let mut o = Vec::new();
        if !r.shut(b'}') {
            loop {
                let k = r.name_here()?;
                o.push((k.to_string(), T::quick(r)?));
                if !r.more(b'}')? { break }
            }
        }
        Some(newdct(o))
    }
    fn blank() -> Option<Self> { Some(newdct(Vec::new())) }
}
impl<T: Take> Take for Th<T> {
    fn take(j: &J) -> Result<Self, String> { T::take(j).map(mkth) }
    fn quick(r: &mut JRead) -> Option<Self> { T::quick(r).map(mkth) }
    fn what() -> String { T::what() }
}
fn take_in<T: Take>(j: &J) -> Result<T, String> {
    match (j, TAKE_SOFT.with(|s| s.get())) {
        (J::Null, true) => T::blank().map_or_else(|| T::take(j), Ok),
        _ => T::take(j),
    }
}
// a part with a ready-made value that says its kind can be left out:  price as number or 5
fn part_left<T: Take>(j: &J, name: &str, ready: T) -> Result<T, String> {
    match j {
        J::Obj(v) if !v.iter().any(|(k, _)| k.to_lowercase() == name) => Ok(ready),
        _ => part_or(j, name, ready),
    }
}
// a part with a ready-made value:  price or 5
fn part_or<T: Take>(j: &J, name: &str, ready: T) -> Result<T, String> {
    match j {
        J::Obj(v) if TAKE_SOFT.with(|s| s.get()) && !v.iter().any(|(k, x)| k.to_lowercase() == name && !matches!(x, J::Null)) => Ok(ready),
        _ => part_of(j, name),
    }
}
// csv(orders): a list as a spreadsheet, with the names of the parts on top
fn csv_out(s: &str) -> String {
    let Some(J::Arr(rows)) = jparse(s) else { return String::new() };
    let mut heads: Vec<String> = Vec::new();
    for r in &rows {
        if let J::Obj(v) = r {
            v.iter().for_each(|x| if !heads.contains(&x.0) { heads.push(x.0.clone()) });
        }
    }
    let cell = |j: &J| {
        let t = match j { J::Str(s) => s.clone(), J::Null => String::new(), J::Bool(b) => if *b { "yes".into() } else { "no".into() }, _ => j.text() };
        // a spreadsheet would run text like  =1+2  as a formula, and that text may come from a stranger
        let t = if matches!(j, J::Str(_)) && t.starts_with(['=', '+', '-', '@', '\t', '\r']) && !t[1..].chars().all(|c| c.is_ascii_digit() || " .()-".contains(c)) && t.trim().parse::<f64>().is_err() { format!("'{}", t) } else { t };
        if t.contains(['"', ',', '\n', '\r']) || t.trim() != t { format!("\"{}\"", t.replace('"', "\"\"")) } else { t }
    };
    let mut out: Vec<String> = Vec::new();
    if !heads.is_empty() {
        out.push(heads.iter().map(|h| cell(&J::Str(h.clone()))).collect::<Vec<_>>().join(","));
    }
    for r in &rows {
        out.push(match r {
            J::Obj(v) => heads.iter().map(|h| v.iter().find(|x| x.0 == *h).map_or(String::new(), |x| cell(&x.1))).collect::<Vec<_>>().join(","),
            J::Arr(v) => v.iter().map(cell).collect::<Vec<_>>().join(","),
            j => cell(j),
        });
    }
    out.join("\n")
}
// read_csv(cake, text): a spreadsheet as JSON. Commas, semicolons or tabs between the cells
fn csv_in(s: &str, parts: &[&str], line: usize) -> String {
    let s = s.trim_start_matches('\u{feff}');
    if s.trim().is_empty() {
        return String::new();
    }
    let top = s.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let sep = [',', ';', '\t'].into_iter().rev().max_by_key(|c| top.matches(*c).count()).unwrap_or(',');
    let (mut rows, mut row, mut cell, mut quoted, mut was) = (Vec::new(), Vec::new(), String::new(), false, false);
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if quoted {
            if c != '"' { cell.push(c) } else if it.peek() == Some(&'"') { cell.push('"'); it.next(); } else { quoted = false }
        } else if c == '"' && cell.trim().is_empty() {
            cell.clear();
            quoted = true;
            was = true;
        } else if c == sep || c == '\n' {
            row.push(if was { std::mem::take(&mut cell) } else { std::mem::take(&mut cell).trim().to_string() });
            was = false;
            if c == '\n' { rows.push(std::mem::take(&mut row)) }
        } else if c != '\r' {
            cell.push(c);
        }
    }
    row.push(if was { cell } else { cell.trim().to_string() });
    rows.push(row);
    rows.retain(|r| r.iter().any(|c| !c.is_empty()));
    let heads: Vec<String> = rows.remove(0).iter().map(|h| h.trim().to_lowercase().replace([' ', '-'], "_")).collect();
    if !heads.iter().any(|h| parts.contains(&h.as_str())) {
        die(line, format!("The top line of this spreadsheet doesn't name any of the parts. It says: {}", cut_short(top.trim())), &format!("the first line needs the names: {}", parts.join(",")));
    }
    format!("[{}]", rows.iter().map(|r| format!("{{{}}}", heads.iter().zip(r).filter(|x| !x.1.is_empty()).map(|(h, c)| format!("{}:{}", jquote(h), jquote(c.strip_prefix('\'').filter(|x| x.starts_with(['=', '+', '-', '@'])).unwrap_or(c)))).collect::<Vec<_>>().join(","))).collect::<Vec<_>>().join(","))
}
// read_things(cake, text)   read_thing(cake, text)
fn read_as<T: Take>(s: &str, none: J, thing: &str, line: usize) -> T {
    if let Some(v) = read_quick(s) { return v; }
    let j = if s.trim().is_empty() { none } else {
        jparse(s).unwrap_or_else(|| die(line, format!("This text isn't JSON, so I can't read a {} from it: {}", thing, cut_short(s.trim())), "print the text first, to see what's in it. It starts with [ or {."))
    };
    TAKE_SOFT.with(|s| s.set(true));
    let r = T::take(&j);
    TAKE_SOFT.with(|s| s.set(false));
    r.unwrap_or_else(|e| die(line, format!("What was read {}.", cut_short(&e)), "check it with  print , or change the thing's parts so they fit."))
}
fn cut_short(s: &str) -> String {
    if s.chars().count() > 160 { format!("{}...", s.chars().take(160).collect::<String>()) } else { s.to_string() }
}
fn part_of<T: Take>(j: &J, name: &str) -> Result<T, String> {
    // a row like  ["Mug", 2]  has places in place of names
    if let (J::Arr(v), Ok(n)) = (j, name.parse::<usize>()) {
        return v.get(n - 1).map_or(Err(format!("needs {} or more things in it", n + 1)), |x| T::take(x).map_err(|e| format!("has a mistake: number {} {}", n - 1, e)));
    }
    let J::Obj(v) = j else { return Err(format!("needs to look like {{\"{}\": ...}}, but it was {}", name, j.text())) };
    let soft = TAKE_SOFT.with(|s| s.get());
    match v.iter().find(|(k, x)| k.to_lowercase() == name && !(soft && matches!(x, J::Null))) {
        Some((_, x)) => T::take(x).map_err(|e| format!("has a mistake: \"{}\" {}", name, e)),
        None if soft && T::blank().is_some() => Ok(T::blank().unwrap()),
        None => Err(format!("is missing \"{}\" ({})", name, T::what())),
    }
}

// dig(answer, "main.temp")   dig(answer, "players.0.name")   -> text ("" if it isn't there)
fn jdig<'a>(mut j: &'a J, path: &str) -> Option<&'a J> {
    for p in path.split('.').map(|p| p.trim()).filter(|p| !p.is_empty()) {
        j = match j {
            J::Obj(v) => &v.iter().find(|(k, _)| k == p).or_else(|| v.iter().find(|(k, _)| k.eq_ignore_ascii_case(p)))?.1,
            J::Arr(v) => v.get(p.parse::<usize>().ok()?)?,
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
    if let Some(t) = pretended(if data.is_some() { "POST" } else { "GET" }, url, data.as_deref().unwrap_or(""), line) {
        return t;
    }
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

// request("PATCH", url, data, dictionary("apikey", key)): any way of asking, with your own headers. Everything goes in quietly
// try_request("GET", url, "", ...): any answer is fine, also "404 not found". answer_code() says which one it was, 0 when nobody answered
thread_local!(static LAST_ANSWER: std::cell::RefCell<(u32, Vec<(String, String)>)> = std::cell::RefCell::new((0, Vec::new())));
fn answer_code() -> f64 { LAST_ANSWER.with(|l| l.borrow().0 as f64) }
fn answer_header(n: &str) -> String { LAST_ANSWER.with(|l| l.borrow().1.iter().find(|h| h.0.eq_ignore_ascii_case(n.trim())).map_or(String::new(), |h| h.1.clone())) }
fn try_request(method: &str, url: &str, data: &str, heads: &[(String, String)], line: usize) -> String {
    let (code, all, body) = web_ask(method, url, data, heads, line, true).unwrap_or_default();
    LAST_ANSWER.with(|l| *l.borrow_mut() = (code, all));
    body
}
fn web_request(method: &str, url: &str, data: &str, heads: &[(String, String)], line: usize) -> String {
    web_ask(method, url, data, heads, line, false).unwrap_or_default().2
}
fn web_ask(method: &str, url: &str, data: &str, heads: &[(String, String)], line: usize, any: bool) -> Option<(u32, Vec<(String, String)>, String)> {
    let (url, method) = (url.trim(), method.trim().to_uppercase());
    if let Some(t) = pretended(&method, url, data, line) {
        return Some((200, Vec::new(), t));
    }
    let low = url.to_lowercase();
    if !(low.starts_with("http://") || low.starts_with("https://")) || url.chars().any(|c| c.is_control()) {
        die(line, format!("\"{}\" isn't a web address.", url), "web addresses start with https://");
    }
    if !["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD"].contains(&method.as_str()) {
        die(line, format!("\"{}\" isn't a way to ask a server.", method), "use GET, POST, PUT, PATCH or DELETE.");
    }
    let mut s = format!("url = {}\n", curl_quote(url));
    s.push_str(&if method == "HEAD" { "head\n".to_string() } else { format!("request = {}\n", curl_quote(&method)) });
    for (k, v) in heads {
        s.push_str(&format!("header = {}\n", curl_quote(&format!("{}: {}", k.trim(), v.trim()))));
    }
    if !data.is_empty() {
        if !heads.iter().any(|h| h.0.trim().eq_ignore_ascii_case("content-type")) {
            s.push_str("header = \"Content-Type: application/json\"\n");
        }
        // a line in curl's settings can't have a line break in it, so those are written as \n
        s.push_str(&format!("data-raw = \"{}\"\n", data.replace('\\', "\\\\").replace('"', "\\\"").replace('\r', "\\r").replace('\n', "\\n")));
    }
    let (ok, text, why) = curl_with(&s, &["--proto", "=http,https", "-A", "Lakerek", "-w", if any { "\n%{header_json}\u{1}%{http_code}" } else { "\n%{http_code}" }], line);
    if !ok && any {
        return None;
    }
    if !ok {
        let why = why.trim().splitn(2, ") ").last().unwrap_or("").to_string();
        die(line, format!("I couldn't open {} ({}).", url, why), "check your internet, and the address.");
    }
    if any {
        let (rest, code) = text.rsplit_once('\u{1}').unwrap_or((&text, "0"));
        // the headers are the JSON at the very end
        let at = rest.rfind("\n{\"").unwrap_or(rest.len());
        let all = match jparse(rest.get(at + 1..).unwrap_or("")) {
            Some(J::Obj(v)) => v.into_iter().map(|(k, x)| (k, match x { J::Arr(v) => v.into_iter().map(|x| match x { J::Str(s) => s, _ => String::new() }).collect::<Vec<_>>().join(", "), _ => String::new() })).collect(),
            _ => Vec::new(),
        };
        return Some((code.trim().parse().unwrap_or(0), all, rest[..at].to_string()));
    }
    let (body, code) = text.rsplit_once('\n').unwrap_or((&text, "0"));
    let code: u32 = code.trim().parse().unwrap_or(0);
    if code >= 400 {
        let start: String = body.chars().take(1000).collect();
        die(line, format!("{} answered with mistake {}{}", url, code, if start.trim().is_empty() { ".".to_string() } else { format!(": {}", start.trim()) }), "check the address, or put it inside  try ... if it fails.");
    }
    Some((code, Vec::new(), body.to_string()))
}

// a setting comes from the computer's own settings first, then  settings.txt  and  anything.secrets.txt  beside the program, with a line for each:  PORT = 8080
fn setting(n: &str, ready: &str, line: usize) -> String {
    static READ: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    if let Ok(v) = std::env::var(n) {
        return v;
    }
    let all = READ.get_or_init(|| {
        let mut out = Vec::new();
        let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf()));
        for folder in [Some(std::path::PathBuf::from(".")), beside].into_iter().flatten() {
            let mut files: Vec<_> = std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.file_name().and_then(|n| n.to_str()).map_or(false, |n| n == "settings.txt" || n.ends_with(".secrets.txt") || n == "secrets.txt")).collect();
            files.sort();
            for f in files {
                for l in std::fs::read_to_string(f).unwrap_or_default().trim_start_matches('\u{feff}').lines() {
                    if let Some((k, v)) = l.split_once('=').filter(|_| !l.trim_start().starts_with('#')) {
                        let v = v.trim();
                        let v = v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(v);
                        out.push((k.trim().to_string(), v.to_string()));
                    }
                }
            }
        }
        out
    });
    match all.iter().find(|p| p.0 == n) {
        Some(p) => p.1.clone(),
        None if ready == "\u{1}" => die(line, format!("There's no setting called \"{}\".", n), &format!("put a line like  {} = ...  in  settings.txt  beside the program", n)),
        None => ready.to_string(),
    }
}
static LOG: std::sync::Mutex<Option<(String, u64)>> = std::sync::Mutex::new(None);
const LOG_FULL: u64 = 5_000_000;
// one line each, whatever is in the text, so nobody can write a line that looks like the program's own
fn write_log(kind: &str, said: &str) {
    let t = local_now();
    let id = REQUEST_ID.with(|r| r.borrow().clone());
    let said: String = said.trim_end().chars().map(|c| if c == '\n' || c == '\r' || c.is_control() { ' ' } else { c }).collect();
    let row = format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}  {:<7}  {}\n", t[0], t[1], t[2], t[3], t[4], t[5], kind, said);
    let row = if !LOG_JSON.load(std::sync::atomic::Ordering::Relaxed) { row } else {
        let who = WHO_IS.with(|w| w.borrow().clone());
        let more = [("request", &id), ("who", &who)].iter().filter(|x| !x.1.is_empty()).map(|(k, v)| format!(",\"{}\":{}", k, jquote(v))).collect::<String>();
        format!("{{\"time\":\"{}\",\"level\":\"{}\",\"message\":{}{}}}\n", utc_now(), match kind { "problem" => "error", k => k }, jquote(&said), more)
    };
    use std::io::Write;
    let _ = std::io::stderr().write_all(row.as_bytes());
    let mut to = LOG.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((file, size)) = to.as_mut() {
        // a full file moves over:  shop.log  is new again, and the old ones are  shop.log.1  to  shop.log.5
        if *size > LOG_FULL {
            for i in (1..5).rev() {
                let _ = std::fs::rename(format!("{}.{}", file, i), format!("{}.{}", file, i + 1));
            }
            let _ = std::fs::rename(&*file, format!("{}.1", file));
            *size = 0;
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&*file) {
            let _ = f.write_all(row.as_bytes());
            *size += row.len() as u64;
        }
    }
}
fn log_to(file: &str, line: usize) {
    if let Err(e) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        die(line, format!("The log can't be written to \"{}\": {}", file, e), "check the folder is there");
    }
    let size = std::fs::metadata(file).map(|m| m.len()).unwrap_or(0);
    *LOG.lock().unwrap_or_else(|e| e.into_inner()) = Some((file.to_string(), size));
}
static LOG_JSON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
// log_as "json":  one JSON object a line, which is what log programs like Splunk, Datadog and Loki read
fn w_log_as(line: usize, how: &str) {
    match how.trim().to_lowercase().as_str() {
        "json" => LOG_JSON.store(true, std::sync::atomic::Ordering::Relaxed),
        "words" | "text" => LOG_JSON.store(false, std::sync::atomic::Ordering::Relaxed),
        o => die(line, format!("I can't write a log as \"{}\".", o), "use  log_as \"json\"  or  log_as \"words\""),
    }
}
fn w_request_id(_: usize) -> String { REQUEST_ID.with(|r| r.borrow().clone()) }

// ---- stand-ins for the internet, in a test ----
// pretend "https://api.bank.com/rate", "83.2":  fetch, send and request get this answer from every address that starts like that
struct Fake { at: String, answer: Result<String, String> }
static FAKES: std::sync::Mutex<Vec<Fake>> = std::sync::Mutex::new(Vec::new());
static SENT: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());
fn only_in_tests(word: &str, line: usize) {
    if !TESTING.load(std::sync::atomic::Ordering::Relaxed) {
        die(line, format!("`{}` only works in a test.", word), "put it between  test  and  end test");
    }
}
fn fake(line: usize, at: &str, answer: Result<String, String>) {
    only_in_tests("pretend", line);
    FAKES.lock().unwrap_or_else(|e| e.into_inner()).insert(0, Fake { at: at.trim().to_string(), answer });
    TEST_ENDS.with(|t| t.borrow_mut().push(|| {
        FAKES.lock().unwrap_or_else(|e| e.into_inner()).clear();
        SENT.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }));
}
fn w_pretend(line: usize, at: &str, answer: &str) { fake(line, at, Ok(answer.to_string())) }
fn w_pretend_problem(line: usize, at: &str, what: &str) { fake(line, at, Err(what.to_string())) }
fn w_pretend_time(line: usize, t: &str) {
    only_in_tests("pretend_time", line);
    let n: Vec<i64> = t.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect();
    let (y, m, d) = match n[..] { [y, m, d, ..] if (1..=12).contains(&m) && (1..=31).contains(&d) => (y, m, d), _ => die(line, format!("\"{}\" isn't a day.", t), "like: pretend_time \"2027-01-31 09:00\"") };
    let (a, b) = (if m <= 2 { y - 1 } else { y }, if m > 2 { m - 3 } else { m + 9 });
    let era = a.div_euclid(400);
    let doe = (a - era * 400) * 365 + (a - era * 400) / 4 - (a - era * 400) / 100 + (153 * b + 2) / 5 + d - 1;
    let at = |k: usize| n.get(k).copied().unwrap_or(0);
    *PRETEND_TIME.lock().unwrap_or_else(|e| e.into_inner()) = Some((era * 146097 + doe - 719468) * 86400 + at(3) * 3600 + at(4) * 60 + at(5));
    TEST_ENDS.with(|t| t.borrow_mut().push(|| *PRETEND_TIME.lock().unwrap_or_else(|e| e.into_inner()) = None));
}
// asked("https://api.bank.com"):  everything the program sent there in this test, oldest first
fn w_asked(line: usize, at: &str) -> Lst<String> {
    only_in_tests("asked", line);
    newlst(SENT.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|s| s.0.split_once(' ').map_or(false, |x| x.1.starts_with(at.trim())) || s.0.starts_with(at.trim())).map(|s| if s.1.is_empty() { s.0.clone() } else { format!("{} {}", s.0, s.1) }).collect())
}
fn pretended(how: &str, url: &str, data: &str, line: usize) -> Option<String> {
    let got = {
        let f = FAKES.lock().unwrap_or_else(|e| e.into_inner());
        if f.is_empty() {
            return None;
        }
        f.iter().find(|x| url.starts_with(x.at.as_str())).map(|x| x.answer.clone())
    };
    SENT.lock().unwrap_or_else(|e| e.into_inner()).push((format!("{} {}", how, url), data.to_string()));
    match got {
        Some(Ok(t)) => Some(t),
        Some(Err(e)) => die(line, match e.trim().parse::<u32>() { Ok(n) => format!("{} answered with mistake {}.", url, n), _ => format!("I couldn't open {} ({}).", url, e) }, "check your internet, and the address."),
        // once a test pretends, it never reaches the real internet by accident
        None => die(line, format!("This test doesn't pretend anything for {}.", url), "add a line like:  pretend \"https://...\", \"the answer\""),
    }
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
fn shell_line(s: &str) -> std::process::Command {
    let mut c = if cfg!(windows) { std::process::Command::new("cmd") } else { std::process::Command::new("sh") };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.raw_arg("/d /s /c \"").raw_arg(s).raw_arg("\"");
    }
    #[cfg(not(windows))]
    c.arg("-c").arg(s);
    c
}
// try_command("git push"): the same, but a command that fails doesn't stop the program. command_worked() says how it went
thread_local!(static LAST_RUN: std::cell::RefCell<(bool, String)> = std::cell::RefCell::new((true, String::new())));
fn command_worked() -> bool { LAST_RUN.with(|l| l.borrow().0) }
fn command_mistake() -> String { LAST_RUN.with(|l| l.borrow().1.clone()) }
fn try_command(s: &str, give: &str, folder: &str, most: f64, line: usize) -> String {
    use std::process::Stdio;
    let mut c = shell_line(s);
    if !folder.is_empty() {
        if !std::path::Path::new(folder).is_dir() { die(line, format!("There's no folder \"{}\" to run that command in.", folder), "check the folder's name."); }
        c.current_dir(folder);
    }
    flush_out();
    let said = |ok: bool, why: String| LAST_RUN.with(|l| *l.borrow_mut() = (ok, why));
    let tidy = |v: Vec<u8>| String::from_utf8_lossy(&v).trim_end().replace("\r\n", "\n");
    let mut p = match c.stdin(if give.is_empty() { Stdio::null() } else { Stdio::piped() }).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
        Ok(p) => p,
        Err(e) => { said(false, e.to_string()); return String::new(); }
    };
    // all three at once, so a program that says a lot before it has read everything doesn't get stuck
    let (o, e, give) = (p.stdout.take(), p.stderr.take(), give.to_string());
    let i = p.stdin.take();
    std::thread::spawn(move || { if let Some(mut i) = i { let _ = i.write_all(give.as_bytes()); } });
    let (ots, os) = std::sync::mpsc::channel(); let (ets, es) = std::sync::mpsc::channel();
    std::thread::spawn(move || { let mut v = Vec::new(); if let Some(mut o) = o { let _ = std::io::Read::read_to_end(&mut o, &mut v); } let _ = ots.send(v); });
    std::thread::spawn(move || { let mut v = Vec::new(); if let Some(mut e) = e { let _ = std::io::Read::read_to_end(&mut e, &mut v); } let _ = ets.send(v); });
    let from = std::time::Instant::now();
    loop {
        match p.try_wait() {
            Ok(Some(st)) => {
                // a helper it left running may keep the output open, so don't wait for that forever
                let wait = std::time::Duration::from_secs(5);
                let (o, e) = (tidy(os.recv_timeout(wait).unwrap_or_default()), tidy(es.recv_timeout(wait).unwrap_or_default()));
                said(st.success(), e);
                return o;
            }
            Ok(None) if most > 0.0 && from.elapsed().as_secs_f64() > most => {
                #[cfg(windows)]
                let _ = std::process::Command::new("taskkill").args(["/T", "/F", "/PID", &p.id().to_string()]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
                let _ = p.kill();
                let _ = p.wait();
                said(false, format!("it took longer than {} seconds, so it was stopped", most));
                return String::new();
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(15)),
            Err(e) => { said(false, e.to_string()); return String::new(); }
        }
    }
}
fn run_program(s: &str, line: usize) -> String {
    let mut c = shell_line(s);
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
    if pretended("EMAIL", &format!("mailto:{}", to), &format!("{}: {}", subject, body), line).is_some() {
        return;
    }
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
