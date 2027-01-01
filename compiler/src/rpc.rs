// How editors talk to Lakerek: messages in JSON over the keyboard and screen pipes, each with its length in front.
// Both `lakerek editor` and `lakerek debugger` use this.
use std::io::{BufRead, Read, Write};

#[derive(Clone, Debug, PartialEq)]
pub enum J {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    List(Vec<J>),
    Obj(Vec<(String, J)>),
}
static NOTHING: J = J::Null;

impl J {
    // "textDocument.uri" goes down two steps. A missing part is Null, so nothing needs checking on the way
    pub fn at(&self, path: &str) -> &J {
        let mut j = self;
        for p in path.split('.') {
            j = match j {
                J::Obj(v) => v.iter().find(|x| x.0 == p).map_or(&NOTHING, |x| &x.1),
                _ => &NOTHING,
            };
        }
        j
    }
    pub fn text(&self) -> &str {
        if let J::Str(s) = self { s } else { "" }
    }
    pub fn num(&self) -> usize {
        if let J::Num(n) = self { *n as usize } else { 0 }
    }
    pub fn yes(&self) -> bool {
        *self == J::Bool(true)
    }
    pub fn list(&self) -> &[J] {
        if let J::List(v) = self { v } else { &[] }
    }
    pub fn none(&self) -> bool {
        *self == J::Null
    }
}
impl std::fmt::Display for J {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            J::Null => f.write_str("null"),
            J::Bool(b) => write!(f, "{}", b),
            J::Num(n) if n.is_finite() => write!(f, "{}", n),
            J::Num(_) => f.write_str("null"),
            J::Str(s) => f.write_str(&crate::json_str(s)),
            J::List(v) => {
                f.write_str("[")?;
                for (i, x) in v.iter().enumerate() {
                    write!(f, "{}{}", if i > 0 { "," } else { "" }, x)?;
                }
                f.write_str("]")
            }
            J::Obj(v) => {
                f.write_str("{")?;
                for (i, (k, x)) in v.iter().enumerate() {
                    write!(f, "{}{}:{}", if i > 0 { "," } else { "" }, crate::json_str(k), x)?;
                }
                f.write_str("}")
            }
        }
    }
}
impl From<&str> for J { fn from(s: &str) -> J { J::Str(s.into()) } }
impl From<String> for J { fn from(s: String) -> J { J::Str(s) } }
impl From<&String> for J { fn from(s: &String) -> J { J::Str(s.clone()) } }
impl From<bool> for J { fn from(b: bool) -> J { J::Bool(b) } }
impl From<usize> for J { fn from(n: usize) -> J { J::Num(n as f64) } }
impl From<i32> for J { fn from(n: i32) -> J { J::Num(n as f64) } }
impl From<Vec<J>> for J { fn from(v: Vec<J>) -> J { J::List(v) } }

// obj!{ "line": 3, "name": "Sam" }
macro_rules! obj {
    ($($k:literal : $v:expr),* $(,)?) => { crate::rpc::J::Obj(vec![$(($k.to_string(), crate::rpc::J::from($v))),*]) };
}
pub(crate) use obj;

pub fn read_json(s: &str) -> Option<J> {
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    let j = value(&c, &mut i, 0)?;
    gap(&c, &mut i);
    if i == c.len() { Some(j) } else { None }
}
fn gap(c: &[char], i: &mut usize) {
    while c.get(*i).map_or(false, |x| x.is_whitespace()) {
        *i += 1;
    }
}
fn value(c: &[char], i: &mut usize, deep: usize) -> Option<J> {
    if deep > 200 {
        return None;
    }
    gap(c, i);
    match *c.get(*i)? {
        '{' | '[' => {
            let (named, end) = (c[*i] == '{', if c[*i] == '{' { '}' } else { ']' });
            *i += 1;
            let (mut all, mut names) = (Vec::new(), Vec::new());
            loop {
                gap(c, i);
                if *c.get(*i)? == end {
                    *i += 1;
                    break;
                }
                if !all.is_empty() {
                    if c[*i] != ',' {
                        return None;
                    }
                    *i += 1;
                    gap(c, i);
                }
                if named {
                    names.push(words(c, i)?);
                    gap(c, i);
                    if *c.get(*i)? != ':' {
                        return None;
                    }
                    *i += 1;
                }
                all.push(value(c, i, deep + 1)?);
            }
            Some(if named { J::Obj(names.into_iter().zip(all).collect()) } else { J::List(all) })
        }
        '"' => words(c, i).map(J::Str),
        _ => {
            let from = *i;
            while c.get(*i).map_or(false, |x| x.is_ascii_alphanumeric() || "+-.".contains(*x)) {
                *i += 1;
            }
            match c[from..*i].iter().collect::<String>().as_str() {
                "null" => Some(J::Null),
                "true" => Some(J::Bool(true)),
                "false" => Some(J::Bool(false)),
                n => n.parse().ok().map(J::Num),
            }
        }
    }
}
fn words(c: &[char], i: &mut usize) -> Option<String> {
    if *c.get(*i)? != '"' {
        return None;
    }
    *i += 1;
    let mut out = String::new();
    let four = |i: usize| c.get(i..i + 4).and_then(|h| u32::from_str_radix(&h.iter().collect::<String>(), 16).ok());
    loop {
        let ch = *c.get(*i)?;
        *i += 1;
        match ch {
            '"' => return Some(out),
            '\\' => {
                let e = *c.get(*i)?;
                *i += 1;
                match e {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    'b' => out.push('\u{8}'),
                    'f' => out.push('\u{c}'),
                    'u' => {
                        let mut n = four(*i)?;
                        *i += 4;
                        // emoji come as two halves
                        if (0xD800..0xDC00).contains(&n) && c.get(*i) == Some(&'\\') && c.get(*i + 1) == Some(&'u') {
                            let low = four(*i + 2)?;
                            if (0xDC00..0xE000).contains(&low) {
                                *i += 6;
                                n = 0x10000 + ((n - 0xD800) << 10) + (low - 0xDC00);
                            }
                        }
                        out.push(char::from_u32(n).unwrap_or('\u{FFFD}'));
                    }
                    x => out.push(x),
                }
            }
            x => out.push(x),
        }
    }
}

// the next message, or None when the editor has gone
pub fn read(from: &mut impl BufRead) -> Option<J> {
    loop {
        let mut size = None;
        loop {
            let mut l = String::new();
            if from.read_line(&mut l).ok()? == 0 {
                return None;
            }
            let l = l.trim();
            if l.is_empty() {
                break;
            }
            if let Some((k, v)) = l.split_once(':') {
                if k.trim().eq_ignore_ascii_case("content-length") {
                    size = v.trim().parse::<usize>().ok();
                }
            }
        }
        let Some(size) = size.filter(|s| *s < 1 << 28) else { continue };
        let mut b = Vec::new();
        if from.take(size as u64).read_to_end(&mut b).ok()? < size {
            return None;
        }
        if let Some(j) = read_json(&String::from_utf8_lossy(&b)) {
            return Some(j);
        }
    }
}
pub fn send(j: &J) {
    let b = j.to_string();
    let mut o = std::io::stdout().lock();
    let _ = write!(o, "Content-Length: {}\r\n\r\n{}", b.len(), b);
    let _ = o.flush();
}

// runs this same Lakerek for one job, in a process of its own, so a problem there can't stop the editor's helper
pub fn ask(args: &[&str], text: &str, dir: &std::path::Path, secs: u64) -> Option<String> {
    let mut c = std::process::Command::new(std::env::current_exe().ok()?);
    c.args(args).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    if dir.is_dir() {
        c.current_dir(dir);
    }
    quiet(&mut c);
    let mut p = c.spawn().ok()?;
    let (mut give, mut take) = (p.stdin.take()?, p.stdout.take()?);
    let text = text.to_string();
    std::thread::spawn(move || give.write_all(text.as_bytes()));
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = take.read_to_end(&mut b);
        let _ = tx.send(b);
    });
    let got = rx.recv_timeout(std::time::Duration::from_secs(secs)).ok();
    if got.is_none() {
        let _ = p.kill();
    }
    let fine = p.wait().map_or(false, |s| s.success());
    got.filter(|_| fine).map(|b| String::from_utf8_lossy(&b).to_string())
}
// no black window flashing up on Windows
pub fn quiet(c: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    let _ = c;
}

// file:///c%3A/games/my%20game.lak   <->   c:\games\my game.lak
pub fn to_path(uri: &str) -> std::path::PathBuf {
    let Some(rest) = uri.strip_prefix("file://") else { return Default::default() };
    let mut b = Vec::new();
    let r = rest.as_bytes();
    let mut i = 0;
    while i < r.len() {
        if r[i] == b'%' && i + 2 < r.len() {
            if let Some(n) = rest.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                b.push(n);
                i += 3;
                continue;
            }
        }
        b.push(r[i]);
        i += 1;
    }
    let s = String::from_utf8_lossy(&b).to_string();
    if cfg!(windows) {
        // /c:/games is on this computer, and  server/games  is on another one
        match s.strip_prefix('/') {
            Some(p) => p.replace('/', "\\").into(),
            None => format!("\\\\{}", s.replace('/', "\\")).into(),
        }
    } else {
        s.into()
    }
}
pub fn to_uri(p: &std::path::Path) -> String {
    let s = p.display().to_string();
    let s = s.trim_start_matches(r"\\?\");
    let s = if cfg!(windows) { s.replace('\\', "/") } else { s.to_string() };
    let mut out = String::from(if s.starts_with("//") { "file:" } else if s.starts_with('/') { "file://" } else { "file:///" });
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~:".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}
// the same file, however its name is written
pub fn same_file(p: &std::path::Path) -> String {
    let c = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()).display().to_string();
    let c = c.trim_start_matches(r"\\?\");
    if cfg!(windows) { c.replace('/', "\\").to_lowercase() } else { c.to_string() }
}
