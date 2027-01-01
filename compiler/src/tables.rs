// Loops over lists of numbers, made quick. This runs on the finished Rust code of a program, after quick.rs and numbers.rs.
// A loop is read into a small tree. Anything unusual in it means it's left alone, so what a program does and says stays the same.
//
// 1. tables that are multiplied:  t += a[i * n + k] * b[k * n + j]  becomes one call that walks the memory well (see prelude_tables.rs)
// 2. lists that can't get longer or shorter in a loop are only found once, before it. When all the places a loop is going to look at are
//    there, it doesn't check each of them again
// 3. rounds that only work out decimals until they're done, like the points of a fractal: 16 of them at the same time (see prelude_lanes.rs)
use super::quick::{closes, cut};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq)]
pub enum E {
    Num(String),
    Var(String),
    Bin(&'static str, Box<E>, Box<E>),
    Un(char, Box<E>),
    Call(String, Vec<E>),
    Meth(Box<E>, String, Vec<E>),
    As(Box<E>, String),
    Ref(Box<E>),
}
#[derive(Clone, Debug, PartialEq)]
pub enum S {
    Let(bool, String, String, E), // can it change, its name, its kind (may be empty), what it is
    Set(String, E),
    Do(E),
    For(String, E, E, Vec<S>),
    Loop(Vec<S>),
    If(E, Vec<S>, Vec<S>),
    Block(Vec<S>),
    Break,
    Again,
}

// ---- reading ----
struct Read<'a> { t: Vec<&'a str>, i: usize }
// the words and signs of a piece of code, up to the } that closes it. None when there's text or a letter in it
fn lex(s: &str) -> Option<(Vec<&str>, usize)> {
    let b = s.as_bytes();
    let (mut i, mut deep, mut out) = (0, 0i32, Vec::new());
    while i < b.len() {
        let a = i;
        let c = b[i];
        if c.is_ascii_whitespace() { i += 1; continue; }
        if c == b'"' || c == b'\'' || c >= 128 { return None; }
        if c == b'/' && b.get(i + 1) == Some(&b'/') { while i < b.len() && b[i] != b'\n' { i += 1 } continue; }
        let word = |x: u8| x.is_ascii_alphanumeric() || x == b'_';
        if c.is_ascii_digit() {
            while i < b.len() && word(b[i]) { i += 1 }
            if b.get(i) == Some(&b'.') && b.get(i + 1).map_or(false, |x| x.is_ascii_digit()) && out.last() != Some(&".") {
                i += 1;
                while i < b.len() && (word(b[i]) || (b[i] == b'-' || b[i] == b'+') && b[i - 1] == b'e') { i += 1 }
            } else if s[a..i].ends_with('e') && matches!(b.get(i), Some(b'-' | b'+')) {
                i += 1;
                while i < b.len() && word(b[i]) { i += 1 }
            }
        } else if word(c) {
            while i < b.len() && word(b[i]) { i += 1 }
            if &s[a..i] == "g" && s[i..].starts_with(".v_") { i += 1; while i < b.len() && word(b[i]) { i += 1 } }
        } else {
            let r = &s[i..];
            i += ["::", "==", "!=", "<=", ">=", "&&", "||", "+=", "-=", "*=", "/=", "%=", ".."].iter().find(|w| r.starts_with(**w)).map_or(1, |w| w.len());
        }
        out.push(&s[a..i]);
        match &s[a..i] { "{" => deep += 1, "}" => { deep -= 1; if deep == 0 { return Some((out, i)); } if deep < 0 { return None; } } _ => {} }
    }
    None
}
const SIGNS: &[(&str, u8)] = &[("||", 1), ("&&", 2), ("==", 3), ("!=", 3), ("<", 3), (">", 3), ("<=", 3), (">=", 3), ("+", 4), ("-", 4), ("*", 5), ("/", 5), ("%", 5)];
const NOT_NAMES: &[&str] = &["if", "else", "match", "return", "move", "let", "for", "loop", "while", "break", "continue", "unsafe", "const", "static", "in", "as", "mut"];
impl<'a> Read<'a> {
    fn now(&self) -> &'a str { self.t.get(self.i).copied().unwrap_or("") }
    fn eat(&mut self, w: &str) -> Option<()> { if self.now() == w { self.i += 1; Some(()) } else { None } }
    fn name(&mut self) -> Option<String> {
        let w = self.now();
        if !w.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') || NOT_NAMES.contains(&w) { return None; }
        self.i += 1;
        Some(w.to_string())
    }
    fn kind(&mut self) -> Option<String> {
        let (mut out, mut deep) = (String::new(), 0);
        loop {
            match self.now() {
                "" | "(" => return None,
                "<" => deep += 1,
                ">" => deep -= 1,
                "=" if deep == 0 => return Some(out),
                _ => {}
            }
            out.push_str(self.now());
            self.i += 1;
        }
    }
    fn e(&mut self, least: u8) -> Option<E> {
        let mut a = self.one()?;
        loop {
            if self.eat("as").is_some() { a = E::As(Box::new(a), self.name()?); continue; }
            let Some((w, p)) = SIGNS.iter().find(|s| s.0 == self.now()).copied() else { return Some(a) };
            if p < least { return Some(a); }
            self.i += 1;
            a = E::Bin(w, Box::new(a), Box::new(self.e(p + 1)?));
        }
    }
    fn args(&mut self) -> Option<Vec<E>> {
        let mut out = Vec::new();
        while self.now() != ")" { out.push(self.e(1)?); if self.now() != ")" { self.eat(",")?; } }
        self.eat(")")?;
        Some(out)
    }
    fn one(&mut self) -> Option<E> {
        let w = self.now();
        let mut a = match w {
            "-" | "!" | "*" => { self.i += 1; return Some(E::Un(w.chars().next()?, Box::new(self.one()?))); }
            "&" => { self.i += 1; return Some(E::Ref(Box::new(self.one()?))); }
            "(" => { self.i += 1; let x = self.e(1)?; self.eat(")")?; x }
            _ if w.starts_with(|c: char| c.is_ascii_digit()) => { self.i += 1; E::Num(w.to_string()) }
            _ => {
                let mut n = self.name()?;
                while self.eat("::").is_some() { n.push_str("::"); n.push_str(&self.name()?); }
                if self.eat("(").is_some() { E::Call(n, self.args()?) } else if self.now() == "!" || n.contains("::") { return None } else { E::Var(n) }
            }
        };
        while self.eat(".").is_some() {
            let n = self.name()?;
            self.eat("(")?;
            a = E::Meth(Box::new(a), n, self.args()?);
        }
        Some(a)
    }
    fn block(&mut self) -> Option<Vec<S>> {
        self.eat("{")?;
        let mut out = Vec::new();
        while self.now() != "}" { if self.eat(";").is_none() { out.push(self.s()?); } }
        self.i += 1;
        Some(out)
    }
    fn s(&mut self) -> Option<S> {
        match self.now() {
            "{" => Some(S::Block(self.block()?)),
            "let" => {
                self.i += 1;
                let change = self.eat("mut").is_some();
                let n = self.name()?;
                let k = if self.eat(":").is_some() { self.kind()? } else { String::new() };
                self.eat("=")?;
                let e = self.e(1)?;
                self.eat(";")?;
                Some(S::Let(change, n, k, e))
            }
            "for" => {
                self.i += 1;
                let n = self.name()?;
                self.eat("in")?;
                let a = self.e(1)?;
                self.eat("..")?;
                let z = self.e(1)?;
                Some(S::For(n, a, z, self.block()?))
            }
            "loop" => { self.i += 1; Some(S::Loop(self.block()?)) }
            "if" => {
                self.i += 1;
                let c = self.e(1)?;
                let a = self.block()?;
                let b = if self.eat("else").is_some() { if self.now() == "if" { vec![self.s()?] } else { self.block()? } } else { vec![] };
                Some(S::If(c, a, b))
            }
            "break" => { self.i += 1; self.eat(";")?; Some(S::Break) }
            "continue" => { self.i += 1; self.eat(";")?; Some(S::Again) }
            _ => {
                if self.t.get(self.i + 1) == Some(&"=") { let n = self.name()?; self.i += 1; let e = self.e(1)?; self.eat(";")?; return Some(S::Set(n, e)); }
                let e = self.e(1)?;
                self.eat(";")?;
                if matches!(e, E::Call(..)) { Some(S::Do(e)) } else { None }
            }
        }
    }
}

// ---- writing ----
pub fn say(e: &E) -> String {
    let all = |a: &[E]| a.iter().map(say).collect::<Vec<_>>().join(", ");
    match e {
        E::Num(n) | E::Var(n) => n.clone(),
        E::Bin(o, a, b) => format!("({} {} {})", say(a), o, say(b)),
        E::Un(c, a) => format!("({}{})", c, say(a)),
        E::Call(n, a) => format!("{}({})", n, all(a)),
        E::Meth(o, n, a) => format!("({}).{}({})", say(o), n, all(a)),
        E::As(a, k) => format!("({} as {})", say(a), k),
        E::Ref(a) => format!("&{}", say(a)),
    }
}
pub fn lines(b: &[S]) -> String { b.iter().map(line).collect() }
fn line(s: &S) -> String {
    match s {
        S::Let(c, n, k, e) => format!("let {}{}{}{} = {};\n", if *c { "mut " } else { "" }, n, if k.is_empty() { "" } else { ": " }, k, say(e)),
        S::Set(n, e) => format!("{} = {};\n", n, say(e)),
        S::Do(e) => format!("{};\n", say(e)),
        S::For(v, a, z, b) => format!("for {} in {}..{} {{\n{}}}\n", v, say(a), say(z), lines(b)),
        S::Loop(b) => format!("loop {{\n{}}}\n", lines(b)),
        S::If(c, a, b) => format!("if {} {{\n{}}}{}\n", say(c), lines(a), if b.is_empty() { String::new() } else { format!(" else {{\n{}}}", lines(b)) }),
        S::Block(b) => format!("{{\n{}}}\n", lines(b)),
        S::Break => "break;\n".into(),
        S::Again => "continue;\n".into(),
    }
}

// ---- looking ----
fn each<'a>(e: &'a E, f: &mut dyn FnMut(&'a E)) {
    f(e);
    match e {
        E::Bin(_, a, b) => { each(a, f); each(b, f); }
        E::Un(_, a) | E::As(a, _) | E::Ref(a) => each(a, f),
        E::Call(_, a) => a.iter().for_each(|x| each(x, f)),
        E::Meth(o, _, a) => { each(o, f); a.iter().for_each(|x| each(x, f)); }
        _ => {}
    }
}
fn all_in<'a>(b: &'a [S], f: &mut dyn FnMut(&'a S)) {
    for s in b {
        f(s);
        match s { S::For(_, _, _, b) | S::Loop(b) | S::Block(b) => all_in(b, f), S::If(_, a, b) => { all_in(a, f); all_in(b, f); } _ => {} }
    }
}
fn names_in(e: &E) -> HashSet<String> { let mut n = HashSet::new(); each(e, &mut |x| if let E::Var(v) = x { n.insert(v.clone()); }); n }
// the names that are given something in this code
fn set_in(b: &[S]) -> HashSet<String> {
    let mut n = HashSet::new();
    all_in(b, &mut |s| match s { S::Set(v, _) | S::Let(_, v, _, _) | S::For(v, ..) => { n.insert(v.clone()); } _ => {} });
    n
}
fn number(n: &str) -> Option<f64> { n.trim_end_matches("_i64").trim_end_matches("_f64").parse().ok() }

// a loop that counts, with what's worked out before it starts
struct Turn<'a> { before: Vec<&'a S>, var: &'a str, many: &'a E, body: &'a [S] }
fn turn(s: &S) -> Option<Turn<'_>> {
    match s {
        S::For(v, E::Num(a), z, b) if a == "0" => Some(Turn { before: vec![], var: v, many: z, body: b }),
        S::Block(b) => {
            let (last, before) = b.split_last()?;
            if !before.iter().all(|s| matches!(s, S::Let(..))) { return None; }
            let mut t = turn(last)?;
            t.before.splice(0..0, before.iter());
            Some(t)
        }
        _ => None,
    }
}

pub struct Kinds<'a> { fields: &'a str, params: Vec<(String, String)>, body: &'a str }
impl Kinds<'_> {
    // the kind of a name:  g.v_a  w_a  l_a  p_l_a
    fn of(&self, n: &str) -> Option<String> { self.full(n).map(|k| k.trim_start_matches('&').to_string()) }
    fn full(&self, n: &str) -> Option<String> {
        if let Some(p) = self.params.iter().find(|p| p.0 == n) { return Some(p.1.clone()); }
        for head in ["let mut ", "let "] {
            let key = format!("{}{}: ", head, n);
            if let Some(p) = self.body.find(&key) { return self.body[p + key.len()..].split(" = ").next().map(|t| t.to_string()); }
        }
        let f = if let Some(v) = n.strip_prefix("g.") { v.to_string() } else { format!("v{}", n.strip_prefix('w')?) };
        self.fields.lines().find_map(|l| l.trim().strip_prefix(&f)?.strip_prefix(": ").map(|t| t.trim_end_matches(',').to_string()))
    }
}

// ---- 1. tables that are multiplied ----
// How a place in a list follows from the numbers of the rounds: only + - and *, and never two of them multiplied with each other.
// Gives back whether it has one in it, and how many bits the answer can have: up to 52 and it's exact, with decimals or without.
// Names that don't change in the loops are 24 bits. That's checked when the program runs
type Way = (bool, u32);
fn straight(e: &E, turns: &HashMap<String, Way>, fixed: &mut HashSet<String>) -> Option<Way> { straight_in(e, turns, fixed, 24, 52) }
fn straight_in(e: &E, turns: &HashMap<String, Way>, fixed: &mut HashSet<String>, one: u32, most: u32) -> Option<Way> {
    let straight = |e: &E, turns: &HashMap<String, Way>, fixed: &mut HashSet<String>| straight_in(e, turns, fixed, one, most);
    let (moves, bits) = match e {
        E::Num(n) => { let x = number(n)?; if x.fract() != 0.0 || x.abs() > 1e9 { return None; } (false, (x.abs() as u64 + 1).ilog2() + 1) }
        E::Var(v) => match turns.get(v) { Some(x) => *x, None => { fixed.insert(v.clone()); (false, one) } },
        E::Bin("+" | "-", a, b) => { let (a, b) = (straight(a, turns, fixed)?, straight(b, turns, fixed)?); (a.0 || b.0, a.1.max(b.1) + 1) }
        E::Bin("*", a, b) => { let (a, b) = (straight(a, turns, fixed)?, straight(b, turns, fixed)?); if a.0 && b.0 { return None; } (a.0 || b.0, a.1 + b.1) }
        E::As(a, k) if k == "f64" || k == "i64" => straight(a, turns, fixed)?,
        // span_at(a, round, by, false):  a + round * by
        E::Call(n, a) if n == "span_at" && a.len() == 4 => {
            let (a, r, by) = (straight(&a[0], turns, fixed)?, straight(&a[1], turns, fixed)?, straight(&a[2], turns, fixed)?);
            if a.0 || by.0 { return None; }
            (r.0, a.1.max(r.1 + if matches!(e, E::Call(_, a) if matches!(&a[2], E::Num(_))) { by.1 } else { 0 }) + 1)
        }
        _ => return None,
    };
    if bits > most { None } else { Some((moves, bits)) }
}
fn gets(n: &str) -> bool { matches!(n, "lget" | "lget_at" | "lget_whole") }
fn sets(n: &str) -> bool { matches!(n, "lset" | "lset_at" | "lset_whole") }
// a[x] or a[x][y]:  the list, and how each place is worked out
fn spot(e: &E) -> Option<(&str, Vec<&E>)> { match e { E::Call(n, a) if gets(n) && a.len() == 3 => spot_of(&a[0], &a[1]), _ => None } }
fn spot_of<'a>(list: &'a E, at: &'a E) -> Option<(&'a str, Vec<&'a E>)> {
    let E::Ref(l) = list else { return None };
    match &**l {
        E::Var(v) => Some((v, vec![at])),
        x => { let (v, mut p) = spot(x)?; if p.len() > 1 { return None; } p.push(at); Some((v, p)) }
    }
}
fn empty_list(e: &E) -> bool { matches!(e, E::Call(n, a) if n == "newlst" && matches!(&a[..], [E::Call(v, x)] if v == "Vec::new" && x.is_empty())) }
// was + a * b
fn plus_times(e: &E) -> Option<(&E, &E, &E)> { if let E::Bin("+", w, t) = e { if let E::Bin("*", a, b) = &**t { return Some((w, a, b)); } } None }
// where a loop starts and stops, worked out early. None when something could go wrong in it
fn early(e: &E, lists: &mut HashSet<String>) -> Option<String> {
    let all = |a: &[E], l: &mut HashSet<String>| a.iter().map(|x| early(x, l)).collect::<Option<Vec<_>>>().map(|a| a.join(", "));
    Some(match e {
        E::Num(_) | E::Var(_) => say(e),
        E::Bin(o, a, b) if *o != "/" && *o != "%" => format!("({} {} {})", early(a, lists)?, o, early(b, lists)?),
        E::Un('-', a) => format!("(-{})", early(a, lists)?),
        E::As(a, k) => format!("({} as {})", early(a, lists)?, k),
        E::Ref(a) => { if let E::Var(v) = &**a { lists.insert(v.clone()); } format!("&{}", early(a, lists)?) }
        E::Meth(o, n, a) if matches!(&n[..], "max" | "min" | "floor" | "ceil") => format!("({}).{}({})", early(o, lists)?, n, all(a, lists)?),
        E::Call(n, a) if gets(n) && a.len() == 3 => format!("peek({}, {})?", early(&a[0], lists)?, whole_say(&a[1])?),
        E::Call(n, a) if matches!(&n[..], "span_at" | "upto" | "llen" | "llen_whole") => format!("{}({})", n, all(a, lists)?),
        // a step above 0, so nothing can go wrong
        E::Call(n, a) if n == "span" && a.len() == 5 => format!("span({})", all(a, lists)?),
        _ => return None,
    })
}
fn whole_say(e: &E) -> Option<String> { match e { E::Num(n) => Some(format!("{}_i64", number(n).filter(|x| x.fract() == 0.0 && x.abs() < 1e9)? as i64)), _ => None } }

// loops inside each other with  t = 0,  t += a[..] * b[..],  c[..] = t      (or  add t to c,  or  c[..] += a[..] * b[..])
fn multiply(s: &S, kinds: &Kinds, old: Option<String>) -> Option<String> {
    // the loops, and what's before and after the next one in each of them
    let mut turns_in: Vec<(Turn, Vec<&S>, Vec<&S>)> = Vec::new();
    let mut now = s;
    loop {
        let t = turn(now)?;
        match t.body.iter().position(|x| turn(x).is_some()) {
            Some(p) => { now = &t.body[p]; let (a, z) = (t.body[..p].iter().collect(), t.body[p + 1..].iter().collect()); turns_in.push((t, a, z)); }
            None => { let (z, a) = t.body.split_last()?; let (a, z) = (a.iter().collect(), vec![z]); turns_in.push((t, a, z)); break; }
        }
    }
    let many = turns_in.len();
    if many != 2 && many != 3 { return None; }
    let nest = std::slice::from_ref(s);
    let set = set_in(nest);
    // the sum itself
    let end = turns_in[many - 1].2[0];
    let (sum, a, b, put) = match end {
        S::Set(t, e) => {
            let (was, a, b) = plus_times(e)?;
            let [S::Do(put)] = turns_in[many - 2].2[..] else { return None };
            if *was != E::Var(t.clone()) || kinds.of(t)? != "f64" { return None; }
            (Some(t.as_str()), a, b, put)
        }
        S::Do(put @ E::Call(n, x)) if sets(n) && x.len() == 4 => {
            let (was, a, b) = plus_times(&x[2])?;
            if spot(was)? != spot_of(&x[0], &x[1])? || many != 3 || !turns_in[1].2.is_empty() { return None; }
            (None, a, b, put)
        }
        _ => return None,
    };
    // row = []   add t to row   add row to c
    let mut row: Option<(&str, &str)> = None;
    if many == 3 && !turns_in[0].2.is_empty() {
        let [S::Do(E::Call(p, x))] = turns_in[0].2[..] else { return None };
        let [E::Ref(c), E::Meth(r, m, none)] = &x[..] else { return None };
        let (E::Var(c), E::Var(r)) = (&**c, &**r) else { return None };
        if p != "lpush" || m != "clone" || !none.is_empty() || c == r { return None; }
        if !matches!(turns_in[0].1.last()?, S::Set(n, e) if n == r && empty_list(e)) { return None; }
        turns_in[0].1.pop();
        row = Some((r, c));
    }
    // t = 0
    let mut first = None;
    if let Some(t) = sum {
        let S::Set(n, e) = turns_in[many - 2].1.pop()? else { return None };
        if n != t || names_in(e).iter().any(|n| set.contains(n)) { return None; }
        let mut no = HashSet::new();
        first = Some(early(e, &mut no)?);
        if !no.is_empty() { return None; }
    }
    // how the places follow from the rounds
    let mut turns: HashMap<String, Way> = HashMap::new();
    let mut fixed: HashSet<String> = HashSet::new();
    let mut lengths: HashSet<String> = HashSet::new();
    let (mut lets, mut starts, mut after) = (Vec::new(), String::new(), Vec::new());
    if many == 2 { starts.push_str("let n1_: i64 = 1;\n"); }
    let mut lets_out = 0; // the lines that aren't in the last loop
    for (at, (t, heads, _)) in turns_in.iter().enumerate() {
        if at + 1 == many { lets_out = lets.iter().filter(|l: &&String| !l.starts_with("/*")).count(); }
        let k = at + 4 - many;
        let mut look_at = HashSet::new();
        for s in &t.before {
            let S::Let(_, n, kind, e) = s else { return None };
            if names_in(e).iter().any(|n| set.contains(n) && !matches!(turns.get(n), Some(w) if !w.0)) { return None; }
            starts.push_str(&format!("let {}{}{} = {};\n", n, if kind.is_empty() { "" } else { ": " }, kind, early(e, &mut look_at)?));
            fixed.insert(n.clone());
            turns.insert(n.clone(), (false, 24));
        }
        if names_in(t.many).iter().any(|n| set.contains(n) && !matches!(turns.get(n), Some(w) if !w.0)) { return None; }
        if let E::Call(n, a) = t.many { if n == "span" && !matches!(&a[2], E::Var(s) if t.before.iter().any(|b| matches!(b, S::Let(_, n, _, E::Num(x)) if n == s && number(x).map_or(false, |x| x > 0.0)))) { return None; } }
        starts.push_str(&format!("let n{}_: i64 = {};\n", k, early(t.many, &mut look_at)?));
        if at > 0 { lengths.extend(look_at); }
        turns.insert(t.var.to_string(), (true, 24));
        let mut last = Vec::new();
        for s in heads {
            let (S::Let(_, n, _, e) | S::Set(n, e)) = s else { return None };
            let way = straight(e, &turns, &mut fixed)?;
            if let S::Set(..) = s {
                // i = count:  only set here, never used before that, and it keeps its last value afterwards
                let mut times = 0;
                all_in(nest, &mut |s| if let S::Set(m, _) = s { times += (m == n) as usize; });
                if times != 1 || turns.contains_key(n) || fixed.contains(n) || !matches!(&kinds.of(n)?[..], "f64" | "i64") { return None; }
                lets.push(format!("let {} = {};", n, say(e)));
                last.push(format!("{} = {};", n, say(e)));
            } else {
                lets.push(line(s).trim().to_string());
                last.push(line(s).trim().to_string());
            }
            turns.insert(n.clone(), way);
        }
        if last.iter().any(|m| !m.starts_with("let ")) { if at + 1 == many { return None; } after.push(k); }
        // the lines of the loops around it are needed for these too
        after.sort();
        if at + 1 < many { lets.push(format!("/*{}*/", k)); starts.push_str(&format!("/*{} let {}: i64 = n{}_ - 1; {}*/", k, t.var, k, last.join(" "))); }
    }
    for n in &fixed { if set.contains(n) && !matches!(turns.get(n), Some(w) if !w.0) { return None; } }
    if let Some(t) = sum { if turns.contains_key(t) || fixed.contains(t) { return None; } }
    // the lines that give  i = count  its last value were kept in between
    let mut lasts = String::new();
    while let Some(p) = starts.find("/*") {
        let z = p + starts[p..].find("*/")?;
        if !after.is_empty() { lasts.push_str(&starts[p + 3..z]); lasts.push('\n'); }
        starts.replace_range(p..z + 2, "");
    }
    lets.retain(|l| !l.starts_with("/*"));
    let list = |n: &str| -> Option<String> { let k = kinds.of(n)?; if set.contains(n) || !matches!(&k[..], "Lst<f64>" | "Lst<Lst<f64>>") { None } else { Some(k) } };
    let vars: Vec<&str> = (many..3).map(|_| "_").chain(turns_in.iter().map(|t| t.0.var)).collect();
    let round = format!("&|{}: i64, {}: i64, {}: i64| -> i64 {{ {} ", vars[0], vars[1], vars[2], lets.join(" "));
    let mut sheet = |(n, at): (&str, Vec<&E>)| -> Option<String> {
        if at.len() != if list(n)? == "Lst<f64>" { 1 } else { 2 } { return None; }
        let mut f = Vec::new();
        for e in at { straight(e, &turns, &mut fixed)?; f.push(format!("{}{} as i64 }}", round, say(e))); }
        Some(format!("{}.sheet(n_, {})?", n, if f.len() == 1 { format!("&|_, _, _| 0, {}", f[0]) } else { f.join(", ") }))
    };
    let (a, b) = (sheet(spot(a)?)?, sheet(spot(b)?)?);
    // where the sums go
    let E::Call(n, x) = put else { return None };
    let mut grows = None;
    let put = match row {
        None if sets(n) && x.len() == 4 => {
            format!("Put::In({})", sheet(spot_of(&x[0], &x[1])?)?)
        }
        _ => {
            let [E::Ref(c), _] = &x[..] else { return None };
            let E::Var(c) = &**c else { return None };
            if n != "lpush" { return None; }
            match row {
                None => { if list(c)? != "Lst<f64>" { return None; } grows = Some(c.as_str()); format!("Put::More(&{})", c) }
                Some((r, all)) => { if c != r || kinds.of(r)? != "Lst<f64>" || list(all)? != "Lst<Lst<f64>>" { return None; } grows = Some(all); format!("Put::Rows(&{})", all) }
            }
        }
    };
    for n in &fixed { if set.contains(n) && !matches!(turns.get(n), Some(w) if !w.0) || sum == Some(n) { return None; } }
    // c[..] = t / 2
    let mut then = "None".to_string();
    let value = if n == "lpush" { &x[1] } else { &x[2] };
    if let Some(t) = sum.filter(|t| *value != E::Var(t.to_string())) {
        let mut fine = true;
        each(value, &mut |x| fine &= match x {
            E::Num(_) | E::Bin("+" | "-" | "*" | "/", ..) | E::Un('-', _) => true,
            E::As(_, k) => k == "f64" || k == "i64",
            E::Var(v) => v == t || turns.contains_key(v) || !set.contains(v) && matches!(kinds.of(v).as_deref(), Some("f64" | "i64")),
            E::Meth(_, n, _) => matches!(&n[..], "sqrt" | "abs" | "min" | "max" | "floor" | "ceil" | "round" | "sin" | "cos" | "exp" | "tanh"),
            _ => false,
        });
        // the numbers of the sum's own loop aren't there any more
        let gone = set_in(std::slice::from_ref(turns_in[many - 2].0.body.iter().find(|s| turn(s).is_some())?));
        if !fine || names_in(value).iter().any(|v| v != t && gone.contains(v)) { return None; }
        then = format!("Some(&|{}: i64, {}: i64, {}: f64| -> f64 {{ {} {} }})", vars[0], vars[1], t, lets[..lets_out].join(" "), say(value));
    }
    let mut told: Vec<&String> = fixed.iter().collect();
    told.sort();
    let told = told.iter().map(|n| format!("{} as f64", n)).collect::<Vec<_>>().join(", ");
    // a loop that goes on until the end of the very list that grows
    let grow: String = grows.iter().flat_map(|c| lengths.iter().map(move |l| format!("if list_id(&{}) == list_id(&{}) {{ return None; }}\n", c, l))).collect();
    let mut done = String::new();
    if let Some(t) = sum { done.push_str(&format!("{} = made_.0;\n", t)); }
    if let Some((r, _)) = row { done.push_str(&format!("if let Some(r_) = made_.1 {{ {} = r_; }}\n", r)); }
    if !after.is_empty() { done.push_str(&format!("{}{}", starts.replace(")?", ").unwrap()"), lasts)); }
    Some(format!("{{ let made_ = (|| {{ {starts}let n_ = [n1_, n2_, n3_];\n{grow}if !worth(n_, &[{told}]) {{ return None; }}\nsums(n_, {first}, {a}, {b}, {put}, {then}) }})();\nif let Some(made_) = made_ {{ {done}}} else {{\n{old}}} }}\n",
        first = first.map_or("None".into(), |f| format!("Some({})", f)), old = old.or_else(|| near(s, kinds)).unwrap_or_else(|| line(s))))
}

// ---- 2. lists that are found once ----
const PURE: &[&str] = &["div", "rem", "rem_by", "rem_whole", "rem_by_whole", "round_to", "clamp3", "mix3", "span", "span_at", "upto", "to_whole", "lget", "lget_at", "lget_whole", "lrow", "lrow_at", "lrow_whole", "lset", "lset_at", "lset_whole", "llen", "llen_whole", "numtxt"];
const PURE_METHODS: &[&str] = &["sqrt", "abs", "floor", "ceil", "round", "trunc", "sin", "cos", "tan", "min", "max", "powi", "powf", "exp", "ln", "log10", "log2", "atan2", "to_radians", "to_degrees", "fract", "signum", "is_nan"];
fn all_exprs<'a>(b: &'a [S], f: &mut dyn FnMut(&'a E)) {
    all_in(b, &mut |s| match s { S::Let(_, _, _, e) | S::Set(_, e) | S::Do(e) | S::If(e, ..) => each(e, f), S::For(_, a, z, _) => { each(a, f); each(z, f); } _ => {} });
}
// the same code with every sum in it changed by this, the innermost ones first
fn change_e(e: &E, f: &mut dyn FnMut(E) -> E) -> E {
    let e = match e {
        E::Num(_) | E::Var(_) => e.clone(),
        E::Bin(o, a, b) => E::Bin(o, Box::new(change_e(a, f)), Box::new(change_e(b, f))),
        E::Un(c, a) => E::Un(*c, Box::new(change_e(a, f))),
        E::Call(n, a) => E::Call(n.clone(), a.iter().map(|x| change_e(x, f)).collect()),
        E::Meth(o, n, a) => E::Meth(Box::new(change_e(o, f)), n.clone(), a.iter().map(|x| change_e(x, f)).collect()),
        E::As(a, k) => E::As(Box::new(change_e(a, f)), k.clone()),
        E::Ref(a) => E::Ref(Box::new(change_e(a, f))),
    };
    f(e)
}
fn change(b: &[S], f: &mut dyn FnMut(E) -> E) -> Vec<S> {
    b.iter().map(|s| match s {
        S::Let(c, n, k, e) => S::Let(*c, n.clone(), k.clone(), change_e(e, f)),
        S::Set(n, e) => S::Set(n.clone(), change_e(e, f)),
        S::Do(e) => S::Do(change_e(e, f)),
        S::For(v, a, z, b) => S::For(v.clone(), change_e(a, f), change_e(z, f), change(b, f)),
        S::Loop(b) => S::Loop(change(b, f)),
        S::If(c, a, b) => S::If(change_e(c, f), change(a, f), change(b, f)),
        S::Block(b) => S::Block(change(b, f)),
        S::Break => S::Break,
        S::Again => S::Again,
    }).collect()
}
fn short(n: &str) -> String { n.replace('.', "_") }
fn kind_in(k: &str) -> usize { match k { "Lst<f64>" | "Lst<bool>" => 1, "Lst<Lst<f64>>" | "Lst<Lst<bool>>" => 2, _ => 0 } }
fn near(s: &S, kinds: &Kinds) -> Option<String> {
    // a[x][y]: the row is only looked at
    let s = &change(std::slice::from_ref(s), &mut |e| match e {
        E::Call(n, mut a) if gets(&n) || sets(&n) || n.starts_with("llen") => {
            if let E::Ref(l) = &a[0] { if let E::Call(g, x) = &**l { if gets(g) { a[0] = E::Call(format!("lrow{}", &g[4..]), x.clone()); } } }
            E::Call(n, a)
        }
        e => e,
    })[0];
    let nest = std::slice::from_ref(s);
    let set = set_in(nest);
    // only sums, and lists of numbers that stay as long as they are
    let (mut fine, mut flat, mut uses) = (true, Vec::new(), 0);
    all_exprs(nest, &mut |e| match e {
        E::Call(n, a) => {
            fine &= PURE.contains(&n.as_str());
            if gets(n) || sets(n) || n.starts_with("llen") {
                uses += 1;
                let Some(E::Ref(l)) = a.first() else { fine &= matches!(a.first(), Some(E::Call(n, _)) if n.starts_with("lrow")); return };
                match &**l { E::Var(v) => match kinds.of(v).as_deref().map_or(0, kind_in) { 0 => fine = false, 1 => if !set.contains(v) && !flat.contains(v) { flat.push(v.clone()) }, _ => fine &= !sets(n) }, _ => {} }
            }
        }
        E::Meth(_, n, _) => fine &= PURE_METHODS.contains(&n.as_str()),
        _ => {}
    });
    if !fine { return None; }
    flat.sort();
    let new = loops(nest, kinds, &flat);
    if uses == 0 && new == nest { return None; }
    let new = found(&new, &flat);
    let lets: String = flat.iter().map(|v| format!("let (q_{0}, m_{0}) = near(&{1});\n", short(v), v)).collect();
    Some(format!("{{ {}{}}}\n", lets, lines(&new)))
}
// a list that's found already is looked at where it is
fn found(b: &[S], flat: &[String]) -> Vec<S> {
    let of = |e: &E| -> Option<String> { let E::Ref(l) = e else { return None }; let E::Var(v) = &**l else { return None }; flat.contains(v).then(|| short(v)) };
    change(b, &mut |e| {
        let E::Call(n, a) = &e else { return e };
        let Some(v) = a.first().and_then(of) else { return e };
        let (q, m) = (E::Var(format!("q_{}", v)), E::Var(format!("m_{}", v)));
        if n == "llen_whole" { return E::As(Box::new(m), "i64".into()); }
        if n == "llen" { return E::As(Box::new(E::As(Box::new(m), "i64".into())), "f64".into()); }
        if !gets(n) && !sets(n) { return e; }
        let mut b = vec![q, m];
        b.extend(a[1..].iter().cloned());
        E::Call(format!("n{}", &n[1..]), b)
    })
}
// the loops with no other loop in them: when every place they look at is there, there's nothing left to check
fn loops(b: &[S], kinds: &Kinds, flat: &[String]) -> Vec<S> {
    b.iter().map(|s| match s {
        S::For(v, a, z, inside) => {
            if let Some(new) = beside(v, a, z, inside, kinds, flat) { return new; }
            let mut other = false;
            all_in(inside, &mut |s| other |= matches!(s, S::For(..) | S::Loop(..) | S::Break));
            if !other { if let Some(new) = middle(v, a, z, inside, kinds, flat).or_else(|| sure(v, a, z, inside, kinds, flat)) { return new; } }
            S::For(v.clone(), a.clone(), z.clone(), loops(inside, kinds, flat))
        }
        S::Loop(b) => S::Loop(loops(b, kinds, flat)),
        S::If(c, a, b) => S::If(c.clone(), loops(a, kinds, flat), loops(b, kinds, flat)),
        S::Block(b) => S::Block(loops(b, kinds, flat)),
        s => s.clone(),
    }).collect()
}
// how much this goes up from one round to the next. None when that's not always the same
fn slope(e: &E, known: &HashMap<String, i64>, set: &HashSet<String>) -> Option<i64> {
    match e {
        E::Num(n) => number(n).filter(|x| x.fract() == 0.0).map(|_| 0),
        E::Var(v) => known.get(v).copied().or(if set.contains(v) { None } else { Some(0) }),
        E::Bin("+", a, b) => Some(slope(a, known, set)? + slope(b, known, set)?),
        E::Bin("-", a, b) => Some(slope(a, known, set)? - slope(b, known, set)?),
        E::Bin("*", a, b) => if slope(a, known, set)? == 0 && slope(b, known, set)? == 0 { Some(0) } else { None },
        _ => None,
    }
}
// left = (x - 1 + wide) % wide   only goes back to 0 in a few rounds. Those are done one by one, and in the rounds between them it's
// just  x - 1 + wide - wide,  so the places it's used for follow each other too
fn middle(v: &str, a: &E, z: &E, body: &[S], kinds: &Kinds, flat: &[String]) -> Option<S> {
    let set = set_in(body);
    let mut known: HashMap<String, i64> = [(v.to_string(), 1)].into_iter().collect();
    let mut lets = String::new();
    for s in body {
        match s {
            S::Let(false, n, k, e) if k == "i64" => if let Some(x) = slope(e, &known, &set) { known.insert(n.clone(), x); lets.push_str(line(s).trim()); lets.push(' '); },
            S::Let(..) | S::Set(..) => {}
            _ => break,
        }
    }
    let over = |e: &E| -> Option<(E, E)> {
        let E::As(x, k) = e else { return None };
        let (E::Bin("%", x, m), "i64") = (&**x, &k[..]) else { return None };
        let (E::As(x, k), E::As(m, l)) = (&**x, &**m) else { return None };
        let long = match &**m { E::Num(n) => number(n)? >= 8.0, E::Var(n) => !set.contains(n) && !known.contains_key(n) && kinds_whole(kinds, n).is_some(), _ => false };
        if long && k == l && matches!(&k[..], "u32" | "u64") && slope(x, &known, &set) == Some(1) { Some(((**x).clone(), (**m).clone())) } else { None }
    };
    let (mut all, mut lists): (Vec<(E, E)>, bool) = (Vec::new(), false);
    all_exprs(body, &mut |e| {
        lists |= matches!(e, E::Call(n, _) if n == "lget_whole" || n == "lset_whole");
        if let Some(x) = over(e) { if !all.contains(&x) { all.push(x); } }
    });
    if all.is_empty() || all.len() > 6 || !lists { return None; }
    let mut text = format!("let (a_, z_): (i64, i64) = ({}, {});\nlet (mut p_, mut y_) = (a_, z_);\nlet mid_ = a_ + (z_ - a_) / 2;\n", say(a), say(z));
    for (k, (x, m)) in all.iter().enumerate() {
        text.push_str(&format!("let mut edge{k}_ = 0_i64;\nif z_ - a_ >= 8 {{ let x_ = (|{v}: i64| -> i64 {{ {lets}{x} }})(mid_); edge{k}_ = x_ / {m} * {m}; p_ = p_.max(mid_ - (x_ - edge{k}_)); y_ = y_.min(mid_ + ({m} - (x_ - edge{k}_))); }}\n", x = say(x), m = say(m)));
    }
    text.push_str("if (y_ - p_) < (z_ - a_) / 2 || z_ - a_ < 8 { p_ = z_; y_ = z_; }");
    let new = change(body, &mut |e| match over(&e) { Some(x) => { let k = all.iter().position(|y| *y == x).unwrap(); E::Bin("-", Box::new(x.0), Box::new(E::Var(format!("edge{}_", k)))) } None => e });
    let name = |n: &str| E::Var(n.to_string());
    let long = sure(v, &name("p_"), &name("y_"), &new, kinds, flat)?;
    Some(S::Block(vec![S::Do(E::Var(text)), S::For(v.to_string(), name("a_"), name("p_"), body.to_vec()), long, S::For(v.to_string(), name("y_"), name("z_"), body.to_vec())]))
}
// can this be worked out in every round, also when the program wouldn't? Only sums, and places that are there for sure
fn free(e: &E) -> bool {
    let mut ok = true;
    each(e, &mut |e| ok &= !matches!(e, E::Call(..) | E::Bin("/" | "%", ..)) && !matches!(e, E::Meth(_, n, _) if n != "offset" && !PURE_METHODS.contains(&n.as_str())));
    ok
}
// if c { list[x] = 1 }   ->   list[x] = if c { 1 } else { list[x] }      so many rounds can be done at the same time
fn no_ifs(b: &[S]) -> Vec<S> {
    b.iter().map(|s| match s {
        S::If(c, a, n) if n.is_empty() && a.len() == 1 && free(c) => {
            let S::Do(E::Call(w, x)) = &a[0] else { return s.clone() };
            if w != "put_in" || !free(&x[0]) || !free(&x[1]) { return s.clone(); }
            let c = change_e(c, &mut |e| match e { E::Bin("&&", a, b) => E::Bin("&", a, b), E::Bin("||", a, b) => E::Bin("|", a, b), e => e });
            S::Do(E::Call("put_in".into(), vec![x[0].clone(), E::Var(format!("if {} {{ {} }} else {{ {} }}", say(&c), say(&x[1]), say(&x[0])))]))
        }
        s => s.clone(),
    }).collect()
}
fn sure(v: &str, a: &E, z: &E, body: &[S], kinds: &Kinds, flat: &[String]) -> Option<S> {
    let set = set_in(body);
    let mut turns: HashMap<String, Way> = HashMap::new();
    turns.insert(v.to_string(), (true, 28));
    let mut fixed = HashSet::new();
    let mut lets = Vec::new();
    let mut times: HashMap<&str, usize> = HashMap::new();
    all_in(body, &mut |s| if let S::Set(n, _) = s { *times.entry(n).or_default() += 1; });
    let mut said: HashSet<String> = HashSet::new();
    for s in body {
        match s {
            S::Let(false, n, k, e) => {
                said.extend(names_in(e));
                if k != "i64" { continue; }
                if let Some(w) = straight_in(e, &turns, &mut fixed, 28, 62) { turns.insert(n.clone(), w); lets.push(line(s).trim().to_string()); }
            }
            // a variable that gets its value first thing in every round
            S::Set(n, e) => {
                said.extend(names_in(e));
                if times[&n[..]] != 1 || said.contains(n) || kinds_whole(kinds, n).is_none() { continue; }
                let mut f = HashSet::new();
                let Some(w) = straight_in(e, &turns, &mut f, 28, 62) else { continue };
                if f.iter().any(|n| set.contains(n) || kinds_whole(kinds, n).is_none()) { continue; }
                fixed.extend(f);
                turns.insert(n.clone(), w);
                lets.push(format!("let {}: i64 = {};", n, say(e)));
            }
            _ => break,
        }
    }
    // the places:  the list, the row when it's a list of lists, and how it's worked out
    let mut spots: Vec<(String, E, E)> = Vec::new();
    let mut rows: Vec<E> = Vec::new();
    all_exprs(body, &mut |e| {
        let E::Call(n, a) = e else { return };
        if n != "lget_whole" && n != "lset_whole" || spots.iter().any(|s| s.1 == a[0] && s.2 == a[1]) { return; }
        let list = match &a[0] {
            E::Ref(l) => { let E::Var(v) = &**l else { return }; if flat.contains(v) { format!("q_{}", short(v)) } else {
                // a list that's another one in the next round of the loop around this one
                if set.contains(v) || kinds.of(v).as_deref().map_or(0, kind_in) != 1 { return; }
                if !rows.contains(&a[0]) { rows.push(a[0].clone()); }
                String::new()
            } }
            // a row that stays the same in this loop
            E::Call(r, x) if r == "lrow_whole" => {
                let E::Ref(l) = &x[0] else { return };
                let E::Var(l) = &**l else { return };
                if set.contains(l) || kinds.of(l).as_deref().map_or(0, kind_in) != 2 || names_in(&x[1]).iter().any(|n| set.contains(n) || n == v) { return; }
                let mut calm = true;
                each(&x[1], &mut |e| calm &= matches!(e, E::Num(_) | E::Var(_) | E::Bin("+" | "-" | "*", ..)));
                if !calm { return; }
                if !rows.contains(&a[0]) { rows.push(a[0].clone()); }
                String::new()
            }
            _ => return,
        };
        let mut f = HashSet::new();
        if straight_in(&a[1], &turns, &mut f, 28, 62).map_or(true, |w| !w.0 && set.iter().any(|n| names_in(&a[1]).contains(n))) || f.iter().any(|n| set.contains(n)) { return; }
        if f.iter().any(|n| kinds_whole(kinds, n).is_none()) { return; }
        fixed.extend(f);
        spots.push((list, a[0].clone(), a[1].clone()));
    });
    if spots.is_empty() && rows.is_empty() || spots.len() > 12 || rows.len() > 6 || fixed.iter().any(|n| set.contains(n) || kinds_whole(kinds, n).is_none()) { return None; }
    let mut checks: Vec<String> = Vec::new();
    for (k, list) in rows.iter().enumerate() {
        checks.push(match list { E::Call(_, x) => format!("let (r{}_, rm{}_) = near(peek_row({}, {})?);", k, k, say(&x[0]), say(&x[1])), _ => format!("let (r{}_, rm{}_) = near({});", k, k, say(list)) });
    }
    let mut lists = Vec::new();
    for (q, list, at) in &spots {
        let q = if q.is_empty() {
            let k = rows.iter().position(|r| r == list)?;
            lists.push(format!("r{}_", k));
            format!("rm{}_", k)
        } else { lists.push(q.clone()); format!("m_{}", &q[2..]) };
        checks.push(format!("if !reach({}, |{}: i64| -> i64 {{ {} {} }}, a_, z_) {{ return None; }}", q, v, lets.join(" "), say(at)));
    }
    let quick = change(body, &mut |e| {
        let E::Call(n, a) = &e else { return e };
        if n != "lget_whole" && n != "lset_whole" { return e; }
        let Some(k) = spots.iter().position(|s| s.1 == a[0] && s.2 == a[1]) else {
            // the row is found once, and the place in it is still checked
            let Some(k) = rows.iter().position(|r| *r == a[0]) else { return e };
            let mut b = vec![E::Var(format!("r{}_", k)), E::Var(format!("rm{}_", k))];
            b.extend(a[1..].iter().cloned());
            return E::Call(format!("n{}", &n[1..]), b);
        };
        let place = E::Un('*', Box::new(E::Meth(Box::new(E::Var(lists[k].clone())), "offset".into(), vec![E::As(Box::new(a[1].clone()), "isize".into())])));
        if n == "lget_whole" { place } else { E::Call("put_in".into(), vec![place, a[2].clone()]) }
    });
    let quick = no_ifs(&quick);
    let mut small: Vec<&String> = fixed.iter().collect();
    small.sort();
    let small: String = small.iter().map(|n| format!("small({}) && ", n)).collect();
    let rows: Vec<String> = (0..rows.len()).flat_map(|k| [format!("r{}_", k), format!("rm{}_", k)]).collect();
    // written as a line of its own, because it isn't the kind of code the rest of this file reads
    let text = format!("{{ let (a_, z_): (i64, i64) = ({}, {});\nlet sure_ = (|| {{ if !({}z_ - a_ >= 4 && z_ < 1 << 28) {{ return None; }}\n{}\nSome(({})) }})();\nif let Some(({})) = sure_ {{ unsafe {{ for {} in a_..z_ {{\n{}}} }} }} else {{ for {} in a_..z_ {{\n{}}} }} }}",
        say(a), say(z), small, checks.join("\n"), rows.iter().map(|r| format!("{}, ", r)).collect::<String>(), rows.iter().map(|r| format!("{}, ", r)).collect::<String>(), v, puts(&lines(&found(&quick, flat))), v, lines(&found(body, flat)));
    Some(S::Do(E::Var(text)))
}
// put_in((*(q).offset(i)), x);   ->   *(q).offset(i) = x;
fn puts(code: &str) -> String {
    let mut out = String::with_capacity(code.len());
    for l in code.split_inclusive('\n') {
        match l.strip_prefix("put_in(").and_then(|r| r.strip_suffix(");\n")) {
            Some(r) => { let a = cut(r); out.push_str(&format!("{} = {};\n", a[0], a[1])); }
            None => out.push_str(l),
        }
    }
    out
}
fn kinds_whole(kinds: &Kinds, n: &str) -> Option<()> { if n.starts_with("edge") && n.ends_with('_') || kinds.of(n)? == "i64" { Some(()) } else { None } }

// ---- 3. 16 rounds at the same time ----
// A round that sets some numbers, works on them in one loop until it's done, and then does something with them
fn beside(v: &str, a: &E, z: &E, body: &[S], kinds: &Kinds, flat: &[String]) -> Option<S> {
    let at = body.iter().position(|s| matches!(s, S::Loop(_)) || turn(s).is_some())?;
    let (before, work, after) = (&body[..at], &body[at], &body[at + 1..]);
    let set = set_in(body);
    // before it: straight on, one thing after another
    let mut kind: HashMap<String, char> = HashMap::new(); // what every round has of its own:  f decimal  i whole
    let (mut lets, mut own): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    let mut flags: Vec<String> = Vec::new();
    let of = |n: &str| match kinds.of(n).as_deref() { Some("f64") => Some('f'), Some("i64") => Some('i'), _ => None };
    kind.insert(v.to_string(), 'i');
    for s in before {
        let (n, e) = match s { S::Let(false, n, _, e) | S::Set(n, e) => (n, e), _ => return None };
        let mut fine = true;
        each(e, &mut |x| match x {
            E::Var(w) => fine &= kind.contains_key(w) || w == "true" || !set.contains(w),
            // nothing that can go wrong in one round and not in another
            E::Call(f, x) if f == "div" => fine &= names_in(&x[1]).iter().all(|w| !kind.contains_key(w)),
            E::Call(f, _) => fine &= matches!(&f[..], "span_at" | "mix3" | "clamp3"),
            _ => {}
        });
        if !fine { return None; }
        match s {
            S::Let(..) => { if names_in(e).iter().any(|w| own.contains(w)) { return None; } kind.insert(n.clone(), of(n)?); lets.push(line(s).trim().to_string()); }
            _ if *e == E::Var("true".into()) => {}
            _ => { kind.insert(n.clone(), of(n)?); if !own.contains(n) { own.push(n.clone()); } }
        }
    }
    let fresh = |kind| Lanes { kind, set: &set, fixed: Vec::new(), flags: Vec::new(), new: Vec::new(), of: &of, out: String::new(), early: true };
    // can what's before the loop be worked out for 16 rounds at once too?
    let mut lane = fresh([(v.to_string(), 'i')].into_iter().collect());
    let together = before.iter().all(|s| match s {
        S::Let(_, n, _, e) => lane.e(e).filter(|x| x.1 != 'y').map(|(x, k)| { lane.kind.insert(n.clone(), k); lane.out.push_str(&format!("let {}_ = {};\n", n, x)); }).is_some(),
        S::Set(_, e) if *e == E::Var("true".into()) => true,
        S::Set(n, e) => lane.e(e).filter(|x| of(n) == Some(x.1)).map(|(x, k)| { lane.kind.insert(n.clone(), k); lane.out.push_str(&format!("{}_ = {};\n", n, x)); }).is_some(),
        _ => false,
    });
    if !together { lane = fresh(kind); }
    lane.early = false;
    let mut head = "loop {".to_string();
    let inside = match work {
        S::Loop(b) => &b[..],
        s => {
            let t = turn(s)?;
            for b in &t.before { let S::Let(_, n, _, e) = b else { return None }; let (x, k) = lane.e(e)?; lane.kind.insert(n.clone(), k); lane.out.push_str(&format!("let {}_ = {};\n", n, x)); }
            // the same number of rounds for everyone
            let (x, k) = lane.e(t.many)?;
            if k != 'i' || names_in(t.many).iter().chain(t.before.iter().filter_map(|b| if let S::Let(_, _, _, e) = b { Some(e) } else { None }).flat_map(|e| names_in(e)).collect::<Vec<_>>().iter()).any(|n| set.contains(n) && !t.before.iter().any(|b| matches!(b, S::Let(_, m, _, _) if m == n)) || n == v) { return None; }
            lane.out.push_str(&format!("let many_ = {};\n", x));
            head = format!("for {} in 0..many_.0[0] {{\nlet {0}_ = many({0});", t.var);
            lane.kind.insert(t.var.to_string(), 'i');
            t.body
        }
    };
    // it's only worth it for a loop with real work in it
    let mut sums = 0;
    all_exprs(inside, &mut |e| sums += matches!(e, E::Bin("*" | "/", ..)) as usize);
    if sums < 2 { return None; }
    let setup = std::mem::take(&mut lane.out);
    lane.run(inside, "on_", &own)?;
    // a round that's done doesn't change any more, so it's enough to look every other time whether all of them are
    if head == "loop {" {
        let (stop, twice) = ("if no_one(on_) { break; }\n", lane.out.clone());
        if twice.matches(stop).count() == 1 && twice.len() < 4000 { lane.out = format!("{{\n{}}}\n{{\n{}}}\n", twice.replace(stop, ""), twice); }
    }
    let Lanes { kind, fixed, new, out, flags: f, .. } = lane;
    flags.extend(f);
    // after it: anything that can't go wrong in a way the others would notice
    let mut fine = true;
    all_in(after, &mut |s| fine &= !matches!(s, S::Break | S::Again));
    all_exprs(after, &mut |e| if let E::Call(n, _) = e { fine &= PURE.contains(&n.as_str()) });
    if !fine || fixed.iter().any(|n| set.contains(n)) { return None; }
    let all: Vec<&String> = own.iter().chain(new.iter()).collect();
    let rust = |n: &str| if kind[n] == 'f' { "f64" } else { "i64" };
    // what's worked out from the round's own number is used in the loop too
    let me = v.to_string();
    let given: Vec<&String> = if together { vec![&me] } else { let mut g: Vec<&String> = kind.keys().filter(|n| !own.contains(n) && !new.contains(n) && (*n == v || lets.iter().any(|l| l.starts_with(&format!("let {}:", n)) || l.starts_with(&format!("let {} ", n)))) && out.contains(&format!("{}_", n))).collect(); g.sort(); g };
    let have: Vec<&String> = all.iter().chain(given.iter()).copied().collect();
    // only what's looked at after the loop comes back for every round. The rounds at the very end set all the others
    let mut seen: HashSet<String> = HashSet::new();
    all_exprs(after, &mut |e| if let E::Var(n) = e { seen.insert(n.clone()); });
    let own_new = new.iter().any(|n| seen.contains(n)) || flags.iter().any(|n| seen.contains(n));
    let keep: String = new.iter().enumerate().map(|(k, n)| format!("{n} = l_.{}[k_]; ", k + own.len())).chain(flags.iter().map(|n| format!("{n} = true; "))).collect();
    let (each_ran, last_ran) = if own_new { (format!("if l_.{}[k_] != 0 {{ {} }}\n", have.len(), keep), String::new()) } else { (String::new(), format!("if let Some(k_) = (0..16usize).rev().find(|k| l_.{}[*k] != 0) {{ {} }}\n", have.len(), keep)) };
    let marks: String = before.iter().filter(|s| matches!(s, S::Set(_, e) if *e == E::Var("true".into()))).map(line).collect();
    let tuple = |f: &dyn Fn(usize, &String) -> String| have.iter().enumerate().map(|(k, n)| f(k, n) + ", ").collect::<String>();
    let kinds_of = format!("({}[i64; 16])", tuple(&|_, n| format!("[{}; 16]", rust(n))));
    let fixed_kinds = format!("({})", fixed.iter().map(|n| format!("{}, ", if of(n) == Some('f') { "f64" } else { "i64" })).collect::<String>());
    let text = format!("{{ let (a_, z_): (i64, i64) = ({a}, {z}); let mut at_ = a_;\n\
#[inline(always)]\nfn beside_(l_: &mut {kinds_of}, f_: {fixed_kinds}) {{\n{take}{fix}let mut on_ = many(-1i64); let mut ran_ = many(0i64);\n{setup}{head}\n{out}}}\n{back}l_.{last} = ran_.0;\n}}\n\
#[cfg(target_arch = \"x86_64\")]\n#[target_feature(enable = \"avx2\")]\nunsafe fn wide_(l_: &mut {kinds_of}, f_: {fixed_kinds}) {{ beside_(l_, f_) }}\n\
if z_ - a_ > 32 {{ while at_ + 16 < z_ {{\nlet mut l_: {kinds_of} = ({zero}[0i64; 16]);\n\
{first}let f_ = ({fixed});\n\
#[cfg(target_arch = \"x86_64\")]\nif wide_ok() {{ unsafe {{ wide_(&mut l_, f_) }} }} else {{ beside_(&mut l_, f_) }}\n#[cfg(not(target_arch = \"x86_64\"))]\nbeside_(&mut l_, f_);\n\
for k_ in 0..16usize {{ let {v}: i64 = at_ + k_ as i64;\n{lets}\n{give}{each_ran}{after}}}\n{last_ran}at_ += 16;\n}} }}\nfor {v} in at_..z_ {{\n{all}}} }}",
        a = say(a), z = say(z), last = have.len(),
        take = have.iter().enumerate().map(|(k, n)| format!("let mut {n}_ = Many(l_.{k});\n")).collect::<String>(),
        fix = fixed.iter().enumerate().map(|(k, n)| format!("let {}_ = many(f_.{k});\n", short(n))).collect::<String>(),
        back = all.iter().enumerate().map(|(k, n)| format!("l_.{k} = {n}_.0;\n")).collect::<String>(),
        zero = tuple(&|_, n| if kind[n.as_str()] == 'f' { "[0f64; 16]".into() } else { "[0i64; 16]".into() }),
        lets = lets.join(" "),
        first = if together { format!("{marks}for k_ in 0..16usize {{ l_.{}[k_] = at_ + k_ as i64; }}\n", have.iter().position(|n| *n == v)?) } else { format!("for k_ in 0..16usize {{ let {v}: i64 = at_ + k_ as i64;\n{}{}}}\n", lines(&found(before, flat)), have.iter().enumerate().filter(|(_, n)| !new.contains(n)).map(|(k, n)| format!("l_.{k}[k_] = {n};\n")).collect::<String>()) },
        fixed = fixed.iter().map(|n| format!("{}, ", n)).collect::<String>(),
        give = own.iter().enumerate().filter(|x| seen.contains(x.1)).map(|(k, n)| format!("{n} = l_.{k}[k_];\n")).collect::<String>(),
        after = lines(&found(after, flat)), all = lines(&found(&loops(body, kinds, flat), flat)));
    // names like g.v_x have a dot in them, and can't be names of their own
    if have.iter().any(|n| n.contains('.')) || flags.iter().any(|n| n.contains('.')) { return None; }
    Some(S::Do(E::Var(text)))
}
struct Lanes<'a> { kind: HashMap<String, char>, set: &'a HashSet<String>, fixed: Vec<String>, flags: Vec<String>, new: Vec<String>, of: &'a dyn Fn(&str) -> Option<char>, out: String, early: bool }
impl Lanes<'_> {
    // a sum for 16 rounds at once, and its kind:  f decimal  i whole  y yes or no
    fn e(&mut self, e: &E) -> Option<(String, char)> {
        Some(match e {
            E::Num(n) => { let k = if n.ends_with("_f64") || n.contains('.') { 'f' } else { 'i' }; (format!("many({}{})", n, if n.contains('_') { "" } else if k == 'f' { "_f64" } else { "_i64" }), k) }
            E::Var(v) => {
                if let Some(k) = self.kind.get(v) { return Some((format!("{}_", v), *k)); }
                if self.set.contains(v) || v == "true" || v == "false" { return None; }
                let k = (self.of)(v)?;
                if !self.fixed.contains(v) { self.fixed.push(v.clone()); }
                (format!("{}_", short(v)), k)
            }
            E::Bin(o, a, b) => {
                let ((a, x), (b, y)) = (self.e(a)?, self.e(b)?);
                if x != y { return None; }
                match (*o, x) {
                    ("+" | "-" | "*", 'f' | 'i') | ("/", 'f') => (format!("two({}, {}, |a, b| a {} b)", a, b, o), x),
                    ("<" | ">" | "<=" | ">=" | "==" | "!=", 'f' | 'i') => (format!("two({}, {}, |a, b| -((a {} b) as i64))", a, b, o), 'y'),
                    ("&&", 'y') => (format!("two({}, {}, |a, b| a & b)", a, b), 'y'),
                    ("||", 'y') => (format!("two({}, {}, |a, b| a | b)", a, b), 'y'),
                    _ => return None,
                }
            }
            // the same number for everyone, so when it's 0 the first round says so
            E::Call(f, x) if f == "div" && x.len() == 3 && self.early => {
                let ((a, k), (b, l)) = (self.e(&x[0])?, self.e(&x[1])?);
                if k != 'f' || l != 'f' || names_in(&x[1]).iter().any(|n| self.kind.contains_key(n)) { return None; }
                (format!("two({}, {{ let b_ = {}; if b_.0[0] == 0.0 {{ no_div({}) }} b_ }}, |a, b| a / b)", a, b, say(&x[2])), 'f')
            }
            E::Un(c, a) => { let (a, k) = self.e(a)?; match (c, k) { ('-', 'f' | 'i') => (format!("one({}, |a| -a)", a), k), ('!', 'y') => (format!("one({}, |a| !a)", a), 'y'), _ => return None } }
            E::As(a, k) => { let (a, x) = self.e(a)?; match (&k[..], x) { ("f64", 'i') => (format!("one({}, |a: i64| a as f64)", a), 'f'), ("f64", 'f') | ("i64", 'i') => (a, x), _ => return None } }
            E::Meth(a, n, b) => {
                let (a, k) = self.e(a)?;
                if k != 'f' { return None; }
                match (&n[..], &b[..]) {
                    ("sqrt" | "abs" | "floor" | "ceil" | "trunc", []) => (format!("one({}, |a: f64| a.{}())", a, n), 'f'),
                    ("min" | "max", [b]) => { let (b, k) = self.e(b)?; if k != 'f' { return None; } (format!("two({}, {}, |a: f64, b: f64| a.{}(b))", a, b, n), 'f') }
                    _ => return None,
                }
            }
            _ => return None,
        })
    }
    fn run(&mut self, b: &[S], on: &str, have: &[String]) -> Option<()> {
        for s in b {
            match s {
                S::Let(false, n, _, e) => { let (x, k) = self.e(e)?; if k == 'y' { return None; } self.kind.insert(n.clone(), k); self.out.push_str(&format!("let {}_ = {};\n", n, x)); }
                S::Set(n, E::Var(t)) if t == "true" => if !self.flags.contains(n) { if on != "on_" { return None; } self.flags.push(n.clone()); self.note(); },
                S::Set(n, e) => {
                    let (x, k) = self.e(e)?;
                    if (self.of)(n)? != k { return None; }
                    if !self.kind.contains_key(n) {
                        // the first time it's set is for everyone who's still busy, so nobody sees what it was before
                        if on != "on_" || have.contains(n) { return None; }
                        self.new.push(n.clone());
                        self.kind.insert(n.clone(), k);
                        self.note();
                    }
                    self.out.push_str(&format!("{n}_ = pick({on}, {x}, {n}_);\n"));
                }
                S::If(c, yes, no) => {
                    let (c, k) = self.e(c)?;
                    if k != 'y' { return None; }
                    let deep = on.len();
                    if let ([S::Break], []) = (&yes[..], &no[..]) {
                        self.out.push_str(&format!("on_ = two(on_, {}, |a, b| a & !b);\nif no_one(on_) {{ break; }}\n", if on == "on_" { c } else { format!("two({}, {}, |a, b| a & b)", on, c) }));
                        if on != "on_" { return None; }
                        continue;
                    }
                    let (y, n) = (format!("y{}_", deep), format!("n{}_", deep));
                    self.out.push_str(&format!("{{ let is_ = {};\nlet {} = two({}, is_, |a, b| a & b);\nlet {} = two({}, is_, |a, b| a & !b);\n", c, y, on, n, on));
                    let (body, stop) = match yes.split_last() { Some((S::Break, b)) => (b, true), _ => (&yes[..], false) };
                    self.run(body, &y, have)?;
                    self.run(no, &n, have)?;
                    if stop { if on != "on_" { return None; } self.out.push_str(&format!("on_ = {};\n}}\nif no_one(on_) {{ break; }}\n", n)); } else { self.out.push_str("}\n"); }
                }
                _ => return None,
            }
        }
        Some(())
    }
    // from here on, this round has done something
    fn note(&mut self) { let w = "ran_ = two(ran_, on_, |a, b| a | b);\n"; if !self.out.contains(w) { self.out.push_str(w); } }
}

// loop v in c:  counts through the list, when nothing in the loop can change how long a list is
fn each_loops(body: &str, kinds: &Kinds) -> String {
    let mut out = body.to_string();
    let mut upto = out.len();
    while let Some(p) = out[..upto].rfind("{ let l") {
        upto = p;
        let Some((new, z)) = each_loop(&out[p..], kinds) else { continue };
        out.replace_range(p..p + z, &new);
    }
    out
}
fn each_loop(t: &str, kinds: &Kinds) -> Option<(String, usize)> {
    let k = t["{ let l".len()..].split(' ').next()?;
    if k.is_empty() || !k.bytes().all(|c| c.is_ascii_digit()) { return None; }
    let (list, rest) = t[format!("{{ let l{} = ", k).len()..].split_once(".clone();")?;
    if !list.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'.') { return None; }
    let rest = rest.trim_start().strip_prefix(&format!("let mut i{} = 0usize;", k))?.trim_start().strip_prefix("loop {")?;
    let inside = rest.trim_start().strip_prefix(&format!("let it{0} = match l{0}.borrow().get(i{0}) {{ Some(x) => x.clone(), None => break }};", k))?;
    let end = closes(inside.as_bytes(), 0);
    let all = t.len() - inside.len() + end + 1;
    let z = all + t[all..].find('}')? + 1;
    if !t[all..z - 1].trim().is_empty() { return None; }
    let (count, work) = inside[..end].split_once(&format!("i{} += 1;", k))?;
    let kind = match list.strip_prefix("it") { Some(d) if d.bytes().all(|c| c.is_ascii_digit()) => "Lst<f64>".to_string(), _ => kinds.of(list)? };
    if kind_in(&kind) == 0 { return None; }
    let text = format!("{{ {} }}", work);
    let (toks, n) = lex(&text)?;
    if n != text.len() { return None; }
    let many = toks.len();
    let mut r = Read { t: toks, i: 0 };
    let tree = r.block().filter(|_| r.i == many)?;
    let mut fine = !set_in(&tree).contains(list);
    all_exprs(&tree, &mut |e| match e {
        E::Call(n, _) => fine &= PURE.contains(&n.as_str()) && !sets(n) || sets(n),
        E::Meth(_, n, _) => fine &= PURE_METHODS.contains(&n.as_str()),
        _ => {}
    });
    if !fine { return None; }
    let count = count.replace(&format!("i{} as i64", k), &format!("i{}", k));
    Some((format!("{{ for i{k} in 0..llen_whole(&{list}) {{ let it{k}: {} = lget_whole(&{list}, i{k}, 0);{}{} }} }}", &kind[4..kind.len() - 1], count, work), z))
}
// a[x][y]: the row is only looked at, without taking hold of it
fn rows(body: &str) -> String {
    let mut out = body.to_string();
    let mut from = 0;
    while let Some(p) = out[from..].find("(&").map(|p| p + from) {
        from = p + 2;
        // what's called with it
        let name_from = out[..p].rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).map_or(0, |x| x + 1);
        let n = out[name_from..p].to_string();
        if !(gets(&n) || sets(&n) || n == "llen" || n == "llen_whole") { continue; }
        let mut a = p + 2;
        let open = out[a..].starts_with('(') as usize;
        a += open;
        let Some(g) = ["lget_whole(", "lget_at(", "lget("].iter().find(|g| out[a..].starts_with(**g)) else { continue };
        let b = out.as_bytes();
        let z = closes(b, a + g.len());
        let whole_end = closes(b, p + 1);
        if whole_end >= b.len() || open == 1 && b.get(z + 1) != Some(&b')') { continue; }
        // nothing else runs while the row is being looked at
        let args = format!("{{ {} }}", &out[p + 1..whole_end]);
        let Some((toks, _)) = lex(&args) else { continue };
        let calm = toks.windows(2).all(|w| w[1] != "(" || !w[0].starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') || PURE.contains(&w[0]) && !sets(w[0]) || PURE_METHODS.contains(&w[0])) && !toks.iter().any(|t| matches!(*t, "{" | "!" | "move") && *t != "{");
        if !calm { continue; }
        let new = format!("lrow{}{}", &g[4..], &out[a + g.len()..z + 1]);
        out.replace_range(p + 1..z + 1 + open, &new);
        from = p + 1; // the row may be in a row itself
    }
    out
}

// ---- the whole program ----
// every loop that can be read, the biggest first. When nothing can be done with one, the loops in it get their turn
fn code(body: &str, kinds: &Kinds) -> String {
    let body = &each_loops(body, kinds);
    rows(&walk(body, &Kinds { fields: kinds.fields, params: kinds.params.clone(), body }))
}
// { let lo_ = 0; let hi_ = ..; let mut one_ = true; ..  for i1 in lo_ + from_..lo_ + to_ { .. }  ..:  a loop that's shared out by beside.rs.
// For a table times a table there's something better
fn shared(t: &str, kinds: &Kinds) -> Option<(String, usize)> {
    let top = t.strip_prefix("{ let lo_ = 0; let hi_ = ")?.split_once("; let mut one_ = true;")?.0;
    let z = closes(t.as_bytes(), 1) + 1;
    let all = t.get(..z)?;
    let p = all.find(" in lo_ + from_..lo_ + to_ {")?;
    let v = &all[all[..p].rfind(' ')? + 1..p];
    let text = format!("{{ for {} in 0..{} {}", v, top, &all[p + " in lo_ + from_..lo_ + to_ ".len()..]);
    // only this loop:  { for .. { .. } }
    let end = closes(text.as_bytes(), text.find(top)? + top.len() + 2);
    let text = format!("{} }} }}", text.get(..end)?);
    let (t, _) = lex(&text)?;
    let many = t.len();
    let mut r = Read { t, i: 0 };
    let b = r.block().filter(|_| r.i == many)?;
    Some((multiply(b.first()?, kinds, Some(format!("{{ {}", walk(&all[2..], kinds))))?, z))
}
fn walk(body: &str, kinds: &Kinds) -> String {
    let b = body.as_bytes();
    let (mut out, mut from, mut i) = (String::with_capacity(body.len()), 0, 0);
    while i < b.len() {
        if b[i] == b'"' { i += 1; while i < b.len() && b[i] != b'"' { i += if b[i] == b'\\' { 2 } else { 1 } } i += 1; continue; }
        let starts = b[i] == b'f' && body[i..].starts_with("for i") || b[i] == b'{' && body[i..].starts_with("{ let a") || b[i] == b'l' && body[i..].starts_with("loop {");
        if !starts || i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_') {
            if b[i] == b'{' && body[i..].starts_with("{ let lo_ = ") {
                if let Some((new, z)) = shared(&body[i..], kinds) { out.push_str(&body[from..i]); out.push_str(&new); i += z; from = i; continue; }
            }
            i += 1;
            continue;
        }
        if let Some((t, z)) = lex(&body[i..]) {
            let n = t.len();
            let mut r = Read { t, i: 0 };
            if let Some(new) = r.s().filter(|_| r.i == n).and_then(|s| multiply(&s, kinds, None).or_else(|| near(&s, kinds))) {
                out.push_str(&body[from..i]);
                out.push_str(&new);
                i += z;
                from = i;
                continue;
            }
        }
        i += 1;
    }
    out.push_str(&body[from..]);
    out
}
pub fn quick(main: &str, fns: &str, fields: &str) -> (String, String) {
    let new_main = code(main, &Kinds { fields, params: vec![], body: main });
    let text = format!("\n{}", fns);
    let (mut out, mut at) = (String::with_capacity(text.len()), 0);
    while let Some(p) = text[at..].find("\nfn ").map(|p| p + at) {
        let Some(b) = text[p..].find("{\n").map(|b| p + b + 2) else { break };
        let end = closes(text.as_bytes(), b);
        if end >= text.len() { break; }
        out.push_str(&text[at..b]);
        let head = text[p..b].split_once('(').map_or("", |x| x.1);
        let params = cut(&head[..closes(head.as_bytes(), 0).min(head.len())]).iter().filter_map(|x| x.trim_start_matches("mut ").split_once(": ")).map(|(a, k)| (a.to_string(), k.to_string())).collect();
        out.push_str(&code(&text[b..end], &Kinds { fields, params, body: &text[b..end] }));
        at = end;
    }
    out.push_str(&text[at..]);
    (new_main, out[1..].to_string())
}
// the Rust code these need, only in programs that use it
pub fn extra(main: &str, fns: &str) -> String {
    let has = |w: &str| main.contains(w) || fns.contains(w);
    format!("{}{}", if has("made_ = (||") { include_str!("prelude_tables.rs") } else { "" }, if has("fn beside_(") { include_str!("prelude_lanes.rs") } else { "" })
}
