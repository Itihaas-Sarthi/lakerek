// lakerek convert: what each name in the other program holds. A number? A list of text? One of its own things?
// It goes through the program again and again until nothing new turns up.
use crate::convert::*;
use std::collections::{HashMap, HashSet};

pub struct Fun {
    pub f: F,
    pub class: Option<usize>,
    pub locals: HashSet<String>,
    pub shared: HashSet<String>,
    pub kinds: HashMap<String, T>,
    pub gives: T,
    pub prop: bool,
    pub called: bool,
    pub yields: bool,
}
#[derive(Clone, Debug)]
pub enum From {
    In(String), // one of the inputs of the constructor
    Fixed(X),
}
pub struct Cls {
    pub c: Cl,
    pub base: Option<usize>,
    pub fields: Vec<(String, T)>,
    pub ready: HashMap<String, X>,
    pub funs: HashMap<String, usize>,
    pub make: Vec<(String, From)>,
    pub simple: bool,
    pub problem: bool,
    pub poly: bool,
    pub init: Option<usize>,
    pub inputs: Vec<Par>,
    pub plain: bool, // a dataclass or a TypeScript interface
}
// a name that only lives inside one line:  x  in  [x * 2 for x in nums]
#[derive(Clone)]
pub struct Here {
    pub name: String,
    pub t: T,
    pub code: String,
    pub off: i64, // what the other language calls it is this much more than the code
    pub low: bool, // never under 0
}
pub struct W {
    pub js: bool,
    pub lines: Vec<String>,
    pub notes: Notes,
    pub funs: Vec<Fun>,
    pub classes: Vec<Cls>,
    pub fun_at: HashMap<String, usize>,
    pub class_at: HashMap<String, usize>,
    pub alias: HashMap<String, Kd>,
    pub cur: usize,
    pub over: Vec<Here>,
    pub neg: HashSet<String>,
    pub autos: HashMap<String, char>,
    pub mods: HashMap<String, (String, String)>,
    pub new: bool,
    pub weak: bool,
    pub ins: HashMap<String, String>, // kinds of what a web visitor sends
    // the writing
    pub out: Vec<String>,
    pub ind: usize,
    pub names: HashMap<String, String>,
    pub made: Made,
    pub line: usize,
    pub shown: usize, // notes up to this line are written
    pub tight: usize, // more than 0 where no extra line can go first
    pub seen: HashSet<String>, // own names of this function that have a value already
    pub files: HashMap<String, (String, String, bool)>,
    pub put: bool,
    pub decimal: bool,
    pub point_said: bool,
    pub has_points: bool,
    pub enums: HashMap<String, T>, // Region.North
    pub chars: HashSet<String>, // names that hold one letter
    pub recs: Vec<(Vec<String>, usize)>, // { title, done } that became a thing
    pub avoid: HashSet<String>,
    pub back: Option<(String, String, u8)>, // where `return` goes in a loop that used to be a small function
    pub route: Option<(String, String)>,
    pub caught: Vec<(String, bool)>,
    pub fresh: usize,
}

pub const PROBLEMS: &[&str] = &["Exception", "BaseException", "ValueError", "KeyError", "IndexError", "TypeError", "RuntimeError", "ZeroDivisionError", "ArithmeticError", "LookupError", "OSError", "IOError", "FileNotFoundError", "FileExistsError", "PermissionError", "NotImplementedError", "AttributeError", "AssertionError", "StopIteration", "TimeoutError", "ConnectionError", "OverflowError", "KeyboardInterrupt", "Error", "RangeError", "SyntaxError", "ReferenceError", "EvalError"];

pub fn num(t: &T) -> bool {
    matches!(t, T::Int | T::Float | T::Real)
}
pub fn lst(t: T) -> T {
    T::List(Box::new(t))
}
pub fn is_var(e: &X, n: &str) -> bool {
    matches!(e, X::Var(v) if v == n)
}
// JSON.parse(text)   json.loads(text)   answer.json()
pub fn reads_json(x: &X) -> bool {
    matches!(x, X::Call(f, _) if matches!(&**f, X::Dot(o, m) if is_var(o, "JSON") && m == "parse" || is_var(o, "json") && (m == "load" || m == "loads") || m == "json"))
}
pub fn word(e: &X) -> &str {
    match e { X::Var(n) => n, X::Call(f, _) => word(f), X::Dot(_, n) => n, _ => "" }
}

impl W {
    pub fn is_base(&self, a: usize, b: usize) -> bool {
        a == b || self.classes[a].base.map_or(false, |a| self.is_base(a, b))
    }
    pub fn field(&self, c: usize, f: &str) -> Option<T> {
        self.classes[c].fields.iter().find(|x| x.0 == f).map(|x| x.1.clone()).or_else(|| self.classes[c].base.and_then(|b| self.field(b, f)))
    }
    pub fn method(&self, c: usize, f: &str) -> Option<usize> {
        self.classes[c].funs.get(f).copied().or_else(|| self.classes[c].base.and_then(|b| self.method(b, f)))
    }
    pub fn mix(&mut self, a: &T, b: &T) -> T {
        if a == b {
            return a.clone();
        }
        match (a, b) {
            (T::Unk, x) | (x, T::Unk) => x.clone(),
            (T::Mix, _) | (_, T::Mix) => T::Mix,
            (T::Maybe(x), T::Maybe(y)) => { let t = self.mix(x, y); T::Maybe(Box::new(t)) }
            (T::Nil, T::Maybe(x)) | (T::Maybe(x), T::Nil) => T::Maybe(x.clone()),
            (T::Nil, x) | (x, T::Nil) => T::Maybe(Box::new(x.clone())),
            (T::Maybe(x), y) | (y, T::Maybe(x)) => { let t = self.mix(x, y); T::Maybe(Box::new(t)) }
            (x, y) if num(x) && num(y) => T::Real,
            (T::List(x), T::List(y)) => lst(self.mix(x, y)),
            (T::Set(x), T::Set(y)) => T::Set(Box::new(self.mix(x, y))),
            (T::Set(x), T::List(y)) | (T::List(x), T::Set(y)) => lst(self.mix(x, y)),
            (T::Dict(a, b), T::Dict(c, d)) => { let (k, v) = (self.mix(a, c), self.mix(b, d)); T::Dict(Box::new(k), Box::new(v)) }
            (T::Tup(x), T::Tup(y)) if x.len() == y.len() => T::Tup(x.iter().zip(y).map(|(a, b)| self.mix(a, b)).collect()),
            (T::Tup(x), T::List(y)) | (T::List(y), T::Tup(x)) => { let mut t = (**y).clone(); for x in x { t = self.mix(&t, x) } lst(t) }
            (T::Tup(x), T::Tup(y)) => { let mut t = T::Unk; for x in x.iter().chain(y) { t = self.mix(&t, x) } lst(t) }
            (T::Rec(x), T::Rec(y)) => {
                let mut out = x.clone();
                for (n, t) in y {
                    match out.iter().position(|o| o.0 == *n) { Some(k) => out[k].1 = { let o = out[k].1.clone(); self.mix(&o, t) }, None => out.push((n.clone(), t.clone())) }
                }
                T::Rec(out)
            }
            (T::Rec(x), T::Obj(c)) | (T::Obj(c), T::Rec(x)) if self.classes[*c].plain => {
                for (n, t) in x.clone() { self.add_field(*c, &n, &t) }
                T::Obj(*c)
            }
            (T::Rec(x), T::Dict(k, v)) | (T::Dict(k, v), T::Rec(x)) => { let mut t = (**v).clone(); for x in x { t = self.mix(&t, &x.1) } let k = self.mix(k, &T::Text); T::Dict(Box::new(k), Box::new(t)) }
            (T::Obj(x), T::Obj(y)) => {
                let mut c = Some(*x);
                while let Some(k) = c {
                    if self.is_base(*y, k) {
                        self.new |= !self.classes[k].poly;
                        self.classes[k].poly = true;
                        return T::Obj(k);
                    }
                    c = self.classes[k].base;
                }
                T::Mix
            }
            _ => T::Mix,
        }
    }
    pub fn add_field(&mut self, c: usize, f: &str, t: &T) {
        let mut k = Some(c);
        while let Some(i) = k {
            if let Some(p) = self.classes[i].fields.iter().position(|x| x.0 == f) {
                let was = self.classes[i].fields[p].1.clone();
                let now = self.mix(&was, t);
                if now != was {
                    self.new = true;
                    self.classes[i].fields[p].1 = now;
                }
                return;
            }
            k = self.classes[i].base;
        }
    }
    pub fn kind(&self, k: &Kd) -> T {
        let b = |k: &Kd| Box::new(self.kind(k));
        match k {
            Kd::Any => T::Unk,
            Kd::Is(t) => t.clone(),
            Kd::Named(n) => match self.class_at.get(n) { Some(c) => T::Obj(*c), None => self.alias.get(n).map_or(T::Unk, |k| self.kind(k)) },
            Kd::List(k) => T::List(b(k)),
            Kd::Set(k) => T::Set(b(k)),
            Kd::Dict(k, v) => T::Dict(b(k), b(v)),
            Kd::Maybe(k) => match self.kind(k) { T::Unk => T::Unk, t => T::Maybe(Box::new(t)) },
            Kd::Tup(v) => T::Tup(v.iter().map(|k| self.kind(k)).collect()),
        }
    }
    pub fn home(&self, n: &str) -> usize {
        if self.cur != 0 && self.funs[self.cur].locals.contains(n) { self.cur } else { 0 }
    }
    pub fn var_t(&self, n: &str) -> T {
        if let Some(h) = self.over.iter().rev().find(|h| h.name == n) {
            return h.t.clone();
        }
        self.funs[self.home(n)].kinds.get(n).cloned().unwrap_or(T::Unk)
    }
    fn add_var(&mut self, at: usize, n: &str, t: &T) {
        let was = self.funs[at].kinds.get(n).cloned().unwrap_or(T::Unk);
        let now = self.mix(&was, t);
        if now != was {
            self.new = true;
            self.funs[at].kinds.insert(n.to_string(), now);
        }
    }
    fn is_neg(&mut self, k: String) {
        self.new |= self.neg.insert(k);
    }
    // a name (or a place in something) gets a value of this kind
    pub fn refine(&mut self, e: &X, t: &T) {
        match e {
            X::Var(n) => {
                if let Some(k) = self.over.iter().rposition(|h| h.name == *n) {
                    let was = self.over[k].t.clone();
                    self.over[k].t = self.mix(&was, t);
                    return;
                }
                let h = self.home(n);
                self.add_var(h, n, t);
            }
            // d.setdefault(k, []).append(x)
            X::Call(f, a) => if let X::Dot(d, m) = &**f { if m == "setdefault" && a.len() == 2 { let k = self.ty(&a[0].1); self.refine(d, &T::Dict(Box::new(k), Box::new(t.clone()))) } }
            X::Dot(a, f) => {
                match self.ty(a) {
                    T::Obj(c) => self.add_field(c, f, t),
                    T::Maybe(b) => if let T::Obj(c) = *b { self.add_field(c, f, t) },
                    T::Rec(mut v) => {
                        if let Some(k) = v.iter().position(|x| x.0 == *f) {
                            let was = v[k].1.clone();
                            v[k].1 = self.mix(&was, t);
                            let t = T::Rec(v);
                            self.refine(a, &t);
                        }
                    }
                    _ => {}
                }
            }
            X::At(a, i) => {
                let ti = self.ty(i);
                let t = match self.ty(a) {
                    T::List(_) | T::Tup(_) => lst(t.clone()),
                    T::Rec(_) if matches!(**i, X::Str(_)) => {
                        let X::Str(k) = &**i else { return };
                        T::Rec(vec![(k.clone(), t.clone())])
                    }
                    T::Dict(..) | T::Rec(_) => T::Dict(Box::new(ti), Box::new(t.clone())),
                    T::Unk if num(&ti) => lst(t.clone()),
                    T::Unk if ti == T::Text => T::Dict(Box::new(ti), Box::new(t.clone())),
                    _ => return,
                };
                self.refine(a, &t);
            }
            _ => {}
        }
    }
    pub fn bind(&mut self, target: &X, t: &T, low: bool) {
        match target {
            X::Var(n) => {
                if !low && !self.over.iter().any(|h| h.name == *n) {
                    let k = format!("{}:{}", self.home(n), n);
                    self.is_neg(k);
                }
                self.refine(target, t);
            }
            X::Dot(_, f) => {
                if !low {
                    self.is_neg(format!(".{}", f));
                }
                self.refine(target, t);
            }
            X::At(a, _) => {
                if !low {
                    self.soil(a);
                }
                self.refine(target, t);
            }
            X::Tuple(v) => {
                for (i, x) in v.iter().enumerate() {
                    let one = match t { T::Tup(ts) if ts.len() == v.len() => ts[i].clone(), t => self.elem(t) };
                    self.bind(x, &one, low);
                }
            }
            _ => {}
        }
    }
    // a list that may have a number under 0 in it
    fn soil(&mut self, a: &X) {
        match a {
            X::Var(n) => { let k = format!("{}:{}", self.home(n), n); self.is_neg(k) }
            X::Dot(_, f) => self.is_neg(format!(".{}", f)),
            X::At(a, _) => self.soil(a),
            _ => {}
        }
    }
    pub fn elem(&mut self, t: &T) -> T {
        match t {
            T::List(t) | T::Set(t) => (**t).clone(),
            T::Tup(v) => { let mut t = T::Unk; for x in v { t = self.mix(&t, x) } t }
            T::Dict(k, v) => if self.js { T::Tup(vec![(**k).clone(), (**v).clone()]) } else { (**k).clone() },
            T::Rec(_) => T::Text,
            T::Text => T::Text,
            T::File => T::Text,
            T::Maybe(t) => self.elem(t),
            _ => T::Unk,
        }
    }
    // names for the parts of one round
    pub fn enter(&mut self, target: &X, t: &T, low: bool) {
        match target {
            X::Var(n) => self.over.push(Here { name: n.clone(), t: t.clone(), code: String::new(), off: 0, low }),
            X::Tuple(v) => {
                for (i, x) in v.iter().enumerate() {
                    let one = match t { T::Tup(ts) if ts.len() == v.len() => ts[i].clone(), t => self.elem(t) };
                    self.enter(x, &one, low);
                }
            }
            _ => {}
        }
    }
    pub fn module<'a>(&'a self, e: &'a X) -> Option<&'a str> {
        match e {
            X::Var(n) if self.over.iter().all(|h| h.name != *n) => self.mods.get(n).filter(|m| m.1.is_empty()).map(|m| m.0.as_str()).or_else(|| (self.js && !self.funs[self.home(n)].locals.contains(n) && matches!(n.as_str(), "Math" | "JSON" | "Object" | "Array" | "Number" | "String" | "console" | "process" | "Promise" | "Date")).then_some(n.as_str())),
            X::Dot(a, n) => match (self.module(a), n.as_str()) { (Some("os"), "path") => Some("os.path"), (Some("os"), "environ") => Some("os.environ"), (Some("process"), "env") => Some("process.env"), (Some("process"), "stdout") => Some("process.stdout"), (Some("datetime"), "datetime") => Some("datetime.datetime"), (Some("datetime"), "date") => Some("datetime.date"), _ => None },
            _ => None,
        }
    }
    // print, len ... or the name that  from math import sqrt  gave it
    pub fn known(&self, n: &str) -> Option<(String, String)> {
        if self.over.iter().any(|h| h.name == n) || self.fun_at.contains_key(n) || self.class_at.contains_key(n) {
            return None;
        }
        if let Some(m) = self.mods.get(n).filter(|m| !m.1.is_empty()) {
            return Some(m.clone());
        }
        if self.funs[self.cur].locals.contains(n) || self.funs[0].locals.contains(n) {
            return None;
        }
        Some((String::new(), n.to_string()))
    }
    pub fn fun_t(&mut self, f: &X, ins: &[T]) -> T {
        match f {
            X::Fun(p, b) => {
                let n = self.over.len();
                for (i, p) in p.iter().enumerate() {
                    self.over.push(Here { name: p.name.clone(), t: ins.get(i).cloned().unwrap_or(T::Unk), code: String::new(), off: 0, low: false });
                }
                let t = match &**b {
                    Body::One(x) => self.ty(x),
                    Body::Many(b) => {
                        let mut t = T::Unk;
                        each_s(b, &mut |s| if let D::Give(Some(x)) = &s.d { let u = self.ty(x); t = self.mix(&t, &u) });
                        t
                    }
                };
                self.over.truncate(n);
                t
            }
            X::Var(n) => match self.fun_at.get(n) {
                Some(k) => self.funs[*k].gives.clone(),
                None => match n.as_str() { "int" | "len" | "ord" => T::Int, "float" | "Number" | "parseInt" | "parseFloat" => if self.js { T::Real } else { T::Float }, "str" | "String" | "chr" => T::Text, "bool" | "Boolean" => T::Bool, _ => T::Unk },
            },
            X::Dot(a, m) if matches!(&**a, X::Var(s) if s == "str") => match m.as_str() { "split" => lst(T::Text), _ => T::Text },
            _ => T::Unk,
        }
    }
    pub fn plain_t(&mut self, e: &X) -> T {
        match self.ty(e) { T::Maybe(t) => *t, t => t }
    }
    pub fn ty(&mut self, e: &X) -> T {
        let n = if self.js { T::Real } else { T::Int };
        match e {
            X::Num(_, d) => if self.js { T::Real } else if *d { T::Float } else { T::Int },
            X::Str(_) | X::Fmt(_) => T::Text,
            X::Yes(_) | X::Cmp(..) => T::Bool,
            X::None => T::Nil,
            X::Me => self.funs[self.cur].class.map_or(T::Unk, T::Obj),
            X::Var(v) => self.var_t(v),
            X::List(v) => {
                let ts: Vec<T> = v.iter().map(|x| match x { X::Spread(x) => { let t = self.ty(x); self.elem(&t) } x => self.ty(x) }).collect();
                let mut t = T::Unk;
                for x in &ts { t = self.mix(&t, x) }
                if t == T::Mix { T::Tup(ts) } else { lst(t) }
            }
            X::Tuple(v) => T::Tup(v.iter().map(|x| self.ty(x)).collect()),
            X::Set(v) => { let mut t = T::Unk; for x in v { let u = self.ty(x); t = self.mix(&t, &u) } T::Set(Box::new(t)) }
            X::Dict(d) => {
                if d.is_empty() {
                    return T::Dict(Box::new(T::Unk), Box::new(T::Unk));
                }
                let ts: Vec<(Option<String>, T)> = d.iter().map(|(k, v)| match k { X::Str(k) => (Some(k.clone()), self.ty(v)), X::Spread(x) => (Some("\u{1}".into()), self.ty(x)), _ => (None, self.ty(v)) }).collect();
                if let Some((_, T::Rec(r))) = ts.iter().find(|t| t.0.as_deref() == Some("\u{1}")) {
                    let mut r = T::Rec(r.clone());
                    for (k, t) in ts.iter().filter(|t| t.0.as_deref() != Some("\u{1}")) {
                        if let Some(k) = k { r = self.mix(&r, &T::Rec(vec![(k.clone(), t.clone())])) }
                    }
                    return r;
                }
                if let Some((_, t @ (T::Obj(_) | T::Dict(..)))) = ts.iter().find(|t| t.0.as_deref() == Some("\u{1}")) {
                    return t.clone();
                }
                let mut all = T::Unk;
                for t in &ts { all = self.mix(&all, &t.1) }
                if ts.iter().all(|t| t.0.is_some()) && (self.js || all == T::Mix) && ts.iter().all(|t| t.0.as_ref().map_or(false, |k| k.chars().all(|c| c.is_alphanumeric() || c == '_') && !k.starts_with(|c: char| c.is_ascii_digit()))) {
                    let mut names: Vec<String> = ts.iter().map(|t| t.0.clone().unwrap()).collect();
                    names.sort();
                    if let Some(c) = self.recs.iter().find(|r| r.0 == names).map(|r| r.1) {
                        for (n, t) in &ts { self.add_field(c, n.as_ref().unwrap(), t) }
                        return T::Obj(c);
                    }
                    return T::Rec(ts.into_iter().map(|t| (t.0.unwrap(), t.1)).collect());
                }
                let mut k = T::Unk;
                for (x, _) in d { let u = self.ty(x); k = self.mix(&k, &u) }
                T::Dict(Box::new(k), Box::new(all))
            }
            X::Un("not", _) => T::Bool,
            X::Un(_, x) => self.ty(x),
            X::And(v) => { let ts: Vec<T> = v.iter().map(|x| self.ty(x)).collect(); if ts.iter().all(|t| *t == T::Bool) { T::Bool } else { ts.last().cloned().unwrap_or(T::Unk) } }
            X::Or(v) => { let mut t = T::Unk; for (i, x) in v.iter().enumerate() { let u = if i + 1 < v.len() { match self.plain_t(x) { T::Nil => T::Unk, t => t } } else { self.ty(x) }; t = self.mix(&t, &u) } t }
            X::If(_, a, b) => { let (a, b) = (self.ty(a), self.ty(b)); self.mix(&a, &b) }
            X::Put(_, _, b) => self.ty(b),
            X::Spread(x) => self.ty(x),
            X::Bin(o, a, b) => {
                let (a, b) = (self.ty(a), self.ty(b));
                match o.as_str() {
                    "??" => { let a = match a { T::Maybe(t) => *t, T::Nil => T::Unk, t => t }; self.mix(&a, &b) }
                    "+" if a == T::Text || b == T::Text => T::Text,
                    "+" if matches!(a, T::List(_) | T::Tup(_)) => self.mix(&a, &b),
                    "*" | "%" if a == T::Text || b == T::Text => T::Text,
                    "*" if matches!(a, T::List(_)) => a,
                    "*" if matches!(b, T::List(_)) => b,
                    "|" | "&" | "-" | "^" if matches!(a, T::Set(_)) => a,
                    "instanceof" => T::Bool,
                    "/" => if self.js { T::Real } else { T::Float },
                    _ if self.js && (num(&a) || num(&b)) => T::Real,
                    _ if a == T::Int && b == T::Int => T::Int,
                    _ if a == T::Float && num(&b) || b == T::Float && num(&a) => T::Float,
                    _ if num(&a) && num(&b) => T::Real,
                    "-" | "*" | "**" | "//" | "%" if self.weak && (num(&a) || num(&b)) => T::Real,
                    _ => T::Unk,
                }
            }
            X::At(a, i) => {
                let t = self.plain_t(a);
                match (t, &**i) {
                    (T::Tup(v), X::Num(k, _)) => { let n = k.parse::<i64>().unwrap_or(0); let k = if n < 0 { n + v.len() as i64 } else { n }; v.get(k as usize).cloned().unwrap_or(T::Unk) }
                    (T::Rec(v), X::Str(k)) => v.iter().find(|x| x.0 == *k).map_or(T::Unk, |x| x.1.clone()),
                    (T::Rec(v), _) => { let mut t = T::Unk; for x in &v { t = self.mix(&t, &x.1) } t }
                    (T::Dict(_, v), _) => *v,
                    (T::Obj(c), X::Str(k)) => self.field(c, k).unwrap_or(T::Unk),
                    (t, _) => self.elem(&t),
                }
            }
            X::Cut(a, ..) => match self.plain_t(a) { T::Tup(v) => { let t = self.elem(&T::Tup(v)); lst(t) } t => t },
            X::Each(k, out, val, rounds) => {
                let from = self.over.len();
                for (t, l, _) in rounds {
                    let lt = self.ty(l);
                    let one = self.elem(&lt);
                    self.enter(t, &one, false);
                }
                let o = self.ty(out);
                let v = val.as_ref().map(|v| self.ty(v));
                self.over.truncate(from);
                match k { 's' => T::Set(Box::new(o)), 'd' => T::Dict(Box::new(o), Box::new(v.unwrap_or(T::Unk))), _ => lst(o) }
            }
            X::Fun(..) => T::Fn,
            X::Rx(..) => T::Mix,
            X::Dot(a, f) => {
                if let Some(m) = self.module(a) {
                    return match (m, f.as_str()) {
                        ("math", _) => T::Float,
                        ("Math", _) | ("Number", _) => T::Real,
                        ("sys" | "process", "argv") => lst(T::Text),
                        ("process.env", _) => T::Text,
                        _ => T::Unk,
                    };
                }
                if let X::Var(n) = &**a { if let Some(t) = self.enums.get(n) { return t.clone() } }
                if let X::Var(n) = &**a { if self.over.iter().any(|h| h.name == *n && h.code == "problem") { return T::Text } }
                match self.plain_t(a) {
                    T::Obj(c) => self.field(c, f).or_else(|| self.method(c, f).filter(|m| self.funs[*m].prop).map(|m| self.funs[m].gives.clone())).unwrap_or(T::Unk),
                    T::Rec(v) => v.iter().find(|x| x.0 == *f).map_or(T::Unk, |x| x.1.clone()),
                    T::Dict(_, v) if self.js && f != "size" => *v,
                    _ if matches!(f.as_str(), "length" | "size") && self.js => T::Real,
                    _ => T::Unk,
                }
            }
            X::New(f, a) => match &**f {
                X::Var(v) if self.class_at.contains_key(v) => T::Obj(self.class_at[v]),
                X::Var(v) => match v.as_str() {
                    "Map" => {
                        if let Some((_, X::List(v))) = a.first() {
                            if let Some(T::Tup(p)) = v.first().map(|x| match x { X::List(p) => X::Tuple(p.clone()), x => x.clone() }).map(|x| self.ty(&x)) {
                                if p.len() == 2 { return T::Dict(Box::new(p[0].clone()), Box::new(p[1].clone())) }
                            }
                        }
                        T::Dict(Box::new(T::Unk), Box::new(T::Unk))
                    }
                    "Set" => { let t = match a.first() { Some(x) => { let t = self.ty(&x.1); self.elem(&t) } None => T::Unk }; T::Set(Box::new(t)) }
                    "Array" => lst(T::Unk),
                    _ => T::Unk,
                },
                _ => T::Unk,
            },
            X::Call(f, _) if word(f).starts_with(crate::convert_web::OWN) => T::Text,
            X::Call(f, a) => match &**f {
                X::Var(v) if self.class_at.contains_key(v) => T::Obj(self.class_at[v]),
                X::Var(v) if self.fun_at.contains_key(v) => {
                    let k = self.fun_at[v];
                    let t = self.funs[k].gives.clone();
                    if self.funs[k].yields { lst(t) } else { t }
                }
                X::Var(v) => match self.known(v) { Some((m, w)) => self.call_t(&m, &w, a), None => T::Unk },
                X::Dot(o, m) => {
                    if let Some(md) = self.module(o).map(|s| s.to_string()) {
                        return self.call_t(&md, m, a);
                    }
                    if let X::Call(s, _) = &**o {
                        if is_var(s, "super") {
                            return self.funs[self.cur].class.and_then(|c| self.classes[c].base).and_then(|b| self.method(b, m)).map_or(T::Unk, |m| self.funs[m].gives.clone());
                        }
                    }
                    let t = self.plain_t(o);
                    self.method_t(&t, m, a)
                }
                _ => T::Unk,
            },
        }
        .fix(&n)
    }
    fn call_t(&mut self, m: &str, w: &str, a: &[(Option<String>, X)]) -> T {
        let n = if self.js { T::Real } else { T::Int };
        let dec = if self.js { T::Real } else { T::Float };
        let first = a.iter().find(|x| x.0.is_none()).map(|x| x.1.clone());
        let t = first.as_ref().map_or(T::Unk, |x| self.ty(x));
        match (m, w) {
            ("", "divmod") => T::Tup(vec![n.clone(), n]),
            ("", "len" | "ord" | "int" | "parseInt") => n,
            ("", "float" | "Number" | "parseFloat") => dec,
            ("", "str" | "input" | "chr" | "hex" | "bin" | "format" | "String" | "repr" | "typeof" | "prompt") => T::Text,
            ("", "bool" | "isinstance" | "any" | "all" | "isNaN" | "Boolean") => T::Bool,
            ("", "range") => lst(n),
            ("", "abs") => t,
            ("", "round") => if a.len() > 1 { t } else { T::Int },
            ("", "sum") => match self.elem(&t) { T::Unk => T::Unk, T::Bool => T::Int, t => t },
            ("", "min" | "max") => if a.iter().filter(|x| x.0.is_none()).count() > 1 { let mut t = T::Unk; for x in a.iter().filter(|x| x.0.is_none()) { let u = self.ty(&x.1); t = self.mix(&t, &u) } t } else { self.elem(&t) },
            ("", "sorted" | "reversed" | "list" | "tuple") => match t { T::Tup(v) if w == "tuple" => T::Tup(v), t => lst(self.elem(&t)) },
            ("", "set" | "frozenset") => T::Set(Box::new(self.elem(&t))),
            ("", "dict") => if a.iter().any(|x| x.0.is_some()) { T::Rec(a.iter().filter_map(|x| x.0.clone().map(|n| (n, self.ty(&x.1)))).collect()) } else { match t { t @ T::Dict(..) => t, T::List(e) => match *e { T::Tup(v) if v.len() == 2 => T::Dict(Box::new(v[0].clone()), Box::new(v[1].clone())), _ => T::Dict(Box::new(T::Unk), Box::new(T::Unk)) }, _ => T::Dict(Box::new(T::Unk), Box::new(T::Unk)) } },
            ("", "enumerate") => lst(T::Tup(vec![T::Int, self.elem(&t)])),
            ("", "zip") => { let v = a.iter().map(|x| { let t = self.ty(&x.1); self.elem(&t) }).collect(); lst(T::Tup(v)) }
            ("", "map") => { let e = a.get(1).map_or(T::Unk, |x| { let t = self.ty(&x.1); self.elem(&t) }); lst(self.fun_t(&a[0].1, &[e])) }
            ("", "filter") => a.get(1).map_or(T::Unk, |x| { let t = self.ty(&x.1); lst(self.elem(&t)) }),
            ("", "open") => T::File,
            ("", "fetch") => T::Reply,
            ("collections", "defaultdict") => T::Dict(Box::new(T::Unk), Box::new(match first { Some(X::Var(n)) if n == "int" => T::Int, Some(X::Var(n)) if n == "float" => T::Float, Some(X::Var(n)) if n == "list" => lst(T::Unk), Some(X::Var(n)) if n == "str" => T::Text, Some(X::Var(n)) if n == "set" => T::Set(Box::new(T::Unk)), _ => T::Unk })),
            ("collections", "Counter") => T::Dict(Box::new(self.elem(&t)), Box::new(T::Int)),
            ("collections", "deque") => lst(self.elem(&t)),
            ("math", "floor" | "ceil" | "gcd" | "factorial" | "trunc" | "comb") => T::Int,
            ("math", "isclose" | "isnan") => T::Bool,
            ("math", _) => T::Float,
            ("Math", _) => T::Real,
            ("Number", "isInteger" | "isNaN" | "isFinite") => T::Bool,
            ("Number", _) => T::Real,
            ("random", "randint" | "randrange") => T::Int,
            ("random", "random" | "uniform") => T::Float,
            ("random", "choice") => self.elem(&t),
            ("random", "sample" | "choices") => lst(self.elem(&t)),
            ("time", _) => T::Float,
            ("json", "dumps") | ("JSON", "stringify") | ("String", _) => T::Text,
            ("os.path", "exists" | "isfile" | "isdir") | ("fs", "existsSync") => T::Bool,
            ("os.path", _) | ("os", "getenv" | "getcwd") | ("os.environ", "get") | ("fs", "readFileSync" | "readFile") => T::Text,
            ("os", "listdir") => lst(T::Text),
            ("Object", "keys") => lst(T::Text),
            ("Object", "values") => match t { T::Dict(_, v) => lst(*v), T::Rec(v) => { let mut t = T::Unk; for x in &v { t = self.mix(&t, &x.1) } lst(t) } _ => lst(T::Unk) },
            ("Object", "entries") => match t { T::Dict(k, v) => lst(T::Tup(vec![*k, *v])), T::Rec(v) => { let mut t = T::Unk; for x in &v { t = self.mix(&t, &x.1) } lst(T::Tup(vec![T::Text, t])) } _ => lst(T::Unk) },
            ("Object", "assign") => t,
            ("Array", "isArray") => T::Bool,
            ("Array", "from") => match a.get(1) { Some(f) => { let e = self.elem(&t); lst(self.fun_t(&f.1, &[e, T::Real])) } None => lst(self.elem(&t)) },
            ("", "Array") => lst(T::Unk),
            ("copy", _) => t,
            ("functools", "reduce") => a.get(2).map_or(T::Unk, |x| self.ty(&x.1)),
            ("Promise", "all") => t,
            ("", "super") => T::Unk,
            _ => T::Unk,
        }
    }
    fn method_t(&mut self, t: &T, m: &str, a: &[(Option<String>, X)]) -> T {
        let n = if self.js { T::Real } else { T::Int };
        let e = self.elem(t);
        let arg = |w: &mut W, k: usize| a.get(k).map_or(T::Unk, |x| w.ty(&x.1));
        if let T::Obj(c) = t {
            return self.method(*c, m).map_or(T::Unk, |m| if self.funs[m].yields { lst(self.funs[m].gives.clone()) } else { self.funs[m].gives.clone() });
        }
        match (t, m) {
            (T::Reply, "text") => T::Text,
            (T::File, "read" | "readline") => T::Text,
            (T::File, "readlines") => lst(T::Text),
            (T::Dict(_, v), "get") => { let d = arg(self, 1); if self.js { T::Maybe(v.clone()) } else if a.len() > 1 { self.mix(v, &d) } else { T::Maybe(v.clone()) } }
            (T::Dict(_, v), "pop" | "setdefault") => { let d = arg(self, 1); self.mix(v, &d) }
            (T::Rec(v), "get") => match a.first() { Some((_, X::Str(k))) => v.iter().find(|x| x.0 == *k).map_or(T::Unk, |x| x.1.clone()), _ => T::Unk },
            (T::Dict(k, _), "keys") => lst((**k).clone()),
            (T::Dict(_, v), "values") => lst((**v).clone()),
            (T::Dict(k, v), "items" | "entries") => lst(T::Tup(vec![(**k).clone(), (**v).clone()])),
            (T::Dict(k, v), "most_common") => lst(T::Tup(vec![(**k).clone(), (**v).clone()])),
            (T::Rec(v), "items") => { let mut t = T::Unk; for x in v { t = self.mix(&t, &x.1) } lst(T::Tup(vec![T::Text, t])) }
            (T::Rec(_), "keys") => lst(T::Text),
            (_, "split" | "splitlines") => lst(T::Text),
            (_, "strip" | "lstrip" | "rstrip" | "upper" | "lower" | "title" | "capitalize" | "replace" | "zfill" | "ljust" | "rjust" | "center" | "join" | "format" | "toUpperCase" | "toLowerCase" | "trim" | "trimStart" | "trimEnd" | "padStart" | "padEnd" | "replaceAll" | "charAt" | "substring" | "toFixed" | "toString" | "toLocaleString" | "repeat" | "isoformat" | "strftime" | "toISOString" | "swapcase") => T::Text,
            (_, "startsWith" | "endsWith" | "includes" | "startswith" | "endswith" | "isdigit" | "isalpha" | "isalnum" | "isspace" | "isupper" | "islower" | "has" | "some" | "every" | "issubset" | "isnumeric") => T::Bool,
            (_, "count" | "index" | "find") if !self.js => T::Int,
            (_, "indexOf" | "findIndex" | "charCodeAt" | "lastIndexOf") => n,
            (T::Text, "slice") => T::Text,
            (T::List(_) | T::Set(_) | T::Tup(_), "slice" | "filter" | "sort" | "reverse" | "copy" | "splice" | "union" | "intersection" | "difference" | "toSorted" | "toReversed") => match t { T::Tup(_) => lst(e), t => t.clone() },
            (T::List(_), "fill") => lst(arg(self, 0)),
            (T::List(_), "concat") => { let b = arg(self, 0); self.mix(t, &b) }
            (T::Dict(..), "copy") => t.clone(),
            (T::List(_), "pop" | "shift" | "popleft" | "at") => e,
            (T::Set(_), "pop") => e,
            (_, "find") if self.js => T::Maybe(Box::new(e)),
            (_, "map") => { let f = a.first().map(|x| x.1.clone()); lst(f.map_or(T::Unk, |f| self.fun_t(&f, &[e, n]))) }
            (_, "flatMap") => { let f = a.first().map(|x| x.1.clone()); f.map_or(T::Unk, |f| self.fun_t(&f, &[e, n])) }
            (_, "flat") => e,
            (_, "reduce") => {
                let first = if a.len() > 1 { arg(self, 1) } else { e.clone() };
                let f = a.first().map(|x| x.1.clone());
                let b = f.map_or(T::Unk, |f| self.fun_t(&f, &[first.clone(), e, n]));
                self.mix(&first, &b)
            }
            _ => T::Unk,
        }
    }

    // is this surely 0 or more? Then  %  and  //  work the same in both languages
    pub fn low(&mut self, e: &X) -> bool {
        match e {
            X::Num(n, _) => !n.starts_with('-'),
            X::Yes(_) | X::Str(_) | X::Fmt(_) | X::Dict(_) => true,
            X::Var(n) => match self.over.iter().rev().find(|h| h.name == *n) { Some(h) => h.low, None => { let k = format!("{}:{}", self.home(n), n); !self.neg.contains(&k) && self.var_t(n) != T::Unk } },
            X::Dot(a, f) => matches!(f.as_str(), "length" | "size") && self.js || self.module(a).is_some() || !self.neg.contains(&format!(".{}", f)) && self.ty(e) != T::Unk,
            X::Bin(o, a, b) => match o.as_str() { "%" if !self.js => self.low(b), "%" => self.low(a), "+" | "*" | "/" | "//" | "**" => self.low(a) && self.low(b), _ => false },
            X::At(a, _) | X::Cut(a, ..) => self.low(a),
            X::List(v) | X::Tuple(v) | X::Set(v) => v.iter().all(|x| self.low(x)),
            X::If(_, a, b) => self.low(a) && self.low(b),
            X::Each(_, a, _, r) => {
                let n = self.over.len();
                for (t, l, _) in r { let lt = self.ty(l); let one = self.elem(&lt); let y = self.low(l); self.enter(t, &one, y) }
                let y = self.low(a);
                self.over.truncate(n);
                y
            }
            X::Call(f, a) => match &**f {
                X::Var(n) => match self.fun_at.get(n) {
                    Some(_) => !self.neg.contains(&format!("fn:{}", n)),
                    None => match n.as_str() { "len" | "abs" | "ord" => true, "range" => { let v: Vec<&X> = a.iter().map(|x| &x.1).collect(); match v[..] { [_] => true, [f, _] => self.low(f), [f, t, X::Num(s, _), ..] => self.low(f) && (!s.starts_with('-') || matches!(t, X::Num(n, _) if n == "-1") || self.low(t)), _ => false } } "min" | "max" | "sum" | "round" | "int" | "sorted" | "list" | "reversed" | "enumerate" | "zip" | "set" | "tuple" => a.iter().all(|x| x.0.is_some() || !matches!(x.1, X::Call(..)) && self.low(&x.1) || matches!(&x.1, X::Call(..)) && self.low(&x.1)), _ => false },
                },
                X::Dot(o, m) => match self.module(o) {
                    Some("Math" | "math") => m != "random" && !matches!(m.as_str(), "sin" | "cos" | "log") && a.iter().all(|x| self.low(&x.1)),
                    Some("random") => a.iter().all(|x| self.low(&x.1)),
                    _ => matches!(m.as_str(), "count" | "charCodeAt" | "size") || matches!(m.as_str(), "slice" | "pop" | "shift" | "copy" | "filter") && self.low(o),
                },
                _ => false,
            },
            _ => false,
        }
    }

    // ---- going through the program ----
    pub fn learn(&mut self) {
        for round in 0..14 {
            self.new = false;
            self.weak = round > 3;
            for k in 0..self.funs.len() {
                self.cur = k;
                let f = self.funs[k].f.clone();
                if round == 5 && k > 0 && !self.funs[k].called {
                    for p in &f.inputs { self.is_neg(format!("{}:{}", k, p.name)) }
                }
                for p in &f.inputs {
                    let t = self.kind(&p.kind);
                    self.add_var(k, &p.name, &t);
                    if let Some(r) = &p.ready {
                        let t = self.ty(r);
                        self.add_var(k, &p.name, &t);
                        if !self.low(r) && *r != X::None { self.is_neg(format!("{}:{}", k, p.name)) }
                    }
                }
                // def __eq__(self, other):  the other one is the same kind of thing
                if let (Some(c), 3, [p], "__eq__" | "__lt__" | "__add__" | "__sub__") = (self.funs[k].class, round, &f.inputs[..], f.name.as_str()) { if self.funs[k].kinds.get(&p.name).map_or(true, |t| *t == T::Unk) { self.add_var(k, &p.name, &T::Obj(c)) } }
                let t = self.kind(&f.gives);
                let t = match t { T::List(t) if self.funs[k].yields => *t, t => t };
                self.gives(k, &t);
                self.learn_b(&f.body);
            }
            self.cur = 0;
            if !self.new && round > 5 {
                break;
            }
        }
    }
    fn gives(&mut self, k: usize, t: &T) {
        let was = self.funs[k].gives.clone();
        let now = self.mix(&was, t);
        if now != was {
            self.new = true;
            self.funs[k].gives = now;
        }
    }
    fn learn_b(&mut self, b: &[S]) {
        for s in b {
            self.learn_s(s);
        }
    }
    fn learn_s(&mut self, s: &S) {
        match &s.d {
            D::Set(ts, v) => {
                self.learn_x(v);
                let t = self.ty(v);
                let low = self.low(v);
                for x in ts {
                    if let X::At(a, i) = x { self.learn_x(a); self.learn_x(i) }
                    self.auto(x, v);
                    if t != T::Fn { self.bind(x, &t, low) }
                    // what the name turns out to hold is what the function gives
                    if let (X::Var(_), X::Call(f, _)) = (x, v) {
                        if let X::Var(f) = &**f {
                            if let Some(k) = self.fun_at.get(f).copied().filter(|k| !self.funs[*k].yields) {
                                let t = self.ty(x);
                                if matches!(t, T::List(_) | T::Dict(..)) { self.gives(k, &t) }
                            }
                        }
                    }
                }
            }
            D::Kind(x, k, v) => {
                let t = self.kind(k);
                self.refine(x, &t);
                if let Some(v) = v {
                    self.learn_x(v);
                    self.auto(x, v);
                    let t = self.ty(v);
                    let low = self.low(v);
                    self.bind(x, &t, low);
                }
            }
            D::Op(a, o, b) => {
                self.learn_x(b);
                let e = X::Bin(o.clone(), Box::new(a.clone()), Box::new(b.clone()));
                let t = if matches!(self.ty(a), T::List(_)) && o == "+" { let t = self.ty(b); let t = self.elem(&t); lst(t) } else { self.ty(&e) };
                let low = o != "-" && self.low(b);
                self.bind(a, &t, low);
                if o == "-" || o == "/" { self.hint(b, &T::Real) }
            }
            D::Do(x) | D::Raise(Some(x)) => self.learn_x(x),
            D::Yield(x) | D::Give(Some(x)) => {
                self.learn_x(x);
                let t = self.ty(x);
                let k = self.cur;
                if self.back.is_none() && (k > 0) {
                    self.gives(k, &t);
                    if !self.low(x) { let n = self.funs[k].f.name.clone(); self.is_neg(format!("fn:{}", n)) }
                    if let X::Var(_) = x { let g = self.funs[k].gives.clone(); if !self.funs[k].yields && matches!(g, T::List(_) | T::Dict(..)) { self.refine(x, &g) } }
                }
            }
            D::Give(None) => {}
            D::If(a, e) => {
                for (c, b) in a { self.learn_x(c); self.learn_b(b) }
                if let Some(b) = e { self.learn_b(b) }
            }
            D::While(c, b) | D::DoWhile(b, c) => { self.learn_x(c); self.learn_b(b) }
            D::For(t, l, b) => {
                self.learn_x(l);
                let lt = self.ty(l);
                if let (T::Text, X::Var(n)) = (&lt, t) { self.chars.insert(n.clone()); }
                let one = self.elem(&lt);
                let low = self.low(l);
                self.bind(t, &one, low);
                self.learn_b(b);
            }
            D::Pick(x, a, e) => {
                self.learn_x(x);
                for (c, b) in a { if let Some(c) = c.first() { let t = self.ty(c); self.hint(x, &t) } self.learn_b(b) }
                if let Some(b) = e { self.learn_b(b) }
            }
            D::Try(a, c, e) => {
                self.learn_b(a);
                for (_, e, b) in c {
                    let n = self.over.len();
                    if let Some(e) = e { self.over.push(Here { name: e.clone(), t: T::Text, code: "problem".into(), off: 0, low: true }) }
                    self.learn_b(b);
                    self.over.truncate(n);
                }
                if let Some(b) = e { self.learn_b(b) }
            }
            D::With(x, n, b) => {
                self.learn_x(x);
                let t = self.ty(x);
                if let Some(n) = n { self.refine(n, &t) }
                self.learn_b(b);
            }
            D::Must(a, b) => { self.learn_x(a); if let Some(b) = b { self.learn_x(b) } }
            D::Del(v) => v.iter().for_each(|x| self.learn_x(x)),
            _ => {}
        }
    }
    fn is_dict(&mut self, a: &X) {
        self.refine(a, &T::Dict(Box::new(T::Text), Box::new(T::Unk)));
    }
    // counts = defaultdict(int)
    fn auto(&mut self, x: &X, v: &X) {
        let n = match x { X::Var(n) | X::Dot(_, n) => n.clone(), _ => return };
        let X::Call(f, a) = v else { return };
        let m = match &**f { X::Var(n) => self.known(n), X::Dot(o, m) => self.module(o).map(|o| (o.to_string(), m.clone())), _ => None };
        if let Some((m, w)) = m {
            if m == "collections" && w == "Counter" { self.autos.insert(n, 'c'); }
            else if m == "collections" && w == "defaultdict" { self.autos.insert(n, match a.first().map(|x| word(&x.1)) { Some("int" | "float") => 'i', Some("list") => 'l', Some("str") => 't', Some("set") => 's', _ => '?' }); }
        }
    }
    // a name nobody has said anything about yet, used like this
    fn hint(&mut self, e: &X, t: &T) {
        if self.weak && matches!(t, T::Real | T::Int | T::Float | T::Text | T::Bool) && matches!(e, X::Var(_) | X::Dot(..) | X::At(..)) && self.ty(e) == T::Unk {
            let t = if num(t) { T::Real } else { t.clone() };
            self.refine(e, &t);
            if let X::Var(n) = e { let k = format!("{}:{}", self.home(n), n); if num(&t) { self.is_neg(k) } }
        }
    }
    pub fn take_in(&mut self, k: usize, a: &[(Option<String>, X)]) {
        self.funs[k].called = true;
        let ins = self.funs[k].f.inputs.clone();
        for (i, (n, x)) in a.iter().enumerate() {
            let p = match n { Some(n) => ins.iter().find(|p| p.name == *n), None => ins.get(i) };
            let Some(p) = p else { continue };
            if matches!(x, X::Spread(_)) || p.rest > 0 { continue }
            let t = self.ty(x);
            if t == T::Fn { continue }
            let low = self.low(x);
            self.add_var(k, &p.name, &t);
            if !low { self.is_neg(format!("{}:{}", k, p.name)) }
            // what the function puts in the list is in our list too
            let back = self.funs[k].kinds.get(&p.name).cloned().unwrap_or(T::Unk);
            if matches!(back, T::List(_) | T::Dict(..)) && matches!(t, T::List(_) | T::Dict(..)) { self.refine(x, &back) }
        }
    }
    fn learn_f(&mut self, f: &X, ins: &[T]) {
        match f {
            X::Fun(p, b) => {
                let n = self.over.len();
                for (i, p) in p.iter().enumerate() {
                    self.over.push(Here { name: p.name.clone(), t: ins.get(i).cloned().unwrap_or(T::Unk), code: String::new(), off: 0, low: false });
                }
                match &**b {
                    Body::One(x) => self.learn_x(x),
                    Body::Many(b) => {
                        let was = self.back.replace(Default::default());
                        self.learn_b(b);
                        self.back = was;
                    }
                }
                self.over.truncate(n);
            }
            X::Var(n) => if let Some(k) = self.fun_at.get(n).copied() {
                self.funs[k].called = true;
                if let (Some(p), Some(t)) = (self.funs[k].f.inputs.first().map(|p| p.name.clone()), ins.first()) {
                    self.add_var(k, &p, t);
                    self.is_neg(format!("{}:{}", k, p));
                }
            },
            _ => {}
        }
    }
    pub fn learn_x(&mut self, e: &X) {
        match e {
            X::Each(_, out, val, rounds) => {
                let from = self.over.len();
                for (t, l, c) in rounds {
                    self.learn_x(l);
                    let lt = self.ty(l);
                    let one = self.elem(&lt);
                    let low = self.low(l);
                    if let (T::Text, X::Var(n)) = (&lt, t) { self.chars.insert(n.clone()); }
                    self.enter(t, &one, low);
                    c.iter().for_each(|x| self.learn_x(x));
                }
                self.learn_x(out);
                if let Some(v) = val { self.learn_x(v) }
                self.over.truncate(from);
            }
            X::Fun(..) => self.learn_f(e, &[]),
            X::New(f, a) => {
                a.iter().for_each(|x| self.learn_x(&x.1));
                if let X::Var(v) = &**f {
                    if let Some(c) = self.class_at.get(v).copied() { self.born(c, a) }
                }
            }
            X::Call(f, a) => {
                let ts: Vec<T> = a.iter().map(|x| if matches!(x.1, X::Fun(..)) { T::Fn } else { self.learn_x(&x.1); self.ty(&x.1) }).collect();
                let n = if self.js { T::Real } else { T::Int };
                match &**f {
                    X::Var(v) => {
                        if let Some(k) = self.fun_at.get(v).copied() {
                            self.take_in(k, a);
                        } else if let Some(c) = self.class_at.get(v).copied() {
                            self.born(c, a);
                        } else if matches!(v.as_str(), "map" | "filter") && a.len() > 1 {
                            let e = self.elem(&ts[1]);
                            self.learn_f(&a[0].1, &[e]);
                        } else if let Some((_, x)) = a.iter().find(|x| x.0.as_deref() == Some("key")) {
                            let e = self.elem(&ts[0]);
                            self.learn_f(x, &[e]);
                        } else if v == "delete" {
                        }
                    }
                    X::Dot(o, m) => {
                        self.learn_x(o);
                        if let X::Call(s, _) = &**o {
                            if is_var(s, "super") {
                                let c = self.funs[self.cur].class.and_then(|c| self.classes[c].base);
                                if let Some(b) = c { if m == "__init__" { self.born(b, a) } else if let Some(k) = self.method(b, m) { self.take_in(k, a) } }
                                return;
                            }
                        }
                        if self.module(o) == Some("Object") && matches!(m.as_str(), "keys" | "values" | "entries") && matches!(ts.first(), Some(T::Rec(_))) { self.is_dict(&a[0].1) }
                        if self.module(o).is_some() {
                            if let Some(X::Fun(..)) = a.get(1).map(|x| &x.1) {
                                let e = self.elem(&ts[0]);
                                self.learn_f(&a[1].1, &[e, n]);
                            }
                            return;
                        }
                        let t = self.plain_t(o);
                        if let T::Obj(c) = t {
                            if let Some(k) = self.method(c, m) { self.take_in(k, a) }
                            for i in 0..self.classes.len() { if i != c && self.is_base(i, c) { if let Some(k) = self.classes[i].funs.get(m).copied() { self.take_in(k, a) } } }
                            return;
                        }
                        if matches!(t, T::Rec(_)) && matches!(m.as_str(), "items" | "keys" | "values") { self.is_dict(o) }
                        let e = self.elem(&t);
                        let low = a.first().map_or(true, |x| self.low(&x.1));
                        match m.as_str() {
                            "append" | "push" | "unshift" | "appendleft" => { if !low { self.soil(o) } for t in &ts { if *t != T::Unk { self.refine(o, &lst(t.clone())) } } }
                            "add" if !matches!(t, T::List(_)) => if let Some(t) = ts.first() { self.refine(o, &T::Set(Box::new(t.clone()))) },
                            "insert" => if let Some(t) = ts.get(1) { self.refine(o, &lst(t.clone())) },
                            "extend" => if let Some(t) = ts.first() { let t = self.elem(t); self.refine(o, &lst(t)) },
                            "set" if ts.len() == 2 => { if !self.low(&a[1].1) { self.soil(o) } self.refine(o, &T::Dict(Box::new(ts[0].clone()), Box::new(ts[1].clone()))) }
                            "setdefault" if ts.len() == 2 => self.refine(o, &T::Dict(Box::new(ts[0].clone()), Box::new(ts[1].clone()))),
                            "update" => if let Some(t) = ts.first() { self.refine(o, t) },
                            "map" | "filter" | "forEach" | "some" | "every" | "find" | "findIndex" | "flatMap" => if let (Some(f), T::Dict(k, v)) = (a.first(), &t) { self.learn_f(&f.1, &[(**v).clone(), (**k).clone()]) } else if let Some(f) = a.first() { self.learn_f(&f.1, &[e, n, t.clone()]) },
                            "sort" => match a.first() { Some((None, f)) => self.learn_f(f, &[e.clone(), e]), Some((_, f)) => self.learn_f(f, &[e]), _ => {} },
                            "reduce" if !a.is_empty() => {
                                let t = self.ty(&X::Call(f.clone(), a.clone()));
                                self.learn_f(&a[0].1, &[t, e, n]);
                            }
                            "trim" | "toUpperCase" | "toLowerCase" | "split" | "strip" | "upper" | "lower" | "startsWith" | "startswith" => self.hint(o, &T::Text),
                            _ => {}
                        }
                        if t == T::Unk && matches!(&**o, X::Var(_) | X::Dot(..)) && !matches!(m.as_str(), "get" | "add" | "append" | "push" | "pop" | "remove" | "update" | "items" | "keys" | "values" | "find" | "map" | "filter" | "count" | "index" | "insert" | "clear" | "sort" | "text" | "json" | "status" | "send" | "read" | "write" | "close") {
                            let who: Vec<usize> = (0..self.classes.len()).filter(|c| self.classes[*c].funs.contains_key(m)).collect();
                            if let [c] = who[..] { self.refine(o, &T::Obj(c)) }
                        }
                    }
                    f => self.learn_x(f),
                }
            }
            X::Cmp(v, o) => {
                v.iter().for_each(|x| self.learn_x(x));
                if v.len() == 2 && matches!(o[0].as_str(), "in" | "not in") && matches!(self.ty(&v[1]), T::Rec(_)) && !matches!(v[0], X::Str(_)) { self.is_dict(&v[1]) }
                if v.len() == 2 && !matches!(o[0].as_str(), "in" | "not in") {
                    let (a, b) = (self.ty(&v[0]), self.ty(&v[1]));
                    self.hint(&v[0], &b);
                    self.hint(&v[1], &a);
                }
            }
            X::Bin(o, a, b) => {
                self.learn_x(a);
                self.learn_x(b);
                if matches!(o.as_str(), "-" | "/" | "**" | "//") {
                    self.hint(a, &T::Real);
                    self.hint(b, &T::Real);
                } else if matches!(o.as_str(), "*" | "%") && self.js || matches!((o.as_str(), &**b), ("*" | "%", X::Num(..))) {
                    self.hint(a, &T::Real);
                    self.hint(b, &T::Real);
                } else if o == "+" {
                    if num(&self.ty(a)) { self.hint(b, &T::Real) }
                    if num(&self.ty(b)) { self.hint(a, &T::Real) }
                }
            }
            X::At(a, i) => {
                self.learn_x(a);
                self.learn_x(i);
                // prices[name]:  then it's a dictionary, and not a thing with parts
                if matches!(self.ty(a), T::Rec(_)) && !matches!(**i, X::Str(_)) { self.is_dict(a) }
            }
            X::Fmt(b) => b.iter().for_each(|b| if let Bit::Val(x, l) = b { self.learn_x(x); if l.ends_with('f') { self.hint(x, &T::Real) } }),
            X::List(v) | X::Tuple(v) | X::Set(v) | X::And(v) | X::Or(v) => v.iter().for_each(|x| self.learn_x(x)),
            X::Dict(d) => d.iter().for_each(|(k, v)| { self.learn_x(k); self.learn_x(v) }),
            X::Un(_, a) | X::Dot(a, _) | X::Spread(a) => self.learn_x(a),
            X::Put(_, a, b) => { self.learn_x(a); self.learn_x(b) }
            X::If(a, b, c) => { self.learn_x(a); self.learn_x(b); self.learn_x(c) }
            X::Cut(a, b, c, d) => { self.learn_x(a); [b, c, d].iter().for_each(|x| if let Some(x) = x { self.learn_x(x) }) }
            _ => {}
        }
    }
    // a new thing is made:  Account("Sam", 5)
    fn born(&mut self, c: usize, a: &[(Option<String>, X)]) {
        let mut k = Some(c);
        while let Some(i) = k {
            if let Some(f) = self.classes[i].init {
                self.take_in(f, a);
                return;
            }
            if self.classes[i].plain {
                let ins = self.classes[i].inputs.clone();
                for (j, (n, x)) in a.iter().enumerate() {
                    let f = match n { Some(n) => Some(n.clone()), None => ins.get(j).map(|p| p.name.clone()) };
                    if let Some(f) = f { let t = self.ty(x); self.add_field(i, &f, &t); if !self.low(x) { self.is_neg(format!(".{}", f)) } }
                }
                return;
            }
            k = self.classes[i].base;
        }
    }
}
trait Fix {
    fn fix(self, n: &T) -> T;
}
impl Fix for T {
    // JavaScript has one kind of number
    fn fix(self, n: &T) -> T {
        if *n == T::Real && matches!(self, T::Int | T::Float) { T::Real } else { self }
    }
}
