// lakerek convert shop.py     lakerek convert shop.js     (and .ts)
// Turns a program from another language into Lakerek. convert_py.rs and convert_js.rs read it into the tree below,
// convert_kinds.rs works out what each name holds, and convert_write.rs writes the Lakerek.
// Anything that can't be turned safely stays as a note in its place. It never guesses.
use crate::{check_all, convert_js, convert_py, convert_web, convert_write, join_files, remap};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

// what a value is
#[derive(Clone, Debug, PartialEq)]
pub enum X {
    Num(String, bool), // its digits, and is it a decimal?
    Str(String),
    Fmt(Vec<Bit>), // f"{a} and {b}"
    Rx(String, String),
    Yes(bool),
    None,
    Me,
    Var(String),
    List(Vec<X>),
    Tuple(Vec<X>),
    Set(Vec<X>),
    Dict(Vec<(X, X)>),
    Un(&'static str, Box<X>),
    Bin(String, Box<X>, Box<X>),
    Cmp(Vec<X>, Vec<String>),
    And(Vec<X>),
    Or(Vec<X>),
    If(Box<X>, Box<X>, Box<X>), // the check, then, else
    Call(Box<X>, Vec<(Option<String>, X)>),
    New(Box<X>, Vec<(Option<String>, X)>),
    Dot(Box<X>, String),
    At(Box<X>, Box<X>),
    Cut(Box<X>, Option<Box<X>>, Option<Box<X>>, Option<Box<X>>),
    Fun(Vec<Par>, Box<Body>),
    Each(char, Box<X>, Option<Box<X>>, Vec<(X, X, Vec<X>)>), // [out for x in list if check]
    Put(String, Box<X>, Box<X>),
    Spread(Box<X>),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Bit {
    Say(String),
    Val(X, String), // and how it should look:  .2f
}
#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    One(X),
    Many(Vec<S>),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Par {
    pub name: String,
    pub kind: Kd,
    pub ready: Option<X>,
    pub rest: u8,
}
#[derive(Clone, Debug, PartialEq)]
pub struct S {
    pub line: usize,
    pub last: usize,
    pub d: D,
}
#[derive(Clone, Debug, PartialEq)]
pub enum D {
    Own(Vec<String>),    // let x
    Shared(Vec<String>), // global x
    Set(Vec<X>, X),
    Kind(X, Kd, Option<X>),
    Op(X, String, X),
    Do(X),
    If(Vec<(X, Vec<S>)>, Option<Vec<S>>),
    While(X, Vec<S>),
    DoWhile(Vec<S>, X),
    For(X, X, Vec<S>),
    Pick(X, Vec<(Vec<X>, Vec<S>)>, Option<Vec<S>>),
    Give(Option<X>),
    Yield(X),
    Stop,
    Skip,
    Pass,
    Fun(F),
    Class(Cl),
    Static(Box<D>),
    Shape(String, Vec<(String, Kd)>, Option<Kd>),
    Words(String, Vec<(String, X)>),
    Raise(Option<X>),
    Try(Vec<S>, Vec<(Vec<String>, Option<String>, Vec<S>)>, Option<Vec<S>>),
    With(X, Option<X>, Vec<S>),
    Import(Vec<(String, String, String)>), // from where, what, and its name here
    Del(Vec<X>),
    Must(X, Option<X>),
    Bad(String),
}
#[derive(Clone, Debug, PartialEq)]
pub struct F {
    pub name: String,
    pub inputs: Vec<Par>,
    pub gives: Kd,
    pub body: Vec<S>,
    pub said: Option<String>,
    pub marks: Vec<X>,
    pub line: usize,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Cl {
    pub name: String,
    pub on: Vec<X>,
    pub body: Vec<S>,
    pub said: Option<String>,
    pub marks: Vec<X>,
    pub line: usize,
}
// a kind the program says itself
#[derive(Clone, Debug, PartialEq)]
pub enum Kd {
    Any,
    Is(T),
    Named(String),
    List(Box<Kd>),
    Set(Box<Kd>),
    Dict(Box<Kd>, Box<Kd>),
    Maybe(Box<Kd>),
    Tup(Vec<Kd>),
}
// a kind as it's worked out
#[derive(Clone, Debug, PartialEq)]
pub enum T {
    Unk,
    Int,
    Float,
    Real, // a number, whole or not
    Text,
    Bool,
    Nil,
    List(Box<T>),
    Set(Box<T>),
    Tup(Vec<T>),
    Dict(Box<T>, Box<T>),
    Rec(Vec<(String, T)>),
    Obj(usize),
    Maybe(Box<T>),
    File,
    Reply, // what a web address answered
    Fn,
    Mix,
}

// the # notes of the program, by line
#[derive(Default, Debug)]
pub struct Notes {
    pub own: BTreeMap<usize, String>,
    pub tail: HashMap<usize, String>,
}
impl Notes {
    pub fn add(&mut self, line: usize, t: &str, after_code: bool) {
        if after_code { self.tail.insert(line, t.to_string()); } else { self.own.insert(line, t.to_string()); }
    }
}

// ---- walking through the tree ----
pub fn look_x(e: &X, f: &mut dyn FnMut(&X)) {
    f(e);
    let mut many = |v: &[X]| v.iter().for_each(|x| look_x(x, f));
    match e {
        X::List(v) | X::Tuple(v) | X::Set(v) | X::And(v) | X::Or(v) | X::Cmp(v, _) => many(v),
        X::Fmt(b) => b.iter().for_each(|b| if let Bit::Val(x, _) = b { look_x(x, f) }),
        X::Dict(d) => d.iter().for_each(|(k, v)| { look_x(k, f); look_x(v, f) }),
        X::Un(_, a) | X::Dot(a, _) | X::Spread(a) => look_x(a, f),
        X::Bin(_, a, b) | X::At(a, b) | X::Put(_, a, b) => { look_x(a, f); look_x(b, f) }
        X::If(a, b, c) => { look_x(a, f); look_x(b, f); look_x(c, f) }
        X::Call(a, v) | X::New(a, v) => { look_x(a, f); v.iter().for_each(|x| look_x(&x.1, f)) }
        X::Cut(a, b, c, d) => { look_x(a, f); [b, c, d].iter().for_each(|x| if let Some(x) = x { look_x(x, f) }) }
        X::Fun(p, b) => {
            p.iter().for_each(|p| if let Some(r) = &p.ready { look_x(r, f) });
            match &**b { Body::One(x) => look_x(x, f), Body::Many(b) => look_all(b, f) }
        }
        X::Each(_, a, b, r) => {
            look_x(a, f);
            if let Some(b) = b { look_x(b, f) }
            r.iter().for_each(|(t, l, c)| { look_x(t, f); look_x(l, f); c.iter().for_each(|x| look_x(x, f)) });
        }
        _ => {}
    }
}
// every value in these lines, also in the blocks inside them
pub fn look_all(b: &[S], f: &mut dyn FnMut(&X)) {
    each_s(b, &mut |s| look_line(s, f));
}
pub fn look_line(s: &S, f: &mut dyn FnMut(&X)) {
    fn d_x(d: &D, f: &mut dyn FnMut(&X)) {
        match d {
            D::Set(t, v) => { t.iter().for_each(|x| look_x(x, f)); look_x(v, f) }
            D::Kind(t, _, v) => { look_x(t, f); if let Some(v) = v { look_x(v, f) } }
            D::Op(a, _, b) => { look_x(a, f); look_x(b, f) }
            D::Do(x) | D::Yield(x) | D::While(x, _) | D::DoWhile(_, x) | D::Give(Some(x)) | D::Raise(Some(x)) => look_x(x, f),
            D::If(a, _) => a.iter().for_each(|x| look_x(&x.0, f)),
            D::For(a, b, _) => { look_x(a, f); look_x(b, f) }
            D::Pick(x, a, _) => { look_x(x, f); a.iter().for_each(|a| a.0.iter().for_each(|x| look_x(x, f))) }
            D::With(a, b, _) => { look_x(a, f); if let Some(b) = b { look_x(b, f) } }
            D::Del(v) => v.iter().for_each(|x| look_x(x, f)),
            D::Must(a, b) => { look_x(a, f); if let Some(b) = b { look_x(b, f) } }
            D::Static(d) => d_x(d, f),
            _ => {}
        }
    }
    d_x(&s.d, f)
}
// every line, also the ones inside blocks (but not inside other functions and classes)
pub fn each_s(b: &[S], f: &mut dyn FnMut(&S)) {
    for s in b {
        f(s);
        inner(s).into_iter().for_each(|b| each_s(b, f));
    }
}
pub fn inner(s: &S) -> Vec<&Vec<S>> {
    match &s.d {
        D::If(a, e) => a.iter().map(|x| &x.1).chain(e).collect(),
        D::While(_, b) | D::DoWhile(b, _) | D::For(_, _, b) | D::With(_, _, b) => vec![b],
        D::Pick(_, a, e) => a.iter().map(|x| &x.1).chain(e).collect(),
        D::Try(a, c, e) => std::iter::once(a).chain(c.iter().map(|x| &x.2)).chain(e).collect(),
        _ => vec![],
    }
}
pub fn any_x(b: &[S], f: &mut dyn FnMut(&X) -> bool) -> bool {
    let mut y = false;
    look_all(b, &mut |x| y |= f(x));
    y
}
// does anything in here give this name another value, or change the list in it?
pub fn changes(b: &[S], n: &str) -> bool {
    let is = |x: &X| { let mut y = false; if let X::Tuple(v) = x { y = v.iter().any(|x| *x == X::Var(n.into())) } y || *x == X::Var(n.into()) };
    let mut y = false;
    each_s(b, &mut |s| y |= match &s.d {
        D::Set(t, _) => t.iter().any(is),
        D::Kind(t, _, Some(_)) | D::Op(t, _, _) | D::For(t, _, _) => is(t),
        _ => false,
    });
    y || any_x(b, &mut |x| match x {
        X::Put(_, t, _) => is(t),
        X::Call(f, _) => matches!(&**f, X::Dot(a, m) if is(a) && matches!(m.as_str(), "push" | "pop" | "shift" | "unshift" | "splice" | "append" | "insert" | "remove" | "extend" | "clear" | "add" | "delete")),
        _ => false,
    })
}
// the same tree with some values swapped for others
pub fn swap_x(e: &X, f: &dyn Fn(&X) -> Option<X>) -> X {
    if let Some(x) = f(e) {
        return x;
    }
    let b = |x: &X| Box::new(swap_x(x, f));
    let v = |v: &[X]| v.iter().map(|x| swap_x(x, f)).collect::<Vec<_>>();
    let a = |v: &[(Option<String>, X)]| v.iter().map(|(n, x)| (n.clone(), swap_x(x, f))).collect::<Vec<_>>();
    match e {
        X::List(x) => X::List(v(x)),
        X::Tuple(x) => X::Tuple(v(x)),
        X::Set(x) => X::Set(v(x)),
        X::And(x) => X::And(v(x)),
        X::Or(x) => X::Or(v(x)),
        X::Cmp(x, o) => X::Cmp(v(x), o.clone()),
        X::Fmt(x) => X::Fmt(x.iter().map(|b| match b { Bit::Val(x, l) => Bit::Val(swap_x(x, f), l.clone()), b => b.clone() }).collect()),
        X::Dict(d) => X::Dict(d.iter().map(|(k, v)| (swap_x(k, f), swap_x(v, f))).collect()),
        X::Un(o, x) => X::Un(o, b(x)),
        X::Dot(x, n) => X::Dot(b(x), n.clone()),
        X::Spread(x) => X::Spread(b(x)),
        X::Bin(o, x, y) => X::Bin(o.clone(), b(x), b(y)),
        X::At(x, y) => X::At(b(x), b(y)),
        X::Put(o, x, y) => X::Put(o.clone(), b(x), b(y)),
        X::If(x, y, z) => X::If(b(x), b(y), b(z)),
        X::Call(x, y) => X::Call(b(x), a(y)),
        X::New(x, y) => X::New(b(x), a(y)),
        X::Cut(x, p, q, r) => X::Cut(b(x), p.as_ref().map(|x| b(x)), q.as_ref().map(|x| b(x)), r.as_ref().map(|x| b(x))),
        X::Fun(p, y) => X::Fun(p.clone(), Box::new(match &**y { Body::One(x) => Body::One(swap_x(x, f)), Body::Many(s) => Body::Many(swap_all(s, f)) })),
        X::Each(k, x, y, r) => X::Each(*k, b(x), y.as_ref().map(|x| b(x)), r.iter().map(|(t, l, c)| (swap_x(t, f), swap_x(l, f), v(c))).collect()),
        x => x.clone(),
    }
}
pub fn swap_all(b: &[S], f: &dyn Fn(&X) -> Option<X>) -> Vec<S> {
    let x = |x: &X| swap_x(x, f);
    let o = |x: &Option<X>| x.as_ref().map(|x| swap_x(x, f));
    let all = |b: &Vec<S>| swap_all(b, f);
    b.iter().map(|s| {
        let d = match &s.d {
            D::Set(t, v) => D::Set(t.iter().map(x).collect(), x(v)),
            D::Kind(t, k, v) => D::Kind(x(t), k.clone(), o(v)),
            D::Op(a, p, b) => D::Op(x(a), p.clone(), x(b)),
            D::Do(e) => D::Do(x(e)),
            D::Yield(e) => D::Yield(x(e)),
            D::Give(e) => D::Give(o(e)),
            D::Raise(e) => D::Raise(o(e)),
            D::Del(v) => D::Del(v.iter().map(x).collect()),
            D::Must(a, b) => D::Must(x(a), o(b)),
            D::If(a, e) => D::If(a.iter().map(|(c, b)| (x(c), all(b))).collect(), e.as_ref().map(all)),
            D::While(c, b) => D::While(x(c), all(b)),
            D::DoWhile(b, c) => D::DoWhile(all(b), x(c)),
            D::For(t, l, b) => D::For(x(t), x(l), all(b)),
            D::Pick(e, a, z) => D::Pick(x(e), a.iter().map(|(c, b)| (c.iter().map(x).collect(), all(b))).collect(), z.as_ref().map(all)),
            D::Try(a, c, e) => D::Try(all(a), c.iter().map(|(k, n, b)| (k.clone(), n.clone(), all(b))).collect(), e.as_ref().map(all)),
            D::With(e, n, b) => D::With(x(e), o(n), all(b)),
            D::Fun(g) => D::Fun(F { body: all(&g.body), ..g.clone() }),
            D::Class(c) => D::Class(Cl { body: all(&c.body), ..c.clone() }),
            D::Static(d) => D::Static(Box::new(swap_all(&[S { line: s.line, last: s.last, d: (**d).clone() }], f).remove(0).d)),
            d => d.clone(),
        };
        S { line: s.line, last: s.last, d }
    }).collect()
}

// ---- the command ----
#[derive(Default)]
pub struct Made {
    pub text: String,
    pub todo: Vec<(usize, usize, String)>, // from line, to line, why
    pub notes: Vec<(usize, String)>,       // worth a look
}

pub fn turn(src: &str, js: bool) -> Result<Made, (usize, String)> {
    let mut notes = Notes::default();
    let tree = if js { convert_js::read(src, &mut notes)? } else { convert_py::read(src, &mut notes)? };
    Ok({
        // the routes of a web server
        let (tree, said) = convert_web::routes(tree, js);
        let mut made = convert_write::write(tree, notes, src, js);
        // counting loops are written the one way:  loop 10  with  count
        let lines: Vec<String> = made.text.lines().map(String::from).collect();
        made.text = crate::counts::plain(&lines, &|_| true).into_iter().map(|l| l.1 + "\n").collect();
        made.notes.extend(said.into_iter().filter(|n| !made.todo.iter().any(|t| t.0 <= n.0 && n.0 <= t.1)).collect::<Vec<_>>());
        made
    })
}
fn plural(n: usize, w: &str) -> String {
    format!("{} {}{}", n, w, if n == 1 { "" } else { "s" })
}
// 3, 7 to 9 and 12
fn lines_said(v: &[(usize, usize)]) -> String {
    let t: Vec<String> = v.iter().map(|(a, b)| if a == b { a.to_string() } else { format!("{} to {}", a, b) }).collect();
    match t.len() { 0 => String::new(), 1 => t[0].clone(), n => format!("{} and {}", t[..n - 1].join(", "), t[n - 1]) }
}

pub fn run(file: &str, to: Option<&str>) -> Result<i32, String> {
    let path = PathBuf::from(file);
    let end = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if end == "css" {
        let src = std::fs::read_to_string(&path).map_err(|_| format!("I can't read the file `{}`.", file))?;
        let made = crate::looks::from_css(&src).map_err(|why| format!("I can't turn this file into Lakerek: {}.", why))?;
        let out = to.map_or_else(|| new_name(&path), PathBuf::from);
        if out.exists() {
            return Err(format!("`{}` is there already, and I never write over a file.\nWhat to do: use another name.", out.display()));
        }
        std::fs::write(&out, &made).map_err(|e| format!("Couldn't write {}: {}", out.display(), e))?;
        println!("Made {}", out.display());
        println!("  {} lines of CSS are {} lines of Lakerek now. To use it, write this in a page:  style \"{}\"", src.lines().count(), made.lines().count(), out.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
        return Ok(0);
    }
    let js = match end.as_str() {
        "py" | "pyw" => false,
        "js" | "mjs" | "cjs" | "ts" | "mts" | "cts" => true,
        "cs" | "rs" | "c" | "cpp" | "h" | "java" | "go" => {
            return Err(format!("I can turn Python, JavaScript and TypeScript into Lakerek, but not .{} files yet.\nWhat to do: keep that code and use it from Lakerek{}", end, if matches!(end.as_str(), "rs" | "c" | "cpp") { format!(", like:  import \"{}\"", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()) } else { ". See docs-moving-to-lakerek.md".into() }));
        }
        _ => return Err(format!("I can turn Python (.py), JavaScript (.js), TypeScript (.ts) and CSS (.css) files into Lakerek, but `{}` isn't one of those.", file)),
    };
    let src = std::fs::read_to_string(&path).map_err(|_| format!("I can't read the file `{}`.", file))?;
    let src = src.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let made = turn(&src, js).map_err(|(l, why)| format!("I can't read this program: line {} has something I don't know ({}).\nWhat to do: check that it runs in {}, then try again.", l, why, if js { "JavaScript" } else { "Python" }))?;
    let out = match to {
        Some(t) => {
            let p = PathBuf::from(t);
            if p.exists() {
                return Err(format!("`{}` is there already, and I never write over a file.\nWhat to do: use another name.", t));
            }
            p
        }
        None => new_name(&path),
    };
    std::fs::write(&out, &made.text).map_err(|e| format!("Couldn't write {}: {}", out.display(), e))?;
    let all = src.lines().enumerate().filter(|(_, l)| { let t = l.trim(); !t.is_empty() && !t.starts_with('#') && !t.starts_with("//") }).map(|(i, _)| i + 1).collect::<Vec<_>>();
    let left = all.iter().filter(|l| made.todo.iter().any(|t| t.0 <= **l && **l <= t.1)).count();
    println!("Made {}", out.display());
    println!("  {} of {} turned into Lakerek.", plural(all.len() - left, "line"), all.len());
    if !made.todo.is_empty() {
        println!("  {} for you to do by hand. Look for TODO in the file:", if left == 1 { "1 line is left".into() } else { format!("{} are left", plural(left, "line")) });
        for (a, b, why) in &made.todo {
            println!("    line {:<9} {}", lines_said(&[(*a, *b)]), why);
        }
    }
    let mut said: Vec<(String, Vec<(usize, usize)>)> = Vec::new();
    for (l, n) in &made.notes {
        match said.iter_mut().find(|s| s.0 == *n) { Some(s) => { if !s.1.contains(&(*l, *l)) { s.1.push((*l, *l)) } } None => said.push((n.clone(), vec![(*l, *l)])) }
    }
    if !said.is_empty() {
        println!("  Worth a look:");
        for (n, mut v) in said {
            v.sort();
            println!("    line{} {}: {}", if v.len() == 1 { "" } else { "s" }, lines_said(&v), n);
        }
    }
    let n = mistakes(&out, &made.text);
    match n {
        0 => println!("  Lakerek's own check finds no mistakes in it."),
        n => println!("  Lakerek's own check still finds {} in it. To see {}:  lakerek check {}", plural(n, "mistake"), if n == 1 { "it" } else { "them" }, out.display()),
    }
    if n == 0 && made.todo.is_empty() {
        println!("  Run both programs with the same input and compare what they do, before you use this one.");
    }
    Ok(if n == 0 && made.todo.is_empty() { 0 } else { 1 })
}
fn mistakes(path: &Path, text: &str) -> usize {
    match join_files(path, text) {
        Ok(j) => {
            let src = j.src.clone();
            remap(check_all(&src).0, &j).len()
        }
        Err(_) => 1,
    }
}
fn new_name(p: &Path) -> PathBuf {
    let first = p.with_extension("lak");
    if !first.exists() {
        return first;
    }
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    (2..).map(|n| p.with_file_name(format!("{}-{}.lak", stem, n))).find(|p| !p.exists()).unwrap()
}
