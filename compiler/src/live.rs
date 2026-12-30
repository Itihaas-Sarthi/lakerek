// The little server behind `live`: it hands out the page, keeps the shared values,
// and tells every open page when one of them changes. No Rust or internet needed to run it.
//
// Pages talk to it over a WebSocket. Each message is text split by \x01, which can't be inside JSON:
//   page -> server   put, number, version it knows, key, value, key, value...     bye, list, thing
//   server -> page   hi, page's name, version, how many people, key, value...     set, version, key, value...
//                    ok, number, version     no, number, missing keys...     n, how many people     gone, keys...     reload
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

const BIG_MESSAGE: usize = 8 << 20;
const BIG_WORLD: usize = 64 << 20;
const MANY_PEOPLE: usize = 300;

enum Out {
    Text(Arc<String>),
    Pong(Vec<u8>),
    Close,
}
#[derive(Default)]
struct World {
    v: u64,
    set: HashMap<String, (String, u64)>, // key -> (its JSON, the version that last changed it)
    size: usize,
    people: HashMap<u64, Sender<Out>>,
    byes: Vec<(u64, String, String)>, // who, which list, what to take out when they leave
    next: u64,
    dirty: bool,
    puts: u64,
}
pub struct Room {
    world: Mutex<World>,
    html: Mutex<Arc<String>>,
    file: PathBuf,
    folder: PathBuf,
    base: String, // "/" or "/k3x9qa/" when shared
    open: bool,
    names: HashSet<String>, // addresses this server is known by
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn good_key(k: &str) -> bool {
    !k.is_empty() && k.len() < 200 && k.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b':'))
}
// a value has to be proper JSON, or it would stop everyone else's page
fn good_value(s: &str) -> bool {
    fn one(b: &[u8], i: &mut usize, deep: u32) -> bool {
        match b.get(*i) {
            Some(b'"') => {
                *i += 1;
                while let Some(&c) = b.get(*i) {
                    *i += 1;
                    match c {
                        b'"' => return true,
                        b'\\' => {
                            let k = b.get(*i).copied().unwrap_or(0);
                            *i += 1;
                            if k == b'u' {
                                if !b.get(*i..*i + 4).map_or(false, |h| h.iter().all(u8::is_ascii_hexdigit)) {
                                    return false;
                                }
                                *i += 4;
                            } else if !b"\"\\/bfnrt".contains(&k) {
                                return false;
                            }
                        }
                        c if c < 32 => return false,
                        _ => {}
                    }
                }
                false
            }
            Some(&c @ (b'[' | b'{')) => {
                *i += 1;
                let end = if c == b'[' { b']' } else { b'}' };
                if deep > 60 {
                    return false;
                }
                if b.get(*i) == Some(&end) {
                    *i += 1;
                    return true;
                }
                loop {
                    if c == b'{' {
                        if b.get(*i) != Some(&b'"') || !one(b, i, deep + 1) || b.get(*i) != Some(&b':') {
                            return false;
                        }
                        *i += 1;
                    }
                    if !one(b, i, deep + 1) {
                        return false;
                    }
                    *i += 1;
                    match b.get(*i - 1) {
                        Some(b',') => {}
                        Some(e) if *e == end => return true,
                        _ => return false,
                    }
                }
            }
            _ => {
                let from = *i;
                while b.get(*i).map_or(false, |c| c.is_ascii_alphanumeric() || b"+-.".contains(c)) {
                    *i += 1;
                }
                let w = std::str::from_utf8(&b[from..*i]).unwrap_or("");
                matches!(w, "true" | "false" | "null") || w.starts_with(|c: char| c == '-' || c.is_ascii_digit()) && !w.ends_with('.') && w.parse::<f64>().is_ok()
            }
        }
    }
    let mut i = 0;
    one(s.as_bytes(), &mut i, 0) && i == s.len()
}
// the things a value points at:  {"r":"a1.5"}. Quotes inside text are written \" so text can't look like this
fn refs(s: &str) -> impl Iterator<Item = &str> {
    s.split("{\"r\":\"").skip(1).filter_map(|p| p.split_once('"').map(|p| p.0))
}
// ["l",1,"two",{"r":"x"}]  ->  "l"   1   "two"   {"r":"x"}
fn pieces(s: &str) -> Vec<&str> {
    let s = s.strip_prefix('[').and_then(|s| s.strip_suffix(']')).unwrap_or("");
    let (mut out, mut from, mut depth, mut text, mut skip) = (Vec::new(), 0, 0i32, false, false);
    for (i, c) in s.bytes().enumerate() {
        if text {
            if skip {
                skip = false;
            } else if c == b'\\' {
                skip = true;
            } else if c == b'"' {
                text = false;
            }
            continue;
        }
        match c {
            b'"' => text = true,
            b'[' | b'{' => depth += 1,
            b']' | b'}' => depth -= 1,
            b',' if depth == 0 => {
                out.push(&s[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    if from < s.len() {
        out.push(&s[from..]);
    }
    out
}

impl World {
    fn tell(&self, msg: String, but: u64) {
        let m = Arc::new(msg);
        for (id, p) in &self.people {
            if *id != but {
                let _ = p.send(Out::Text(m.clone()));
            }
        }
    }
    fn write(&mut self, k: &str, val: &str) {
        let v = self.v;
        self.size += k.len() + val.len();
        if let Some(old) = self.set.insert(k.to_string(), (val.to_string(), v)) {
            self.size -= (k.len() + old.0.len()).min(self.size);
        }
        self.dirty = true;
    }
    // a page changed something. Err: someone else changed the same thing first (or it uses things that are gone)
    fn put(&mut self, base: u64, pairs: &[&str]) -> Result<(), Vec<String>> {
        if pairs.len() % 2 == 1 || pairs.chunks(2).any(|p| !good_key(p[0]) || !good_value(p[1])) {
            return Err(vec![]);
        }
        if pairs.chunks(2).any(|p| self.set.get(p[0]).map_or(false, |o| o.1 > base)) {
            return Err(vec![]);
        }
        let mine: HashSet<&str> = pairs.chunks(2).map(|p| p[0]).collect();
        let lost: Vec<String> = pairs.chunks(2).flat_map(|p| refs(p[1])).filter(|r| !mine.contains(r) && !self.set.contains_key(*r)).map(String::from).collect();
        if !lost.is_empty() {
            return Err(lost);
        }
        if self.size + pairs.iter().map(|p| p.len()).sum::<usize>() > BIG_WORLD {
            return Err(vec![]);
        }
        self.v += 1;
        for p in pairs.chunks(2) {
            self.write(p[0], p[1]);
        }
        self.puts += 1;
        if self.puts % 400 == 0 {
            self.tidy();
        }
        Ok(())
    }
    // forget things that no shared variable can reach any more
    fn tidy(&mut self) {
        let mut keep: HashSet<String> = self.set.keys().filter(|k| k.starts_with("v:")).cloned().collect();
        let mut todo: Vec<String> = keep.iter().cloned().collect();
        while let Some(k) = todo.pop() {
            if let Some((s, _)) = self.set.get(&k) {
                for r in refs(s) {
                    if !keep.contains(r) {
                        keep.insert(r.to_string());
                        todo.push(r.to_string());
                    }
                }
            }
        }
        let gone: Vec<String> = self.set.keys().filter(|k| !keep.contains(*k)).cloned().collect();
        if gone.is_empty() {
            return;
        }
        for k in &gone {
            if let Some(o) = self.set.remove(k) {
                self.size -= (k.len() + o.0.len()).min(self.size);
            }
        }
        self.tell(format!("gone\x01{}", gone.join("\x01")), 0);
    }
    // remove me from players when i leave
    fn leave(&mut self, who: u64) {
        let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.byes).into_iter().partition(|b| b.0 == who);
        self.byes = rest;
        for (_, list, what) in mine {
            let Some((s, _)) = self.set.get(&list) else { continue };
            let mut ps = pieces(s);
            if ps.first() != Some(&"\"l\"") {
                continue;
            }
            if let Some(i) = ps.iter().skip(1).position(|p| *p == what) {
                ps.remove(i + 1);
                let new = format!("[{}]", ps.join(","));
                self.v += 1;
                self.write(&list, &new);
                self.tell(format!("set\x01{}\x01{}\x01{}", self.v, list, new), 0);
            }
        }
    }
    fn save(&self) -> String {
        let mut s = String::from("lakerek-live 1\n");
        for (k, (v, _)) in &self.set {
            s.push_str(&format!("{}\t{}\n", k, v));
        }
        for (_, l, x) in &self.byes {
            s.push_str(&format!("bye\t{}\t{}\n", l, x));
        }
        s
    }
    fn load(text: &str) -> World {
        let mut w = World { next: 1, v: 1, ..World::default() };
        let mut lines = text.lines();
        if lines.next() != Some("lakerek-live 1") {
            return w;
        }
        for l in lines {
            let mut p = l.splitn(2, '\t');
            match (p.next(), p.next()) {
                (Some("bye"), Some(r)) => {
                    if let Some((l, x)) = r.split_once('\t') {
                        w.byes.push((0, l.to_string(), x.to_string()));
                    }
                }
                (Some(k), Some(v)) if good_key(k) => w.write(k, v),
                _ => {}
            }
        }
        w.leave(0); // nobody from last time is here any more
        w.tidy();
        w
    }
}

// ----------------------------------------------------------------- web sockets

fn sha1(msg: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut m = msg.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 {
        m.push(0);
    }
    m.extend_from_slice(&((msg.len() as u64) * 8).to_be_bytes());
    for c in m.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([c[i * 4], c[i * 4 + 1], c[i * 4 + 2], c[i * 4 + 3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut cc, mut d, mut e] = h;
        for (i, x) in w.iter().enumerate() {
            let (f, k) = match i / 20 {
                0 => ((b & cc) | (!b & d), 0x5A827999),
                1 => (b ^ cc ^ d, 0x6ED9EBA1),
                2 => ((b & cc) | (b & d) | (cc & d), 0x8F1BBCDC),
                _ => (b ^ cc ^ d, 0xCA62C1D6u32),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*x);
            e = d;
            d = cc;
            cc = b.rotate_left(30);
            b = a;
            a = t;
        }
        for (x, y) in h.iter_mut().zip([a, b, cc, d, e]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 20];
    for (i, x) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&x.to_be_bytes());
    }
    out
}
pub fn base64(b: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() { T[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    s
}
fn frame(kind: u8, b: &[u8]) -> Vec<u8> {
    let mut f = vec![0x80 | kind];
    match b.len() {
        n if n < 126 => f.push(n as u8),
        n if n < 65536 => {
            f.push(126);
            f.extend_from_slice(&(n as u16).to_be_bytes());
        }
        n => {
            f.push(127);
            f.extend_from_slice(&(n as u64).to_be_bytes());
        }
    }
    f.extend_from_slice(b);
    f
}
// one whole message from a page: None when it's gone
fn read_message(s: &mut TcpStream, out: &Sender<Out>) -> Option<String> {
    let mut all: Vec<u8> = Vec::new();
    loop {
        let mut h = [0u8; 2];
        s.read_exact(&mut h).ok()?;
        let mut n = (h[1] & 127) as usize;
        if n == 126 {
            let mut b = [0u8; 2];
            s.read_exact(&mut b).ok()?;
            n = u16::from_be_bytes(b) as usize;
        } else if n == 127 {
            let mut b = [0u8; 8];
            s.read_exact(&mut b).ok()?;
            n = usize::try_from(u64::from_be_bytes(b)).ok()?;
        }
        if h[1] & 128 == 0 || n > BIG_MESSAGE || all.len() + n > BIG_MESSAGE {
            return None;
        }
        let mut mask = [0u8; 4];
        s.read_exact(&mut mask).ok()?;
        let mut b = vec![0u8; n];
        s.read_exact(&mut b).ok()?;
        b.iter_mut().enumerate().for_each(|(i, x)| *x ^= mask[i & 3]);
        match h[0] & 15 {
            0 | 1 => {
                all.extend_from_slice(&b);
                if h[0] & 128 != 0 {
                    return String::from_utf8(all).ok();
                }
            }
            9 => {
                let _ = out.send(Out::Pong(b));
            }
            10 => {}
            _ => return None,
        }
    }
}

fn visitor(room: Arc<Room>, mut s: TcpStream) {
    let _ = s.set_nodelay(true);
    let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(10)));
    let mut head = Vec::new();
    let mut b = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() > 16_384 || s.read_exact(&mut b).is_err() {
            return;
        }
        head.push(b[0]);
    }
    let head = String::from_utf8_lossy(&head).to_string();
    let mut lines = head.lines();
    let first: Vec<&str> = lines.next().unwrap_or("").split(' ').collect();
    let headers: HashMap<String, String> = lines.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_string())).collect();
    let get = |k: &str| headers.get(k).cloned().unwrap_or_default();
    let mut answer = |code: &str, kind: &str, body: &[u8]| {
        let h = format!("HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n", code, kind, body.len());
        let _ = s.write_all(h.as_bytes());
        if first.first() != Some(&"HEAD") {
            let _ = s.write_all(body);
        }
    };
    let host = get("host").to_lowercase();
    // another website could point its own name at this computer, so only answer to names we gave out
    if !room.names.contains(&host) {
        return answer("403 Forbidden", "text/plain; charset=utf-8", b"Open this program with the link Lakerek printed.");
    }
    if first.len() < 2 || !matches!(first[0], "GET" | "HEAD") {
        return answer("405 Method Not Allowed", "text/plain; charset=utf-8", b"This page only shows things.");
    }
    let path = first[1].split(['?', '#']).next().unwrap_or("");
    let Some(rest) = path.strip_prefix(&room.base) else {
        return answer("404 Not Found", "text/plain; charset=utf-8", b"There's nothing here. Check the link: it needs the letters at the end too.");
    };
    if rest.is_empty() {
        let html = lock(&room.html).clone();
        return answer("200 OK", "text/html; charset=utf-8", html.as_bytes());
    }
    if rest != "ws" {
        // pictures and sounds from the program's own folder
        let name = decode(rest);
        let kind = match name.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "webp" => "image/webp",
            "mp3" => "audio/mpeg",
            "wav" => "audio/wav",
            "ogg" => "audio/ogg",
            "m4a" => "audio/mp4",
            "mp4" => "video/mp4",
            "webm" => "video/webm",
            "svg" => "image/svg+xml",
            "glb" => "model/gltf-binary",
            _ => "",
        };
        let safe = !kind.is_empty() && !name.contains(['\\', ':', '\0']) && name.split('/').all(|p| !p.is_empty() && !p.starts_with('.'));
        return match if safe { std::fs::read(room.folder.join(&name)).ok() } else { None } {
            Some(b) => answer("200 OK", kind, &b),
            None => answer("404 Not Found", "text/plain; charset=utf-8", b"There's nothing here."),
        };
    }
    // a page on another website must not be able to listen in
    let from = get("origin").to_lowercase();
    let key = get("sec-websocket-key");
    if from != format!("http://{}", host) || key.is_empty() || !get("upgrade").eq_ignore_ascii_case("websocket") {
        return answer("403 Forbidden", "text/plain; charset=utf-8", b"Only the program's own page can use this.");
    }
    let accept = base64(&sha1(format!("{}258EAFA5-E914-47DA-95CA-C5AB0DC85B11", key).as_bytes()));
    if s.write_all(format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n", accept).as_bytes()).is_err() {
        return;
    }
    // phones that go to sleep just stop answering, so ask now and then if they're still there
    let _ = s.set_read_timeout(Some(Duration::from_secs(25)));
    let Ok(mut w) = s.try_clone() else { return };
    let (out, inbox) = channel::<Out>();
    std::thread::spawn(move || {
        loop {
            let f = match inbox.recv_timeout(Duration::from_secs(8)) {
                Ok(Out::Text(t)) => frame(1, t.as_bytes()),
                Ok(Out::Pong(b)) => frame(10, &b),
                Ok(Out::Close) | Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => frame(9, b""),
            };
            if w.write_all(&f).is_err() {
                break;
            }
        }
        let _ = w.shutdown(std::net::Shutdown::Both);
    });
    let me = {
        let mut w = lock(&room.world);
        if w.people.len() >= MANY_PEOPLE {
            return;
        }
        w.next += 1;
        let me = w.next;
        w.people.insert(me, out.clone());
        let n = w.people.len();
        w.tell(format!("n\x01{}", n), me);
        // a new name each time the server starts, so things made by different pages never share a name
        let mut hi = format!("hi\x01p{:x}_{}\x01{}\x01{}", start_time(), me, w.v, n);
        for (k, (v, _)) in &w.set {
            hi.push('\x01');
            hi.push_str(k);
            hi.push('\x01');
            hi.push_str(v);
        }
        let _ = out.send(Out::Text(Arc::new(hi)));
        me
    };
    // a page sends a few changes for every picture it draws. Thousands a second is somebody trying to break things
    let (mut since, mut sent) = (std::time::Instant::now(), 0u32);
    while let Some(m) = read_message(&mut s, &out) {
        sent += 1;
        if since.elapsed() > Duration::from_secs(5) {
            (since, sent) = (std::time::Instant::now(), 0);
        } else if sent > 5000 {
            break;
        }
        let p: Vec<&str> = m.split('\x01').collect();
        let mut w = lock(&room.world);
        match p[0] {
            "put" if p.len() >= 5 => {
                let reply = match w.put(p[2].parse().unwrap_or(0), &p[3..]) {
                    Ok(()) => {
                        let v = w.v;
                        w.tell(format!("set\x01{}\x01{}", v, p[3..].join("\x01")), me);
                        format!("ok\x01{}\x01{}", p[1], v)
                    }
                    Err(lost) => format!("no\x01{}{}", p[1], lost.iter().map(|l| format!("\x01{}", l)).collect::<String>()),
                };
                let _ = out.send(Out::Text(Arc::new(reply)));
            }
            "bye" if p.len() == 3 && good_key(p[1]) && good_value(p[2]) && w.byes.iter().filter(|b| b.0 == me).count() < 50 => {
                w.byes.push((me, p[1].to_string(), p[2].to_string()));
                w.dirty = true;
            }
            _ => {}
        }
    }
    let mut w = lock(&room.world);
    w.people.remove(&me);
    w.leave(me);
    let n = w.people.len();
    w.tell(format!("n\x01{}", n), 0);
    let _ = out.send(Out::Close);
}

fn start_time() -> u64 {
    static T: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *T.get_or_init(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_millis() as u64))
}
pub fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let hex = |k: usize| b.get(k).and_then(|c| (*c as char).to_digit(16));
        if let (b'%', Some(x), Some(y)) = (b[i], hex(i + 1), hex(i + 2)) {
            out.push((x * 16 + y) as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).to_string()
}
// this computer's address on the wifi (nothing is sent to find it)
fn my_address() -> Option<IpAddr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:80").ok()?;
    s.local_addr().ok().map(|a| a.ip()).filter(|a| !a.is_loopback() && !a.is_unspecified())
}
// letters nobody can guess: the standard library seeds its hash maps from the system's random source
fn secret() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut s = String::new();
    while s.len() < 10 {
        let n = std::collections::hash_map::RandomState::new().build_hasher().finish();
        s.push(b"abcdefghjkmnpqrstuvwxyz23456789"[(n % 31) as usize] as char);
    }
    s
}

// Runs a shared program until the window is closed. `again` gives a new page when the program's file changes.
pub fn host(html: String, file: PathBuf, folder: &Path, open: bool, join: &str, show_page: &dyn Fn(&str), mut again: Option<Box<dyn FnMut() -> Option<String>>>) -> Result<i32, String> {
    // LAKEREK_ADDRESS: which of this computer's addresses to use, if it has many
    let chosen = std::env::var("LAKEREK_ADDRESS").ok().and_then(|a| a.parse::<IpAddr>().ok());
    let ip = if open { chosen.map_or("0.0.0.0".into(), |a| a.to_string()) } else { "127.0.0.1".into() };
    let first: u16 = std::env::var("LAKEREK_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080);
    let (net, port) = (first..first.saturating_add(40)).find_map(|p| {
        // on Windows a port can look free while another program has it on this computer only
        if TcpStream::connect_timeout(&([127, 0, 0, 1], p).into(), Duration::from_millis(40)).is_ok() {
            return None;
        }
        TcpListener::bind((ip.as_str(), p)).ok().map(|l| (l, p))
    }).ok_or("Every port from 8080 up is busy. Close another server first.")?;
    let base = if open { format!("/{}/", secret()) } else { "/".to_string() };
    let mut names: HashSet<String> = [format!("localhost:{}", port), format!("127.0.0.1:{}", port)].into();
    let wifi = if open { chosen.or_else(my_address) } else { None };
    if let Some(a) = wifi {
        names.insert(format!("{}:{}", a, port));
    }
    let world = std::fs::read_to_string(&file).map(|t| World::load(&t)).unwrap_or(World { next: 1, ..World::default() });
    let room = Arc::new(Room { world: Mutex::new(world), html: Mutex::new(Arc::new(html)), file, folder: folder.to_path_buf(), base: base.clone(), open, names });
    let here = format!("http://localhost:{}{}", port, base);
    println!("Your program is running at {}", here);
    if let Some(a) = wifi {
        let link = format!("http://{}:{}{}", a, port, base);
        println!("\nPeople on the same wifi can join. Point a phone's camera at this, or type the link:\n\n{}\n  {}\n", crate::qr::show(&link), link);
        println!("Anyone with the link can see and change what's shared. If Windows asks, allow private networks.");
    } else if room.open {
        println!("I couldn't find a wifi or network connection, so only this computer can open it.");
    } else {
        println!("Only this computer can open it. To let phones and friends on your wifi join:  {}", join);
    }
    println!("Press Ctrl+C to stop. What's shared is saved in {}", room.file.display());
    show_page(&here);
    let r = room.clone();
    std::thread::spawn(move || {
        for s in net.incoming().flatten() {
            static OPEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            use std::sync::atomic::Ordering::SeqCst;
            if OPEN.load(SeqCst) > MANY_PEOPLE * 3 + 50 {
                continue; // far too busy: drop it
            }
            let r = r.clone();
            OPEN.fetch_add(1, SeqCst);
            if std::thread::Builder::new().stack_size(256 << 10).spawn(move || {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| visitor(r, s)));
                OPEN.fetch_sub(1, SeqCst);
            }).is_err() {
                OPEN.fetch_sub(1, SeqCst);
            }
        }
    });
    loop {
        std::thread::sleep(Duration::from_millis(400));
        let text = {
            let mut w = lock(&room.world);
            if std::mem::take(&mut w.dirty) { Some(w.save()) } else { None }
        };
        if let Some(t) = text {
            let tmp = room.file.with_extension("saving");
            if std::fs::write(&tmp, t).and_then(|_| std::fs::rename(&tmp, &room.file)).is_err() {
                lock(&room.world).dirty = true;
            }
        }
        if let Some(h) = again.as_mut().and_then(|f| f()) {
            *lock(&room.html) = Arc::new(h);
            lock(&room.world).tell("reload".into(), 0);
        }
    }
}

#[cfg(test)]
mod checks {
    use super::*;
    #[test]
    fn handshake() {
        // the example from the WebSocket standard
        assert_eq!(base64(&sha1(b"dGhlIHNhbXBsZSBub25jZQ==258EAFA5-E914-47DA-95CA-C5AB0DC85B11")), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }
    #[test]
    fn splitting() {
        assert_eq!(pieces(r#"["l",1,"a,\"]b",{"r":"x"},[1,2]]"#), vec!["\"l\"", "1", r#""a,\"]b""#, r#"{"r":"x"}"#, "[1,2]"]);
        assert_eq!(refs(r#"["l",{"r":"a"},"{\"r\":\"no\"}",{"r":"b"}]"#).collect::<Vec<_>>(), vec!["a", "b"]);
    }
    #[test]
    fn values() {
        for ok in ["1", "-2.5e3", "true", "null", "\"a\\n\\u00e9\"", "[]", "{}", r#"["l",1,{"r":"x"},[2]]"#, r#"{"a":1,"b":"c"}"#] {
            assert!(good_value(ok), "{}", ok);
        }
        for bad in ["", "nan", "1 2", "[1,]", "[1", "\"a", "\"a\nb\"", "{a:1}", "{\"a\"}", "alert(1)", "[1]]"] {
            assert!(!good_value(bad), "{}", bad);
        }
    }
    #[test]
    fn two_people() {
        let mut w = World::default();
        assert!(w.put(0, &["v:x", r#"{"r":"l1"}"#, "l1", r#"["l"]"#]).is_ok());
        assert!(w.put(0, &["l1", r#"["l",1]"#]).is_err()); // made with an old version
        assert!(w.put(1, &["l1", r#"["l",{"r":"m"}]"#, "m", "[\"t\",\"player\"]"]).is_ok());
        assert_eq!(w.put(2, &["l1", r#"["l",{"r":"nope"}]"#]), Err(vec!["nope".to_string()]));
        w.byes.push((7, "l1".into(), r#"{"r":"m"}"#.into()));
        w.leave(7);
        assert_eq!(w.set["l1"].0, r#"["l"]"#);
        w.tidy();
        assert!(!w.set.contains_key("m"));
        let again = World::load(&w.save());
        assert_eq!(again.set["l1"].0, r#"["l"]"#);
    }
}
