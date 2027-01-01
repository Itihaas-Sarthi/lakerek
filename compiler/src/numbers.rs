// Works out which numbers of a program are always whole, and how big they can get. Those become real whole numbers (i64) in the
// Rust code, which the computer counts, compares and looks up with much faster than numbers with decimals. What the program does stays the same:
// a number is only changed when every value it can ever have is whole and small enough to be exact both ways (under 2^53).
//
// 1. the Rust code Lakerek made for a function is read into a tree (only the kinds of code Lakerek makes; anything else is kept as it is)
// 2. the program is followed without running it, with a lowest and a highest value for each number, until nothing changes any more
// 3. the code is written again, with whole numbers where that's safe
use super::*;

const EXACT: f64 = 9007199254740992.0; // 2^53
const LONG: f64 = 4503599627370495.5; // just below 2^52, and not a whole number. A number that only grows by 16 or less at a time takes years to get here
const INF: f64 = f64::INFINITY;
const PARTS: usize = 1 << 40; // what's known about name x: it can be divided by this

// what's known about a value: nothing came here yet, a whole number from here to there, or anything
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum V { Never, Whole(f64, f64), Any }
impl V {
    fn join(self, o: V) -> V {
        match (self, o) {
            (V::Never, x) | (x, V::Never) => x,
            (V::Whole(a, b), V::Whole(c, d)) => V::Whole(a.min(c), b.max(d)),
            _ => V::Any,
        }
    }
    fn fits(self) -> bool { matches!(self, V::Whole(a, b) if a >= -EXACT && b <= EXACT) }
    // what it can be after the check that it isn't too big
    fn held(self, guard: bool) -> V { match self { V::Whole(a, b) if guard => V::Whole(a.clamp(-EXACT, EXACT), b.clamp(-EXACT, EXACT)), v => v } }
    fn within(self, lo: f64, hi: f64) -> bool { matches!(self, V::Whole(a, b) if a >= lo && b <= hi) }
}
// a sum that can pass the biggest number there is can become inf or NaN, and those aren't whole numbers
fn sure(lo: f64, hi: f64) -> V { if lo.is_finite() && hi.is_finite() { V::Whole(lo, hi) } else { V::Any } }

// the kind of a value in the Rust code
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum T { F, Long, Size, Yes, Other }

#[derive(Clone, Debug)]
pub struct Ex { pub id: usize, pub t: T, pub k: K }
#[derive(Clone, Debug)]
pub enum K {
    Num(f64, String),
    Text(String),
    Var(usize),
    Bin(&'static str, Box<Ex>, Box<Ex>),
    Un(&'static str, Box<Ex>),
    Call(String, Vec<Ex>),
    Meth(Box<Ex>, String, Vec<Ex>),
    Field(Box<Ex>, String),
    At(Box<Ex>, Box<Ex>),
    As(Box<Ex>, String),
    Paren(Box<Ex>),
    Tuple(Vec<Ex>),
    List(String, Vec<Ex>, &'static str, &'static str), // vec![a, b]   [a; n]
    Make(String, Vec<(String, Ex)>),
    Block(Vec<St2>, Option<Box<Ex>>),
    If(Box<Ex>, Box<Ex>, Option<Box<Ex>>),
}
#[derive(Clone, Debug)]
pub enum St2 {
    Let(bool, usize, Option<String>, Option<Ex>),
    Set(Ex, String, Ex),
    Do(Ex),
    Loop(Option<Ex>, Box<Ex>), // loop, or while
    For(usize, Ex, Ex, bool, Box<Ex>),
    Each(String, Ex, Box<Ex>),
    Part(usize, String, Vec<usize>, String, Box<Ex>), // let part_ = |from_: i64, to_: i64| -> (f64,) { }
    Break,
    Again,
    Return(Option<Ex>),
    Raw(usize, usize, bool, bool, bool, Vec<usize>), // tokens, kept as they are. Does it have a break, a continue, a return? Its names
}

#[derive(Clone, Copy, PartialEq)]
enum Tk { Id, Num, Str, Chr, Sym }
#[derive(Clone)]
struct Tok2 { k: Tk, a: usize, z: usize }

fn lex2(s: &str) -> Option<Vec<Tok2>> {
    let b = s.as_bytes();
    let mut out: Vec<Tok2> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() { i += 1; continue; }
        let a = i;
        if c == b'/' && b.get(i + 1) == Some(&b'/') { while i < b.len() && b[i] != b'\n' { i += 1 } continue; }
        if c == b'/' && b.get(i + 1) == Some(&b'*') { i = s[i..].find("*/").map(|p| i + p + 2)?; continue; }
        let word = |x: u8| x.is_ascii_alphanumeric() || x == b'_' || x >= 128;
        let k = if c.is_ascii_digit() {
            while i < b.len() && word(b[i]) { i += 1 }
            let part = out.last().map_or(false, |t| &s[t.a..t.z] == ".");
            if !part && b.get(i) == Some(&b'.') && b.get(i + 1).map_or(false, |x| x.is_ascii_digit()) {
                i += 1;
                while i < b.len() && (word(b[i]) || (b[i] == b'-' || b[i] == b'+') && b[i - 1] == b'e') { i += 1 }
            } else if s[a..i].ends_with('e') && matches!(b.get(i), Some(b'-' | b'+')) {
                i += 1;
                while i < b.len() && word(b[i]) { i += 1 }
            }
            Tk::Num
        } else if word(c) {
            while i < b.len() && word(b[i]) { i += 1 }
            if matches!(&s[a..i], "r" | "b" | "br") && matches!(b.get(i), Some(b'"' | b'#')) { return None; }
            Tk::Id
        } else if c == b'"' {
            i += 1;
            while i < b.len() && b[i] != b'"' { i += if b[i] == b'\\' { 2 } else { 1 } }
            i += 1;
            Tk::Str
        } else if c == b'\'' {
            if b.get(i + 1) == Some(&b'\\') { i += 2; i += s[i..].find('\'')? + 1; }
            else { let n = s[i + 1..].chars().next()?; if b.get(i + 1 + n.len_utf8()) != Some(&b'\'') { return None; } i += n.len_utf8() + 2; }
            Tk::Chr
        } else {
            let r = &s[i..];
            let w = ["..=", "<<=", ">>=", "::", "->", "=>", "==", "!=", "<=", ">=", "&&", "||", "+=", "-=", "*=", "/=", "%=", "|=", "&=", "^=", ".."].iter().find(|w| r.starts_with(**w)).map_or(1, |w| w.len());
            i += w;
            Tk::Sym
        };
        out.push(Tok2 { k, a, z: i });
    }
    Some(out)
}

pub struct Name { pub said: String, pub t: T, pub kind: String, pub fixed: bool } // fixed: stays as it is
struct Read<'a> {
    s: &'a str,
    t: Vec<Tok2>,
    i: usize,
    scopes: Vec<HashMap<String, usize>>,
    names: &'a mut Vec<Name>,
    mine: &'a HashMap<String, usize>, // the program's own variables that no function uses
    fields: &'a HashMap<String, String>,
    funs: &'a HashMap<String, (usize, T)>,
    ids: &'a mut usize,
    open: &'a mut HashSet<String>, // functions that are used in code this can't read
    plain: bool, // where  Name {  isn't a new thing
}
type Ok2<X> = Option<X>;

const GIVES_F: &[&str] = &["div", "rem", "rem_by", "rem_whole", "rem_by_whole", "span_at", "llen", "tlen", "code_of", "round_to", "rround", "clamp3", "mix3", "tonum"];
const F_METH: &[&str] = &["floor", "ceil", "round", "trunc", "abs", "sqrt", "sin", "cos", "tan", "min", "max", "powf", "powi", "to_radians", "to_degrees", "fract", "atan2", "ln", "exp", "log10", "log2", "signum"];

impl<'a> Read<'a> {
    fn w(&self, k: usize) -> &'a str { self.t.get(self.i + k).map_or("", |t| &self.s[t.a..t.z]) }
    fn kind(&self) -> Option<Tk> { self.t.get(self.i).map(|t| t.k) }
    fn is(&self, w: &str) -> bool { self.w(0) == w && !matches!(self.kind(), Some(Tk::Str | Tk::Chr)) }
    fn eat(&mut self, w: &str) -> bool { let y = self.is(w); if y { self.i += 1 } y }
    fn need(&mut self, w: &str) -> Ok2<()> { if self.eat(w) { Some(()) } else { None } }
    fn ex(&mut self, t: T, k: K) -> Ex { *self.ids += 1; Ex { id: *self.ids, t, k } }
    fn new_name(&mut self, n: &str, t: T, kind: &str, fixed: bool) -> usize {
        self.names.push(Name { said: n.to_string(), t, kind: kind.to_string(), fixed });
        let id = self.names.len() - 1;
        if n != "g" { self.scopes.last_mut().unwrap().insert(n.to_string(), id); }
        id
    }
    fn find(&self, n: &str) -> Option<usize> { self.scopes.iter().rev().find_map(|s| s.get(n).copied()) }

    // a block, after its {
    fn block(&mut self) -> Ok2<Ex> {
        self.scopes.push(HashMap::new());
        let plain = std::mem::replace(&mut self.plain, false);
        let mut list = Vec::new();
        let mut last = None;
        while !self.is("}") {
            if self.i >= self.t.len() { self.scopes.pop(); return None; }
            if self.eat(";") { continue; }
            let (at, made) = (self.i, self.names.len());
            let scope = self.scopes.last().unwrap().clone();
            let depth = self.scopes.len();
            match self.line() {
                Some((s, end)) => { if end && self.is("}") { if let St2::Do(e) = s { last = Some(Box::new(e)); } else { list.push(s); } } else { list.push(s); } }
                None => {
                    // kept as it is
                    self.i = at;
                    self.scopes.truncate(depth);
                    *self.scopes.last_mut().unwrap() = scope;
                    self.names.truncate(made);
                    self.plain = false;
                    let s = self.raw()?;
                    if std::env::var("LAKEREK_NUMBERS").is_ok() { if let St2::Raw(a, z, ..) = &s { eprintln!("kept: {}", self.s[self.t[*a].a..self.t[*z - 1].z].replace('\n', " ").chars().take(230).collect::<String>()); } }
                    list.push(s);
                }
            }
        }
        self.i += 1;
        self.scopes.pop();
        self.plain = plain;
        let t = last.as_ref().map_or(T::Other, |e: &Box<Ex>| e.t);
        Some(self.ex(t, K::Block(list, last)))
    }
    // a line this can't read
    fn raw(&mut self) -> Ok2<St2> {
        let from = self.i;
        let word = matches!(self.w(0), "if" | "match" | "for" | "while" | "loop" | "unsafe" | "fn" | "impl" | "struct" | "{");
        let is_let = self.is("let");
        let mut deep = 0;
        loop {
            if self.i >= self.t.len() { return None; }
            let sym = self.t[self.i].k == Tk::Sym;
            let w = self.w(0);
            if sym && matches!(w, "(" | "[" | "{") { deep += 1; }
            if sym && matches!(w, ")" | "]" | "}") {
                if deep == 0 { break; }
                deep -= 1;
                if deep == 0 && w == "}" && word && !matches!(self.w(1), "else" | "." | "?" | "as") { self.i += 1; break; }
            }
            self.i += 1;
            if sym && w == ";" && deep == 0 { break; }
        }
        if self.i == from { return None; }
        let (mut out, mut again, mut back, mut used) = (false, false, false, Vec::new());
        // the names a  let  makes
        let mut made = Vec::new();
        let mut in_let = is_let;
        for k in from..self.i {
            let t = self.t[k].clone();
            let w = &self.s[t.a..t.z];
            if w == "=" || w == ":" { in_let = false; }
            if t.k != Tk::Id { continue; }
            if in_let && !matches!(w, "let" | "mut" | "ref" | "Some" | "Ok" | "Err") { made.push(w.to_string()); continue; }
            match w {
                "break" => out = true,
                "continue" => again = true,
                "return" => back = true,
                "g" => if let Some(n) = self.t.get(k + 2).map(|t| &self.s[t.a..t.z]).filter(|_| self.t.get(k + 1).map_or(false, |t| &self.s[t.a..t.z] == ".")) { if let Some(id) = self.mine.get(n) { used.push(*id); } },
                _ if w.starts_with("f_") => { self.open.insert(w.to_string()); }
                _ => if let Some(id) = self.find(w) {
                    // the number of a round is only looked at here, unless it's set
                    let near = |k: usize| self.t.get(k).map_or("", |t| &self.s[t.a..t.z]);
                    let set = near(k + 1).ends_with('=') && !matches!(near(k + 1), "==" | "<=" | ">=" | "!=") || k > 0 && near(k - 1) == "mut";
                    if set || !matches!(self.names[id].t, T::Long | T::Size) { used.push(id); }
                },
            }
        }
        for id in &used { self.names[*id].fixed = true; }
        for n in made { self.new_name(&n, T::Other, "", true); }
        Some(St2::Raw(from, self.i, out, again, back, used))
    }
    fn kind_text(&mut self) -> Ok2<String> {
        let a = self.t.get(self.i)?.a;
        let mut deep = 0;
        loop {
            let w = self.w(0);
            if w.is_empty() { return None; }
            if deep == 0 && matches!(w, "=" | ";" | "{" | ")" | "," | "|" | "}") { break; }
            if matches!(w, "<" | "(" | "[") { deep += 1 } else if matches!(w, ">" | ")" | "]") { deep -= 1 }
            self.i += 1;
        }
        Some(self.s[a..self.t[self.i - 1].z].to_string())
    }
    // one line. And is it a value without a ; after it?
    fn line(&mut self) -> Ok2<(St2, bool)> {
        if self.kind()? == Tk::Id {
            match self.w(0) {
                "let" => {
                    self.i += 1;
                    let change = self.eat("mut");
                    if self.kind()? != Tk::Id { return None; }
                    let n = self.w(0).to_string();
                    self.i += 1;
                    let kind = if self.eat(":") { Some(self.kind_text()?) } else { None };
                    if self.eat(";") {
                        let id = self.new_name(&n, if kind.as_deref() == Some("f64") { T::F } else { T::Other }, kind.as_deref().unwrap_or(""), false);
                        return Some((St2::Let(change, id, kind, None), false));
                    }
                    self.need("=")?;
                    if self.is("|") && n.starts_with("part_") {
                        self.i += 1;
                        self.scopes.push(HashMap::new());
                        let mut inputs = Vec::new();
                        while !self.eat("|") {
                            let p = self.w(0).to_string();
                            self.i += 1;
                            self.need(":")?;
                            self.need("i64")?;
                            inputs.push(self.new_name(&p, T::Long, "i64", false));
                            self.eat(",");
                        }
                        self.need("->")?;
                        let gives = self.kind_text()?;
                        self.need("{")?;
                        let body = self.block()?;
                        self.scopes.pop();
                        self.need(";")?;
                        let id = self.new_name(&n, T::Other, "", true);
                        return Some((St2::Part(id, n, inputs, gives, Box::new(body)), false));
                    }
                    let e = self.value()?;
                    self.need(";")?;
                    let t = match kind.as_deref() { Some("f64") => T::F, Some("i64") => T::Long, Some("usize") => T::Size, Some("bool") => T::Yes, Some(_) => T::Other, None => e.t };
                    let id = self.new_name(&n, t, kind.as_deref().unwrap_or(""), false);
                    return Some((St2::Let(change, id, kind, Some(e)), false));
                }
                "loop" => { self.i += 1; self.need("{")?; let b = self.block()?; return Some((St2::Loop(None, Box::new(b)), false)); }
                "while" => {
                    self.i += 1;
                    if self.is("let") { return None; }
                    let c = self.check()?;
                    self.need("{")?;
                    let b = self.block()?;
                    return Some((St2::Loop(Some(c), Box::new(b)), false));
                }
                "for" => {
                    self.i += 1;
                    let a = self.i;
                    let one = self.kind()? == Tk::Id && self.w(1) == "in";
                    while !self.is("in") { if self.i >= self.t.len() || self.is("{") { return None; } self.i += 1; }
                    let (pa, pz) = (self.t[a].a, self.t[self.i - 1].z);
                    self.i += 1;
                    let lo = self.check()?;
                    if one && (self.is("..") || self.is("..=")) {
                        let all = self.is("..=");
                        self.i += 1;
                        let hi = self.check()?;
                        self.need("{")?;
                        self.scopes.push(HashMap::new());
                        let id = self.new_name(&self.s[pa..pz], T::Long, "i64", false);
                        let b = self.block();
                        self.scopes.pop();
                        // only the loops that go to  upto(),  span()  or to_  count with i64
                        let long = hi.t == T::Long || matches!(&hi.k, K::Paren(e) if e.t == T::Long);
                        if !long { return None; }
                        return Some((St2::For(id, lo, hi, all, Box::new(b?)), false));
                    }
                    self.need("{")?;
                    self.scopes.push(HashMap::new());
                    for k in a.. { let t = self.t[k].clone(); let w = &self.s[t.a..t.z]; if t.a >= pz { break; } if t.k == Tk::Id && w != "mut" { self.new_name(w, T::Other, "", true); } }
                    let b = self.block();
                    self.scopes.pop();
                    return Some((St2::Each(self.s[pa..pz].to_string(), lo, Box::new(b?)), false));
                }
                "break" => { self.i += 1; if !self.eat(";") && !self.is("}") { return None; } return Some((St2::Break, false)); }
                "continue" => { self.i += 1; if !self.eat(";") && !self.is("}") { return None; } return Some((St2::Again, false)); }
                "return" => {
                    self.i += 1;
                    if self.eat(";") || self.is("}") { return Some((St2::Return(None), false)); }
                    let e = self.value()?;
                    if !self.eat(";") && !self.is("}") { return None; }
                    return Some((St2::Return(Some(e)), false));
                }
                "match" | "unsafe" | "fn" | "const" | "static" | "struct" | "impl" | "use" | "move" | "enum" => return None,
                "if" => {
                    let e = self.pick()?;
                    if self.is(".") || self.is("?") { return None; }
                    let semi = self.eat(";");
                    return Some((St2::Do(e), !semi));
                }
                _ => {}
            }
        }
        if self.eat("{") {
            let e = self.block()?;
            if self.is(".") || self.is("?") { return None; }
            let semi = self.eat(";");
            return Some((St2::Do(e), !semi));
        }
        let e = self.value()?;
        for op in ["=", "+=", "-=", "*=", "/=", "%="] {
            if self.is(op) {
                self.i += 1;
                let x = self.value()?;
                if !self.eat(";") && !self.is("}") { return None; }
                return Some((St2::Set(e, op.to_string(), x), false));
            }
        }
        if self.eat(";") { return Some((St2::Do(e), false)); }
        if self.is("}") { Some((St2::Do(e), true)) } else { None }
    }
    fn pick(&mut self) -> Ok2<Ex> {
        self.need("if")?;
        if self.is("let") { return None; }
        let c = self.check()?;
        self.need("{")?;
        let a = self.block()?;
        let mut z = None;
        if self.eat("else") {
            z = Some(Box::new(if self.is("if") { self.pick()? } else { self.need("{")?; self.block()? }));
        }
        let t = if a.t != T::Other { a.t } else { z.as_ref().map_or(T::Other, |e| e.t) };
        Some(self.ex(t, K::If(Box::new(c), Box::new(a), z)))
    }
    fn check(&mut self) -> Ok2<Ex> {
        let was = std::mem::replace(&mut self.plain, true);
        let e = self.value();
        self.plain = was;
        e
    }
    fn value(&mut self) -> Ok2<Ex> { self.level(0) }
    fn level(&mut self, n: usize) -> Ok2<Ex> {
        const LEVELS: [&[&str]; 6] = [&["||"], &["&&"], &["==", "!=", "<", ">", "<=", ">="], &["|", "^", "&", "<<", ">>"], &["+", "-"], &["*", "/", "%"]];
        if n == LEVELS.len() { return self.cast(); }
        let mut l = self.level(n + 1)?;
        while let Some(op) = LEVELS[n].iter().find(|o| self.is(o)) {
            self.i += 1;
            let r = self.level(n + 1)?;
            let t = if n < 3 { T::Yes } else if l.t == T::F || r.t == T::F { T::F } else if l.t != T::Other { l.t } else { r.t };
            l = self.ex(t, K::Bin(op, Box::new(l), Box::new(r)));
        }
        Some(l)
    }
    fn cast(&mut self) -> Ok2<Ex> {
        let mut e = self.unary()?;
        while self.is("as") {
            self.i += 1;
            let a = self.t.get(self.i)?.a;
            while self.is("&") || self.is("*") || self.is("mut") || self.is("const") { self.i += 1; }
            if self.kind()? != Tk::Id { return None; }
            self.i += 1;
            while self.is("::") { self.i += 2; }
            if self.is("<") { return None; }
            let k = self.s[a..self.t[self.i - 1].z].to_string();
            let t = match &k[..] { "f64" => T::F, "i64" => T::Long, "usize" => T::Size, _ => T::Other };
            e = self.ex(t, K::As(Box::new(e), k));
        }
        Some(e)
    }
    fn unary(&mut self) -> Ok2<Ex> {
        if self.kind()? == Tk::Sym {
            for op in ["-", "!", "*"] {
                if self.eat(op) { let e = self.unary()?; let t = if op == "*" { T::Other } else { e.t }; return Some(self.ex(t, K::Un(op, Box::new(e)))); }
            }
            if self.eat("&") || self.is("&&") && { self.i += 1; true } {
                let two = &self.s[self.t[self.i - 1].a..self.t[self.i - 1].z] == "&&";
                let m = self.eat("mut");
                let e = self.unary()?;
                // a number that's lent out stays what it is
                fn root(e: &Ex) -> Option<usize> { match &e.k { K::Var(i) => Some(*i), K::Paren(e) => root(e), _ => None } }
                if let Some(id) = root(&e) { if self.names[id].t == T::F || m { self.names[id].fixed = true; } }
                return Some(self.ex(T::Other, K::Un(if two { "&&" } else if m { "&mut " } else { "&" }, Box::new(e))));
            }
        }
        self.post()
    }
    fn args(&mut self, end: &str) -> Ok2<Vec<Ex>> {
        let was = std::mem::replace(&mut self.plain, false);
        let mut out = Vec::new();
        while !self.is(end) {
            let e = self.value()?;
            out.push(e);
            if !self.eat(",") && !self.is(end) { return None; }
        }
        self.i += 1;
        self.plain = was;
        Some(out)
    }
    fn post(&mut self) -> Ok2<Ex> {
        let mut e = self.first()?;
        loop {
            if self.is(".") {
                self.i += 1;
                let n = self.w(0).to_string();
                if !matches!(self.kind()?, Tk::Id | Tk::Num) { return None; }
                self.i += 1;
                let mut turbo = String::new();
                if self.is("::") {
                    let a = self.t[self.i].a;
                    self.i += 1;
                    let mut deep = 0;
                    loop { if self.is("<") { deep += 1 } else if self.is(">") { deep -= 1 } else if self.w(0).is_empty() || self.is("(") { return None; } self.i += 1; if deep == 0 { break; } }
                    turbo = self.s[a..self.t[self.i - 1].z].to_string();
                }
                if self.eat("(") {
                    let a = self.args(")")?;
                    let t = if F_METH.contains(&&n[..]) && e.t == T::F || n == "clone" && e.t == T::F { T::F } else if n == "len" { T::Size } else { T::Other };
                    e = self.ex(t, K::Meth(Box::new(e), n + &turbo, a));
                } else {
                    let t = if matches!(&e.k, K::Text(g) if g == "g") { match self.fields.get(&n).map(|s| &s[..]) { Some("f64") => T::F, Some("bool") => T::Yes, _ => T::Other } } else { T::Other };
                    e = self.ex(t, K::Field(Box::new(e), n));
                }
            } else if self.is("[") {
                self.i += 1;
                let was = std::mem::replace(&mut self.plain, false);
                let x = self.value()?;
                self.plain = was;
                self.need("]")?;
                e = self.ex(T::Other, K::At(Box::new(e), Box::new(x)));
            } else if self.is("?") { return None; } else { return Some(e); }
        }
    }
    fn first(&mut self) -> Ok2<Ex> {
        let w = self.w(0).to_string();
        match self.kind()? {
            Tk::Num => {
                self.i += 1;
                let n = w.trim_end_matches("_f64").replace('_', "");
                if w.ends_with("_f64") || w.contains('.') { if let Ok(x) = n.parse::<f64>() { return Some(self.ex(T::F, K::Num(x, w))); } }
                let t = if w.ends_with("usize") { T::Size } else if w.ends_with("i64") { T::Long } else { T::Other };
                Some(self.ex(t, K::Text(w)))
            }
            Tk::Str | Tk::Chr => { self.i += 1; Some(self.ex(T::Other, K::Text(w))) }
            Tk::Sym => {
                if self.eat("(") {
                    let mut a = self.args(")")?;
                    let comma = self.s[..self.t[self.i - 1].a].trim_end().ends_with(',');
                    if a.len() == 1 && !comma { let e = a.pop().unwrap(); let t = e.t; return Some(self.ex(t, K::Paren(Box::new(e)))); }
                    return Some(self.ex(T::Other, K::Tuple(a)));
                }
                if self.eat("{") { return self.block(); }
                if self.eat("[") { return self.list(String::new(), "[", "]"); }
                None
            }
            Tk::Id => {
                match &w[..] {
                    "if" => return self.pick(),
                    "match" | "unsafe" | "move" | "return" | "break" | "continue" | "loop" | "let" | "async" | "while" | "for" => return None,
                    "true" | "false" => { self.i += 1; return Some(self.ex(T::Yes, K::Text(w))); }
                    _ => {}
                }
                if w == "g" && self.w(1) == "." {
                    if let Some(id) = self.mine.get(self.w(2)).copied() { self.i += 3; let t = self.names[id].t; return Some(self.ex(t, K::Var(id))); }
                }
                self.i += 1;
                let mut path = w.clone();
                while self.is("::") {
                    self.i += 1;
                    path.push_str("::");
                    if self.is("<") {
                        let a = self.t[self.i].a;
                        let mut deep = 0;
                        loop { if self.is("<") { deep += 1 } else if self.is(">") { deep -= 1 } else if self.w(0).is_empty() { return None; } self.i += 1; if deep == 0 { break; } }
                        path.push_str(&self.s[a..self.t[self.i - 1].z]);
                    } else { path.push_str(self.w(0)); self.i += 1; }
                }
                if self.is("!") && matches!(self.w(1), "[" | "(") && self.w(0) == "!" {
                    self.i += 1;
                    let open = if self.is("[") { "[" } else { "(" };
                    self.i += 1;
                    return self.list(path + "!", open, if open == "[" { "]" } else { ")" });
                }
                if self.eat("(") {
                    let a = self.args(")")?;
                    let t = if GIVES_F.contains(&&path[..]) { T::F } else if matches!(&path[..], "upto" | "span") { T::Long } else if let Some(f) = self.funs.get(&path) { f.1 }
                        else if matches!(&path[..], "lget" | "lget_at") && matches!(a.first(), Some(Ex { k: K::Un("&", v), .. }) if matches!(&v.k, K::Var(i) if self.names[*i].kind == "Lst<f64>") || matches!(&v.k, K::Field(g, n) if matches!(&g.k, K::Text(x) if x == "g") && self.fields.get(n).map_or(false, |t| t == "Lst<f64>"))) { T::F }
                        else { T::Other };
                    return Some(self.ex(t, K::Call(path, a)));
                }
                if self.is("{") && !self.plain && path.starts_with(|c: char| c.is_ascii_uppercase()) {
                    self.i += 1;
                    let mut parts = Vec::new();
                    while !self.is("}") {
                        if self.kind()? != Tk::Id { return None; }
                        let n = self.w(0).to_string();
                        self.i += 1;
                        self.need(":")?;
                        let e = self.value()?;
                        parts.push((n, e));
                        if !self.eat(",") && !self.is("}") { return None; }
                    }
                    self.i += 1;
                    return Some(self.ex(T::Other, K::Make(path, parts)));
                }
                if let Some(id) = self.find(&path) { let t = self.names[id].t; return Some(self.ex(t, K::Var(id))); }
                if path.starts_with("f_") { self.open.insert(path.clone()); }
                Some(self.ex(T::Other, K::Text(path)))
            }
        }
    }
    fn list(&mut self, front: String, open: &'static str, end: &'static str) -> Ok2<Ex> {
        let was = std::mem::replace(&mut self.plain, false);
        let mut out = Vec::new();
        let mut sep = ", ";
        while !self.is(end) {
            let e = self.value()?;
            out.push(e);
            if self.eat(";") { sep = "; "; } else if !self.eat(",") && !self.is(end) { return None; }
        }
        self.i += 1;
        self.plain = was;
        let _ = open;
        Some(self.ex(T::Other, K::List(format!("{}{}", front, open), out, sep, end)))
    }
}

// ---- following the program ----
type Now = HashMap<usize, V>; // what each name can be right here. A name that isn't in it can be anything
#[derive(Default)]
struct Ways { ends: Vec<Now>, again: Vec<Now> }

struct Look<'a> {
    names: &'a [Name],
    funs: &'a HashMap<String, (usize, T)>,
    takes: Vec<Vec<V>>,     // what each function was given
    gives: Vec<V>,          // and what it gave back
    new_takes: Vec<Vec<V>>,
    new_gives: V,
    steps: Vec<f64>,        // numbers to try when something keeps growing
    noting: bool,
    seen: HashMap<usize, V>,  // every value a name ever had
    at: HashMap<usize, V>,    // every value a part of a line ever had
    guard: bool,              // the code gives up when a number gets too big, so here it never does
    work: usize,
}
fn join_now(a: Option<Now>, b: Option<Now>) -> Option<Now> {
    match (a, b) {
        (None, x) | (x, None) => x,
        (Some(a), Some(b)) => Some(a.iter().filter_map(|(k, v)| b.get(k).map(|w| (*k, v.join(*w)))).collect()),
    }
}
fn mul(a: f64, b: f64) -> f64 { if a == 0.0 || b == 0.0 { 0.0 } else { a * b } }

impl<'a> Look<'a> {
    fn val(&mut self, e: &Ex, now: &mut Now, ways: &mut Ways) -> V {
        self.work += 1;
        let v = self.val_of(e, now, ways);
        if self.noting { let was = self.at.get(&e.id).copied().unwrap_or(V::Never); self.at.insert(e.id, was.join(v)); }
        v
    }
    fn val_of(&mut self, e: &Ex, now: &mut Now, ways: &mut Ways) -> V {
        match &e.k {
            K::Num(x, _) => if x.fract() == 0.0 && x.abs() <= EXACT { V::Whole(*x, *x) } else { V::Any },
            K::Text(t) => { let t = t.trim_end_matches("_i64").trim_end_matches("i64").trim_end_matches("usize"); match t.parse::<i64>() { Ok(x) if (x as f64).abs() <= EXACT => V::Whole(x as f64, x as f64), _ => V::Any } }
            K::Var(i) => now.get(i).copied().unwrap_or(V::Any),
            K::Paren(a) => self.val(a, now, ways),
            K::Un(op, a) => { let v = self.val(a, now, ways); match (*op, v) { ("-", V::Whole(a, b)) => V::Whole(-b, -a), ("-", V::Never) => V::Never, _ => V::Any } }
            K::Bin(op, a, b) => {
                let a0 = a;
                if *op == "&&" || *op == "||" {
                    self.val(a, now, ways);
                    // the second one only counts when the first didn't settle it
                    let mut then = match self.only_if(a, *op == "&&", now) { Some(n) => n, None => now.clone() };
                    self.val(b, &mut then, ways);
                    return V::Any;
                }
                let (x, y) = (self.val(a, now, ways), self.val(b, now, ways));
                match (x, y) {
                    (V::Never, _) | (_, V::Never) => if matches!(*op, "+" | "-" | "*") { V::Never } else { V::Any },
                    (V::Whole(a, b), V::Whole(c, d)) => match *op {
                        "+" => sure(a + c, b + d),
                        "-" => sure(a - d, b - c),
                        "*" => { let p = [mul(a, c), mul(a, d), mul(b, c), mul(b, d)]; sure(p.iter().copied().fold(INF, f64::min), p.iter().copied().fold(-INF, f64::max)) }
                        "/" => return self.exact(a0, x, y, now),
                        _ => V::Any,
                    },
                    _ => V::Any,
                }.held(self.guard)
            }
            K::As(a, k) => { let v = self.val(a, now, ways); if matches!(&k[..], "f64" | "i64" | "usize") && matches!(a.t, T::Long | T::Size) { v } else { V::Any } }
            K::Field(a, _) => { self.val(a, now, ways); V::Any }
            K::At(a, b) => { self.val(a, now, ways); self.val(b, now, ways); V::Any }
            K::Tuple(a) | K::List(_, a, ..) => { for x in a { self.val(x, now, ways); } V::Any }
            K::Make(_, a) => { for x in a { self.val(&x.1, now, ways); } V::Any }
            K::Meth(a, n, more) => {
                let x = self.val(a, now, ways);
                let y: Vec<V> = more.iter().map(|m| self.val(m, now, ways)).collect();
                if a.t != T::F { return if n == "len" { V::Whole(0.0, 1e12) } else { V::Any }; }
                match (&n[..], x, y.first().copied()) {
                    ("floor" | "round" | "trunc" | "ceil" | "clone", V::Whole(..), _) => x,
                    ("floor", _, _) => match floor_div(a) {
                        Some((p, q)) => {
                            let (p, q) = (self.peek(p, now), self.peek(q, now));
                            if let (V::Whole(a, b), V::Whole(c, d)) = (p, q) { if a >= 0.0 && c > 0.0 && b < 1e15 && d < 1e15 { return V::Whole((a / d).floor(), (b / c).floor()); } }
                            V::Any
                        }
                        None => V::Any,
                    },
                    ("abs", V::Whole(a, b), _) => V::Whole(if a <= 0.0 && b >= 0.0 { 0.0 } else { a.abs().min(b.abs()) }, a.abs().max(b.abs())),
                    ("min", V::Whole(a, b), Some(V::Whole(c, d))) => V::Whole(a.min(c), b.min(d)),
                    ("max", V::Whole(a, b), Some(V::Whole(c, d))) => V::Whole(a.max(c), b.max(d)),
                    (_, V::Never, _) => V::Never,
                    _ => V::Any,
                }
            }
            K::Call(n, a) => {
                let v: Vec<V> = a.iter().map(|x| self.val(x, now, ways)).collect();
                match &n[..] {
                    "div" => self.exact(&a[0], v[0], v[1], now),
                    "rem" | "rem_by" | "rem_whole" | "rem_by_whole" => match (v[0], v[1]) {
                        (V::Whole(a, b), V::Whole(c, d)) => { let m = (c.abs().max(d.abs()) - 1.0).max(0.0); V::Whole(if a >= 0.0 { 0.0 } else { (-m).max(a) }, if b <= 0.0 { 0.0 } else { m.min(b) }) }
                        (V::Never, _) | (_, V::Never) => V::Never,
                        _ => V::Any,
                    },
                    "span_at" => match (v[0], v[1], v[2]) {
                        (V::Whole(a, b), V::Whole(c, d), V::Whole(p, q)) if p >= 0.0 => if says_true(&a_of(e, 3)) { sure(a - mul(d, q), b - mul(c, p)) } else { sure(a + mul(c, p), b + mul(d, q)) },
                        _ => V::Any,
                    },
                    "llen" | "tlen" => V::Whole(0.0, 1e12),
                    "code_of" => V::Whole(0.0, 1114111.0),
                    "upto" => match v[0] { V::Whole(_, b) => V::Whole(f64::MIN.max(-LONG), b.clamp(-LONG, LONG)), V::Never => V::Never, V::Any => V::Whole(-LONG, LONG) },
                    "span" => match (v[0], v[1], v[2], matches!(&a[3].k, K::Text(t) if t == "false")) {
                        (V::Whole(a, _), V::Whole(_, z), V::Whole(s, _), true) if s >= 1.0 => V::Whole(0.0, ((z - a) / s + 1.0).floor().clamp(0.0, LONG)),
                        (V::Whole(_, a), V::Whole(z, _), V::Whole(s, _), false) if s >= 1.0 => V::Whole(0.0, ((a - z) / s + 1.0).floor().clamp(0.0, LONG)),
                        _ => V::Whole(0.0, LONG),
                    },
                    _ => match self.funs.get(n) {
                        Some((f, _)) => {
                            for (k, x) in v.iter().skip(1).enumerate() { if let Some(t) = self.new_takes[*f].get_mut(k) { *t = t.join(*x); } }
                            self.gives[*f]
                        }
                        None => V::Any,
                    },
                }
            }
            K::Block(list, last) => {
                let mut here = Some(now.clone());
                for s in list { here = self.line(s, here, ways); }
                let mut v = V::Never;
                if let Some(h) = &mut here { v = V::Any; if let Some(l) = last { v = self.val(l, h, ways); } }
                // code after something that never comes back doesn't matter: what was known stays a safe answer only for what didn't change
                match here { Some(h) => *now = h, None => { now.clear(); now.insert(usize::MAX, V::Any); } }
                v
            }
            K::If(c, a, z) => {
                self.val(c, now, ways);
                let (mut yes, mut no) = (self.only_if(c, true, now), self.only_if(c, false, now));
                let mut v = V::Never;
                if let Some(n) = &mut yes { v = v.join(self.val(a, n, ways)); if n.contains_key(&usize::MAX) { yes = None; } }
                if let (Some(n), Some(z)) = (&mut no, z) { v = v.join(self.val(z, n, ways)); if n.contains_key(&usize::MAX) { no = None; } }
                match join_now(yes, no) { Some(n) => *now = n, None => { now.clear(); now.insert(usize::MAX, V::Any); } }
                if z.is_none() { V::Any } else { v }
            }
        }
    }
    // x / 2  is whole where  x % 2 = 0  was just checked
    fn exact(&self, x: &Ex, a: V, b: V, now: &Now) -> V {
        if let (K::Var(i), V::Whole(lo, hi), V::Whole(k, l)) = (&bare(x).k, a, b) {
            if k == l && k > 0.0 { if let Some(V::Whole(p, q)) = now.get(&(PARTS + i)) { if p == q && p % k == 0.0 { return V::Whole((lo / k).floor(), (hi / k).ceil()); } } }
        }
        V::Any
    }
    // a value, without noting anything or calling anything
    fn peek(&mut self, e: &Ex, now: &Now) -> V {
        let was = std::mem::replace(&mut self.noting, false);
        let takes = self.new_takes.clone();
        let v = self.val(e, &mut now.clone(), &mut Ways::default());
        self.new_takes = takes;
        self.noting = was;
        v
    }
    // what's known when a check is true, or when it isn't. None: that can't happen
    fn only_if(&mut self, c: &Ex, yes: bool, now: &Now) -> Option<Now> {
        match &c.k {
            K::Paren(a) => self.only_if(a, yes, now),
            K::Un("!", a) => self.only_if(a, !yes, now),
            K::Bin("&&", a, b) | K::Bin("||", a, b) => {
                let and = matches!(&c.k, K::Bin("&&", ..));
                if and == yes { let n = self.only_if(a, yes, now)?; self.only_if(b, yes, &n) }
                else { let first = self.only_if(a, yes, now); let other = self.only_if(a, !yes, now).and_then(|n| self.only_if(b, yes, &n)); join_now(first, other) }
            }
            K::Bin(op, a, b) => {
                let op = match (*op, yes) { ("<", true) | (">=", false) => "<", ("<=", true) | (">", false) => "<=", (">", true) | ("<=", false) => ">", (">=", true) | ("<", false) => ">=", ("==", true) | ("!=", false) => "==", ("!=", true) | ("==", false) => "!=", _ => return Some(now.clone()) };
                let mut n = now.clone();
                let (x, y) = (self.peek(a, now), self.peek(b, now));
                if let (V::Whole(a1, a2), V::Whole(b1, b2)) = (x, y) {
                    let (p, q) = match op {
                        "<" => ((a1, a2.min(b2 - 1.0)), (b1.max(a1 + 1.0), b2)),
                        "<=" => ((a1, a2.min(b2)), (b1.max(a1), b2)),
                        ">" => ((a1.max(b1 + 1.0), a2), (b1, b2.min(a2 - 1.0))),
                        ">=" => ((a1.max(b1), a2), (b1, b2.min(a2))),
                        "==" => ((a1.max(b1), a2.min(b2)), (a1.max(b1), a2.min(b2))),
                        _ => ((if b1 == b2 && a1 == b1 { a1 + 1.0 } else { a1 }, if b1 == b2 && a2 == b1 { a2 - 1.0 } else { a2 }), (b1, b2)),
                    };
                    if p.0 > p.1 || q.0 > q.1 { return None; }
                    self.learn(a, p, &mut n);
                    self.learn(b, q, &mut n);
                    if let (K::Call(w, r), true, true) = (&bare(a).k, op == "==", (b1, b2) == (0.0, 0.0)) {
                        if matches!(&w[..], "rem" | "rem_by" | "rem_whole" | "rem_by_whole") { if let (K::Var(i), V::Whole(k, l)) = (&bare(&r[0]).k, self.peek(&r[1], now)) { if k == l && k > 0.0 { n.insert(PARTS + i, V::Whole(k, k)); } } }
                    }
                }
                Some(n)
            }
            _ => Some(now.clone()),
        }
    }
    fn learn(&mut self, e: &Ex, r: (f64, f64), now: &mut Now) {
        match &e.k {
            K::Paren(a) => self.learn(a, r, now),
            K::As(a, _) if a.t == T::Long => self.learn(a, r, now),
            K::Var(i) => if let Some(V::Whole(a, b)) = now.get(i).copied() { now.insert(*i, V::Whole(a.max(r.0), b.min(r.1))); },
            // i * i <= n
            K::Bin("*", a, b) => {
                fn var(e: &Ex) -> Option<usize> { match &e.k { K::Var(i) => Some(*i), K::Paren(e) => var(e), _ => None } }
                if let (Some(x), Some(y)) = (var(a), var(b)) { if x == y && r.1 >= 0.0 { let m = (r.1.sqrt() + 1e-9).floor() + if r.1 > 1e15 { 1.0 } else { 0.0 }; if let Some(V::Whole(a, b)) = now.get(&x).copied() { now.insert(x, V::Whole(a.max(-m), b.min(m))); } } }
            }
            // n - 1 < 5
            K::Bin(op @ ("+" | "-"), a, b) => {
                let (x, y) = (self.peek(a, now), self.peek(b, now));
                if let V::Whole(c, d) = y { if c == d && c.abs() < 1e9 { let k = if *op == "+" { -c } else { c }; self.learn(a, (r.0 + k, r.1 + k), now); } }
                if let V::Whole(c, d) = x { if c == d && c.abs() < 1e9 && *op == "+" { self.learn(b, (r.0 - c, r.1 - c), now); } }
            }
            _ => {}
        }
    }
    fn give(&mut self, id: usize, v: V, now: &mut Now) {
        if self.noting { let was = self.seen.get(&id).copied().unwrap_or(V::Never); self.seen.insert(id, was.join(v)); }
        now.remove(&(PARTS + id));
        if v == V::Any || self.names[id].fixed { now.remove(&id); } else { now.insert(id, v); }
    }
    fn line(&mut self, s: &St2, now: Option<Now>, ways: &mut Ways) -> Option<Now> {
        let mut now = now?;
        self.work += 1;
        match s {
            St2::Let(_, id, _, e) => {
                let v = match e { Some(e) => self.val(e, &mut now, ways), None => V::Never };
                if now.contains_key(&usize::MAX) { return None; }
                self.give(*id, v, &mut now);
            }
            St2::Set(to, op, e) => {
                let v = self.val(e, &mut now, ways);
                if now.contains_key(&usize::MAX) { return None; }
                if let K::Var(id) = &to.k {
                    let id = *id;
                    let was = now.get(&id).copied().unwrap_or(V::Any);
                    let v = match (&op[..], was, v) { ("=", _, v) => v, ("+=", V::Whole(a, b), V::Whole(c, d)) => sure(a + c, b + d), ("-=", V::Whole(a, b), V::Whole(c, d)) => sure(a - d, b - c), _ => V::Any };
                    // n = n + 1  never gets too big, because that would take years. Unless it was very big to begin with
                    let small = |v: V| v.within(-16.0, 16.0);
                    let slow_end = |x: f64| x.abs() <= 2251799813685248.0 || x.abs() == LONG;
                    let slow = match (&op[..], &bare(e).k) {
                        ("=", K::Bin("+" | "-", a, b)) if matches!(&bare(a).k, K::Var(x) if *x == id) => small(self.peek(b, &now)),
                        ("=", K::Bin("+", a, b)) if matches!(&bare(b).k, K::Var(x) if *x == id) => small(self.peek(a, &now)),
                        ("+=" | "-=", _) => small(self.peek(e, &now)),
                        _ => false,
                    };
                    let v = match v { V::Whole(a, b) if slow && matches!(was, V::Whole(p, q) if slow_end(p) && slow_end(q)) => V::Whole(a.max(-LONG), b.min(LONG)), v => v };
                    self.give(id, v, &mut now);
                } else { self.val(to, &mut now, ways); }
            }
            St2::Do(e) => { self.val(e, &mut now, ways); if now.contains_key(&usize::MAX) { return None; } }
            St2::Break => { ways.ends.push(now); return None; }
            St2::Again => { ways.again.push(now); return None; }
            St2::Return(e) => { let v = match e { Some(e) => self.val(e, &mut now, ways), None => V::Any }; self.new_gives = self.new_gives.join(v); return None; }
            St2::Raw(_, _, out, again, back, used) => {
                if *back { self.new_gives = V::Any; }
                for id in used { now.remove(id); now.remove(&(PARTS + id)); }
                if *out { ways.ends.push(now.clone()); }
                if *again { ways.again.push(now.clone()); }
            }
            St2::Part(id, _, inputs, _, body) => {
                // the rounds go up to  n_,  which is the line before
                let most = match (0..*id).rev().find(|i| self.names[*i].said == "n_").and_then(|i| now.get(&i).copied()) { Some(V::Whole(_, z)) => z.clamp(0.0, LONG), _ => LONG };
                let mut here = now.clone();
                for id in inputs { self.give(*id, V::Whole(0.0, most), &mut here); }
                let was = self.new_gives;
                self.val(body, &mut here, &mut Ways::default());
                self.new_gives = was;
            }
            St2::Loop(c, body) => return self.round(now, &mut |me, now, w| {
                let mut h = now;
                if let Some(c) = c {
                    me.val(c, &mut h, w);
                    if let Some(no) = me.only_if(c, false, &h) { w.ends.push(no); }
                    h = me.only_if(c, true, &h)?;
                }
                me.val(body, &mut h, w);
                if h.contains_key(&usize::MAX) { None } else { Some(h) }
            }),
            St2::For(id, lo, hi, all, body) => {
                let (a, b) = (self.val(lo, &mut now, ways), self.val(hi, &mut now, ways));
                let (lo, hi) = match (a, b) { (V::Whole(a, _), V::Whole(_, b)) => (a, if *all { b } else { b - 1.0 }), (V::Whole(a, _), _) => (a, LONG), _ => (-LONG, LONG) };
                let never = hi < lo;
                let skip = now.clone();
                if never { return Some(skip); }
                let out = self.round(now, &mut |me, now, w| {
                    w.ends.push(now.clone());
                    let mut h = now;
                    me.give(*id, V::Whole(lo, hi), &mut h);
                    me.val(body, &mut h, w);
                    if h.contains_key(&usize::MAX) { None } else { Some(h) }
                });
                return out;
            }
            St2::Each(_, over, body) => {
                self.val(over, &mut now, ways);
                return self.round(now, &mut |me, now, w| {
                    w.ends.push(now.clone());
                    let mut h = now;
                    me.val(body, &mut h, w);
                    if h.contains_key(&usize::MAX) { None } else { Some(h) }
                });
            }
        }
        Some(now)
    }
    // a loop: goes round until nothing new turns up. One round gives what's known at its end
    fn round(&mut self, start: Now, go: &mut dyn FnMut(&mut Self, Now, &mut Ways) -> Option<Now>) -> Option<Now> {
        let noting = std::mem::replace(&mut self.noting, false);
        let mut at = start.clone();
        let once = |me: &mut Self, go: &mut dyn FnMut(&mut Self, Now, &mut Ways) -> Option<Now>, at: &Now| -> (Option<Now>, Option<Now>) {
            let mut w = Ways::default();
            let mut end = go(me, at.clone(), &mut w);
            for a in w.again { end = join_now(end, Some(a)); }
            (end, w.ends.into_iter().fold(None, |a, b| join_now(a, Some(b))))
        };
        for k in 0..60 {
            let (end, _) = once(self, go, &at);
            let mut next = join_now(Some(at.clone()), end).unwrap();
            if next == at { break; }
            if k >= 2 {
                for (id, v) in next.iter_mut() {
                    if let (V::Whole(a, b), Some(V::Whole(c, d))) = (*v, at.get(id).copied()) {
                        let lo = if a < c { self.steps.iter().rev().find(|s| **s <= a).copied().unwrap_or(-INF) } else { a };
                        let hi = if b > d { self.steps.iter().find(|s| **s >= b).copied().unwrap_or(INF) } else { b };
                        *v = V::Whole(lo, hi);
                    }
                }
            }
            if k == 59 { next.clear(); }
            at = next;
        }
        // and back: what it really gets to
        for _ in 0..3 {
            let (end, _) = once(self, go, &at);
            at = join_now(Some(start.clone()), end).unwrap();
        }
        self.noting = noting;
        once(self, go, &at).1
    }
}
fn a_of(e: &Ex, k: usize) -> Option<Ex> { match &e.k { K::Call(_, a) => a.get(k).cloned(), _ => None } }
fn says_true(e: &Option<Ex>) -> bool { matches!(e, Some(Ex { k: K::Text(t), .. }) if t == "true") }
fn bare(e: &Ex) -> &Ex { match &e.k { K::Paren(a) => bare(a), _ => e } }
// (div(a, b, 4)).floor()
fn floor_div(e: &Ex) -> Option<(&Ex, &Ex)> {
    match &bare(e).k {
        K::Call(n, a) if n == "div" => Some((&a[0], &a[1])),
        K::Bin("/", a, b) => Some((a, b)),
        _ => None,
    }
}

// ---- writing it again ----
struct Write2<'a> { s: &'a str, t: &'a [Tok2], names: &'a [Name], whole: &'a HashSet<usize>, at: &'a HashMap<usize, V>, funs: &'a HashMap<String, (usize, T)>, in_whole: &'a [Vec<bool>], out_whole: &'a [bool], mine: &'a HashMap<String, usize>, me: usize, lent: &'a [Vec<bool>], lends: &'a HashMap<usize, usize>, quiet: &'a HashSet<String>, uses: &'a HashMap<usize, usize>, inside: std::cell::Cell<bool>, guard: bool }
impl<'a> Write2<'a> {
    fn v(&self, e: &Ex) -> V { self.at.get(&e.id).copied().unwrap_or(V::Any) }
    fn name(&self, id: usize) -> &str { &self.names[id].said }
    // can it be worked out with whole numbers only?
    fn can(&self, e: &Ex) -> bool {
        match &e.k {
            K::Num(x, _) => x.fract() == 0.0 && x.abs() <= EXACT,
            K::Var(i) => self.whole.contains(i) || matches!(self.names[*i].t, T::Long | T::Size),
            K::Paren(a) => self.can(a),
            K::Un("-", a) => a.t == T::F && self.can(a),
            K::As(a, k) => k == "f64" && matches!(a.t, T::Long | T::Size) && self.v(e).fits() && matches!(bare(a).k, K::Var(_)),
            K::Bin("+" | "-" | "*" | "/", a, b) => e.t == T::F && self.can(a) && self.can(b) && self.v(e).fits(),
            K::Call(n, a) if n == "div" => self.can(&a[0]) && self.can(&a[1]) && self.v(e).fits(),
            K::Call(n, a) => match &n[..] {
                "rem" | "rem_by" | "rem_whole" | "rem_by_whole" => self.can(&a[0]) && self.can(&a[1]) && self.v(&a[0]).fits() && (self.v(&a[1]).within(1.0, EXACT) || self.v(&a[1]).within(-EXACT, -1.0)),
                "span_at" => self.can(&a[0]) && self.can(&a[1]) && self.can(&a[2]) && self.v(e).fits(),
                "llen" | "tlen" | "code_of" => true,
                _ => self.funs.get(n).map_or(false, |f| self.out_whole[f.0]),
            },
            K::Meth(a, n, more) => a.t == T::F && match &n[..] {
                "floor" => self.can(a) || floor_div(a).map_or(false, |(p, q)| self.can(p) && self.can(q) && self.v(p).within(0.0, 1e15) && self.v(q).within(1.0, 1e15)),
                "abs" | "round" | "trunc" | "ceil" => self.can(a),
                "min" | "max" => self.can(a) && more.len() == 1 && self.can(&more[0]),
                _ => false,
            },
            K::Block(_, Some(l)) => self.can(l),
            K::If(_, a, Some(z)) => e.t == T::F && self.can(a) && self.can(z),
            _ => false,
        }
    }
    // whole division and what's left over: quickest when neither is below 0
    fn split(&self, a: &Ex, op: &str, b: &Ex) -> String {
        let kind = if self.small(a) && self.small(b) { "u32" } else if self.v(a).within(0.0, EXACT) && self.v(b).within(0.0, EXACT) { "u64" } else { return format!("({} {} {})", self.i(a), op, self.i(b)); };
        format!("(({} as {} {} {} as {}) as i64)", self.i(a), kind, op, self.i(b), kind)
    }
    fn small(&self, e: &Ex) -> bool { self.v(e).within(0.0, 4294967295.0) }
    // as a whole number
    fn i(&self, e: &Ex) -> String {
        if !self.can(e) { return format!("to_whole({})", self.f(e)); }
        match &e.k {
            K::Num(x, _) => if *x < 0.0 { format!("({}_i64)", *x as i64) } else { format!("{}_i64", *x as i64) },
            // always the same number
            K::Var(_) if matches!(self.v(e), V::Whole(a, b) if a == b) => { let V::Whole(a, _) = self.v(e) else { unreachable!() }; if a < 0.0 { format!("({}_i64)", a as i64) } else { format!("{}_i64", a as i64) } }
            K::Var(i) => if self.names[*i].t == T::Size { format!("({} as i64)", self.name(*i)) } else { self.name(*i).to_string() },
            K::Paren(a) => self.i(a),
            K::Un(_, a) => format!("(-{})", self.i(a)),
            K::As(a, _) => self.i(a),
            K::Bin(op, a, b) => {
                if *op == "/" { return self.split(a, op, b); }
                let plain = format!("({} {} {})", self.i(a), op, self.i(b));
                if !self.guard { return plain; }
                // can it get too big? Then this way of working it out gives up
                let (V::Whole(p, q), V::Whole(r, s)) = (self.v(a), self.v(b)) else { return format!("{{ let v_ = {}.checked_{}({})?; if v_.unsigned_abs() > 1 << 53 {{ return None; }} v_ }}", self.i(a), match *op { "+" => "add", "-" => "sub", _ => "mul" }, self.i(b)) };
                let (lo, hi) = match *op { "+" => (p + r, q + s), "-" => (p - s, q - r), _ => { let m = [mul(p, r), mul(p, s), mul(q, r), mul(q, s)]; (m.iter().copied().fold(INF, f64::min), m.iter().copied().fold(-INF, f64::max)) } };
                if lo >= -EXACT && hi <= EXACT { plain }
                else if lo > -4e18 && hi < 4e18 { format!("{{ let v_: i64 = {}; if v_.unsigned_abs() > 1 << 53 {{ return None; }} v_ }}", plain) }
                else { format!("{{ let v_: i64 = i64::checked_mul({}, {})?; if v_.unsigned_abs() > 1 << 53 {{ return None; }} v_ }}", self.i(a), self.i(b)) }
            }
            K::Call(n, a) => match &n[..] {
                "div" => self.split(&a[0], "/", &a[1]),
                "span_at" => {
                    let down = says_true(&a.get(3).cloned());
                    let step = if self.v(&a[2]) == V::Whole(1.0, 1.0) { self.i(&a[1]) } else { format!("{} * {}", self.i(&a[1]), self.i(&a[2])) };
                    if !down && self.v(&a[0]) == V::Whole(0.0, 0.0) { format!("({})", step) } else { format!("({} {} {})", self.i(&a[0]), if down { "-" } else { "+" }, step) }
                }
                "llen" => format!("llen_whole({})", self.any(&a[0])),
                "tlen" => format!("tlen_whole({})", self.any(&a[0])),
                "code_of" => format!("code_whole({}, {})", self.any(&a[0]), self.any(&a[1])),
                n if n.starts_with("rem") => self.split(&a[0], "%", &a[1]),
                _ => self.call(n, a),
            },
            K::Meth(a, n, more) => match &n[..] {
                "floor" if !self.can(a) => { let (p, q) = floor_div(a).unwrap(); self.split(p, "/", q) }
                "floor" | "round" | "trunc" | "ceil" => self.i(a),
                "abs" => format!("{}.abs()", self.i(a)),
                _ => format!("{}.{}({})", self.i(a), n, self.i(&more[0])),
            },
            K::Block(list, Some(l)) => format!("{{ {}{} }}", self.lines(list), self.i(l)),
            K::If(c, a, Some(z)) => format!("(if {} {{ {} }} else {{ {} }})", self.any(c), self.i(a), self.i(z)),
            _ => unreachable!(),
        }
    }
    // worked out without looking if it got too big on the way, for looking once when it's done. How far from too big it has to stay
    // then, and if looking is needed at all
    fn late(&self, e: &Ex) -> Option<(String, f64, bool)> {
        let e = bare(e);
        let fine = || if self.can(e) { Some((self.i(e), 0.0, false)) } else { None };
        let K::Bin(op @ ("+" | "-" | "*"), a, b) = &e.k else { return fine() };
        let (V::Whole(p, q), V::Whole(r, s)) = (self.v(a), self.v(b)) else { return None };
        let most = match *op { "*" => [mul(p, r), mul(p, s), mul(q, r), mul(q, s)].iter().fold(0.0, |m: f64, x| m.max(x.abs())), _ => p.abs().max(q.abs()) + r.abs().max(s.abs()) };
        if most < EXACT { return fine(); } // (EXACT + 1 is EXACT again with decimals)
        match *op {
            "+" | "-" if r == s && r.abs() < 1e12 && self.can(b) => { let (x, far, _) = self.late(a)?; Some((format!("({} {} {})", x, op, self.i(b)), far + r.abs(), true)) }
            "*" if self.can(a) && self.can(b) && most < 4e18 => Some((format!("({} * {})", self.i(a), self.i(b)), 0.0, true)),
            _ => None,
        }
    }
    // if c { n = a } else { n = b }   picks one of two numbers, and then looks once if it's too big. The processor doesn't have to guess c then
    fn either(&self, e: &Ex) -> Option<String> {
        let K::If(c, a, Some(z)) = &e.k else { return None };
        let one = |e: &Ex| match &e.k { K::Block(l, None) => match &l[..] { [St2::Set(to, op, x)] if op == "=" => match to.k { K::Var(i) if self.whole.contains(&i) => Some((i, self.late(x)?)), _ => None }, _ => None }, _ => None };
        let ((i, x), (j, y)) = (one(a)?, one(z)?);
        if i != j || !(x.2 || y.2) { return None; }
        Some(format!("{0} = if {1} {{ {2} }} else {{ {3} }};\nif {0}.unsigned_abs() > (1 << 53) - {4} {{ return None; }}", self.name(i), self.any(c), x.0, y.0, x.1.max(y.1)))
    }
    // as a number with decimals
    fn f(&self, e: &Ex) -> String {
        if let K::Num(_, t) = &e.k { return t.clone(); }
        if e.t == T::F && self.can(e) { return format!("({} as f64)", self.i(e)); }
        self.shape(e)
    }
    // as what it was
    fn any(&self, e: &Ex) -> String { if e.t == T::F { self.f(e) } else { self.shape(e) } }
    fn call(&self, n: &str, a: &[Ex]) -> String {
        let f = self.funs.get(n).map(|f| f.0);
        let list: Vec<String> = a.iter().enumerate().map(|(k, x)| if k > 0 && f.map_or(false, |f| self.in_whole[f].get(k - 1).copied().unwrap_or(false)) { self.i(x) } else if k > 0 && f.map_or(false, |f| self.lent[f].get(k - 1).copied().unwrap_or(false)) {
            match x.k { K::Var(i) if self.lends.contains_key(&i) => self.name(i).to_string(), _ => format!("&{}", self.any(x)) }
        } else { self.any(x) }).collect();
        format!("{}({})", n, list.join(", "))
    }
    fn shape(&self, e: &Ex) -> String {
        match &e.k {
            K::Num(_, t) | K::Text(t) => t.clone(),
            K::Var(i) => if self.whole.contains(i) { format!("({} as f64)", self.name(*i)) } else { self.name(*i).to_string() },
            K::Paren(a) => format!("({})", self.any(a)),
            K::Un(op, a) => format!("{}{}", op, self.any(a)),
            K::Bin(op, a, b) => {
                if matches!(*op, "==" | "!=" | "<" | ">" | "<=" | ">=") && a.t == T::F && b.t == T::F && self.can(a) && self.can(b) { return format!("({} {} {})", self.i(a), op, self.i(b)); }
                format!("({} {} {})", self.any(a), op, self.any(b))
            }
            K::Call(n, a) => match &n[..] {
                "upto" if self.can(&a[0]) => format!("({})", self.i(&a[0])),
                "span" if self.can(&a[0]) && self.can(&a[1]) && self.v(&a[2]) == V::Whole(1.0, 1.0) => {
                    let (p, q) = if says_true(&a.get(3).cloned()) { (&a[0], &a[1]) } else { (&a[1], &a[0]) };
                    format!("({} - {} + 1).max(0)", self.i(p), self.i(q))
                }
                "lget" | "lget_at" | "lset" | "lset_at" | "lget_into" | "lget_at_into" if a.len() > 1 && a[1].t == T::F && self.can(&a[1]) => {
                    let w = if n.starts_with("lset") { "lset_whole" } else if n.ends_with("into") { "lget_whole_into" } else { "lget_whole" };
                    let list: Vec<String> = a.iter().enumerate().map(|(k, x)| if k == 1 { self.i(x) } else { self.any(x) }).collect();
                    format!("{}({})", w, list.join(", "))
                }
                "letter_of" if a.len() == 2 && self.can(&a[0]) => format!("letter_of_whole({}, {})", self.i(&a[0]), self.any(&a[1])),
                "numtxt" if a.len() == 1 && self.can(&a[0]) => format!("whole_text({})", self.i(&a[0])),
                _ => { let c = self.call(n, a); if self.funs.get(n).map_or(false, |f| self.out_whole[f.0]) { format!("({} as f64)", c) } else { c } }
            },
            K::Meth(a, n, more) => format!("{}.{}({})", self.any(a), n, more.iter().map(|x| self.any(x)).collect::<Vec<_>>().join(", ")),
            K::Field(a, n) => format!("{}.{}", self.any(a), n),
            K::At(a, b) => format!("{}[{}]", self.any(a), self.any(b)),
            K::As(a, k) => format!("({} as {})", self.any(a), k),
            K::Tuple(a) => format!("({}{})", a.iter().map(|x| self.any(x)).collect::<Vec<_>>().join(", "), if a.len() == 1 { "," } else { "" }),
            K::List(front, a, sep, end) => format!("{}{}{}", front, a.iter().map(|x| self.any(x)).collect::<Vec<_>>().join(sep), end),
            K::Make(n, a) => format!("{} {{ {} }}", n, a.iter().map(|(n, x)| format!("{}: {}", n, self.any(x))).collect::<Vec<_>>().join(", ")),
            K::Block(list, last) => format!("{{ {}{} }}", self.lines(list), last.as_ref().map_or(String::new(), |l| self.any(l))),
            K::If(c, a, z) => {
                let c = self.any(c);
                let front = format!("if {} {}", c, self.braces(a));
                match z { Some(z) => format!("{} else {}", front, if matches!(z.k, K::If(..)) { self.any(z) } else { self.braces(z) }), None => front }
            }
        }
    }
    fn braces(&self, e: &Ex) -> String { let t = self.any(e); if matches!(&e.k, K::Block(..)) && t.starts_with('{') { t } else { format!("{{ {} }}", t) } }
    fn lines(&self, l: &[St2]) -> String { l.iter().map(|s| self.line(s) + "\n").collect() }
    fn line(&self, s: &St2) -> String {
        match s {
            St2::Let(_, id, _, _) if self.lends.contains_key(id) => format!("let {} = &{};", self.name(*id), self.name(self.lends[id])),
            St2::Let(m, id, k, e) => {
                let whole = self.whole.contains(id);
                let front = format!("let {}{}{}", if *m { "mut " } else { "" }, self.name(*id), if whole { ": i64".to_string() } else { k.as_ref().map_or(String::new(), |k| format!(": {}", k)) });
                match e { Some(e) => format!("{} = {};", front, if whole { self.i(e) } else { self.any(e) }), None => front + ";" }
            }
            St2::Set(to, op, e) => match &to.k {
                K::Var(id) if self.whole.contains(id) => format!("{} {} {};", self.name(*id), op, self.i(e)),
                K::Var(id) => format!("{} {} {};", self.name(*id), op, self.any(e)),
                _ => format!("{} {} {};", self.shape(to), op, self.any(e)),
            },
            St2::Do(e) => match &e.k { K::If(..) if self.guard => self.either(e).unwrap_or_else(|| self.stmt_shape(e)), K::If(..) | K::Block(..) => self.stmt_shape(e), _ => self.shape(e) + ";" },
            St2::Loop(c, b) => match c { Some(c) => format!("while {} {}", self.any(c), self.stmt_shape(b)), None => format!("loop {}", self.stmt_shape(b)) },
            St2::For(id, a, b, false, body) if !self.inside.get() && self.name(*id).starts_with('i') => self.every(*id, a, b, body).unwrap_or_else(|| self.one_by_one(s)),
            _ => self.one_by_one(s),
        }
    }
    // a loop that fills a table, on every core
    fn every(&self, id: usize, a: &Ex, b: &Ex, body: &Ex) -> Option<String> {
        let shape = beside::Shape { names: self.names, funs: self.funs, quiet: self.quiet, lends: self.lends, at: self.at, whole: self.whole, uses: self.uses };
        let p = beside::plan(&shape, id, body)?;
        let kind = |i: usize| if self.whole.contains(&i) { "i64".to_string() } else { match self.names[i].t { T::F => "f64".into(), T::Yes => "bool".into(), _ => self.names[i].kind.clone() } };
        let empty = |i: usize| match &kind(i)[..] { "i64" => "0", "f64" => "0.0", "bool" => "false", _ => "String::new()" };
        self.inside.set(true);
        let work = self.stmt_shape(body);
        self.inside.set(false);
        let again = self.stmt_shape(body);
        let gives: Vec<usize> = p.sums.iter().chain(&p.last).copied().collect();
        let n = |i: &usize| self.name(*i).to_string();
        let mut o = format!("{{ let lo_ = {}; let hi_ = {}; let mut one_ = true;\nif hi_ - lo_ > {} && !BESIDE.with(|b| b.get()) && {} {{\n", self.any(a), self.any(b), p.least, p.checks.join(" && "));
        // a list that's read too has to be as it was when something goes wrong and the loop starts again
        for (l, read) in &p.keep { o.push_str(&format!("let was_{} = if {} {{ Some({}.seen().clone()) }} else {{ None }};\n", n(l), if *read { "true" } else { "TRY_DEPTH.with(|d| d.get()) > 0" }, n(l))); }
        o.push_str(&format!("let gp_ = SendBox(&*g as *const G);\nlet part_ = |from_: i64, to_: i64| -> ({}) {{ let mut g_ = g_beside(*gp_.it()); let g = &mut *g_; let _ = &g;\n", gives.iter().map(|i| kind(*i) + ",").collect::<String>()));
        for i in p.sums.iter().chain(&p.own) { o.push_str(&format!("let mut {}: {} = {};\n", n(i), kind(*i), empty(*i))); }
        o.push_str(&format!("for {} in lo_ + from_..lo_ + to_ {}\n({}) }};\n", self.name(id), work, gives.iter().map(|i| n(i) + ",").collect::<String>()));
        o.push_str("if let Some(t) = every_core(hi_ - lo_, &SendBox(&part_)) { one_ = false; for r in t { let _ = &r;");
        for (k, i) in gives.iter().enumerate() { o.push_str(&if p.sums.contains(i) { format!(" {} += r.{};", n(i), k) } else { format!(" {} = r.{};", n(i), k) }); }
        o.push_str(" } }");
        o.push_str(" else {");
        for (l, _) in &p.keep { o.push_str(&format!(" if let Some(w) = was_{0} {{ *{0}.borrow_mut() = w; }}", n(l))); }
        o.push_str(&format!(" }}\n}}\nif one_ {{ for {} in lo_..hi_ {} }} }}", self.name(id), again));
        Some(o)
    }
    fn one_by_one(&self, s: &St2) -> String {
        match s {
            St2::For(id, a, b, all, body) => format!("for {} in {}{}{} {}", self.name(*id), self.any(a), if *all { "..=" } else { ".." }, self.any(b), self.stmt_shape(body)),
            St2::Each(p, over, body) => format!("for {} in {} {}", p, self.any(over), self.stmt_shape(body)),
            St2::Part(_, n, inputs, gives, body) => format!("let {} = |{}| -> {} {};", n, inputs.iter().map(|i| format!("{}: i64", self.name(*i))).collect::<Vec<_>>().join(", "), gives, self.stmt_shape(body)),
            St2::Break => "break;".into(),
            St2::Again => "continue;".into(),
            St2::Return(e) if self.guard => format!("return Some({});", e.as_ref().map_or("()".into(), |e| if self.out_whole[self.me] { self.i(e) } else { self.any(e) })),
            St2::Return(e) => match e { Some(e) => format!("return {};", if self.out_whole[self.me] { self.i(e) } else { self.any(e) }), None => "return;".into() },
            St2::Raw(a, z, ..) => {
                let mut out = String::new();
                let mut at = self.t[*a].a;
                let mut k = *a;
                while k < *z {
                    let w = |k: usize| self.t.get(k).map_or("", |t| &self.s[t.a..t.z]);
                    if w(k) == "g" && w(k + 1) == "." && (k == 0 || w(k - 1) != ".") {
                        if let Some(id) = self.mine.get(w(k + 2)) { out.push_str(&self.s[at..self.t[k].a]); out.push_str(self.name(*id)); k += 2; at = self.t[k].z; }
                    }
                    k += 1;
                }
                out.push_str(&self.s[at..self.t[*z - 1].z]);
                out
            }
            _ => unreachable!(),
        }
    }
    // a block whose last value nobody needs
    fn stmt_shape(&self, e: &Ex) -> String { self.shape(e) }
}

// how each name is used. fine: only looked at, so a lent one does as well
#[derive(Default)]
pub struct Uses { pub all: HashMap<usize, usize>, fine: HashMap<usize, usize>, given: HashMap<usize, (String, usize)>, copies: HashMap<usize, usize> }
impl Uses {
    pub fn ex(&mut self, e: &Ex) {
        match &e.k {
            K::Num(..) | K::Text(_) => {}
            K::Var(i) => *self.all.entry(*i).or_default() += 1,
            K::Un("&", a) | K::Meth(a, ..) | K::Field(a, _) if matches!(a.k, K::Var(_)) => {
                if let K::Var(i) = a.k { *self.all.entry(i).or_default() += 1; *self.fine.entry(i).or_default() += 1; }
                if let K::Meth(_, _, more) = &e.k { for x in more { self.ex(x); } }
            }
            K::Un(_, a) | K::Field(a, _) | K::As(a, _) | K::Paren(a) => self.ex(a),
            K::Bin(_, a, b) | K::At(a, b) => { self.ex(a); self.ex(b); }
            K::Call(n, a) => for (k, x) in a.iter().enumerate() {
                if let K::Var(i) = x.k { self.given.insert(i, (n.clone(), k)); }
                self.ex(x);
            },
            K::Meth(a, _, more) => { self.ex(a); for x in more { self.ex(x); } }
            K::Tuple(a) | K::List(_, a, ..) => for x in a { self.ex(x); },
            K::Make(_, a) => for x in a { self.ex(&x.1); },
            K::Block(l, z) => { for s in l { self.st(s); } if let Some(z) = z { self.ex(z); } }
            K::If(c, a, z) => { self.ex(c); self.ex(a); if let Some(z) = z { self.ex(z); } }
        }
    }
    fn st(&mut self, s: &St2) {
        match s {
            St2::Let(_, id, _, e) => if let Some(e) = e {
                if let K::Meth(a, n, _) = &e.k { if let (K::Var(x), "clone") = (&a.k, &n[..]) { self.copies.insert(*id, *x); } }
                self.ex(e);
            },
            St2::Set(a, _, b) => { self.ex(a); self.ex(b); }
            St2::Do(e) => self.ex(e),
            St2::Loop(c, b) => { if let Some(c) = c { self.ex(c); } self.ex(b); }
            St2::For(_, a, b, _, c) => { self.ex(a); self.ex(b); self.ex(c); }
            St2::Each(_, a, b) => { self.ex(a); self.ex(b); }
            St2::Part(_, _, _, _, b) => self.ex(b),
            St2::Return(Some(e)) => self.ex(e),
            St2::Raw(.., used) => for i in used { *self.all.entry(*i).or_default() += 1; },
            _ => {}
        }
    }
}

pub struct Part { pub name: String, pub params: Vec<(String, String)>, pub gives: String, pub body: String }

// main: the program's own lines. mine: may its variables live in the program itself, where the computer gets to them faster?
// Gives back the new main lines and functions: (params, what it gives back, body). None: nothing to gain, or it can't be read
pub fn whole(all: &[Part], fields: &str, mine: bool, outside: &str) -> Option<(Vec<Option<(Vec<(String, String)>, String, String)>>, String)> {
    let fields: HashMap<String, String> = fields.lines().filter_map(|l| l.trim().trim_end_matches(',').split_once(": ")).map(|(a, b)| (a.to_string(), b.to_string())).collect();
    let funs: HashMap<String, (usize, T)> = all.iter().enumerate().skip(1).map(|(i, f)| (f.name.clone(), (i, if f.gives == "f64" { T::F } else { T::Other }))).collect();
    let mut names: Vec<Name> = Vec::new();
    let mut ids = 0;
    let mut open: HashSet<String> = HashSet::new();
    // the variables that only the program's own lines use
    let mut own: HashMap<String, usize> = HashMap::new();
    if mine {
        let used = |n: &str, t: &str| { let w = format!("g.{}", n); t.match_indices(&w).any(|(i, _)| !t[i + w.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')) };
        for (n, k) in &fields {
            if !n.starts_with("v_") || !used(n, &all[0].body) || all[1..].iter().any(|f| used(n, &f.body)) || used(n, outside) { continue; }
            names.push(Name { said: format!("w{}", &n[1..]), t: match &k[..] { "f64" => T::F, "bool" => T::Yes, _ => T::Other }, kind: k.clone(), fixed: false });
            own.insert(n.clone(), names.len() - 1);
        }
    }
    let none = HashMap::new();
    struct Got { toks: Vec<Tok2>, tree: Option<Ex>, params: Vec<usize> }
    let mut got: Vec<Got> = Vec::new();
    for (i, f) in all.iter().enumerate() {
        let text = format!("{}\n}}", f.body);
        let Some(toks) = lex2(&text) else { got.push(Got { toks: vec![], tree: None, params: vec![] }); open.extend(funs.keys().filter(|n| f.body.contains(&format!("{}(", n))).cloned()); continue; };
        let mut r = Read { s: &text, t: toks, i: 0, scopes: vec![HashMap::new()], names: &mut names, mine: if i == 0 { &own } else { &none }, fields: &fields, funs: &funs, ids: &mut ids, open: &mut open, plain: false };
        let params: Vec<usize> = f.params.iter().map(|(n, k)| r.new_name(n, if k == "f64" { T::F } else if k == "bool" { T::Yes } else { T::Other }, k, false)).collect();
        let tree = r.block().filter(|_| r.i == r.t.len());
        let toks = std::mem::take(&mut r.t);
        if tree.is_none() {
            if std::env::var("LAKEREK_NUMBERS").is_ok() { eprintln!("{} can't be read", f.name); }
            if i == 0 && !own.is_empty() { return None; }
            open.extend(funs.keys().filter(|n| f.body.contains(&format!("{}(", n))).cloned());
        }
        got.push(Got { toks, tree, params });
    }
    for n in funs.keys() { if outside.contains(&format!("{}(", n)) || outside.contains(&format!("{},", n)) || outside.contains(&format!("{})", n)) { open.insert(n.clone()); } }
    let mut steps: Vec<f64> = vec![-INF, -1e100, -EXACT, -LONG, -4294967296.0, -2147483648.0, -1048576.0, -65536.0, -256.0, -1.0, 0.0, 1.0, 255.0, 65535.0, 1048576.0, 16777216.0, 2147483647.0, 4294967295.0, 1099511627776.0, LONG, EXACT, 1e100, INF];
    for f in all { for w in f.body.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '_' || c == 'f')) { if let Some(x) = w.strip_suffix("_f64").and_then(|x| x.parse::<f64>().ok()).filter(|x| x.fract() == 0.0 && x.abs() < EXACT) { steps.extend([x - 1.0, x, x + 1.0, -x]); } } }
    steps.sort_by(|a, b| a.total_cmp(b));
    steps.dedup();
    let first = |f: usize| -> Vec<V> { all[f].params.iter().map(|p| if p.1 != "f64" || open.contains(&all[f].name) { V::Any } else { V::Never }).collect() };
    let n = all.len();
    let mut me = Look { names: &names, funs: &funs, takes: (0..n).map(first).collect(), gives: vec![V::Never; n], new_takes: vec![], new_gives: V::Never, steps, noting: false, seen: HashMap::new(), at: HashMap::new(), guard: false, work: 0 };
    for (i, f) in all.iter().enumerate() { if f.gives != "f64" || got[i].tree.is_none() { me.gives[i] = V::Any; } }
    let once = |me: &mut Look| -> Option<(Vec<Vec<V>>, Vec<V>)> {
        me.new_takes = (0..n).map(first).collect();
        let mut gives = me.gives.clone();
        for i in 0..n {
            let Some(tree) = &got[i].tree else { continue };
            // never called, as far as this can see
            if i > 0 && !open.contains(&all[i].name) && me.takes[i].iter().any(|v| *v == V::Never) { continue; }
            let mut now: Now = HashMap::new();
            for (id, v) in got[i].params.iter().zip(me.takes[i].clone()) { me.give(*id, v, &mut now); }
            if i == 0 { for id in own.values() { if names[*id].t == T::F { me.give(*id, V::Whole(0.0, 0.0), &mut now); } } }
            me.new_gives = V::Never;
            let v = me.val(tree, &mut now, &mut Ways::default());
            if all[i].gives == "f64" { gives[i] = if now.contains_key(&usize::MAX) { me.new_gives } else { me.new_gives.join(v) }; }
            if me.work > 4_000_000 { return None; }
        }
        Some((me.new_takes.clone(), gives))
    };
    let wider = |steps: &[f64], was: V, new: V| match (was, new) {
        (V::Whole(a, b), V::Whole(c, d)) => V::Whole(if c < a { steps.iter().rev().find(|s| **s <= c).copied().unwrap_or(-INF) } else { a }, if d > b { steps.iter().find(|s| **s >= d).copied().unwrap_or(INF) } else { b }),
        (a, b) => a.join(b),
    };
    let mut calm = false;
    for k in 0..40 {
        let (t, g) = once(&mut me)?;
        let mut same = true;
        for i in 0..n {
            for p in 0..me.takes[i].len() { let (was, new) = (me.takes[i][p], me.takes[i][p].join(t[i][p])); if was != new { same = false; me.takes[i][p] = if k > 2 { wider(&me.steps, was, new) } else { new }; } }
            let (was, new) = (me.gives[i], me.gives[i].join(g[i])); if was != new { same = false; me.gives[i] = if k > 2 { wider(&me.steps, was, new) } else { new }; }
        }
        if same { calm = true; break; }
    }
    if std::env::var("LAKEREK_NUMBERS").is_ok() { eprintln!("calm {} work {}", calm, me.work); }
    if !calm { return None; }
    for _ in 0..2 {
        let (t, g) = once(&mut me)?;
        me.takes = t;
        me.gives = g;
    }
    me.noting = true;
    once(&mut me)?;
    // which names become whole
    let good: HashSet<usize> = names.iter().enumerate().filter(|(i, x)| x.t == T::F && !x.fixed && me.seen.get(i).map_or(false, |v| v.fits())).map(|(i, _)| i).collect();
    let in_whole: Vec<Vec<bool>> = (0..n).map(|i| got[i].params.iter().map(|id| good.contains(id)).collect()).collect();
    let out_whole: Vec<bool> = (0..n).map(|i| i > 0 && all[i].gives == "f64" && got[i].tree.is_some() && !open.contains(&all[i].name) && me.gives[i].fits()).collect();
    if std::env::var("LAKEREK_NUMBERS").is_ok() {
        for (i, x) in names.iter().enumerate() { if x.t == T::F { eprintln!("{} {} {:?}{}", if good.contains(&i) { "whole" } else { "-    " }, x.said, me.seen.get(&i), if x.fixed { " kept" } else { "" }); } }
        for i in 0..n { eprintln!("{} {:?} gives {:?} whole {} read {} open {}", all[i].name, me.takes[i], me.gives[i], out_whole[i], got[i].tree.is_some(), open.contains(&all[i].name)); }
    }
    // lists and things that a function only looks at are lent to it
    let mut uses = Uses::default();
    for g in &got { if let Some(t) = &g.tree { uses.ex(t); } }
    let lent: Vec<Vec<bool>> = (0..n).map(|i| all[i].params.iter().zip(&got[i].params).map(|(p, id)| {
        i > 0 && got[i].tree.is_some() && !open.contains(&all[i].name) && !names[*id].fixed && (p.1.starts_with("Lst<") || p.1.starts_with("Dct<") || p.1.starts_with("Th<"))
            && uses.all.get(id).copied().unwrap_or(0) == uses.fine.get(id).copied().unwrap_or(0)
    }).collect()).collect();
    let lends: HashMap<usize, usize> = uses.copies.iter().filter(|(id, _)| uses.all.get(id) == Some(&1) && !names[**id].fixed && uses.given.get(id).map_or(false, |(f, k)| *k > 0 && funs.get(f).map_or(false, |f| lent[f.0].get(k - 1).copied().unwrap_or(false)))).map(|(a, b)| (*a, *b)).collect();
    let trees: Vec<Option<&Ex>> = got.iter().map(|g| g.tree.as_ref()).collect();
    let inputs: Vec<&[usize]> = got.iter().map(|g| &g.params[..]).collect();
    let quiet = beside::quiet(all, &trees, &inputs, &names, &funs, &lends, &lent);
    if std::env::var("LAKEREK_NUMBERS").is_ok() { eprintln!("quiet {:?}", quiet); }
    let mut out = Vec::new();
    let mut extra = String::new();
    for (i, f) in all.iter().enumerate() {
        let Some(Ex { k: K::Block(list, last), .. }) = &got[i].tree else { out.push(None); continue };
        let text = format!("{}\n}}", f.body);
        let w = Write2 { s: &text, t: &got[i].toks, names: &names, whole: &good, at: &me.at, funs: &funs, in_whole: &in_whole, out_whole: &out_whole, mine: if i == 0 { &own } else { &none }, me: i, lent: &lent, lends: &lends, quiet: &quiet, uses: &uses.all, inside: std::cell::Cell::new(false), guard: false };
        let mut body = w.lines(list);
        if let Some(l) = last { body.push_str(&if out_whole[i] { w.i(l) } else { w.any(l) }); body.push('\n'); }
        if i == 0 {
            let mut all_own: Vec<(&String, &usize)> = own.iter().collect();
            all_own.sort();
            let front: String = all_own.iter().map(|(n, id)| if good.contains(*id) { format!("let mut {}: i64 = 0;\n", names[**id].said) } else { format!("let mut {} = g.{}.clone();\n", names[**id].said, n) }).collect();
            body.insert_str(0, &front);
        }
        // a way with only whole numbers, that gives up when one gets too big
        if i > 0 && quiet.contains(&f.name) && has_loop(got[i].tree.as_ref().unwrap()) && got[i].tree.as_ref().map_or(false, |t| !f.body.contains(&format!("{}(", f.name)) && !has_kept(t)) {
            let mut g = Look { names: &names, funs: &funs, takes: vec![], gives: me.gives.clone(), new_takes: (0..n).map(first).collect(), new_gives: V::Never, steps: me.steps.clone(), noting: true, seen: HashMap::new(), at: HashMap::new(), guard: true, work: 0 };
            let mut now: Now = HashMap::new();
            for (k, id) in got[i].params.iter().enumerate() { if names[*id].t == T::F { g.give(*id, match me.takes[i][k] { V::Whole(a, b) => V::Whole(a, b).held(true), _ => V::Whole(-EXACT, EXACT) }, &mut now); } }
            g.val(got[i].tree.as_ref().unwrap(), &mut now, &mut Ways::default());
            let here: HashSet<usize> = g.seen.iter().filter(|(x, v)| names[**x].t == T::F && !names[**x].fixed && v.fits()).map(|(x, _)| *x).collect();
            if std::env::var("LAKEREK_NUMBERS").is_ok() { eprintln!("held {} work {}: {:?}", f.name, g.work, g.seen.iter().map(|(x, v)| (&names[*x].said, v)).collect::<Vec<_>>()); }
            // only when it makes something whole that wasn't
            if g.work < 1_000_000 && here.iter().any(|x| !good.contains(x)) && got[i].params.iter().all(|p| names[*p].t != T::F || here.contains(p)) {
                let w = Write2 { s: &text, t: &got[i].toks, names: &names, whole: &here, at: &g.at, funs: &funs, in_whole: &in_whole, out_whole: &out_whole, mine: &none, me: i, lent: &lent, lends: &lends, quiet: &quiet, uses: &uses.all, inside: std::cell::Cell::new(true), guard: true };
                let other = f.name.replacen("f_", "fw_", 1);
                let kind = |k: usize| if f.params[k].1 == "f64" { "i64".to_string() } else if lent[i][k] { format!("&{}", f.params[k].1) } else { f.params[k].1.clone() };
                let back = if out_whole[i] { "i64" } else { &f.gives[..] };
                let mut b = w.lines(list);
                if let Some(l) = last { b.push_str(&format!("Some({})\n", if out_whole[i] { w.i(l) } else { w.any(l) })); }
                extra.push_str(&format!("\nfn {}(g: &mut G, {}) -> Option<{}> {{\n{}}}\n", other, (0..f.params.len()).map(|k| format!("mut {}: {}", f.params[k].0, kind(k))).collect::<Vec<_>>().join(", "), back, b));
                let need: String = (0..f.params.len()).filter(|k| f.params[*k].1 == "f64" && !in_whole[i][*k]).map(|k| format!("&& fits_whole({}) ", f.params[k].0)).collect();
                let given: Vec<String> = (0..f.params.len()).map(|k| if f.params[k].1 == "f64" && !in_whole[i][k] { format!("to_whole({})", f.params[k].0) } else { f.params[k].0.clone() }).collect();
                // after a few times too big it stops trying
                body.insert_str(0, &format!("static MISSED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);\nif MISSED.load(std::sync::atomic::Ordering::Relaxed) < 20 {}{{ match {}(g, {}) {{ Some(v) => return v, None => {{ MISSED.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }} }} }}\n", need, other, given.join(", ")));
            }
        }
        let params = f.params.iter().enumerate().map(|(k, p)| (p.0.clone(), if in_whole[i][k] { "i64".to_string() } else if lent[i][k] { format!("&{}", p.1) } else { p.1.clone() })).collect();
        out.push(Some((params, if out_whole[i] { "i64".to_string() } else { f.gives.clone() }, body)));
    }
    Some((out, extra))
}
fn has_loop(e: &Ex) -> bool { some_line(e, &|s| matches!(s, St2::Loop(..) | St2::For(..))) }
fn has_kept(e: &Ex) -> bool { some_line(e, &|s| matches!(s, St2::Raw(..) | St2::Part(..) | St2::Each(..))) }
fn some_line(e: &Ex, is: &dyn Fn(&St2) -> bool) -> bool {
    match &e.k {
        K::Block(l, z) => l.iter().any(|s| is(s) || match s { St2::Do(e) | St2::Set(_, _, e) | St2::Let(_, _, _, Some(e)) => some_line(e, is), St2::Loop(_, e) | St2::For(.., e) => some_line(e, is), _ => false }) || z.as_ref().map_or(false, |z| some_line(z, is)),
        K::If(_, a, z) => some_line(a, is) || z.as_ref().map_or(false, |z| some_line(z, is)),
        K::Paren(a) => some_line(a, is),
        _ => false,
    }
}
