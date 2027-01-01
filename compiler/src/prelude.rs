// ---- Lakerek runtime (added to every program) ----
#![allow(warnings)]
use std::cell::{Cell, RefCell};
use std::io::{BufRead, Write};

thread_local! {
    static OUT: RefCell<(std::io::BufWriter<std::io::Stdout>, u64)> = // and when it was last shown
        RefCell::new((std::io::BufWriter::with_capacity(1 << 16, std::io::stdout()), ticks()));
    static SEED: Cell<u64> = Cell::new(0);
    static NOBODY: Cell<u32> = Cell::new(0); // how many times in a row there was no answer
}


fn flush_out() {
    OUT.with(|o| {
        let _ = o.borrow_mut().0.flush();
    });
}

fn ask(p: String) -> String {
    OUT.with(|o| {
        let mut o = o.borrow_mut();
        let _ = o.0.write_all(p.as_bytes());
        let _ = o.0.flush();
    });
    let mut s = String::new();
    let read = std::io::stdin().lock().read_line(&mut s);
    // nobody can answer (the input is closed). A program that keeps asking would go on forever
    let gone = NOBODY.with(|n| { n.set(if matches!(read, Ok(0)) { n.get() + 1 } else { 0 }); n.get() });
    if gone > 1000 {
        nobody(0);
    }
    s.trim_end_matches(|c| c == '\r' || c == '\n').to_string()
}

fn nobody(line: usize) -> ! {
    say(String::new());
    die(line, "This program is waiting for an answer, but there's nobody to type one.".to_string(), "run it in a window where you can type.")
}
fn ask_int(p: String, line: usize) -> f64 {
    loop {
        let s = ask(p.clone());
        if NOBODY.with(|n| n.get()) > 0 {
            nobody(line);
        }
        if let Ok(v) = s.trim().parse::<f64>() {
            if v.is_finite() && v.fract() == 0.0 {
                return v;
            }
        }
        say("That's not a whole number, try again.".to_string());
    }
}

fn wait(sec: f64) {
    flush_out();
    if sec > 0.0 && sec.is_finite() {
        std::thread::sleep(std::time::Duration::from_secs_f64(sec.min(1e9)));
    }
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GetStdHandle(n: u32) -> *mut std::ffi::c_void;
    fn GetConsoleMode(h: *mut std::ffi::c_void, m: *mut u32) -> i32;
    fn SetConsoleMode(h: *mut std::ffi::c_void, m: u32) -> i32;
}
#[cfg(not(windows))]
fn enable_vt() {}

// lets the Windows console show colours
#[cfg(windows)]
fn enable_vt() {
    unsafe {
        for n in [-11i32 as u32, -12i32 as u32] {
            let h = GetStdHandle(n);
            let mut m = 0u32;
            if GetConsoleMode(h, &mut m) != 0 {
                SetConsoleMode(h, m | 4);
            }
        }
    }
}

thread_local! {
    static LAST_WORDS: Cell<Option<fn()>> = Cell::new(None); // what to do before stopping in the middle
}
fn last_words() {
    if let Some(f) = LAST_WORDS.with(|l| l.take()) {
        f()
    }
}
fn die(line: usize, msg: String, fix: &str) -> ! {
    if TRY_DEPTH.with(|d| d.get()) > 0 {
        PROBLEM_LINE.with(|p| p.set(line));
        PROBLEM.with(|p| *p.borrow_mut() = msg);
        std::panic::resume_unwind(Box::new(0u8));
    }
    last_words();
    flush_out();
    let color = std::io::IsTerminal::is_terminal(&std::io::stderr());
    if color { enable_vt(); }
    let (r, gr, b, d, x) = if color { ("\x1b[31m", "\x1b[32m", "\x1b[1m", "\x1b[2m", "\x1b[0m") } else { ("", "", "", "", "") };
    // inside one of Lakerek's own words, the line to show is the one that used it
    let mut calls = calls_here().all();
    let more = calls_here().many() - calls.len();
    if let Some(l) = leaf_call(line) { calls.push(l); }
    let mut line = line;
    while line > SRC.len() && !SRC.is_empty() && !calls.is_empty() {
        line = calls.pop().unwrap() as usize;
    }
    let place = WHERE.get(line.wrapping_sub(1)).map(|s| s.to_string()).unwrap_or_else(|| format!("line {}", line));
    let place = if line == 0 { String::new() } else { format!(", {}", place) };
    eprintln!("\n{r}{b}Problem while running{place}{x}");
    if let Some(s) = SRC.get(line.wrapping_sub(1)) {
        let n = if WHERE.is_empty() { format!("{:>3}", line) } else { "   ".to_string() };
        eprintln!("  {d}{} |{x} {r}{b}{}{x}", n, s.trim());
    }
    eprintln!("  {}", msg);
    if !fix.is_empty() {
        eprintln!("  {gr}{b}What to do:{x} {}", fix);
    }
    // the chain of function calls that led here, newest first
    if !calls.is_empty() {
        eprintln!("  {d}How it got there:{x}");
        for (k, l) in calls.iter().rev().enumerate() {
            if k == 6 {
                eprintln!("    {d}... and {} more{x}", calls.len() + more - 6);
                break;
            }
            let place = WHERE.get(l.wrapping_sub(1)).map(|s| s.to_string()).unwrap_or_else(|| format!("line {}", l));
            eprintln!("    {d}{:<9}|{x} {}", place, SRC.get(l.wrapping_sub(1)).map(|s| s.trim()).unwrap_or(""));
        }
    }
    std::process::exit(1)
}

// numbers with a long part after the point, and very big or very small ones (see put_num)
fn after_point(x: f64) -> String {
    if x.is_finite() && x.fract() == 0.0 && x.abs() < 1e15 {
        (x as i64).to_string()
    } else if x.is_finite() && (x.abs() >= 1e21 || x.abs() < 1e-12) {
        format!("{:e}", x) // 2e30, not a 2 with 30 zeros
    } else {
        let t = x.to_string();
        // 0.1 + 0.2 is 0.3 and not 0.30000000000000004
        if t.len() > 16 && x.is_finite() {
            let y: f64 = format!("{:.14e}", x).parse().unwrap_or(x);
            if y != x && format!("{:e}", y).split('e').next().unwrap_or("").chars().filter(|c| c.is_ascii_digit()).count() < 13 {
                return numtxt(y);
            }
        }
        t
    }
}

fn booltxt(b: bool) -> String {
    if b { "true".to_string() } else { "false".to_string() }
}

fn odd_number(s: &str, line: usize) -> f64 {
    match s.trim().parse::<f64>() {
        Ok(v) if v.is_finite() => v,
        _ if s.contains(',') && s.replace(',', "").trim().parse::<f64>().is_ok() => die(line, format!("\"{}\" has a comma in it, so I can't read it as a number.", s), "write it without commas, or take them out first:  number(replace(answer, \",\", \"\"))"),
        _ => die(line, format!("\"{}\" is not a number.", s), "make sure it's a number, like 42. If someone typed it, type digits only."),
    }
}

fn cat(mut a: String, b: &str) -> String {
    a.push_str(b);
    a
}

#[inline(always)]
fn div(a: f64, b: f64, line: usize) -> f64 {
    if b == 0.0 { no_div(line) }
    a / b
}
#[cold]
#[inline(never)]
fn no_div(line: usize) -> ! {
    die(line, "You can't divide by zero.".to_string(), "check the number you divide by isn't 0 first, like: if b != 0, print(a / b)")
}

fn rem(a: f64, b: f64, line: usize) -> f64 {
    if b == 0.0 { die(line, "You can't use % with zero.".to_string(), "check the number after % isn't 0 first.") }
    rem_by(a, b)
}
// whole numbers: a division and a times are much faster than the slow decimal remainder, and just as exact below 2^52
const TWO_52: f64 = 4503599627370496.0;
// both are known to be whole numbers
#[inline(always)]
fn rem_whole(a: f64, b: f64, line: usize) -> f64 {
    if b == 0.0 { die(line, "You can't use % with zero.".to_string(), "check the number after % isn't 0 first.") }
    rem_by_whole(a, b)
}
#[inline(always)]
fn rem_by_whole(a: f64, b: f64) -> f64 {
    if a > -1e15 && a < TWO_52 && b.abs() < 1e15 {
        let q = unsafe { (a / b).to_int_unchecked::<i64>() };
        return a - q as f64 * b;
    }
    a % b
}
#[inline(always)]
fn rem_by(a: f64, b: f64) -> f64 {
    if a > -1e15 && a < TWO_52 && b.abs() < 1e15 {
        let (x, y) = unsafe { (a.to_int_unchecked::<i64>(), b.to_int_unchecked::<i64>()) };
        if x as f64 == a && y as f64 == b {
            let q = unsafe { (a / b).to_int_unchecked::<i64>() };
            return a - q as f64 * b;
        }
    }
    a % b
}

fn rnd(a: f64, b: f64) -> f64 {
    SEED.with(|c| {
        let mut x = c.get();
        if x == 0 {
            x = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(88172645463325252)
                | 1;
        }
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        c.set(x);
        let lo = a.min(b).ceil() as i64;
        let hi = a.max(b).floor() as i64;
        if hi <= lo { return lo as f64; }
        (lo + (x % ((hi - lo + 1) as u64)) as i64) as f64
    })
}
// ---- your program ----

// ---- lists ----
type Lst<T> = std::rc::Rc<RefCell<Vec<T>>>;
fn newlst<T>(v: Vec<T>) -> Lst<T> {
    std::rc::Rc::new(RefCell::new(v))
}
trait Show {
    fn show(&self) -> String;
    fn put(&self, to: &mut String) { to.push_str(&self.show()) }
}
impl Show for f64 {
    fn show(&self) -> String { numtxt(*self) }
    fn put(&self, to: &mut String) { put_num(to, *self) }
}
impl Show for String {
    fn show(&self) -> String { self.clone() }
    fn put(&self, to: &mut String) { to.push_str(self) }
}
impl Show for bool {
    fn show(&self) -> String { booltxt(*self) }
}
#[inline(always)]
fn spot(i: f64, n: usize, line: usize, what: &str) -> usize {
    if i >= 0.0 && i < n as i64 as f64 {
        let k = unsafe { i.to_int_unchecked::<i64>() };
        if k as f64 == i { return k as usize; }
    }
    no_spot(i, n, line, what)
}
#[cold]
#[inline(never)]
fn no_spot(i: f64, n: usize, line: usize, what: &str) -> usize {
    if i.is_nan() || i.fract() != 0.0 || i < 0.0 || i >= n as f64 {
        if n == 0 {
            die(line, format!("This {} is empty, so there's no number {}.", what, numtxt(i)), "put something in it first.");
        }
        if i == n as f64 {
            die(line, format!("This {} has {} thing{}, and the first one is number 0, so there's no number {}.", what, n, if n == 1 { "" } else { "s" }, n), &format!("the last one is number {}.", n - 1));
        }
        if i == -1.0 {
            die(line, format!("There's no number -1 in this {}. A place is -1 when something wasn't found.", what), "check it first, like: if place >= 0");
        }
        die(line, format!("This {} has {} thing{}, so there's no number {}.", what, n, if n == 1 { "" } else { "s" }, numtxt(i)),
            &if n == 1 { "its only one is number 0.".to_string() } else { format!("use a whole number from 0 up to {}.", n - 1) });
    }
    i as usize
}
#[inline(always)]
fn lget<T: Clone>(l: &Lst<T>, i: f64, line: usize) -> T {
    let v = l.seen();
    let k = spot(i, v.len(), line, "list");
    unsafe { v.get_unchecked(k) }.clone() // spot has just checked it
}
#[inline(always)]
fn lget_into<T: Clone>(l: &Lst<T>, i: f64, line: usize, to: &mut T) {
    let v = l.seen();
    let k = spot(i, v.len(), line, "list");
    to.clone_from(unsafe { v.get_unchecked(k) });
}
// the place is known to be a whole number
#[inline(always)]
fn spot_at(i: f64, n: usize, line: usize) -> usize {
    if i >= 0.0 && i < n as i64 as f64 { return unsafe { i.to_int_unchecked::<i64>() } as usize; }
    no_spot(i, n, line, "list")
}
#[inline(always)]
fn lget_at<T: Clone>(l: &Lst<T>, i: f64, line: usize) -> T {
    let v = l.seen();
    let k = spot_at(i, v.len(), line);
    unsafe { v.get_unchecked(k) }.clone()
}
#[inline(always)]
fn lget_at_into<T: Clone>(l: &Lst<T>, i: f64, line: usize, to: &mut T) {
    let v = l.seen();
    let k = spot_at(i, v.len(), line);
    to.clone_from(unsafe { v.get_unchecked(k) });
}
#[inline(always)]
fn lset_at<T>(l: &Lst<T>, i: f64, x: T, line: usize) {
    let v = unsafe { &mut *l.as_ptr() };
    let k = spot_at(i, v.len(), line);
    let old = std::mem::replace(unsafe { v.get_unchecked_mut(k) }, x);
    drop(old);
}
// the same, for a place that's worked out with whole numbers
#[inline(always)]
fn spot_whole(i: i64, n: usize, line: usize) -> usize { if (i as u64) < n as u64 { i as usize } else { no_spot(i as f64, n, line, "list") } }
#[inline(always)]
fn lget_whole<T: Clone>(l: &Lst<T>, i: i64, line: usize) -> T {
    let v = l.seen();
    let k = spot_whole(i, v.len(), line);
    unsafe { v.get_unchecked(k) }.clone()
}
#[inline(always)]
fn lget_whole_into<T: Clone>(l: &Lst<T>, i: i64, line: usize, to: &mut T) {
    let v = l.seen();
    let k = spot_whole(i, v.len(), line);
    to.clone_from(unsafe { v.get_unchecked(k) });
}
#[inline(always)]
fn lget_whole_seen<T>(l: &Lst<Th<T>>, i: i64, line: usize, to: &mut std::mem::ManuallyDrop<Th<T>>) {
    let v = l.seen();
    let k = spot_whole(i, v.len(), line);
    unsafe { std::ptr::copy_nonoverlapping(v.get_unchecked(k), &mut **to, 1) } // only looked at: it's never let go
}
#[inline(always)]
fn lset_whole<T>(l: &Lst<T>, i: i64, x: T, line: usize) {
    let v = unsafe { &mut *l.as_ptr() };
    let k = spot_whole(i, v.len(), line);
    let old = std::mem::replace(unsafe { v.get_unchecked_mut(k) }, x);
    drop(old);
}
// a list in a list, only looked at
#[inline(always)]
fn lrow<T>(l: &Lst<T>, i: f64, line: usize) -> &T { let v = l.seen(); let k = spot(i, v.len(), line, "list"); unsafe { v.get_unchecked(k) } }
#[inline(always)]
fn lrow_at<T>(l: &Lst<T>, i: f64, line: usize) -> &T { let v = l.seen(); let k = spot_at(i, v.len(), line); unsafe { v.get_unchecked(k) } }
#[inline(always)]
fn lrow_whole<T>(l: &Lst<T>, i: i64, line: usize) -> &T { let v = l.seen(); let k = spot_whole(i, v.len(), line); unsafe { v.get_unchecked(k) } }
// lists in a loop that can't change how long they are: where the numbers are, and how many
#[inline(always)]
fn near<T>(l: &Lst<T>) -> (*mut T, usize) { let v = unsafe { &mut *l.as_ptr() }; (v.as_mut_ptr(), v.len()) }
#[inline(always)]
fn nget<T: Copy>(q: *mut T, n: usize, i: f64, line: usize) -> T { let k = spot(i, n, line, "list"); unsafe { *q.add(k) } }
#[inline(always)]
fn nget_at<T: Copy>(q: *mut T, n: usize, i: f64, line: usize) -> T { let k = spot_at(i, n, line); unsafe { *q.add(k) } }
#[inline(always)]
fn nget_whole<T: Copy>(q: *mut T, n: usize, i: i64, line: usize) -> T { let k = spot_whole(i, n, line); unsafe { *q.add(k) } }
#[inline(always)]
fn nset<T: Copy>(q: *mut T, n: usize, i: f64, x: T, line: usize) { let k = spot(i, n, line, "list"); unsafe { *q.add(k) = x } }
#[inline(always)]
fn nset_at<T: Copy>(q: *mut T, n: usize, i: f64, x: T, line: usize) { let k = spot_at(i, n, line); unsafe { *q.add(k) = x } }
#[inline(always)]
fn nset_whole<T: Copy>(q: *mut T, n: usize, i: i64, x: T, line: usize) { let k = spot_whole(i, n, line); unsafe { *q.add(k) = x } }
// are the first and the last place a loop looks at both there? Then all those in between are
#[inline(always)]
fn reach(n: usize, f: impl Fn(i64) -> i64, a: i64, z: i64) -> bool { (f(a) as u64) < n as u64 && (f(z - 1) as u64) < n as u64 }
#[inline(always)]
fn small(x: i64) -> bool { x.unsigned_abs() < 1 << 28 }
#[inline(always)]
fn peek_row<T>(l: &Lst<T>, i: i64) -> Option<&T> { l.seen().get(usize::try_from(i).ok()?) }
#[inline(always)]
fn llen_whole<T>(l: &Lst<T>) -> i64 { l.seen().len() as i64 }
#[inline(always)]
fn fits_whole(x: f64) -> bool { x.abs() <= 9007199254740992.0 && x == unsafe { x.to_int_unchecked::<i64>() } as f64 }
#[inline(always)]
fn to_whole(x: f64) -> i64 { unsafe { x.to_int_unchecked::<i64>() } }
// Looking at a list or a thing for a moment, to copy one part out of it. Nothing else runs in between, so it can't change meanwhile
trait Seen<T> { fn seen(&self) -> &T; }
impl<T> Seen<T> for std::rc::Rc<RefCell<T>> {
    #[inline(always)]
    fn seen(&self) -> &T { unsafe { &*self.as_ptr() } }
}
fn lget_or<T: Clone>(l: &Lst<T>, i: f64, other: T) -> T {
    let v = l.seen();
    if i >= 0.0 && i < v.len() as f64 { v[i as usize].clone() } else { other }
}
fn treverse(t: &str) -> String {
    if t.is_ascii() { return unsafe { String::from_utf8_unchecked(t.bytes().rev().collect()) }; }
    t.chars().rev().collect()
}
fn or_text(a: String, b: String) -> String { if a.trim().is_empty() { b } else { a } }
// these let go of the list before anything else happens, so  names[length(names)] = "Jo"  works
#[inline(always)]
fn llen<T>(l: &Lst<T>) -> f64 { l.seen().len() as i64 as f64 }
fn same<T: PartialEq>(a: &std::rc::Rc<std::cell::RefCell<T>>, b: &std::rc::Rc<std::cell::RefCell<T>>) -> bool { *a.borrow() == *b.borrow() }
#[inline(always)]
fn lset<T>(l: &Lst<T>, i: f64, x: T, line: usize) {
    let v = unsafe { &mut *l.as_ptr() };
    let k = spot(i, v.len(), line, "list");
    let old = std::mem::replace(unsafe { v.get_unchecked_mut(k) }, x);
    drop(old);
}
#[inline(always)]
fn lpush<T>(l: &Lst<T>, x: T) {
    unsafe { &mut *l.as_ptr() }.push(x); // x is worked out before this
}
fn lpick<T: Clone>(l: &Lst<T>, line: usize) -> T {
    let n = l.borrow().len();
    if n == 0 {
        die(line, "You can't pick from an empty list.".to_string(), "add something to it first, like: add \"Sam\" to names");
    }
    lget(l, rnd(0.0, n as f64 - 1.0), line)
}
// where the letter with this place (counted from 0) starts, without looking at every letter one by one
fn letter_at(s: &str, k: usize) -> Option<usize> {
    let b = s.as_bytes();
    if k < b.len() && b[..=k].is_ascii() {
        return Some(k); // plain letters take one byte each
    }
    let (mut at, mut left) = (0, k);
    while at < b.len() {
        let end = (at + 128).min(b.len());
        let n = b[at..end].iter().filter(|c| (**c as i8) >= -64).count(); // the first bytes of letters
        if n > left {
            return (at..end).filter(|i| (b[*i] as i8) >= -64).nth(left);
        }
        left -= n;
        at = end;
    }
    if left == 0 { Some(b.len()) } else { None }
}

// ---- files ----
fn make_room(p: &str) {
    if let Some(d) = std::path::Path::new(p).parent() {
        if !d.as_os_str().is_empty() && !d.exists() {
            let _ = std::fs::create_dir_all(d);
        }
    }
}
// the new words go in a file beside it first, so stopping halfway never loses the old ones
fn write_file(p: &str, s: &[u8]) -> std::io::Result<()> {
    if let Ok(real) = std::fs::canonicalize(p) {
        if real.is_file() {
            let mut beside = real.clone().into_os_string();
            beside.push(".saving");
            let kept = std::fs::metadata(&real).map(|m| m.permissions());
            if std::fs::write(&beside, s).is_ok() && kept.and_then(|k| std::fs::set_permissions(&beside, k)).is_ok() && std::fs::rename(&beside, &real).is_ok() {
                return Ok(());
            }
            let _ = std::fs::remove_file(&beside);
        }
    }
    std::fs::write(p, s)
}
// text files come in a few kinds: Notepad and PowerShell can put marks at the start, or two bytes for each letter
fn text_of(b: Vec<u8>) -> String {
    let wide = |f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| f([c[0], c[1]])).collect::<Vec<_>>());
    if b.starts_with(&[0xFF, 0xFE]) {
        return wide(u16::from_le_bytes);
    }
    if b.starts_with(&[0xFE, 0xFF]) {
        return wide(u16::from_be_bytes);
    }
    let b = if b.starts_with(&[0xEF, 0xBB, 0xBF]) { b[3..].to_vec() } else { b };
    // an old Windows file: every byte is one letter
    String::from_utf8(b).unwrap_or_else(|e| e.into_bytes().into_iter().map(|c| if (0x80..0xA0).contains(&c) { WIN_LETTERS[c as usize - 0x80] } else { c as char }).collect())
}
const WIN_LETTERS: [char; 32] = ['€', ' ', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', ' ', 'Ž', ' ', ' ', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', ' ', 'ž', 'Ÿ'];
fn read_words(p: &str) -> String { std::fs::read(p).map(text_of).unwrap_or_default() }
fn fsave(p: &str, s: &str, line: usize) {
    make_room(p);
    if let Err(e) = write_file(p, s.as_bytes()) {
        die(line, format!("I couldn't save to \"{}\" ({}).", p, e), "check the file name, and that the folder exists.");
    }
}
fn fload(p: &str) -> String {
    read_words(p).trim_end_matches(|c| c == '\r' || c == '\n').to_string()
}

// ---- colours + sounds ----
#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn Beep(freq: u32, ms: u32) -> i32;
}
// Mac + Linux: ring the terminal bell, then wait as long as the sound would last
#[cfg(not(windows))]
unsafe fn Beep(_freq: u32, ms: u32) -> i32 {
    print!("\x07");
    let _ = std::io::stdout().flush();
    std::thread::sleep(std::time::Duration::from_millis(ms as u64));
    1
}
fn colour(code: &str, s: String) -> String {
    format!("\x1b[{}m{}\x1b[0m", code, s)
}
fn term_clear() {
    OUT.with(|o| {
        let mut o = o.borrow_mut();
        let _ = o.0.write_all(b"\x1b[2J\x1b[H");
        let _ = o.0.flush();
    });
}
fn sound(freq: f64, secs: f64) {
    flush_out();
    if freq >= 37.0 && freq <= 32767.0 && secs > 0.0 {
        unsafe { Beep(freq as u32, (secs * 1000.0) as u32); }
    }
}
fn beep() {
    sound(880.0, 0.15);
}
// short sounds that play while the game goes on: notes as (from, to, seconds)
fn effect(name: String, line: usize) {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let notes: &'static [(f64, f64, f64)] = match name.trim().to_lowercase().as_str() {
        "boom" => &[(220.0, 60.0, 0.35)],
        "click" => &[(800.0, 800.0, 0.03)],
        "coin" => &[(988.0, 988.0, 0.07), (1319.0, 1319.0, 0.2)],
        "hit" => &[(300.0, 120.0, 0.12)],
        "jump" => &[(250.0, 600.0, 0.15)],
        "laser" => &[(900.0, 200.0, 0.14)],
        "lose" => &[(392.0, 392.0, 0.14), (330.0, 330.0, 0.14), (262.0, 262.0, 0.14), (196.0, 196.0, 0.35)],
        "pop" => &[(500.0, 900.0, 0.06)],
        "win" => &[(523.0, 523.0, 0.1), (659.0, 659.0, 0.1), (784.0, 784.0, 0.1), (1047.0, 1047.0, 0.3)],
        _ => die(line, format!("There's no sound called \"{}\".", name), "use one of: boom, click, coin, hit, jump, laser, lose, pop, win"),
    };
    use std::sync::atomic::Ordering::SeqCst;
    if BUSY.swap(true, SeqCst) {
        return; // one at a time: the computer's beeper can't mix them
    }
    let go = std::thread::Builder::new().spawn(move || {
        for (from, to, secs) in notes {
            let steps = if from == to { 1 } else { ((secs / 0.03) as usize).max(2) };
            for k in 0..steps {
                let f = from + (to - from) * k as f64 / (steps - 1).max(1) as f64;
                unsafe { Beep(f as u32, (secs * 1000.0 / steps as f64) as u32); }
            }
        }
        BUSY.store(false, SeqCst);
    });
    if go.is_err() {
        BUSY.store(false, SeqCst);
    }
}

// ---- text + file helpers ----
// exact decimals: the nearest number with 15 digits, the way a spreadsheet does it. So ten times 0.1 is 1
fn snap(x: f64) -> f64 {
    if x == x.trunc() || !x.is_finite() {
        return x;
    }
    let digits = 14 - x.abs().log10().floor() as i32;
    if !(0..=22).contains(&digits) {
        return x;
    }
    let p = 10f64.powi(digits);
    (x * p).round() / p
}
fn rem_snap(a: f64, b: f64, line: usize) -> f64 {
    let q = snap(div(a, b, line));
    if q == q.trunc() { 0.0 } else { snap(rem(a, b, line)) }
}
fn round_to(x: f64, n: f64) -> f64 {
    let m = 10f64.powi(n as i32);
    // 1.005 is stored as a tiny bit less, so give it a nudge the right way
    let y = (x * m * if n > 0.0 { 1.0 + 1e-15 } else { 1.0 }).round() / m;
    if y.is_finite() { y } else { x }
}
fn pretend_now() -> Option<[i64; 6]> {
    let s = if TESTING.load(std::sync::atomic::Ordering::Relaxed) { *PRETEND_TIME.lock().unwrap_or_else(|e| e.into_inner()) } else { None }?;
    let ((y, m, d), r) = (day_parts(s.div_euclid(86400)), s.rem_euclid(86400));
    Some([y, m, d, r / 3600, r % 3600 / 60, r % 60])
}
// this computer's own date and time: year, month, day, hour, minute, second
#[cfg(windows)]
fn local_now() -> [i64; 6] {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(t: *mut [u16; 8]);
    }
    if let Some(t) = pretend_now() { return t; }
    let mut t = [0u16; 8];
    unsafe { GetLocalTime(&mut t) };
    [t[0] as i64, t[1] as i64, t[3] as i64, t[4] as i64, t[5] as i64, t[6] as i64]
}
#[cfg(not(windows))]
fn local_now() -> [i64; 6] {
    extern "C" {
        fn localtime_r(t: *const i64, out: *mut [i32; 16]) -> *mut [i32; 16];
    }
    if let Some(t) = pretend_now() { return t; }
    let s = unix_secs();
    let mut t = [0i32; 16];
    unsafe { localtime_r(&s, &mut t) };
    [t[5] as i64 + 1900, t[4] as i64 + 1, t[3] as i64, t[2] as i64, t[1] as i64, t[0] as i64]
}
fn today_txt() -> String {
    let t = local_now();
    format!("{:04}-{:02}-{:02}", t[0], t[1], t[2])
}
fn time_txt() -> String {
    let t = local_now();
    format!("{:02}:{:02}", t[3], t[4])
}
// say "hello": the computer's own voice reads it out
fn speak(t: String) {
    if t.trim().is_empty() {
        return;
    }
    flush_out();
    use std::process::{Command, Stdio};
    #[cfg(windows)]
    let mut c = {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("powershell");
        c.args(["-NoProfile", "-Command", "[Console]::InputEncoding = [Text.Encoding]::UTF8; $t = [Console]::In.ReadToEnd(); Add-Type -AssemblyName System.Speech; (New-Object System.Speech.Synthesis.SpeechSynthesizer).Speak($t)"]);
        c.creation_flags(0x08000000);
        c
    };
    #[cfg(target_os = "macos")]
    let mut c = Command::new("say");
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut c = { let mut c = Command::new("espeak"); c.arg("--stdin"); c };
    if let Ok(mut p) = c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        if let Some(mut i) = p.stdin.take() {
            let _ = i.write_all(t.as_bytes());
        }
        let _ = p.wait();
    }
}
// secret(12): letters nobody can guess, from the computer's own safe random numbers
#[cfg(windows)]
fn safe_bytes(b: &mut [u8]) -> bool {
    #[link(name = "advapi32")]
    extern "system" {
        #[link_name = "SystemFunction036"]
        fn RtlGenRandom(b: *mut u8, n: u32) -> u8;
    }
    unsafe { RtlGenRandom(b.as_mut_ptr(), b.len() as u32) != 0 }
}
#[cfg(not(windows))]
fn safe_bytes(b: &mut [u8]) -> bool {
    use std::io::Read;
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(b)).is_ok()
}
fn secret(n: f64, line: usize) -> String {
    let set = b"ABCDEFGHJKMNPQRSTUVWXYZabcdefghjkmnpqrstuvwxyz23456789";
    let n = n.max(0.0).min(10000.0) as usize;
    let mut out = String::new();
    let mut b = [0u8; 64];
    while out.len() < n {
        if !safe_bytes(&mut b) {
            die(line, "This computer couldn't make a safe secret.".into(), "try again.");
        }
        // bytes past the last full round are thrown away, so every letter is as likely as the next
        for x in b.iter().filter(|x| (**x as usize) < 256 / set.len() * set.len()) {
            if out.len() < n {
                out.push(set[*x as usize % set.len()] as char);
            }
        }
    }
    out
}
// SHA-256, in pieces so that locking a password doesn't work out the same numbers again and again
struct Sha { k: [u32; 64], h: [u32; 8] }
fn sha_start() -> &'static Sha {
    static S: std::sync::OnceLock<Sha> = std::sync::OnceLock::new();
    S.get_or_init(|| {
        // the first 32 bits of the fractional parts of the square and cube roots of the first primes
        let mut k = [0u32; 64];
        let mut h = [0u32; 8];
        let root = |p: u128, cube: bool| -> u32 {
            // floor(root(p) * 2^32), low 32 bits
            let (mut lo, mut hi) = (0u128, 1u128 << 36);
            while lo + 1 < hi {
                let m = (lo + hi) / 2;
                let ok = if cube { m * m * m <= p << 96 } else { m * m <= p << 64 };
                if ok { lo = m } else { hi = m }
            }
            lo as u32
        };
        let mut p = 2u128;
        let mut i = 0;
        while i < 64 {
            if (2..p).take_while(|d| d * d <= p).all(|d| p % d != 0) {
                k[i] = root(p, true);
                if i < 8 {
                    h[i] = root(p, false);
                }
                i += 1;
            }
            p += 1;
        }
        Sha { k, h }
    })
}
// most processors have their own SHA-256 instructions, a few times faster than doing the sums here
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sha,sse2,ssse3,sse4.1")]
unsafe fn sha_block_chip(k: &[u32; 64], h: &mut [u32; 8], c: &[u8]) {
    use std::arch::x86_64::*;
    assert!(c.len() >= 64);
    let at = |p: *const u8| unsafe { _mm_loadu_si128(p as *const __m128i) };
    let flip = _mm_set_epi64x(0x0c0d0e0f08090a0bu64 as i64, 0x0405060700010203u64 as i64);
    let x = _mm_shuffle_epi32(at(h.as_ptr() as *const u8), 0xB1);
    let y = _mm_shuffle_epi32(at(h.as_ptr().add(4) as *const u8), 0x1B);
    let (mut a, mut b) = (_mm_alignr_epi8(x, y, 8), _mm_blend_epi16(y, x, 0xF0));
    let was = (a, b);
    let mut m = [_mm_setzero_si128(); 16];
    for i in 0..16 {
        m[i] = if i < 4 {
            _mm_shuffle_epi8(at(c.as_ptr().add(i * 16)), flip)
        } else {
            _mm_sha256msg2_epu32(_mm_add_epi32(_mm_sha256msg1_epu32(m[i - 4], m[i - 3]), _mm_alignr_epi8(m[i - 1], m[i - 2], 4)), m[i - 1])
        };
        let w = _mm_add_epi32(m[i], at(k.as_ptr().add(i * 4) as *const u8));
        b = _mm_sha256rnds2_epu32(b, a, w);
        a = _mm_sha256rnds2_epu32(a, b, _mm_shuffle_epi32(w, 0x0E));
    }
    let x = _mm_shuffle_epi32(_mm_add_epi32(a, was.0), 0x1B);
    let y = _mm_shuffle_epi32(_mm_add_epi32(b, was.1), 0xB1);
    _mm_storeu_si128(h.as_mut_ptr() as *mut __m128i, _mm_blend_epi16(x, y, 0xF0));
    _mm_storeu_si128(h.as_mut_ptr().add(4) as *mut __m128i, _mm_alignr_epi8(y, x, 8));
}
fn sha_block(k: &[u32; 64], h: &mut [u32; 8], c: &[u8]) {
    let c = &c[..64];
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("sha") && is_x86_feature_detected!("ssse3") && is_x86_feature_detected!("sse4.1") {
        return unsafe { sha_block_chip(k, h, c) };
    }
    sha_block_plain(k, h, c)
}
fn sha_block_plain(k: &[u32; 64], h: &mut [u32; 8], c: &[u8]) {
    let mut w = [0u32; 64];
    for i in 0..16 {
        w[i] = u32::from_be_bytes([c[i * 4], c[i * 4 + 1], c[i * 4 + 2], c[i * 4 + 3]]);
    }
    for i in 16..64 {
        let a = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let b = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16].wrapping_add(a).wrapping_add(w[i - 7]).wrapping_add(b);
    }
    let mut v = *h;
    for i in 0..64 {
        let a = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
        let x = v[7].wrapping_add(a).wrapping_add((v[4] & v[5]) ^ (!v[4] & v[6])).wrapping_add(k[i]).wrapping_add(w[i]);
        let b = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
        let y = b.wrapping_add((v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]));
        v = [x.wrapping_add(y), v[0], v[1], v[2], v[3].wrapping_add(x), v[4], v[5], v[6]];
    }
    for i in 0..8 {
        h[i] = h[i].wrapping_add(v[i]);
    }
}
// carries on from `h`, which has already seen `before` bytes
fn sha_from(mut h: [u32; 8], before: usize, t: &[u8]) -> [u8; 32] {
    let k = &sha_start().k;
    let mut m = t.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 {
        m.push(0);
    }
    m.extend(((before + t.len()) as u64 * 8).to_be_bytes());
    for c in m.chunks(64) {
        sha_block(k, &mut h, c);
    }
    let mut o = [0u8; 32];
    for i in 0..8 {
        o[i * 4..i * 4 + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    o
}
fn hex_of(b: &[u8]) -> String { b.iter().map(|x| format!("{:02x}", x)).collect() }
fn sha256(t: &str) -> String { hex_of(&sha_from(sha_start().h, 0, t.as_bytes())) }
// the two halves of an HMAC key, ready to use many times
fn hmac_key(key: &[u8]) -> ([u32; 8], [u32; 8]) {
    let s = sha_start();
    let mut k = [0u8; 64];
    if key.len() > 64 { k[..32].copy_from_slice(&sha_from(s.h, 0, key)) } else { k[..key.len()].copy_from_slice(key) }
    let half = |x: u8| { let mut h = s.h; sha_block(&s.k, &mut h, &k.map(|b| b ^ x)); h };
    (half(0x36), half(0x5c))
}
fn hmac(k: &([u32; 8], [u32; 8]), m: &[u8]) -> [u8; 32] { sha_from(k.1, 64, &sha_from(k.0, 64, m)) }
// takes the same time whether they match early or late, so nobody can guess it letter by letter
fn same_bytes(a: &[u8], b: &[u8]) -> bool { a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0 }
fn sign_txt(m: &str, key: &str, line: usize) -> String {
    if key.is_empty() {
        die(line, "`seal` needs a secret key, but this one is empty.".into(), "make one once with  secret(40)  and keep it in a file only the server reads.");
    }
    hex_of(&hmac(&hmac_key(key.as_bytes()), m.as_bytes()))
}
fn signed_ok(m: &str, key: &str, mark: &str, line: usize) -> bool { same_bytes(sign_txt(m, key, line).as_bytes(), mark.trim().to_lowercase().as_bytes()) }
// PBKDF2: slow on purpose, so a stolen file of locked passwords is very hard to guess from
fn slow_lock(p: &str, salt: &str, times: u32) -> String { hex_of(&slow_bytes(p.as_bytes(), salt, times)) }
fn slow_bytes(p: &[u8], salt: &str, times: u32) -> [u8; 32] {
    let k = hmac_key(p);
    let mut u = hmac(&k, &[salt.as_bytes(), &[0, 0, 0, 1]].concat());
    let mut t = u;
    // the same as  u = hmac(&k, &u)  each time, but with nothing copied around
    let s = &sha_start().k;
    let mut b = [0u8; 64];
    b[32] = 0x80;
    b[62] = 3; // 96 bytes is 768 bits
    for _ in 1..times {
        for half in [k.0, k.1] {
            b[..32].copy_from_slice(&u);
            let mut h = half;
            sha_block(s, &mut h, &b);
            for i in 0..8 {
                u[i * 4..i * 4 + 4].copy_from_slice(&h[i].to_be_bytes());
            }
        }
        for i in 0..32 {
            t[i] ^= u[i];
        }
    }
    t
}
fn lock_pass(p: &str, line: usize) -> String {
    let salt = secret(22.0, line);
    format!("lock2.6.{}.{}", salt, slow_rounds(p, &salt, 6))
}
// 6 rounds of 100,000, each starting from the last one's answer: the cloud can do this too, so a locked password works in both
fn slow_rounds(p: &str, salt: &str, rounds: u32) -> String {
    let mut k = p.as_bytes().to_vec();
    for _ in 0..rounds {
        k = slow_bytes(&k, salt, 100_000).to_vec();
    }
    hex_of(&k)
}
fn unlocks(p: &str, locked: &str) -> bool {
    let b: Vec<&str> = locked.trim().split('.').collect();
    match b[..] {
        ["lock2", n, salt, mark] => n.parse::<u32>().map_or(false, |n| n > 0 && n <= 50 && same_bytes(slow_rounds(p, salt, n).as_bytes(), mark.as_bytes())),
        ["lock1", n, salt, mark] => n.parse::<u32>().map_or(false, |n| n <= 10_000_000 && same_bytes(slow_lock(p, salt, n).as_bytes(), mark.as_bytes())),
        _ => false,
    }
}
fn now_txt() -> String { utc_now().replace('T', " ").replace('Z', " UTC") }
fn fappend(p: &str, s: &str, line: usize) {
    use std::io::Write as _;
    make_room(p);
    let f = std::fs::OpenOptions::new().create(true).append(true).open(p);
    match f {
        Ok(mut f) => {
            let _ = writeln!(f, "{}", s);
        }
        Err(e) => die(line, format!("I couldn't add to \"{}\" ({}).", p, e), "check the file name, and that the folder exists."),
    }
}
fn tsafe(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}
fn isnum(s: &str) -> bool {
    s.trim().parse::<f64>().map_or(false, |v| v.is_finite())
}

// ---- try: a mistake inside `try` jumps to `if it fails` instead of stopping ----
thread_local! {
    static TRY_DEPTH: Cell<usize> = Cell::new(0);
    static PROBLEM: RefCell<String> = RefCell::new(String::new());
}
thread_local! { static KIND: RefCell<(String, String)> = RefCell::new(Default::default()); }
fn fail_as(said: String, kind: String, line: usize) -> ! {
    KIND.with(|k| *k.borrow_mut() = (said.clone(), kind));
    let line = if line == 0 { PROBLEM_LINE.with(|p| p.get()) } else { line };
    die(line, said, "")
}
// what kind the problem was that  if it fails  just caught, or "" when it didn't say
// what a route answers for  fail("no order 7", "missing")   or   fail("no order 7", 404)
fn kind_code(kind: &str) -> Option<u16> {
    let k = kind.trim().to_lowercase();
    match k.as_str() {
        "missing" | "not found" => Some(404),
        "not allowed" => Some(403),
        "not signed in" => Some(401),
        "taken" => Some(409),
        k if k == "bad" || k == "wrong" || k.starts_with("bad ") || k.starts_with("wrong ") => Some(400),
        k => k.parse().ok().filter(|n| (400..500).contains(n)),
    }
}
fn problem_kind(said: &str) -> String { KIND.with(|k| { let k = k.borrow(); if k.0 == said { k.1.clone() } else { String::new() } }) }
fn take_problem() -> String {
    let p = PROBLEM.with(|p| std::mem::take(&mut *p.borrow_mut()));
    if p.is_empty() { "something went wrong".to_string() } else { p }
}

// ---- more list helpers ----
impl<T: Show> Show for Lst<T> {
    fn show(&self) -> String { ltxt(self) }
}
fn lreverse<T>(l: &Lst<T>) {
    l.borrow_mut().reverse();
}
// from a up to b, and b itself isn't in it (the first one is 0), cut down to what's really there
fn crange(n: usize, a: f64, b: f64) -> (usize, usize) {
    let a = if a.is_nan() { 0 } else { a.max(0.0).floor().min(n as f64) as usize };
    let b = if b.is_nan() { n } else { b.min(n as f64).floor().max(0.0) as usize };
    if a >= b { (0, 0) } else { (a, b) }
}
fn lpart<T: Clone>(l: &Lst<T>, a: f64, b: f64) -> Lst<T> {
    let v = l.borrow();
    let (s, e) = crange(v.len(), a, b);
    newlst(v[s..e].to_vec())
}

// ---- more ways to change lists ----
fn first_of<T: Clone>(l: &Lst<T>, line: usize) -> T {
    l.borrow().first().cloned().unwrap_or_else(|| die(line, "Nothing in the list fits this check.".to_string(), "say what to use then, after one more comma, like: first_where(players, item.name = who, nobody)"))
}
fn ltake<T>(l: &Lst<T>, i: f64, line: usize) -> T {
    let mut v = l.borrow_mut();
    let k = spot(i, v.len(), line, "list");
    v.remove(k)
}
fn linsert<T>(l: &Lst<T>, i: f64, x: T, line: usize) {
    let mut v = l.borrow_mut();
    let k = spot(i, v.len() + 1, line, "list");
    v.insert(k, x);
}
// copy(x): lists inside are copied too, things inside stay the same things
trait Dup: Sized {
    fn dup(&self) -> Self;
}
impl Dup for f64 { fn dup(&self) -> Self { *self } }
impl Dup for bool { fn dup(&self) -> Self { *self } }
impl Dup for String { fn dup(&self) -> Self { self.clone() } }
impl<T: Dup> Dup for Lst<T> {
    fn dup(&self) -> Self { newlst(self.borrow().iter().map(|x| x.dup()).collect()) }
}
impl<T> Dup for Th<T> {
    fn dup(&self) -> Self { self.clone() }
}
fn lgrid<T: Dup>(w: f64, h: f64, v: T, line: usize) -> Lst<Lst<T>> {
    if !(w >= 0.0 && h >= 0.0 && w * h <= 100_000_000.0) {
        die(line, "`grid` needs how many across and how many down.".to_string(), "like: grid(8, 8, 0)");
    }
    newlst((0..w as usize).map(|_| newlst((0..h as usize).map(|_| v.dup()).collect())).collect())
}
fn tan_deg(a: f64) -> f64 { a.to_radians().tan() }
#[inline(always)]
fn code_of(s: &str, line: usize) -> f64 { code_whole(s, line) as f64 }
#[inline(always)]
fn code_whole(s: &str, line: usize) -> i64 {
    match s.as_bytes().first() { Some(b) if *b < 0x80 => *b as i64, _ => code_far(s, line) }
}
#[inline(never)]
fn code_far(s: &str, line: usize) -> i64 {
    match s.chars().next() {
        Some(c) => c as u32 as i64,
        None => die(line, "This text is empty, so it has no first letter.".to_string(), "check it first, like: if length(word) > 0"),
    }
}
fn letter_of(n: f64, line: usize) -> String { letter_numbered(n, line).to_string() }
#[inline(always)]
fn letter_numbered(n: f64, line: usize) -> char {
    if n >= 0.0 && n < 128.0 {
        let k = unsafe { n.to_int_unchecked::<i32>() };
        if k as f64 == n { return k as u8 as char; }
    }
    letter_far(n, line)
}
fn letter_of_whole(n: i64, line: usize) -> String { letter_numbered_whole(n, line).to_string() }
#[inline(always)]
fn letter_numbered_whole(n: i64, line: usize) -> char { if n >= 0 && n < 128 { n as u8 as char } else { letter_far(n as f64, line) } }
#[inline(never)]
fn letter_far(n: f64, line: usize) -> char {
    match char::from_u32(n as u32).filter(|_| n >= 0.0 && n.fract() == 0.0) {
        Some(c) => c,
        None => die(line, format!("There's no letter number {}.", numtxt(n)), "use a whole number, like: letter(65)"),
    }
}

// ---- things (objects): shared, so changing one part changes it everywhere ----
struct Th<T>(Option<std::rc::Rc<RefCell<T>>>);
impl<T> Clone for Th<T> {
    fn clone(&self) -> Self { Th(self.0.clone()) }
}
// rows like  ["Mug", 2]  are the same when what's in them is the same. Things are the same only when they're one thing
trait Same {
    fn same(&self, _: &Self) -> bool { false }
}
impl<T: Same> PartialEq for Th<T> {
    fn eq(&self, o: &Self) -> bool {
        match (&self.0, &o.0) {
            (Some(a), Some(b)) => std::rc::Rc::ptr_eq(a, b) || a.borrow().same(&b.borrow()),
            (None, None) => true,
            _ => false,
        }
    }
}
impl<T> Th<T> {
    #[inline(always)]
    fn get(&self, line: usize) -> &T {
        match &self.0 {
            Some(r) => r.seen(),
            None => die(line, "There's nothing here, so it has no parts.".to_string(), "check first, like: if p is not nothing   (or make the thing first)"),
        }
    }
    #[inline(always)]
    #[allow(clippy::mut_from_ref)]
    fn get_mut(&self, line: usize) -> &mut T {
        match &self.0 {
            Some(r) => unsafe { &mut *r.as_ptr() }, // what goes in is worked out before this
            None => die(line, "There's nothing here, so it has no parts.".to_string(), "check first, like: if p is not nothing   (or make the thing first)"),
        }
    }
}
impl<T: Show> Show for Th<T> {
    fn show(&self) -> String {
        let Some(r) = &self.0 else { return "nothing".to_string() };
        // a thing that holds itself would never end
        let me = std::rc::Rc::as_ptr(r) as *const () as usize;
        if SHOWING.with(|s| s.borrow().len() > 100 || s.borrow().contains(&me)) {
            return "...".to_string();
        }
        SHOWING.with(|s| s.borrow_mut().push(me));
        let t = r.borrow().show();
        SHOWING.with(|s| s.borrow_mut().pop());
        t
    }
}
thread_local! {
    static SHOWING: RefCell<Vec<usize>> = RefCell::new(Vec::new());
}
fn mkth<T>(x: T) -> Th<T> {
    Th(Some(std::rc::Rc::new(RefCell::new(x))))
}

// ---- newer helpers ----
fn min2(a: f64, b: f64) -> f64 { if a <= b { a } else { b } }
fn max2(a: f64, b: f64) -> f64 { if a >= b { a } else { b } }
fn power(a: f64, b: f64) -> f64 {
    // whole powers by multiplying, so 3 to the 20 is exact
    if b.fract() == 0.0 && b >= 0.0 && b <= 1100.0 {
        let (mut r, mut x, mut n) = (1.0, a, b as u32);
        while n > 0 {
            if n & 1 == 1 { r *= x; }
            x *= x;
            n >>= 1;
        }
        return r;
    }
    a.powf(b)
}
// the maths the easy words need: which one, the number, the line it's on
fn lw_math(k: f64, x: f64, line: usize) -> f64 {
    let v = match k as i32 {
        1 => x.ln(),
        2 => x.exp(),
        3 => x.log10(),
        4 => x.log2(),
        5 => (x % 180.0).to_radians().tan(),
        6 => x.asin().to_degrees(),
        7 => x.acos().to_degrees(),
        _ => x.atan().to_degrees(),
    };
    if !v.is_finite() {
        let (what, fix) = match k as i32 {
            1 | 3 | 4 => (format!("There's no logarithm of {}.", numtxt(x)), "use a number above 0."),
            2 => ("That answer is too big to write down.".to_string(), "use a smaller number."),
            _ => (format!("No angle gives {}.", numtxt(x)), "use a number from -1 to 1."),
        };
        die(line, what, fix);
    }
    v
}
fn lw_code(t: &str) -> f64 { t.chars().next().map_or(0.0, |c| c as u32 as f64) }
fn lw_char(n: f64) -> String { char::from_u32(n.max(0.0) as u32).filter(|c| *c != '\0').map_or(String::new(), |c| c.to_string()) }
fn lw_bytes(t: &str) -> Lst<f64> { std::rc::Rc::new(RefCell::new(t.bytes().map(|b| b as f64).collect())) }
fn lw_unbytes(l: &Lst<f64>) -> String { String::from_utf8_lossy(&l.borrow().iter().map(|x| *x as i64 as u8).collect::<Vec<u8>>()).into_owned() }
fn ceiling(a: f64) -> f64 { let c = a.ceil(); if c == 0.0 { 0.0 } else { c } }
fn seconds() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}
fn ttrim(s: &str) -> String { s.trim().to_string() }
fn no_numbers(what: &str, line: usize) -> ! {
    die(line, format!("There's nothing in this list, so it has no {} number.", what), "check it isn't empty first, like: if length(scores) > 0")
}
fn laverage(l: &Lst<f64>, line: usize) -> f64 {
    let n = l.borrow().len();
    if n == 0 { no_numbers("average", line) }
    lsum(l, line) / n as f64
}
fn lshuffle<T>(l: &Lst<T>) {
    let mut v = l.borrow_mut();
    for i in (1..v.len()).rev() {
        let j = rnd(1.0, i as f64 + 1.0) as usize - 1;
        v.swap(i, j);
    }
}
fn tfind(s: &str, x: &str) -> f64 {
    s.find(x).map_or(-1.0, |p| s[..p].chars().count() as f64)
}

// ---- import "proof" ----
const BIG: f64 = 9007199254740992.0; // 2^53: whole numbers below this are exact
fn is_whole(x: f64) -> bool { x.fract() == 0.0 && x.abs() < BIG }
#[inline(always)]
fn exact_or_stop(v: f64, line: usize) -> f64 {
    if v.abs() < BIG { return v; }
    too_big(line)
}
#[cold]
fn too_big(line: usize) -> f64 {
    die(line, "A number got too big to be exact (over 9 quadrillion), so I stopped instead of giving a wrong answer.".to_string(), "use smaller numbers here.")
}
// ---- things several parts of a program at work need ----
thread_local! {
    static FREE: Cell<bool> = const { Cell::new(false) };  // this visitor only reads, so it runs beside the others without a turn
    static AGAIN: Cell<bool> = const { Cell::new(false) }; // it turned out to need a turn after all
    static WHO_IS: RefCell<String> = const { RefCell::new(String::new()) }; // who is signed in
    static REQUEST_ID: RefCell<String> = const { RefCell::new(String::new()) };
    static TEST_ENDS: RefCell<Vec<fn()>> = const { RefCell::new(Vec::new()) }; // what to put back after a test
}
static WELL: std::sync::Mutex<Option<fn() -> bool>> = std::sync::Mutex::new(None); // is the database there?
static STOPPING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static PRETEND_TIME: std::sync::Mutex<Option<i64>> = std::sync::Mutex::new(None); // pretend_time, in a test
fn unix_secs() -> i64 {
    if TESTING.load(std::sync::atomic::Ordering::Relaxed) {
        if let Some(t) = *PRETEND_TIME.lock().unwrap_or_else(|e| e.into_inner()) {
            return t;
        }
    }
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}
fn day_parts(days: i64) -> (i64, i64, i64) {
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, doy - (153 * mp + 2) / 5 + 1)
}
// 2027-01-31T09:05:00Z:  the same moment everywhere, whatever the clock on the wall says
fn utc_now() -> String {
    let s = unix_secs();
    let ((y, m, d), r) = (day_parts(s.div_euclid(86400)), s.rem_euclid(86400));
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", y, m, d, r / 3600, r % 3600 / 60, r % 60)
}
static LEAF_LINES: std::sync::OnceLock<&'static [u32]> = std::sync::OnceLock::new();
#[inline(always)]
fn used_at(g: &G, line: u32) { unsafe { (*std::ptr::read_volatile(&g.k_).0).leaf = line; } }
// is this line in a small function? Then this is the line that used it
fn leaf_call(line: usize) -> Option<usize> {
    let leaf = unsafe { (*calls_here().0).leaf } as usize;
    if leaf > 0 && leaf != line && LEAF_LINES.get().map_or(false, |l| l.contains(&(line as u32))) { Some(leaf) } else { None }
}
fn call_line(line: usize) -> usize { calls_here().all().last().copied().unwrap_or(line) }

// ---- debugger: `pause`, and `lakerek debug` (stop before every line) ----
thread_local! {
    static STEP: Cell<bool> = Cell::new(false);
}
fn dbg_line(line: usize, g: &G, locals: &dyn Fn() -> Vec<(&'static str, String)>) {
    if STEP.with(|s| s.get()) {
        dbg_stop(line, g, locals, false);
    }
}
fn dbg_pause(line: usize, g: &G, locals: &dyn Fn() -> Vec<(&'static str, String)>) {
    dbg_stop(line, g, locals, true);
}
fn dbg_vars(g: &G, locals: &dyn Fn() -> Vec<(&'static str, String)>) {
    let l = locals();
    if !l.is_empty() {
        eprintln!("  \x1b[2mhere:\x1b[0m");
        for (n, v) in l { eprintln!("    {} = {}", n, v); }
    }
    let all = dump_globals(g);
    if all.is_empty() {
        eprintln!("  \x1b[2m(no variables yet)\x1b[0m");
    } else {
        eprintln!("  \x1b[2mshared:\x1b[0m");
        for (n, v) in all { eprintln!("    {} = {}", n, v); }
    }
}
fn dbg_stop(line: usize, g: &G, locals: &dyn Fn() -> Vec<(&'static str, String)>, paused: bool) {
    flush_out();
    let place = WHERE.get(line.wrapping_sub(1)).map(|s| s.to_string()).unwrap_or_else(|| format!("line {}", line));
    let src = SRC.get(line.wrapping_sub(1)).map(|s| s.trim()).unwrap_or("");
    if paused {
        eprintln!("\x1b[33m\x1b[1m-- paused at {} --\x1b[0m", place);
        dbg_vars(g, locals);
    }
    loop {
        eprint!("\x1b[36m{} |\x1b[0m {}   \x1b[2m>\x1b[0m ", place, src);
        let mut s = String::new();
        if std::io::stdin().read_line(&mut s).unwrap_or(0) == 0 {
            STEP.with(|x| x.set(false));
            return;
        }
        match s.trim().to_lowercase().as_str() {
            "" | "n" => { STEP.with(|x| x.set(true)); return; }
            "c" => { STEP.with(|x| x.set(false)); return; }
            "v" => dbg_vars(g, locals),
            "q" => { last_words(); flush_out(); std::process::exit(0); }
            _ => eprintln!("  Enter = run the next line, v = show variables, c = keep running, q = stop"),
        }
    }
}

// ---- start: functions running at the same time ----
// Like Python, only one runs Lakerek code at a time (it holds the "turn"). A function gives up its turn
// while it waits (wait, ask, visitor) and every few milliseconds, so the others get to run.
static TASKS_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static TURN: std::sync::Mutex<(u64, u64)> = std::sync::Mutex::new((0, 0)); // (next ticket, ticket now running)
static TURN_CV: std::sync::Condvar = std::sync::Condvar::new();
static JOBS: std::sync::Mutex<Vec<std::thread::JoinHandle<()>>> = std::sync::Mutex::new(Vec::new());
thread_local! {
    static SLICE: Cell<Option<std::time::Instant>> = Cell::new(None);
    static VISITING: Cell<bool> = Cell::new(false);
}
fn tasks_on() -> bool {
    TASKS_ON.load(std::sync::atomic::Ordering::Relaxed)
}
fn take_turn() {
    if FREE.with(|f| f.get()) { return; }
    let mut t = TURN.lock().unwrap();
    let me = t.0;
    t.0 += 1;
    while t.1 != me {
        t = TURN_CV.wait(t).unwrap();
    }
    g_turn();
    SLICE.with(|s| s.set(Some(std::time::Instant::now())));
}
fn gil_off() {
    if !tasks_on() || FREE.with(|f| f.get()) {
        return;
    }
    flush_out();
    TURN.lock().unwrap().1 += 1;
    TURN_CV.notify_all();
}
fn gil_on(g: &mut G) {
    if tasks_on() {
        take_turn();
        std::hint::black_box(&mut *g); // other functions may have changed the variables
    }
}
// While you're away, the others get their turn. It ends by itself when something goes wrong too,
// so a `try` around it goes on with its turn in its hands
struct Away(bool);
impl Away {
    // visitors: someone being answered by `serve` lets the next visitor in as well (waiting for the internet can take long)
    fn go(visitors: bool) -> Away {
        let mine = visitors && VISITING.with(|v| v.get());
        gil_off();
        if mine {
            visit_off();
        }
        Away(mine)
    }
    fn back(self, g: &mut G) {
        drop(self);
        std::hint::black_box(&mut *g); // other functions may have changed the variables
    }
}
impl Drop for Away {
    fn drop(&mut self) {
        if self.0 {
            visit_on();
        }
        if tasks_on() {
            take_turn();
        }
    }
}
// visitors of `serve` are answered one at a time: the same kind of line as the turns above
static VISITS: std::sync::Mutex<(u64, u64)> = std::sync::Mutex::new((0, 0));
static VISITS_CV: std::sync::Condvar = std::sync::Condvar::new();
fn visit_on() {
    if FREE.with(|f| f.get()) { return; }
    let mut t = VISITS.lock().unwrap();
    let me = t.0;
    t.0 += 1;
    while t.1 != me {
        t = VISITS_CV.wait(t).unwrap();
    }
    VISITING.with(|v| v.set(true));
}
fn visit_off() {
    if FREE.with(|f| f.get()) { return; }
    VISITING.with(|v| v.set(false));
    VISITS.lock().unwrap().1 += 1;
    VISITS_CV.notify_all();
}
fn gil_tick(g: &mut G) {
    if FREE.with(|f| f.get()) { return; }
    let due = SLICE.with(|s| s.get().map_or(false, |t| t.elapsed().as_micros() >= 2000));
    if !due {
        return;
    }
    let others = { let t = TURN.lock().unwrap(); t.0 > t.1 + 1 };
    if others {
        gil_off();
        gil_on(g);
    } else {
        SLICE.with(|s| s.set(Some(std::time::Instant::now())));
    }
}
fn tasks_begin() {
    TASKS_ON.store(true, std::sync::atomic::Ordering::Relaxed);
    take_turn();
}
struct SendBox<F>(F);
unsafe impl<F> Send for SendBox<F> {}
fn spawn_job<F: FnOnce(&mut G) + 'static>(g: &mut G, f: F) {
    let gp = SendBox(g as *mut G);
    let job = SendBox(f);
    let h = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || {
            stack_room(64 << 20);
            let (gp, job) = (gp, job);
            take_turn();
            let g = unsafe { &mut *gp.0 };
            (job.0)(g);
            gil_off();
        })
        .expect("couldn't start a thread");
    JOBS.lock().unwrap().push(h);
}
fn wait_jobs(g: &mut G) {
    loop {
        let hs: Vec<_> = std::mem::take(&mut *JOBS.lock().unwrap());
        if hs.is_empty() {
            return;
        }
        gil_off();
        for h in hs {
            // a server that was told to stop doesn't wait for a job that never ends
            while !h.is_finished() && !STOPPING.load(std::sync::atomic::Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            if h.is_finished() {
                let _ = h.join();
            }
        }
        gil_on(g);
    }
}

// ---- the chain of calls, shown when there's a problem ----
thread_local! {
    static CALLS: Cell<*mut CallList> = const { Cell::new(std::ptr::null_mut()) };
    static PROBLEM_LINE: Cell<usize> = const { Cell::new(0) };
}
// the lines of the calls that are still going on: how many, and the last 1024 of them. Each thread has its own
struct CallList {
    leaf: u32, // the line that last used a small function, one that calls nothing itself
    n: usize,
    end: usize, // a function that keeps calling itself fills the computer's memory for calls. This is where that has to stop, with a message
    lines: [u32; 1024],
}
#[derive(Clone, Copy)]
struct Calls(*mut CallList);
fn calls_here() -> Calls {
    CALLS.with(|c| {
        if c.get().is_null() {
            c.set(Box::into_raw(Box::new(CallList { leaf: 0, n: 0, end: 0, lines: [0; 1024] })));
        }
        Calls(c.get())
    })
}
impl Calls {
    fn none(self) { unsafe { (*self.0).n = 0 } }
    fn many(self) -> usize { unsafe { (*self.0).n } }
    fn all(self) -> Vec<usize> {
        let c = unsafe { &*self.0 };
        (c.n.saturating_sub(1024)..c.n).map(|i| c.lines[i & 1023] as usize).collect()
    }
}
// the variables are used by one thread at a time, and that thread writes down its own calls
static THE_G: std::sync::atomic::AtomicPtr<G> = std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
fn g_here(g: &mut G) {
    g.k_ = calls_here();
    THE_G.store(g, std::sync::atomic::Ordering::Release);
}
fn g_turn() {
    let g = THE_G.load(std::sync::atomic::Ordering::Acquire);
    if !g.is_null() { unsafe { (*g).k_ = calls_here() } }
}
// for work beside the others that never touches the shared variables: the same ones, with a call list of its own
fn g_beside(g: *const G) -> std::mem::ManuallyDrop<G> {
    let mut mine = std::mem::ManuallyDrop::new(unsafe { std::ptr::read(g) });
    mine.k_ = calls_here();
    mine
}
fn stack_room(size: usize) {
    let here = 0u8;
    unsafe { (*calls_here().0).end = (&here as *const u8 as usize).saturating_sub(size - size / 8) };
}
#[cold]
fn too_deep(line: usize) -> ! {
    let many = calls_here().many();
    die(line, format!("Your functions called each other {} times without finishing, so I stopped.", if many < 1000 { "too many".to_string() } else { many.to_string() }), "a function that calls itself needs a line that stops it, like: if n = 0, return 0")
}
struct Cs(Calls);
impl Cs {
    #[inline(always)]
    fn at(g: &G, line: usize) -> Cs {
        let k = unsafe { std::ptr::read_volatile(&g.k_) }; // another thread may have had its turn in between
        let here = 0u8;
        let c = unsafe { &mut *k.0 };
        if (&here as *const u8 as usize) < c.end {
            too_deep(line);
        }
        c.lines[c.n & 1023] = line as u32;
        c.n += 1;
        Cs(k)
    }
}
// the same look at how much room is left, for functions that can't go wrong in any other way
#[inline(always)]
fn deep_enough(g: &G, line: usize) {
    let k = unsafe { std::ptr::read_volatile(&g.k_) };
    let here = 0u8;
    if (&here as *const u8 as usize) < unsafe { (*k.0).end } { too_deep(line); }
}
// answers a function gave before
trait Bits { fn bits(self) -> u64; fn back(b: u64) -> Self; }
impl Bits for f64 { fn bits(self) -> u64 { self.to_bits() } fn back(b: u64) -> f64 { f64::from_bits(b) } }
impl Bits for i64 { fn bits(self) -> u64 { self as u64 } fn back(b: u64) -> i64 { b as i64 } }
impl Bits for bool { fn bits(self) -> u64 { self as u64 } fn back(b: u64) -> bool { b != 0 } }
#[derive(Clone, Copy)]
struct Row<const N: usize> { k: [u64; N], v: u64, on: bool }
struct Known<const N: usize> { rows: std::cell::UnsafeCell<[Row<N>; 512]>, looks: std::cell::Cell<u32>, hits: std::cell::Cell<u32>, off: std::cell::Cell<bool> }
impl<const N: usize> Known<N> {
    const fn new() -> Self { Known { rows: std::cell::UnsafeCell::new([Row { k: [0; N], v: 0, on: false }; 512]), looks: std::cell::Cell::new(0), hits: std::cell::Cell::new(0), off: std::cell::Cell::new(false) } }
    #[inline(always)]
    fn spot(k: &[u64; N]) -> usize { let mut h = 0u64; for x in k { h = (h.rotate_left(23) ^ x).wrapping_mul(0x9E3779B97F4A7C15); } (h >> 55) as usize }
    #[inline(always)]
    fn look(&self, k: &[u64; N]) -> Option<u64> {
        if self.off.get() { return None; }
        let r = unsafe { &(&*self.rows.get())[Self::spot(k)] };
        self.looks.set(self.looks.get() + 1);
        if r.on && r.k == *k { self.hits.set(self.hits.get() + 1); return Some(r.v); }
        // it doesn't help here
        if self.looks.get() == 20000 { if self.hits.get() < 2500 { self.off.set(true) } self.looks.set(0); self.hits.set(0); }
        None
    }
    #[inline(always)]
    fn put(&self, k: &[u64; N], v: u64) { if !self.off.get() { unsafe { (&mut *self.rows.get())[Self::spot(k)] = Row { k: *k, v, on: true }; } } }
}
impl Drop for Cs {
    #[inline(always)]
    fn drop(&mut self) {
        unsafe { (*self.0.0).n -= 1 };
    }
}

// ---- lakerek test ----
// a test never touches the program's real database: it gets an empty one, and this puts it away again
/*COVER*/static COVER_LINES: &[u32] = &[];
static COVERED: [std::sync::atomic::AtomicU32; 0] = [];/*COVER END*/
static TESTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static AFTER_TEST: std::sync::Mutex<Option<fn()>> = std::sync::Mutex::new(None);
fn run_test_list(g: &mut G, tests: Vec<(&'static str, usize, fn(&mut G))>, before: Option<fn(&mut G)>, last: Option<fn(&mut G)>) -> i32 {
    enable_vt();
    if tests.is_empty() {
        println!("There are no tests in this file. Add one like:\n\n  test \"adding works\"\n    expect 2 + 2 = 4\n  end test");
        return 1;
    }
    let (mut pass, mut fail) = (0, 0);
    let tty = std::io::IsTerminal::is_terminal(&std::io::stdout());
    let (gr, rd, x) = if tty { ("\x1b[32m", "\x1b[31m", "\x1b[0m") } else { ("", "", "") };
    let report = std::env::var("LAKEREK_REPORT").ok();
    TESTING.store(true, std::sync::atomic::Ordering::Relaxed);
    for (name, _line, f) in tests {
        let began = std::time::Instant::now();
        TRY_DEPTH.with(|d| d.set(d.get() + 1));
        let mut r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { if let Some(b) = before { b(g); } f(g) }));
        if let Some(l) = last {
            let l = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| l(g)));
            if r.is_ok() { r = l; }
        }
        TRY_DEPTH.with(|d| d.set(d.get() - 1));
        TEST_ENDS.with(|t| std::mem::take(&mut *t.borrow_mut())).into_iter().for_each(|f| f());
        flush_out();
        let after = AFTER_TEST.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(after) = after {
            after();
        }
        if let Some(p) = &report {
            use std::io::Write;
            let one = |s: &str| s.replace(['\t', '\n', '\r'], " ");
            let l = PROBLEM_LINE.with(|p| p.get());
            let said = if r.is_ok() { String::new() } else { format!("{}: {}", WHERE.get(l.wrapping_sub(1)).map(|s| s.to_string()).unwrap_or_else(|| format!("line {}", l)), PROBLEM.with(|p| p.borrow().clone())) };
            let file = std::env::args().next().unwrap_or_default();
            if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(p) {
                let _ = f.write_all(format!("{}\t{}\t{:.4}\t{}\t{}\n", std::env::var("LAKEREK_FILE").unwrap_or(file), one(name), began.elapsed().as_secs_f64(), r.is_ok(), one(&said)).as_bytes());
            }
        }
        match r {
            Ok(_) => {
                pass += 1;
                println!("  {gr}pass{x}  {}", name);
            }
            Err(_) => {
                fail += 1;
                let l = PROBLEM_LINE.with(|p| p.get());
                let place = WHERE.get(l.wrapping_sub(1)).map(|s| s.to_string()).unwrap_or_else(|| format!("line {}", l));
                println!("  {rd}FAIL{x}  {}\n        {}: {}", name, place, take_problem());
            }
        }
    }
    let col = if fail > 0 { rd } else { gr };
    println!("\n{}{} passed, {} failed{x}", col, pass, fail);
    let _ = std::io::Write::flush(&mut std::io::stdout());
    if let Ok(p) = std::env::var("LAKEREK_COVER") {
        // which lines the tests ran
        let ran: Vec<String> = COVER_LINES.iter().zip(COVERED.iter()).filter(|x| x.1.load(std::sync::atomic::Ordering::Relaxed) > 0).map(|(l, n)| format!("{} {}", l, n.load(std::sync::atomic::Ordering::Relaxed))).collect();
        let _ = std::fs::write(p, format!("{}\n{}\n", COVER_LINES.iter().map(|l| l.to_string()).collect::<Vec<_>>().join(" "), ran.join("\n")));
    }
    if fail > 0 { 1 } else { 0 }
}

// ---- together(work, items): every core works on part of the list ----
fn par_map<T: Send + Clone, R: Send>(g: &mut G, items: Vec<T>, f: impl Fn(&mut G, T) -> R + Sync) -> Vec<R> {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let n = cores.min(items.len());
    if n <= 1 {
        return items.into_iter().map(|x| f(g, x)).collect();
    }
    flush_out();
    let gp = g as *mut G as usize; // the work only uses its own variables, never the shared ones
    let size = (items.len() + n - 1) / n;
    let parts: Vec<Vec<T>> = items.chunks(size).map(|c| c.to_vec()).collect();
    let mut out: Vec<R> = Vec::with_capacity(items.len());
    std::thread::scope(|s| {
        let f = &f;
        let hs: Vec<_> = parts
            .into_iter()
            .map(|part| {
                std::thread::Builder::new()
                    .stack_size(64 << 20)
                    .spawn_scoped(s, move || {
                        stack_room(64 << 20);
                        let mut g = g_beside(gp as *const G);
                        let g = &mut *g;
                        let r: Vec<R> = part.into_iter().map(|x| f(g, x)).collect();
                        flush_out();
                        r
                    })
                    .expect("couldn't start a thread")
            })
            .collect();
        for h in hs {
            out.extend(h.join().unwrap_or_else(|_| std::process::exit(1)));
        }
    });
    out
}

// ---- loops on every core ----
// how many rounds a loop runs that counts from a, by s, until it's at the top or past it
fn rounds(a: f64, top: f64, s: f64, past: bool) -> i64 {
    if top.is_nan() { return if past { 0 } else { 1 << 60 }; }
    let n = if past { if top < a { 0.0 } else { ((top - a) / s).floor() + 1.0 } } else { ((top - a) / s).ceil() };
    n.clamp(0.0, (1i64 << 60) as f64) as i64
}
thread_local! { static BESIDE: Cell<bool> = const { Cell::new(false) }; }
unsafe impl<F> Sync for SendBox<F> {}
impl<F> SendBox<F> { fn it(&self) -> &F { &self.0 } }
// Runs the rounds of a loop in pieces, on every core, and gives back what each piece found, in order. It starts with a few rounds on
// this core to see how long they take: a short loop isn't worth waking the others for. When something goes wrong in a piece it
// gives back nothing, and the loop runs one by one, so the message is about the round that comes first.
// threads that wait for work, so a loop that's shared out doesn't have to start new ones each time
struct Crew { turn: std::sync::Mutex<Turn>, bell: std::sync::Condvar, done: std::sync::Condvar, round: std::sync::atomic::AtomicU64, busy: std::sync::atomic::AtomicBool }
struct Turn { work: Option<SendBox<*const (dyn Fn() + Sync)>>, left: usize, inside: usize }
static CREW: std::sync::OnceLock<Crew> = std::sync::OnceLock::new();
fn crew_member(c: &'static Crew) {
    use std::sync::atomic::Ordering::*;
    stack_room(64 << 20);
    let _room = room_join();
    BESIDE.with(|b| b.set(true));
    let mut seen = 0;
    loop {
        // the next loop often comes at once, so it looks around a moment before it goes to sleep
        let t = std::time::Instant::now();
        while c.round.load(Acquire) == seen && t.elapsed().as_micros() < 40 { std::hint::spin_loop() }
        let mut j = c.turn.lock().unwrap_or_else(|e| e.into_inner());
        while c.round.load(Acquire) == seen { j = c.bell.wait(j).unwrap_or_else(|e| e.into_inner()); }
        seen = c.round.load(Acquire);
        if j.left == 0 { continue; }
        j.left -= 1;
        j.inside += 1;
        let w = j.work.as_ref().map(|w| w.0);
        drop(j);
        if let Some(w) = w { unsafe { (*w)() } }
        let mut j = c.turn.lock().unwrap_or_else(|e| e.into_inner());
        j.inside -= 1;
        if j.inside == 0 { c.done.notify_all(); }
    }
}
// does this work here and on up to this many others, until all of them are finished
// how many cores a loop may use. One in a server (it has many visitors at the same time) and when LAKEREK_ONE was set
fn cores_here() -> usize { if ONE_CORE { 1 } else { std::thread::available_parallelism().map_or(4, |n| n.get()) } }
fn with_crew(helpers: usize, work: &dyn Fn()) {
    if helpers == 0 || ONE_CORE { return work(); }
    use std::sync::atomic::Ordering::*;
    let c = CREW.get_or_init(|| Crew { turn: std::sync::Mutex::new(Turn { work: None, left: 0, inside: 0 }), bell: std::sync::Condvar::new(), done: std::sync::Condvar::new(), round: std::sync::atomic::AtomicU64::new(0), busy: std::sync::atomic::AtomicBool::new(false) });
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| for _ in 1..cores_here() { let _ = std::thread::Builder::new().stack_size(64 << 20).spawn(move || crew_member(c)); });
    // somebody else's loop has them
    if c.busy.swap(true, AcqRel) { work(); return; }
    {
        let mut j = c.turn.lock().unwrap_or_else(|e| e.into_inner());
        // they're all finished with it before this function ends
        j.work = Some(SendBox(unsafe { std::mem::transmute::<*const dyn Fn(), *const (dyn Fn() + Sync)>(work as *const dyn Fn()) }));
        j.left = helpers;
        c.round.fetch_add(1, AcqRel);
    }
    c.bell.notify_all();
    work();
    let mut j = c.turn.lock().unwrap_or_else(|e| e.into_inner());
    j.left = 0;
    while j.inside > 0 { j = c.done.wait(j).unwrap_or_else(|e| e.into_inner()); }
    j.work = None;
    drop(j);
    c.busy.store(false, Release);
}
// Which places of a list a round of a loop can use: a * round + (from lo to hi)
#[derive(Clone, Copy, PartialEq)]
struct Reach { a: i128, lo: i128, hi: i128, ok: bool }
impl Reach {
    fn round() -> Reach { Reach { a: 1, lo: 0, hi: 0, ok: true } }
    fn from(lo: i64, hi: i64) -> Reach { Reach { a: 0, lo: lo as i128, hi: hi as i128, ok: true } }
    fn more(self, o: Reach) -> Reach { Reach { a: self.a + o.a, lo: self.lo + o.lo, hi: self.hi + o.hi, ok: self.ok && o.ok } }
    fn less(self, o: Reach) -> Reach { Reach { a: self.a - o.a, lo: self.lo - o.hi, hi: self.hi - o.lo, ok: self.ok && o.ok } }
    fn times(self, o: Reach) -> Reach {
        let big = |r: &Reach| r.a.abs().max(r.lo.abs()).max(r.hi.abs()) > 1 << 60;
        let ok = self.ok && o.ok && !big(&self) && !big(&o) && (self.a == 0 || o.a == 0 && o.lo == o.hi) && (o.a == 0 || self.a == 0 && self.lo == self.hi);
        if !ok { return Reach { a: 0, lo: 0, hi: 0, ok: false }; }
        let p = [self.lo * o.lo, self.lo * o.hi, self.hi * o.lo, self.hi * o.hi];
        Reach { a: if self.a != 0 { self.a * o.lo } else { o.a * self.lo }, lo: *p.iter().min().unwrap(), hi: *p.iter().max().unwrap(), ok }
    }
    // the rounds of a loop inside, from this up to just before that
    fn to(self, end: Reach) -> Reach { Reach { a: 0, lo: self.lo, hi: (end.hi - 1).max(self.lo), ok: self.ok && end.ok && self.a == 0 && end.a == 0 } }
}
// does every round have places of its own?
fn apart(all: &[Reach]) -> bool {
    let a = all[0].a;
    a != 0 && all.iter().all(|r| r.ok && r.a == a) && all.iter().map(|r| r.hi).max().unwrap() - all.iter().map(|r| r.lo).min().unwrap() < a.abs()
}
fn same_list<A, B>(a: &Lst<A>, b: &Lst<B>) -> bool { std::rc::Rc::as_ptr(a) as *const u8 == std::rc::Rc::as_ptr(b) as *const u8 }
fn every_core<R: Send, F: Fn(i64, i64) -> R>(end: i64, part: &SendBox<&F>) -> Option<Vec<R>> {
    let cores = cores_here();
    let part = &part;
    BESIDE.with(|b| b.set(true));
    let tried = |a: i64, z: i64| {
        TRY_DEPTH.with(|d| d.set(d.get() + 1));
        let was = calls_here().many();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (part.it())(a, z)));
        if r.is_err() { unsafe { (*calls_here().0).n = was } }
        TRY_DEPTH.with(|d| d.set(d.get() - 1));
        r.ok()
    };
    let mut out: Vec<R> = Vec::new();
    let mut at = 0;
    let mut size = 1;
    let began = std::time::Instant::now();
    let mut fine = true;
    while at < end {
        let z = (at + size).min(end);
        match tried(at, z) { Some(r) => out.push(r), None => { fine = false; break; } }
        at = z;
        let spent = began.elapsed().as_nanos() as f64;
        let (some, lots) = if CREW.get().is_some() { (30_000.0, 120_000.0) } else { (100_000.0, 400_000.0) };
        if spent > some && cores > 1 && spent / at as f64 * (end - at) as f64 > lots { break; }
        size = (size * 2).min(1 << 40);
    }
    if fine && at < end {
        let left = end - at;
        let size = (left / (cores as i64 * 16)).max(1);
        let many = ((left + size - 1) / size) as usize;
        let next = std::sync::atomic::AtomicUsize::new(0);
        let found: std::sync::Mutex<Vec<Option<R>>> = std::sync::Mutex::new((0..many).map(|_| None).collect());
        let wrong = std::sync::atomic::AtomicBool::new(false);
        let work = || loop {
            let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if k >= many || wrong.load(std::sync::atomic::Ordering::Relaxed) { return; }
            let a = at + k as i64 * size;
            match tried(a, (a + size).min(end)) {
                Some(r) => found.lock().unwrap_or_else(|e| e.into_inner())[k] = Some(r),
                None => wrong.store(true, std::sync::atomic::Ordering::Relaxed),
            }
        };
        with_crew(cores.min(many) - 1, &work);
        fine = !wrong.load(std::sync::atomic::Ordering::Relaxed);
        if fine { out.extend(found.into_inner().unwrap_or_else(|e| e.into_inner()).into_iter().flatten()); }
    }
    BESIDE.with(|b| b.set(false));
    if fine { Some(out) } else { None }
}

fn clamp3(x: f64, a: f64, b: f64) -> f64 { if x < a { a } else if x > b { b } else { x } }
fn mix3(a: f64, b: f64, t: f64) -> f64 { a + (b - a) * t }
fn angle(x: f64, y: f64) -> f64 { y.atan2(x).to_degrees() }
fn lfill<T: Clone>(n: f64, v: T, line: usize) -> Lst<T> {
    if !(n >= 0.0 && n <= 100_000_000.0) {
        die(line, "`fill` needs how many things to make, from 0 to 100 million.".to_string(), "like: fill(100, 0)");
    }
    newlst(filled(v, n as usize))
}
// ---- small helpers for the shorter ways to write things ----
fn lcat<T: Clone>(a: &Lst<T>, b: &Lst<T>) -> Lst<T> {
    let mut v = a.borrow().clone();
    v.extend(b.borrow().iter().cloned());
    newlst(v)
}
// counting in steps: how many rounds, and the number in each one
fn span(a: f64, z: f64, by: f64, down: bool, line: usize) -> i64 {
    if !(by > 0.0) {
        die(line, format!("A loop can't go in steps of {}.", numtxt(by)), "use a number above 0. To count backwards, use  10 - count  in a  loop 10");
    }
    // a tiny bit extra, because steps like 0.1 aren't exact
    let n = ((if down { a - z } else { z - a }) / by + 1e-9).floor() + 1.0;
    if n > 0.0 { n.min(9e18) as i64 } else { 0 }
}
// loop n: the rounds are 0 up to this
#[inline(always)]
fn upto(n: f64) -> i64 { n.min(9e18) as i64 }
#[inline(always)]
fn span_at(a: f64, round: f64, by: f64, down: bool) -> f64 {
    if by == 1.0 && a.abs() < 1e15 && unsafe { a.to_int_unchecked::<i64>() } as f64 == a {
        return if down { a - round } else { a + round };
    }
    let v = if down { a - round * by } else { a + round * by };
    if (a.fract() == 0.0 && by.fract() == 0.0) || v.abs() > 1e5 { v } else { (v * 1e10).round() / 1e10 }
}
fn times_text(t: &str, n: f64) -> String { t.repeat(n.clamp(0.0, 10_000_000.0) as usize) }
fn lplaces<T>(l: &Lst<T>) -> Lst<f64> { newlst((0..l.borrow().len()).map(|x| x as f64).collect()) }
fn lw_pull<T>(l: &Lst<T>, i: f64, line: usize) -> T {
    let n = l.borrow().len();
    let at = spot(i, n, line, "list");
    l.borrow_mut().remove(at)
}
fn lw_put<T>(l: &Lst<T>, i: f64, x: T) {
    let n = l.borrow().len();
    l.borrow_mut().insert((i.max(0.0) as usize).min(n), x);
}
fn seed(n: f64) {
    let mut z = (n.to_bits()).wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    SEED.with(|c| c.set((z ^ (z >> 31)) | 1));
}
static LAST_SEEN: std::sync::Mutex<Vec<(f64, String)>> = std::sync::Mutex::new(Vec::new());
fn lw_changed(id: f64, now: String) -> bool {
    let mut all = LAST_SEEN.lock().unwrap();
    match all.iter_mut().find(|x| x.0 == id) {
        Some(x) => {
            let new = x.1 != now;
            x.1 = now;
            new
        }
        None => {
            all.push((id, now));
            false
        }
    }
}
// {price:2}  {n:,}  {name:>10}
fn lw_show(t: &str, look: &str) -> String {
    let (kind, rest) = look.split_at(look.chars().next().map_or(0, |c| c.len_utf8()));
    let wide = |t: &str, fill: char, n: usize| -> String { std::iter::repeat(fill).take(n.saturating_sub(t.chars().count())).collect() };
    let size: usize = rest.parse().unwrap_or(0);
    match kind {
        ">" => return wide(t, ' ', size) + t,
        "<" => return t.to_string() + &wide(t, ' ', size),
        "^" => {
            let gap = size.saturating_sub(t.chars().count());
            return " ".repeat(gap / 2) + t + &" ".repeat(gap - gap / 2);
        }
        _ => {}
    }
    let Ok(x) = t.trim().parse::<f64>() else { return t.to_string() };
    let fixed = |x: f64, d: usize| format!("{:.*}", d, round_to(x, d as f64));
    let group = |s: String| -> String {
        let (sign, s) = if let Some(r) = s.strip_prefix('-') { ("-", r.to_string()) } else { ("", s) };
        let (a, b) = s.split_once('.').map_or((s.clone(), String::new()), |(a, b)| (a.to_string(), format!(".{}", b)));
        let mut out = String::new();
        for (i, c) in a.chars().enumerate() {
            if i > 0 && (a.len() - i) % 3 == 0 { out.push(','); }
            out.push(c);
        }
        format!("{}{}{}", sign, out, b)
    };
    match kind {
        "," => group(if rest.is_empty() { numtxt(x) } else { fixed(x, size) }),
        "%" => fixed(x * 100.0, size) + "%",
        "x" => format!("{:x}", x as i64),
        "b" => format!("{:b}", x as i64),
        "o" => format!("{:o}", x as i64),
        "0" if !rest.is_empty() => {
            let s = numtxt(x);
            let (sign, s) = if let Some(r) = s.strip_prefix('-') { ("-", r.to_string()) } else { ("", s) };
            format!("{}{}{}", sign, wide(&s, '0', look.parse::<usize>().unwrap_or(0).saturating_sub(sign.len())), s)
        }
        _ => fixed(x, look.parse().unwrap_or(0)),
    }
}
