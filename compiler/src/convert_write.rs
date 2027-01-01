// lakerek convert: writes the Lakerek, line by line, the way a person would. A line it isn't sure of becomes a TODO note.
use crate::convert::*;
use crate::convert_kinds::*;
use std::collections::{HashMap, HashSet};

pub type C = (String, u8); // the code, and how tightly it holds together (0 loose, 9 one piece)
pub type Rr<T> = Result<T, String>;

// words that can't be a name in Lakerek, or that would be read as something else
const TAKEN: &[&str] = &["and", "as", "ask", "check", "else", "end", "expect", "false", "fixed", "function", "has", "if", "import", "is", "loop", "loopend", "no", "not", "or", "otherwise", "pause", "print", "return", "start", "thing", "true", "try", "wait", "when", "yes", "add", "remove", "item", "count", "me", "problem", "in", "to", "from", "by", "then", "unless", "until", "where", "while", "own", "shared", "private", "saved", "live", "nothing", "every", "some", "each", "only", "down", "newline", "pi", "quit", "skip", "give", "gives", "result", "list"];
// Lakerek words this file writes: a function of the program with the same name gets another one
const USED: &[&str] = &["count", "length", "trim", "upper", "lower", "split", "join", "replace", "starts", "ends", "find", "sum", "round", "floor", "ceiling", "abs", "sqrt", "min", "max", "power", "copy", "insert", "sorted", "sort", "reverse", "flipped", "backwards", "unique", "keys", "values", "json", "load", "save", "append", "readlines", "exists", "random", "pick", "shuffle", "code", "letter", "fill", "words", "capital", "titlecase", "left_pad", "right_pad", "middle", "modulo", "pop", "take", "first_where", "place_where", "look_up", "fetch", "env", "args", "files", "gcd", "factorial", "number", "text", "first", "last", "biggest", "smallest", "whole_part", "numbers_between", "letters_of", "is_number", "with_point", "put_words", "put_line", "exp", "ln", "log10", "sin", "cos", "tan", "seed", "delete_file", "make_folder", "read_things", "read_thing", "serve", "must", "fail", "refuse", "own", "circle", "box", "line", "write", "ball", "block", "cone", "tube", "triangle", "camera", "cube", "color", "window", "spin", "light", "fog"];

fn one(s: impl Into<String>) -> C {
    (s.into(), 9)
}
fn at_least(c: &C, p: u8) -> String {
    if c.1 < p { format!("({})", c.0) } else { c.0.clone() }
}
fn no<T>(s: impl Into<String>) -> Rr<T> {
    Err(s.into())
}
fn v(n: &str) -> X {
    X::Var(n.to_string())
}
fn b(x: X) -> Box<X> {
    Box::new(x)
}
fn n(k: i64) -> X {
    X::Num(k.to_string(), false)
}
fn call(f: &str, a: Vec<X>) -> X {
    X::Call(b(v(f)), a.into_iter().map(|x| (None, x)).collect())
}
fn whole(e: &X) -> Option<i64> {
    match e { X::Num(n, false) => n.parse().ok(), X::Un("-", x) => whole(x).map(|n| -n), _ => None }
}
// is this name used in here?
fn uses(e: &X, name: &str) -> bool {
    let mut y = false;
    look_x(e, &mut |x| y |= is_var(x, name));
    y
}
fn uses_b(b: &[S], name: &str) -> bool {
    any_x(b, &mut |x| is_var(x, name)) || { let mut y = false; each_s(b, &mut |s| if let D::Try(_, c, _) = &s.d { y |= c.iter().any(|c| c.1.as_deref() == Some(name)) }); y && false }
}
pub fn lit(s: &str) -> Rr<C> {
    if s.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\t')) {
        return no("a letter in this text that has no picture");
    }
    let plain = |s: &str, q: char| {
        let mut o = String::new();
        for c in s.chars() {
            match c { '\n' => o.push_str("\\n"), '\t' => o.push_str("\\t"), c if c == q => { o.push('\\'); o.push(c) } c => o.push(c) }
        }
        o
    };
    // does Lakerek read it back the same?  C:\new  is a place and  one\ntwo  has a new line in it
    let good = |body: &str, s: &str| !s.contains("\\\"") && !s.contains("\\'") && !s.ends_with('\\') && crate::new_lines(body.to_string()) == s;
    let braces = s.contains(['{', '}']);
    if !braces {
        let t = plain(s, '"');
        if good(&t, s) { return Ok(one(format!("\"{}\"", t))) }
    } else if !s.contains(['\'', '\n', '\t']) && good(s, s) {
        return Ok(one(format!("'{}'", s)));
    }
    // braces and other special letters: in pieces
    let mut out: Vec<String> = Vec::new();
    let mut now = String::new();
    let mut brace = false;
    let k: Vec<char> = s.chars().collect();
    let flush = |now: &mut String, brace: bool, out: &mut Vec<String>| -> Rr<()> {
        if now.is_empty() { return Ok(()) }
        let q = if brace { '\'' } else { '"' };
        let t = plain(now, q);
        if !good(&t, now) { return no("a text that Lakerek reads in another way") }
        out.push(format!("{}{}{}", q, t, q));
        now.clear();
        Ok(())
    };
    for (i, c) in k.iter().enumerate() {
        let odd = match c { '\n' => "newline", '\t' => "letter(9)", '\\' if matches!(k.get(i + 1), None | Some('n' | 't' | '"' | '\'' | '\\')) => "letter(92)", _ => "" };
        let is = matches!(c, '{' | '}');
        if is != brace || !odd.is_empty() { flush(&mut now, brace, &mut out)? }
        brace = is;
        if odd.is_empty() { now.push(*c) } else { out.push(odd.into()) }
    }
    flush(&mut now, brace, &mut out)?;
    Ok((out.join(" + "), if out.len() == 1 { 9 } else { 5 }))
}
// "...{x}..." with new lines in it. Lakerek takes  Total:\n  for a place on a computer, so that one goes in pieces
pub fn text_in_pieces(o: &str) -> String {
    let want = o.replace("\\\"", "\"").replace("\\n", "\n").replace("\\t", "\t");
    if crate::new_lines(o.to_string()) == want { return format!("\"{}\"", o) }
    let mut all: Vec<String> = Vec::new();
    for (i, t) in o.split("\\n").enumerate() {
        if i > 0 { all.push("newline".into()) }
        for (j, t) in t.split("\\t").enumerate() {
            if j > 0 { all.push("letter(9)".into()) }
            if !t.is_empty() { all.push(format!("\"{}\"", t)) }
        }
    }
    all.join(" + ")
}
// one piece of a text that's put together
#[derive(Clone, Debug)]
pub enum Pc {
    Say(String),
    Is(C, String, bool), // the code, its look, and is it text already?
}

pub fn write(tree: Vec<S>, notes: Notes, src: &str, js: bool) -> Made {
    // `sorted = sorted(names)` can't be: when a name of the program is also a word the Lakerek needs, it gets another name
    let mut avoid = HashSet::new();
    loop {
        let mut w = build(tree.clone(), Notes { own: notes.own.clone(), tail: notes.tail.clone() }, src, js, avoid.clone());
        w.learn();
        w.shapes();
        w.sent_texts();
        w.program();
        let funs: HashSet<String> = w.fun_at.keys().chain(w.class_at.keys()).map(|n| w.fun_name(n).to_lowercase()).collect();
        let more: Vec<String> = w.names.values().map(|n| n.to_lowercase()).filter(|n| !funs.contains(n) && crate::builtin(n).is_some() && calls(&w.made.text, n)).collect();
        // a thing's own function called `sum`, and the word sum
        let own = w.classes.iter().flat_map(|c| c.funs.keys()).map(|n| n.to_lowercase()).filter(|n| !w.avoid.contains(&format!(".{}", n)) && matches!(n.as_str(), "sum" | "join" | "biggest" | "smallest" | "upper" | "lower" | "trim" | "round" | "min" | "max" | "take" | "copy" | "unique" | "save" | "floor" | "abs" | "insert") && calls(&w.made.text, n)).map(|n| format!(".{}", n));
        let more: Vec<String> = more.into_iter().chain(own).collect();
        if more.is_empty() {
            return w.made;
        }
        avoid.extend(more);
    }
}
// is  name(  in here?
fn calls(text: &str, name: &str) -> bool {
    let what = format!("{}(", name);
    text.to_lowercase().match_indices(&what).any(|(i, _)| !text[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.'))
}

// ---- getting ready: small functions out of bigger ones, things that belong to a class, every name ----
fn is_main_check(e: &X) -> bool {
    matches!(e, X::Cmp(v, o) if o[0] == "==" && is_var(&v[0], "__name__"))
}
fn lift(b: &[S], out: &mut Vec<S>, known: &HashSet<String>, js: bool) -> Vec<S> {
    let mut mine = HashSet::new();
    names_in(b, js, &mut mine);
    let mut rest = Vec::new();
    for s in b {
        if let D::Fun(f) = &s.d {
            let mut own: HashSet<String> = f.inputs.iter().map(|p| p.name.clone()).collect();
            names_in(&f.body, js, &mut own);
            let bad = any_x(&f.body, &mut |x| matches!(x, X::Var(n) if !own.contains(n) && mine.contains(n)) || *x == X::Me);
            if !bad && !known.contains(&f.name) {
                let mut f = f.clone();
                f.body = lift(&f.body.clone(), out, known, js);
                out.push(S { d: D::Fun(f), ..s.clone() });
                continue;
            }
        }
        rest.push(s.clone());
    }
    rest
}
fn target_names(x: &X, out: &mut HashSet<String>) {
    match x {
        X::Var(n) => { out.insert(n.clone()); }
        X::Tuple(v) | X::List(v) => v.iter().for_each(|x| target_names(x, out)),
        X::Spread(x) => target_names(x, out),
        _ => {}
    }
}
// the names a function makes for itself
fn names_in(b: &[S], js: bool, out: &mut HashSet<String>) {
    let mut not = HashSet::new();
    each_s(b, &mut |s| match &s.d {
        D::Own(v) => out.extend(v.iter().cloned()),
        D::Shared(v) => not.extend(v.iter().cloned()),
        D::Set(t, _) if !js => t.iter().for_each(|x| target_names(x, out)),
        D::Kind(t, ..) | D::Op(t, ..) | D::For(t, ..) if !js => target_names(t, out),
        D::With(_, Some(t), _) => target_names(t, out),
        _ => {}
    });
    if js {
        look_all(b, &mut |x| if let X::Fun(_, body) = x { if let Body::Many(b) = &**body { each_s(b, &mut |s| if let D::Own(v) = &s.d { out.extend(v.iter().cloned()) }) } });
    }
    not.iter().for_each(|n| { out.remove(n); });
}
fn mark<'a>(f: &'a [X], n: &str) -> Option<&'a X> {
    f.iter().find(|m| word(m) == n)
}

// (name or "you")  on its own doesn't need its ( )
fn bare(c: &str) -> &str {
    let (mut deep, mut q) = (0, None);
    if !c.starts_with('(') || !c.ends_with(')') || !c.contains(" or ") { return c }
    for (i, k) in c.char_indices() {
        match (q, k) { (Some(x), y) if x == y => q = None, (Some(_), _) => {} (None, '"' | '\'') => q = Some(k), (None, '(') => deep += 1, (None, ')') => { deep -= 1; if deep == 0 && i + 1 < c.len() { return c } } _ => {} }
    }
    &c[1..c.len() - 1]
}
fn build(tree: Vec<S>, notes: Notes, src: &str, js: bool, avoid: HashSet<String>) -> W {
    // everything that belongs to a class and not to one of its things becomes a value or function of its own
    let mut flat: Vec<S> = Vec::new();
    let mut moved: Vec<(String, String)> = Vec::new();
    for s in tree {
        let mut s = s;
        if let D::If(a, None) = &s.d {
            if a.len() == 1 && is_main_check(&a[0].0) {
                flat.extend(a[0].1.clone());
                continue;
            }
        }
        if let D::Class(c) = &mut s.d {
            let data = mark(&c.marks, "dataclass").is_some() || c.on.iter().any(|x| matches!(word(x), "NamedTuple" | "TypedDict"));
            let set_on_me = |n: &str, c: &Cl| c.body.iter().any(|s| if let D::Fun(f) = &s.d { let me = f.inputs.first().map(|p| p.name.clone()).unwrap_or_default(); let mut y = false; each_s(&f.body, &mut |s| if let D::Set(t, _) = &s.d { y |= t.iter().any(|t| matches!(t, X::Dot(a, m) if m == n && (**a == X::Me || is_var(a, &me)))) } else if let D::Op(X::Dot(a, m), ..) = &s.d { y |= m == n && (**a == X::Me || is_var(a, &me)) }); y } else { false });
            let mut keep = Vec::new();
            let mut first = Vec::new();
            for m in std::mem::take(&mut c.body) {
                match &m.d {
                    D::Fun(f) if mark(&f.marks, "staticmethod").is_some() || mark(&f.marks, "classmethod").is_some() => {
                        let mut f = f.clone();
                        if mark(&f.marks, "classmethod").is_some() && !js {
                            let me = f.inputs.remove(0).name;
                            let to = v(&c.name);
                            f.body = swap_all(&f.body, &|x| is_var(x, &me).then(|| to.clone()));
                        }
                        moved.push((c.name.clone(), f.name.clone()));
                        f.name = format!("{}_{}", c.name, f.name);
                        f.marks.clear();
                        first.push((true, S { d: D::Fun(f), ..m }));
                    }
                    D::Static(d) => if let D::Kind(X::Var(name), k, x) = &**d {
                        moved.push((c.name.clone(), name.clone()));
                        let t = v(&format!("{}_{}", c.name, name));
                        first.push((false, S { line: m.line, last: m.last, d: match x { Some(x) => D::Kind(t, k.clone(), Some(x.clone())), None => D::Pass } }));
                    },
                    D::Set(t, x) if !js && t.len() == 1 && matches!(&t[0], X::Var(name) if !data && !set_on_me(name, c) && !name.starts_with("__")) => {
                        let X::Var(name) = &t[0] else { unreachable!() };
                        moved.push((c.name.clone(), name.clone()));
                        first.push((false, S { line: m.line, last: m.last, d: D::Set(vec![v(&format!("{}_{}", c.name, name))], x.clone()) }));
                    }
                    _ => keep.push(m),
                }
            }
            c.body = keep;
            let name = c.name.clone();
            flat.extend(first.iter().filter(|x| !x.0).map(|x| x.1.clone()));
            flat.push(s);
            flat.extend(first.into_iter().filter(|x| x.0).map(|x| x.1));
            let _ = name;
            continue;
        }
        flat.push(s);
    }
    if !moved.is_empty() {
        let swap = |x: &X| match x { X::Dot(a, m) => match &**a { X::Var(c) if moved.contains(&(c.clone(), m.clone())) => Some(v(&format!("{}_{}", c, m))), _ => None }, _ => None };
        flat = swap_all(&flat, &swap);
        for s in flat.iter_mut() {
            if let D::Class(c) = &mut s.d {
                let name = c.name.clone();
                for m in c.body.iter_mut() {
                    if let D::Fun(f) = &mut m.d {
                        let me = f.inputs.first().map(|p| p.name.clone()).filter(|_| !js);
                        f.body = swap_all(&f.body, &|x| match x { X::Dot(a, m) if (**a == X::Me || me.as_ref().map_or(false, |n| is_var(a, n))) && moved.contains(&(name.clone(), m.clone())) => Some(v(&format!("{}_{}", name, m))), _ => None });
                    }
                }
            }
        }
    }
    let top: HashSet<String> = flat.iter().filter_map(|s| match &s.d { D::Fun(f) => Some(f.name.clone()), D::Class(c) => Some(c.name.clone()), _ => None }).collect();
    let mut all: Vec<S> = Vec::new();
    for mut s in flat {
        if let D::Fun(f) = &mut s.d {
            let mut up = Vec::new();
            f.body = lift(&f.body.clone(), &mut up, &top, js);
            all.extend(up);
        }
        all.push(s);
    }

    let mut w = W {
        js,
        lines: src.lines().map(|l| l.to_string()).collect(),
        notes,
        funs: vec![],
        classes: vec![],
        fun_at: HashMap::new(),
        class_at: HashMap::new(),
        alias: HashMap::new(),
        cur: 0,
        over: vec![],
        neg: HashSet::new(),
        autos: HashMap::new(),
        mods: HashMap::new(),
        new: false,
        weak: false,
        ins: HashMap::new(),
        out: vec![],
        ind: 0,
        names: HashMap::new(),
        made: Made::default(),
        line: 1,
        shown: 0,
        tight: 0,
        seen: HashSet::new(),
        files: HashMap::new(),
        put: false,
        decimal: false,
        point_said: false,
        has_points: src.contains(" / ") || src.as_bytes().windows(3).any(|w| w[0].is_ascii_digit() && w[1] == b'.' && w[2].is_ascii_digit()),
        chars: HashSet::new(),
        enums: HashMap::new(),
        recs: vec![],
        avoid,
        back: None,
        route: None,
        caught: vec![],
        fresh: 0,
    };
    each_s(&all, &mut |s| if let D::Import(v) = &s.d {
        for (m, what, a) in v {
            let m = m.trim_start_matches("node:");
            let (m, what) = if m == "datetime" && matches!(what.as_str(), "datetime" | "date") { (format!("datetime.{}", what), String::new()) } else { (m.to_string(), what.clone()) };
            let what = if m == "fs" && what == "promises" || m == "fs/promises" && what.is_empty() { String::new() } else { what };
            let m = if m == "fs/promises" { "fs".into() } else { m };
            w.mods.insert(a.split('.').next().unwrap_or("").to_string(), (if what.is_empty() && a.contains('.') { a.split('.').next().unwrap_or("").to_string() } else { m }, what));
        }
    });
    let mut main = F { name: String::new(), inputs: vec![], gives: Kd::Any, body: vec![], said: None, marks: vec![], line: 1 };
    let new = |f: F, class: Option<usize>, js: bool| {
        let mut locals: HashSet<String> = f.inputs.iter().map(|p| p.name.clone()).collect();
        names_in(&f.body, js, &mut locals);
        let mut shared = HashSet::new();
        each_s(&f.body, &mut |s| if let D::Shared(v) = &s.d { shared.extend(v.iter().cloned()) });
        if js {
            each_s(&f.body, &mut |s| match &s.d { D::Set(t, _) => t.iter().for_each(|x| target_names(x, &mut shared)), D::Op(t, ..) => target_names(t, &mut shared), _ => {} });
            shared.retain(|n| !locals.contains(n));
        }
        let mut yields = false;
        each_s(&f.body, &mut |s| yields |= matches!(s.d, D::Yield(_)));
        let prop = mark(&f.marks, "property").is_some() || mark(&f.marks, "cached_property").is_some();
        Fun { f, class, locals, shared, kinds: HashMap::new(), gives: T::Unk, prop, called: false, yields }
    };
    w.funs.push(new(main.clone(), None, js));
    for s in &all {
        match &s.d {
            D::Fun(f) if !w.fun_at.contains_key(&f.name) => {
                w.fun_at.insert(f.name.clone(), w.funs.len());
                w.funs.push(new(f.clone(), None, js));
            }
            D::Class(c) => {
                let at = w.classes.len();
                w.class_at.insert(c.name.clone(), at);
                let base = c.on.iter().find_map(|x| w.class_at.get(word(x)).copied().filter(|k| *k != at));
                let problem = c.on.iter().any(|x| PROBLEMS.contains(&word(x)) || word(x).ends_with("Error")) || base.map_or(false, |k: usize| w.classes[k].problem);
                let data = mark(&c.marks, "dataclass").is_some() || c.on.iter().any(|x| matches!(word(x), "NamedTuple" | "TypedDict"));
                let mut k = Cls { c: c.clone(), base, fields: vec![], ready: HashMap::new(), funs: HashMap::new(), make: vec![], simple: true, problem, poly: false, init: None, inputs: vec![], plain: data };
                for m in &c.body {
                    match &m.d {
                        D::Kind(X::Var(n), kd, x) => {
                            let x = match x { Some(X::Call(f, a)) if word(f) == "field" => a.iter().find_map(|(n, x)| match (n.as_deref(), x) { (Some("default"), x) => Some(x.clone()), (Some("default_factory"), X::Var(l)) => Some(if l == "list" || l == "set" { X::List(vec![]) } else { X::Dict(vec![]) }), _ => None }), x => x.clone() };
                            k.fields.push((n.clone(), T::Unk));
                            if data { k.inputs.push(Par { name: n.clone(), kind: kd.clone(), ready: x.clone(), rest: 0 }) }
                            if let Some(x) = x { k.ready.insert(n.clone(), x); }
                        }
                        D::Set(t, x) if matches!(t[0], X::Var(_)) => {
                            let X::Var(n) = &t[0] else { unreachable!() };
                            k.fields.push((n.clone(), T::Unk));
                            k.ready.insert(n.clone(), x.clone());
                        }
                        D::Fun(f) => {
                            let mut f = f.clone();
                            if !js && !f.inputs.is_empty() {
                                let me = f.inputs.remove(0).name;
                                f.body = swap_all(&f.body, &|x| is_var(x, &me).then_some(X::Me));
                            }
                            // constructor(private name: string)
                            let mut first = Vec::new();
                            for p in f.inputs.iter_mut().filter(|p| p.name.ends_with('\u{1}')) {
                                p.name.pop();
                                first.push(S { line: f.line, last: f.line, d: D::Set(vec![X::Dot(b(X::Me), p.name.clone())], v(&p.name)) });
                            }
                            first.extend(std::mem::take(&mut f.body));
                            f.body = first;
                            each_s(&f.body, &mut |s| {
                                let mut see = |x: &X| if let X::Dot(a, n) = x { if **a == X::Me && !k.fields.iter().any(|f| f.0 == *n) { k.fields.push((n.clone(), T::Unk)) } };
                                match &s.d { D::Set(t, _) => t.iter().for_each(|x| match x { X::Tuple(v) => v.iter().for_each(&mut see), x => see(x) }), D::Kind(t, ..) => see(t), _ => {} }
                            });
                            if let Some(b) = base { k.fields.retain(|f| w.field(b, &f.0).is_none()) }
                            let i = w.funs.len();
                            if f.name == "__init__" { k.init = Some(i); k.inputs = f.inputs.clone(); }
                            k.funs.insert(if mark(&f.marks, "setter").is_some() { format!("{}=", f.name) } else { f.name.clone() }, i);
                            w.funs.push(new(f, Some(at), js));
                        }
                        _ => {}
                    }
                }
                w.classes.push(k);
                w.makes(at);
            }
            D::Shape(name, parts, None) => {
                let at = w.classes.len();
                w.class_at.insert(name.clone(), at);
                let inputs = parts.iter().map(|(n, k)| Par { name: n.clone(), kind: k.clone(), ready: None, rest: 0 }).collect();
                let c = Cl { name: name.clone(), on: vec![], body: vec![], said: None, marks: vec![], line: s.line };
                w.classes.push(Cls { c, base: None, fields: parts.iter().map(|p| (p.0.clone(), T::Unk)).collect(), ready: HashMap::new(), funs: HashMap::new(), make: vec![], simple: true, problem: false, poly: false, init: None, inputs, plain: true });
            }
            D::Shape(name, _, Some(k)) => { w.alias.insert(name.clone(), k.clone()); }
            // the words of an enum are texts or numbers
            D::Words(name, v) => { let t = if v.iter().all(|x| matches!(x.1, X::Str(_))) { T::Text } else { T::Real }; w.enums.insert(name.clone(), t.clone()); w.alias.insert(name.clone(), Kd::Is(t)); }
            _ => {}
        }
    }
    // what the parts of a class say about themselves
    for c in 0..w.classes.len() {
        for p in w.classes[c].inputs.clone() {
            if w.classes[c].plain { let t = w.kind(&p.kind); w.add_field(c, &p.name, &t); if let Some(x) = &p.ready { let t = w.ty(x); w.add_field(c, &p.name, &t) } }
        }
        for m in w.classes[c].c.body.clone() {
            match &m.d {
                D::Kind(X::Var(n), k, x) => { let t = w.kind(k); w.add_field(c, n, &t); if let Some(x) = x { let t = w.ty(x); w.add_field(c, n, &t); if !w.low(x) { w.neg.insert(format!(".{}", n)); } } }
                D::Set(t, x) => if let X::Var(n) = &t[0] { let t = w.ty(x); w.add_field(c, n, &t) },
                _ => {}
            }
        }
    }
    main.body = all;
    let locals = { let mut l = HashSet::new(); names_in(&main.body, js, &mut l); if js { each_s(&main.body, &mut |s| if let D::Set(t, _) = &s.d { t.iter().for_each(|x| target_names(x, &mut l)) }) } l };
    w.funs[0].f = main;
    w.funs[0].locals = locals;
    // names a function makes without saying so belong to the program
    for k in 1..w.funs.len() {
        let mine: Vec<String> = w.funs[k].shared.iter().cloned().collect();
        w.funs[0].locals.extend(mine);
    }
    w.name_all();
    w.put = any_x(&w.funs[0].f.body, &mut |x| w.is_put(x)) || w.funs.iter().any(|f| any_x(&f.f.body, &mut |x| w.is_put(x)));
    w
}

impl W {
    fn is_put(&self, x: &X) -> bool {
        match x {
            X::Call(f, a) => match &**f {
                X::Var(n) if n == "print" && !self.js => a.iter().any(|(n, x)| n.as_deref() == Some("end") && !matches!(x, X::Str(s) if s.ends_with('\n'))),
                X::Dot(o, m) if m == "write" => self.module(o) == Some("process.stdout") && !matches!(a.first(), Some((_, X::Str(s))) if s.ends_with('\n')) && !matches!(a.first(), Some((_, X::Fmt(b))) if matches!(b.last(), Some(Bit::Say(s)) if s.ends_with('\n'))),
                _ => false,
            },
            _ => false,
        }
    }
    // is the constructor only  self.name = name  and ready-made values?
    fn makes(&mut self, c: usize) {
        let Some(i) = self.classes[c].init else {
            // it uses the constructor of the thing it's built on
            if let Some(b) = self.classes[c].base {
                self.classes[c].inputs = self.classes[b].inputs.clone();
                self.classes[c].make = self.classes[b].make.clone();
                self.classes[c].simple = self.classes[b].simple;
            }
            let more: Vec<(String, From)> = self.classes[c].fields.iter().filter_map(|f| self.classes[c].ready.get(&f.0).map(|x| (f.0.clone(), From::Fixed(x.clone())))).collect();
            self.classes[c].make.extend(more);
            return;
        };
        let f = self.funs[i].f.clone();
        let mut make: Vec<(String, From)> = Vec::new();
        let fixed = |x: &X| -> bool {
            fn ok(x: &X) -> bool { match x { X::Num(..) | X::Str(_) | X::Yes(_) | X::None => true, X::List(v) => v.iter().all(ok), X::Dict(d) => d.is_empty(), X::New(f, a) => a.is_empty() && matches!(word(f), "Map" | "Set"), X::Call(f, a) => a.is_empty() && matches!(word(f), "set" | "list" | "dict") || word(f) == "defaultdict", _ => false } }
            ok(x)
        };
        let mut simple = f.inputs.iter().all(|p| p.rest == 0);
        for s in &f.body {
            let (t, x) = match &s.d {
                D::Set(t, x) if t.len() == 1 => (&t[0], x),
                D::Kind(t, _, Some(x)) => (t, x),
                D::Do(X::Call(g, a)) => match (&**g, self.classes[c].base) {
                    (X::Dot(o, m), Some(b)) if m == "__init__" && matches!(&**o, X::Call(s, _) if is_var(s, "super")) && self.classes[b].simple => {
                        let ins = self.classes[b].inputs.clone();
                        for (name, from) in self.classes[b].make.clone() {
                            let from = match from {
                                From::In(p) => {
                                    let k = ins.iter().position(|i| i.name == p);
                                    let given = a.iter().find(|x| x.0.as_ref() == Some(&p)).or_else(|| k.and_then(|k| a.get(k)).filter(|x| x.0.is_none())).map(|x| x.1.clone());
                                    match given {
                                        Some(X::Var(n)) if f.inputs.iter().any(|i| i.name == n) => From::In(n),
                                        Some(x) if fixed(&x) => From::Fixed(x),
                                        Some(_) => { simple = false; continue }
                                        None => match k.and_then(|k| ins[k].ready.clone()) { Some(x) => From::Fixed(x), None => { simple = false; continue } },
                                    }
                                }
                                f => f,
                            };
                            make.push((name, from));
                        }
                        continue;
                    }
                    _ => { simple = false; break }
                },
                D::Pass | D::Own(_) => continue,
                _ => { simple = false; break }
            };
            match (t, x) {
                (X::Dot(a, n), X::Var(p)) if **a == X::Me && f.inputs.iter().any(|i| i.name == *p) => {
                    make.retain(|m| m.0 != *n);
                    make.push((n.clone(), From::In(p.clone())))
                }
                // self.tags = tags or []
                (X::Dot(a, n), X::Or(o)) if **a == X::Me && o.len() == 2 && matches!(&o[0], X::Var(p) if f.inputs.iter().any(|i| i.name == *p && i.ready == Some(X::None))) && fixed(&o[1]) => {
                    let X::Var(p) = &o[0] else { unreachable!() };
                    let k = self.classes[c].inputs.iter().position(|i| i.name == *p).unwrap();
                    self.classes[c].inputs[k].ready = Some(o[1].clone());
                    self.funs[i].f.inputs[k].ready = Some(o[1].clone());
                    make.push((n.clone(), From::In(p.clone())))
                }
                (X::Dot(a, n), x) if **a == X::Me && fixed(x) => { make.retain(|m| m.0 != *n); make.push((n.clone(), From::Fixed(x.clone()))) }
                _ => { simple = false; break }
            }
        }
        for (n, x) in self.classes[c].ready.clone() {
            if !make.iter().any(|m| m.0 == n) { make.push((n, From::Fixed(x))) }
        }
        // every input has to end up in one part
        simple &= f.inputs.iter().all(|p| make.iter().filter(|m| matches!(&m.1, From::In(n) if *n == p.name)).count() == 1);
        self.classes[c].simple = simple;
        if simple {
            // inputs first, in their own order
            let mut own: Vec<(String, T)> = Vec::new();
            for p in &f.inputs { if let Some(m) = make.iter().find(|m| matches!(&m.1, From::In(n) if *n == p.name)) { if let Some(f) = self.classes[c].fields.iter().find(|f| f.0 == m.0) { own.push(f.clone()) } } }
            for f in &self.classes[c].fields { if !own.iter().any(|o| o.0 == f.0) { own.push(f.clone()) } }
            self.classes[c].fields = own;
        }
        self.classes[c].make = make;
    }
    fn name_all(&mut self) {
        let clean = |s: &str| {
            let t = s.trim_start_matches(['_', '$', '#']).trim_end_matches('_').replace('$', "_");
            if t.is_empty() { "other".to_string() } else if t.starts_with(|c: char| c.is_ascii_digit()) { format!("n{}", t) } else { t }
        };
        let mut taken: HashMap<String, String> = HashMap::new();
        let mut names = HashMap::new();
        let mut give = |s: &str, bad: &dyn Fn(&str) -> bool, what: &str, taken: &mut HashMap<String, String>| {
            if names.contains_key(&format!("{}{}", what, s)) {
                return;
            }
            let mut t = clean(s);
            let front = if t.len() > 1 && t.chars().all(|c| !c.is_lowercase()) { "THE_" } else { "my_" };
            if bad(&t.to_lowercase()) || taken.contains_key(&t.to_lowercase()) {
                t = format!("{}{}", front, t);
            }
            let first = t.clone();
            let mut k = 2;
            while taken.contains_key(&t.to_lowercase()) { t = format!("{}_{}", first, k); k += 1; }
            taken.insert(t.to_lowercase(), s.to_string());
            names.insert(format!("{}{}", what, s), t);
        };
        let avoid = self.avoid.clone();
        let word_bad = |t: &str| TAKEN.contains(&t) || avoid.contains(t);
        let fun_bad = |t: &str| TAKEN.contains(&t) || USED.contains(&t);
        for c in &self.classes { give(&c.c.name, &fun_bad, "", &mut taken) }
        let mut funs: Vec<(&String, usize)> = self.fun_at.iter().map(|(n, k)| (n, *k)).collect();
        funs.sort_by_key(|x| x.1);
        for (f, _) in funs { give(f, &fun_bad, "", &mut taken) }
        for s in &self.funs[0].f.body { if let D::Words(n, _) = &s.d { give(n, &fun_bad, "", &mut taken) } }
        let mut vars: Vec<String> = Vec::new();
        for f in &self.funs {
            let mut own: Vec<String> = f.locals.iter().cloned().collect();
            own.sort();
            vars.extend(f.f.inputs.iter().map(|p| p.name.clone()));
            vars.extend(own);
            look_all(&f.f.body, &mut |x| match x { X::Fun(p, _) => vars.extend(p.iter().map(|p| p.name.clone())), X::Each(_, _, _, r) => r.iter().for_each(|r| { let mut o = HashSet::new(); target_names(&r.0, &mut o); vars.extend(o) }), _ => {} });
        }
        // small names win over BIG ones
        vars.sort_by_key(|n| (n.chars().all(|c| !c.is_lowercase()), 0));
        for n in vars {
            if n == "_" { continue }
            let same = names_same(&self.fun_at, &self.class_at, &n);
            give(&n, &word_bad, if same { "v:" } else { "" }, &mut taken);
        }
        self.names = names;
    }
    pub fn name(&self, s: &str) -> String {
        self.names.get(&format!("v:{}", s)).or_else(|| self.names.get(s)).cloned().unwrap_or_else(|| s.trim_start_matches('_').to_string())
    }
    pub fn fun_name(&self, s: &str) -> String {
        self.names.get(s).cloned().unwrap_or_else(|| s.to_string())
    }
    // the part of a thing
    pub fn part_name(&self, s: &str) -> String {
        let t = s.trim_start_matches(['_', '$', '#']).replace('$', "_");
        let bad = ["if", "else", "loop", "loopend", "function", "return", "and", "or", "not", "true", "false", "yes", "no", "import", "as", "has", "is", "try", "thing", "fixed", "me", "otherwise", "to", "in", "gives", "private", "item", "count", "text"];
        if t.is_empty() { "other".into() } else if bad.contains(&t.to_lowercase().as_str()) { format!("my_{}", t) } else { t }
    }
    // a method can't have the name of a part:  _balance  and  balance()
    fn method_name(&self, c: usize, m: &str) -> String {
        let n = self.part_name(m);
        let clash = (0..self.classes.len()).any(|k| (self.is_base(c, k) || self.is_base(k, c)) && self.classes[k].fields.iter().any(|f| self.part_name(&f.0).to_lowercase() == n.to_lowercase()));
        match m { m if self.avoid.contains(&format!(".{}", m.to_lowercase())) => format!("get_{}", n), "__str__" | "__repr__" => "text".into(), "__add__" => "plus".into(), "__sub__" => "minus".into(), "__mul__" => "times".into(), "__truediv__" => "over".into(), "__eq__" => "same".into(), "__lt__" => "less".into(), "__len__" => "how_many".into(), _ if clash => format!("get_{}", n), _ => n }
    }
    pub fn new_name(&mut self, like: &str) -> String {
        let used: HashSet<String> = self.names.values().map(|n| n.to_lowercase()).collect();
        let mut t = like.to_string();
        let mut k = 2;
        while used.contains(&t.to_lowercase()) || TAKEN.contains(&t.to_lowercase().as_str()) { t = format!("{}_{}", like, k); k += 1; }
        self.names.insert(format!("\u{2}{}", t), t.clone());
        t
    }
    fn new_var(&mut self, like: &str, t: T) -> String {
        let n = self.new_name(like);
        let cur = self.cur;
        self.funs[cur].locals.insert(n.clone());
        self.names.insert(n.clone(), n.clone());
        self.funs[cur].kinds.insert(n.clone(), t);
        n
    }
    pub fn worth(&mut self, s: &str) {
        self.made.notes.push((self.line, s.to_string()));
    }

    // ---- lines ----
    pub fn put(&mut self, t: impl AsRef<str>) {
        self.out.push(format!("{}{}", "  ".repeat(self.ind), t.as_ref()));
    }
    fn tail(&mut self, line: usize) {
        if let Some(t) = self.notes.tail.remove(&line) {
            if t.starts_with("type:") || t.starts_with("noqa") || t.is_empty() { return }
            if let Some(l) = self.out.last_mut() { l.push_str(&format!("  # {}", t)) }
        }
    }
    // the notes and empty lines above this one
    fn above(&mut self, line: usize) {
        for l in self.shown + 1..line {
            if let Some(t) = self.notes.own.remove(&l) {
                if t.starts_with('!') || t.starts_with("-*-") { continue }
                self.put(format!("# {}", t).trim_end());
            } else if self.lines.get(l - 1).map_or(false, |x| x.trim().is_empty()) && self.out.last().map_or(false, |x| !x.is_empty()) {
                self.out.push(String::new());
            }
        }
        self.shown = self.shown.max(line - 1);
    }
    fn todo(&mut self, s: &S, why: String) {
        let last = s.last.max(s.line);
        self.made.todo.push((s.line, last, why.clone()));
        let from = self.lines.get(s.line - 1).map_or(0, |l| l.len() - l.trim_start().len());
        for l in s.line..=last {
            let Some(t) = self.lines.get(l - 1).cloned() else { continue };
            let cut = from.min(t.len() - t.trim_start().len());
            if l == s.line { self.put(format!("# TODO: couldn't turn this {} into Lakerek: {}", if last > s.line { "part" } else { "line" }, t.trim())) } else if !t.trim().is_empty() { self.put(format!("#   {}", t[cut..].trim_end())) }
            self.notes.own.remove(&l);
            self.notes.tail.remove(&l);
        }
        self.put(format!("#   Why: {}", why));
        self.shown = self.shown.max(last);
    }
    pub fn block(&mut self, b: &[S]) {
        for s in b {
            self.s(s);
        }
    }
    fn inside(&mut self, b: &[S]) {
        self.ind += 1;
        self.block(b);
        self.ind -= 1;
    }
    fn s(&mut self, s: &S) {
        if matches!(s.d, D::Own(_) | D::Shared(_) | D::Pass) {
            return;
        }
        // lines made by the converter have the line of what they came from
        if s.line > self.shown { self.above(s.line) }
        self.line = s.line;
        let (at, todo, notes, seen, ind) = (self.out.len(), self.made.todo.len(), self.made.notes.len(), self.seen.clone(), self.ind);
        let over = self.over.len();
        match self.st(s) {
            Ok(()) => { if self.out.len() > at { self.tail(s.line) } }
            Err(why) => {
                self.out.truncate(at);
                self.made.todo.truncate(todo);
                self.made.notes.truncate(notes);
                self.over.truncate(over);
                self.seen = seen;
                self.ind = ind;
                self.tight = 0;
                self.line = s.line;
                self.todo(s, why);
            }
        }
        self.shown = self.shown.max(s.last);
    }
    fn program(&mut self) {
        let body = self.funs[0].f.body.clone();
        self.cur = 0;
        if self.put {
            self.above(body.first().map_or(1, |s| s.line));
            self.put("line_so_far = \"\"");
        }
        if let Some(first) = body.iter().find(|s| !matches!(s.d, D::Import(_) | D::Pass | D::Own(_) | D::Do(X::Str(_)))) {
            // things that had no name in the other program
            let made: Vec<usize> = self.recs.iter().map(|r| r.1).collect();
            if !made.is_empty() {
                let k = body.iter().position(|s| s == first).unwrap();
                self.block(&body[..k]);
                self.above(first.line);
                for c in made { if let Err(why) = self.thing_line(c) { self.put(format!("# TODO: {}", why)) } }
                self.out.push(String::new());
                self.block(&body[k..]);
            } else { self.block(&body) }
        }
        self.above(self.lines.len() + 1);
        if self.put {
            self.put("if line_so_far != \"\", print(line_so_far)");
            self.put("");
            self.put("# puts words on the screen without going to a new line yet");
            self.put("function put_words words =");
            self.put("  shared line_so_far = line_so_far + words");
            self.put("end function");
            self.put("function put_line words =");
            self.put("  print(line_so_far + words)");
            self.put("  shared line_so_far = \"\"");
            self.put("end function");
        }
        if self.decimal {
            self.put("");
            self.put("# Python shows 2.0 where Lakerek shows 2. This writes it Python's way");
            self.put("function with_point amount = if amount = floor(amount) then \"{amount}.0\" else \"{amount}\"");
        }
        while self.out.last().map_or(false, |l| l.is_empty()) { self.out.pop(); }
        while self.out.first().map_or(false, |l| l.is_empty()) { self.out.remove(0); }
        self.made.text = self.out.join("\n") + "\n";
    }

    // ---- one statement ----
    fn set_front(&mut self, t: &X) -> &'static str {
        // own: only this function's.  shared: the program's
        let X::Var(n) = t else { return "" };
        if self.cur == 0 || self.over.iter().any(|h| h.name == *n) || !self.seen.insert(n.clone()) {
            return "";
        }
        if self.funs[self.cur].shared.contains(n) { return "shared " }
        if self.funs[self.cur].locals.contains(n) && self.funs[0].locals.contains(n) && !self.funs[self.cur].f.inputs.iter().any(|p| p.name == *n) { "own " } else { "" }
    }
    fn target(&mut self, t: &X) -> Rr<String> {
        match t {
            X::Var(n) => {
                if let Some(h) = self.over.iter().rev().find(|h| h.name == *n) {
                    if h.off != 0 || h.code != self.name(n) { return no("this changes the name its own loop counts with") }
                }
                if n == "_" { return Ok("other".into()) }
                Ok(self.name(n))
            }
            X::Dot(..) | X::At(..) => {
                if let X::At(a, _) = t { if self.plain_t(a) == T::Text { return no("a letter inside a text can't be changed") } }
                if let X::Dot(a, f) = t { if let T::Obj(c) = self.plain_t(a) { if self.field(c, f).is_none() { return no(format!("setting `{}` runs a function", f)) } } }
                self.tight += 1;
                let c = self.place(t);
                self.tight -= 1;
                Ok(c?.0)
            }
            _ => no("this way of giving names to a list"),
        }
    }
    // the same as a line of its own, but the caller says what to do when it doesn't work
    pub fn go(&mut self, s: &S) -> Rr<()> {
        self.st(s)
    }
    fn st(&mut self, s: &S) -> Rr<()> {
        match &s.d {
            D::Bad(why) => no(why.clone()),
            D::Own(_) | D::Shared(_) | D::Pass => Ok(()),
            D::Import(v) => self.import(v),
            D::Shape(name, _, None) => {
                let c = self.class_at[name];
                self.thing_line(c)
            }
            D::Shape(..) => Ok(()),
            D::Words(name, v) => {
                let v = v.clone();
                let all: Rr<Vec<String>> = v.iter().map(|(k, x)| Ok(format!("{}: {}", self.part_name(k), self.x(x)?.0))).collect();
                let t = format!("fixed {} = {{{}}}", self.fun_name(name), all?.join(", "));
                self.put(t);
                Ok(())
            }
            D::Fun(f) => {
                let Some(k) = self.fun_at.get(&f.name).copied().filter(|k| self.funs[*k].f == *f) else { return no("a function inside a function that uses its names, or a second one with the same name") };
                self.fun(k)
            }
            D::Class(c) => self.class(self.class_at[&c.name]),
            D::Static(d) => self.st(&S { d: (**d).clone(), ..s.clone() }),
            D::Kind(t, k, x) => match x {
                Some(x) => {
                    // an empty list says what will go in it
                    if let (X::Var(n), X::List(v)) = (t, x) {
                        if v.is_empty() {
                            let t = self.kind(k);
                            if let Some(k) = self.kind_text(&t).filter(|k| k.contains(" of ")) {
                                if self.is_poly(&t) {
                                    let f = self.set_front(&X::Var(n.clone()));
                                    let l = format!("{}{} as {} = []", f, self.name(n), k);
                                    self.put(l);
                                    return Ok(());
                                }
                            }
                        }
                    }
                    self.set(std::slice::from_ref(t), x)
                }
                None => Ok(()),
            },
            D::Set(t, x) => self.set(t, x),
            D::Op(a, o, x) => self.op(a, o, x),
            D::Do(X::Str(t)) => { if t != "use strict" { self.said(t) } Ok(()) }
            D::Do(x) => self.act(x),
            D::If(arms, last) => {
                let mut conds = vec![self.truth(&arms[0].0, true)?.0];
                let hoisted = self.out.len();
                self.tight += 1;
                for a in &arms[1..] { conds.push(self.truth(&a.0, true)?.0) }
                self.tight -= 1;
                let _ = hoisted;
                // if done, return 5
                if arms.len() == 1 && last.is_none() && arms[0].1.iter().filter(|s| !matches!(s.d, D::Own(_) | D::Pass)).count() == 1 && !self.notes.own.keys().any(|l| *l > s.line && *l <= s.last) {
                    let at = self.out.len();
                    let (todo, tails) = (self.made.todo.len(), self.notes.tail.clone());
                    let tail = self.notes.tail.remove(&s.line);
                    self.inside(&arms[0].1);
                    let t = self.out.last().cloned().unwrap_or_default().trim().to_string();
                    let short = !["#", "loop", "try", "check", "own ", "shared ", "if "].iter().any(|w| t.starts_with(w));
                    if self.out.len() == at + 1 && todo == self.made.todo.len() && short && !t.contains('#') && !top_comma(&t) && conds[0].len() + t.len() < 88 {
                        self.out.truncate(at);
                        self.put(format!("if {}, {}", conds[0], t));
                        if let Some(t) = tail { self.notes.tail.insert(s.line, t); }
                        return Ok(());
                    }
                    let rest = self.out.split_off(at);
                    self.put(format!("if {}", conds[0]));
                    self.notes.tail = tails;
                    self.tail(s.line);
                    self.out.extend(rest);
                    self.put("end if");
                    return Ok(());
                }
                for (i, (a, c)) in arms.iter().zip(&conds).enumerate() {
                    self.put(format!("{} {}", if i == 0 { "if" } else { "else if" }, c));
                    if i == 0 { self.tail(s.line) }
                    self.inside(&a.1);
                }
                if let Some(b) = last {
                    self.put("else");
                    self.inside(b);
                }
                self.put("end if");
                Ok(())
            }
            D::While(c, b) => {
                if *c == X::Yes(true) || matches!(c, X::Num(n, _) if n == "1") {
                    self.put("loop");
                    self.tail(s.line);
                    self.inside(b);
                } else {
                    self.tight += 1;
                    let t = self.truth(c, true);
                    self.tight -= 1;
                    match t {
                        Ok(t) => {
                            self.put(format!("loop while {}", t.0));
                            self.tail(s.line);
                            self.inside(b);
                        }
                        Err(_) => {
                            self.put("loop");
                            self.ind += 1;
                            let t = self.truth(c, false)?;
                            self.put(format!("if {}, loopend", t.0));
                            self.block(b);
                            self.ind -= 1;
                        }
                    }
                }
                self.put("end loop");
                Ok(())
            }
            D::DoWhile(b, c) => {
                let mut skips = false;
                each_s(b, &mut |s| skips |= matches!(s.d, D::Skip));
                if skips { return no("`continue` inside do ... while") }
                self.put("loop");
                self.inside(b);
                self.ind += 1;
                let t = self.truth(c, false)?;
                self.put(format!("if {}, loopend", t.0));
                self.ind -= 1;
                self.put("end loop");
                Ok(())
            }
            D::For(t, l, b) => self.for_loop(s, t, l, b),
            D::Pick(e, arms, other) => {
                let c = self.x(e)?;
                let mut heads = Vec::new();
                for (v, _) in arms { let v: Rr<Vec<String>> = v.iter().map(|x| self.x(x).map(|c| c.0)).collect(); heads.push(v?.join(" or ")) }
                self.put(format!("check {}", c.0));
                for ((_, b), h) in arms.iter().zip(heads) {
                    self.put(format!("is {}", h));
                    self.inside(b);
                }
                if let Some(b) = other {
                    self.put("otherwise");
                    self.inside(b);
                }
                self.put("end check");
                Ok(())
            }
            D::Give(x) => self.give(x.as_ref()),
            D::Yield(x) => {
                let c = self.x(x)?;
                self.put(format!("give {}", c.0));
                Ok(())
            }
            D::Stop => { self.put("loopend"); Ok(()) }
            D::Skip => { self.put("skip"); Ok(()) }
            D::Raise(x) => self.raise(x.as_ref()),
            D::Try(a, c, e) => self.attempt(a, c, e.as_ref()),
            D::With(x, n, b) => self.with(x, n.as_ref(), b),
            D::Del(v) => {
                for x in v {
                    match x {
                        X::At(a, i) => match self.plain_t(a) {
                            T::Dict(..) | T::Rec(_) => { let (d, k) = (self.x(a)?, self.key(i)?); self.put(format!("remove {} from {}", k.0, d.0)) }
                            T::List(_) => { let (l, i) = (self.x(a)?, self.index(a, i)?); self.put(format!("take({}, {})", l.0, i)) }
                            _ => return no("I can't tell what this takes something out of"),
                        },
                        _ => return no("Lakerek never needs `del` for a name: take this line out if nothing depends on it"),
                    }
                }
                Ok(())
            }
            D::Must(c, m) => {
                let c = self.truth(c, true)?;
                let m = match m { Some(m) => self.x(m)?, None => lit("this isn't true")? };
                self.put(format!("must {}, {}", c.0, m.0));
                Ok(())
            }
        }
    }
    fn import(&mut self, v: &[(String, String, String)]) -> Rr<()> {
        const KNOWN: &[&str] = &["math", "random", "json", "os", "os.path", "sys", "time", "re", "typing", "dataclasses", "abc", "collections", "functools", "enum", "copy", "string", "__future__", "datetime", "pathlib", "itertools", "operator", "flask", "decimal", "fs", "fs/promises", "path", "util", "express", "assert", "process", "typing_extensions", "contextlib", "csv", "textwrap", "logging", "readline", "url", "http", "crypto", "cors"];
        for (m, what, a) in v {
            let m = m.trim_start_matches("node:");
            if KNOWN.contains(&m) { continue }
            let near = m.trim_start_matches("./").trim_start_matches('.').trim_end_matches(".js").trim_end_matches(".ts").trim_end_matches(".mjs").replace('.', "/");
            if m.starts_with('.') || !self.js && !what.is_empty() && m.chars().all(|c| c.is_lowercase() || c == '_') && !["requests", "numpy", "pandas", "django", "sqlalchemy"].contains(&m) {
                let l = format!("import \"{}.lak\"", near);
                if self.out.last().map_or(true, |x| x.trim() != l) { self.put(l) }
                self.worth(&format!("turn {}{} into Lakerek too, so this import works", near, if self.js { ".js" } else { ".py" }));
                continue;
            }
            if !self.js && what.is_empty() {
                // Lakerek can use any Python library itself
                self.put(if a == m { format!("import {}", m) } else { format!("import {} as {}", m, a) });
                self.worth("this Python library still runs as Python, inside the Lakerek program");
                continue;
            }
            return no(format!("Lakerek has no `{}` library", m));
        }
        Ok(())
    }
    fn set(&mut self, ts: &[X], x: &X) -> Rr<()> {
        // a = b = 0
        for t in ts {
            let ty = self.plain_t(x);
            if ts.len() > 1 && !(num(&ty) || matches!(ty, T::Text | T::Bool)) { return no("two names for the same list or thing on one line") }
            self.set_one(t, x)?;
        }
        Ok(())
    }
    fn set_one(&mut self, t: &X, x: &X) -> Rr<()> {
        if let X::Tuple(names) = t {
            if names.iter().any(|n| matches!(n, X::Spread(_) | X::Tuple(_))) { return no("`*` in a list of names") }
            // a, b = b, a
            if let X::Tuple(v) | X::List(v) = x {
                if v.len() != names.len() { return no("a list of names and values that aren't as many") }
                let r: Rr<Vec<String>> = v.iter().map(|x| self.x(x).map(|c| c.0)).collect();
                let r = r?;
                let l: Rr<Vec<String>> = names.iter().map(|n| self.target(n)).collect();
                let l = l?;
                if names.iter().any(|n| matches!(n, X::Var(_)) && !self.set_front(n).is_empty()) { return no("names of the function and of the program mixed on one line") }
                self.put(format!("{} = {}", l.join(", "), r.join(", ")));
                return Ok(());
            }
            let ok = matches!(x, X::Call(..) | X::Var(_) | X::At(..) | X::Dot(..));
            if !ok { return no("this way of giving names to a list") }
            // const [a, setA] = ...
            let r = self.x(x)?;
            let l: Rr<Vec<String>> = names.iter().map(|n| self.target(n)).collect();
            if names.iter().any(|n| !self.set_front(n).is_empty()) { return no("names of the function and of the program mixed on one line") }
            self.put(format!("{} = {}", l?.join(", "), r.0));
            return Ok(());
        }
        if let (X::Var(name), X::Call(f, a)) = (t, x) {
            // f = open("notes.txt")
            if self.known(word(f)).map_or(false, |k| k.1 == "open") && matches!(**f, X::Var(_)) {
                return self.open(name, a);
            }
            if matches!(self.ty(x), T::Mix) { return no("what this gives has more than one kind") }
        }
        if let X::Dot(a, f) = t { if matches!(**a, X::At(..)) && matches!(self.plain_t(a), T::Unk) { return no(format!("I can't tell what kind of thing has `{}`", f)) } }
        let want = self.ty(t);
        if want == T::Mix { return no(format!("`{}` holds more than one kind of value, and in Lakerek a name keeps one kind", match t { X::Var(n) | X::Dot(_, n) => n.as_str(), _ => "this place" })) }
        // squares = [ ... for ... ]   needs lines of its own?
        if let X::Var(name) = t {
            if !uses(x, name) {
                let (at, notes) = (self.out.len(), self.made.notes.len());
                self.tight += 1;
                let easy = self.want(x, &want);
                self.tight -= 1;
                if easy.is_err() {
                    self.out.truncate(at);
                    self.made.notes.truncate(notes);
                    let seen = self.seen.clone();
                    let front = self.set_front(t);
                    if self.fill_in(name, x, front)? { return Ok(()) }
                    self.seen = seen;
                    self.out.truncate(at);
                }
            }
        }
        let c = self.want(x, &want)?;
        let l = self.target(t)?;
        let front = self.set_front(t);
        // values that never change
        if let X::Var(n) = t {
            if self.cur == 0 && self.ind == 0 && n.len() > 1 && n.chars().all(|c| !c.is_lowercase()) && matches!(x, X::Num(..) | X::Str(_)) && self.set_times(n) == 1 {
                self.put(format!("fixed {} = {}", l, c.0));
                return Ok(());
            }
            // an empty list for things that come in many kinds
            if matches!(x, X::List(v) if v.is_empty()) && self.is_poly(&want) {
                if let Some(k) = self.kind_text(&want) { self.put(format!("{}{} as {} = []", front, l, k)); return Ok(()) }
            }
            if matches!(x, X::List(v) if !v.is_empty()) && self.is_poly(&want) && self.kind_text(&want).is_some() {
                let k = self.kind_text(&want).unwrap();
                let X::List(v) = x else { unreachable!() };
                self.put(format!("{}{} as {} = []", front, l, k));
                for x in v { let c = self.x(x)?; self.put(format!("add {} to {}", c.0, l)) }
                return Ok(());
            }
        }
        self.long(&format!("{}{} = ", front, l), bare(&c.0));
        Ok(())
    }
    // a long list or dictionary goes on lines of its own
    fn long(&mut self, front: &str, c: &str) {
        let k: Vec<char> = c.chars().collect();
        if front.len() + c.len() + self.ind * 2 > 100 && k.len() > 2 && (k[0] == '[' && k[k.len() - 1] == ']' || k[0] == '{' && k[k.len() - 1] == '}') {
            let (mut deep, mut q, mut now, mut all) = (0, None, String::new(), Vec::new());
            for (i, ch) in k[1..k.len() - 1].iter().enumerate() {
                match (q, *ch) {
                    (Some(x), y) if x == y && k[i] != '\\' => q = None,
                    (Some(_), _) => {}
                    (None, '"' | '\'') => q = Some(*ch),
                    (None, '(' | '[' | '{') => deep += 1,
                    (None, ')' | ']' | '}') => { deep -= 1; if deep < 0 { self.put(format!("{}{}", front, c)); return } }
                    (None, ',') if deep == 0 => { all.push(now.trim().to_string()); now.clear(); continue }
                    _ => {}
                }
                now.push(*ch);
            }
            all.push(now.trim().to_string());
            // many small ones stay together on a line
            let mut lines: Vec<String> = Vec::new();
            for x in all { match lines.last_mut() { Some(l) if x.len() < 16 && !x.contains(['[', '{']) && l.len() + x.len() < 90 && k[0] == '[' => { l.push_str(", "); l.push_str(&x) } _ => lines.push(x) } }
            self.put(format!("{}{}", front, k[0]));
            let n = lines.len();
            for (i, l) in lines.into_iter().enumerate() { self.put(format!("  {}{}", l, if i + 1 < n { "," } else { "" })) }
            self.put(k[k.len() - 1].to_string());
            return;
        }
        self.put(format!("{}{}", front, c));
    }
    fn set_times(&self, n: &str) -> usize {
        let mut k = 0;
        for f in &self.funs { each_s(&f.f.body, &mut |s| match &s.d { D::Set(t, _) => k += t.iter().filter(|t| is_var(t, n)).count(), D::Kind(t, _, Some(_)) | D::Op(t, ..) => k += is_var(t, n) as usize, _ => {} }) }
        k
    }
    fn is_poly(&self, t: &T) -> bool {
        match t { T::Obj(c) => self.classes[*c].poly, T::List(t) | T::Maybe(t) | T::Dict(_, t) => self.is_poly(t), _ => false }
    }
    fn op(&mut self, a: &X, o: &str, x: &X) -> Rr<()> {
        let ta = self.plain_t(a);
        if self.ty(a) == T::Mix { return no("a name that holds more than one kind of value") }
        // counts[word] += 1  with defaultdict(int) or Counter()
        if let X::At(d, k) = a {
            if let Some(c) = self.auto_of(d) {
                let (d, k) = (self.x(d)?, self.key(k)?);
                let c2 = self.x(x)?;
                let zero = match c { 'c' | 'i' => "0", 't' => "\"\"", _ => return no("adding a whole list to one that may not be there yet") };
                if o != "+" && o != "-" { return no("this sign on a dictionary that makes its own places") }
                let l = format!("{}[{}]", at_least(&d, 9), k.0);
                self.put(format!("{l} = ({l} or {zero}) {o} {}", at_least(&c2, 6)));
                return Ok(());
            }
        }
        if matches!(ta, T::List(_)) && o == "+" {
            let c = self.x(x)?;
            let l = self.x(a)?;
            let i = self.new_name("one");
            self.put(format!("loop {i} in {}, add {i} to {}", c.0, l.0));
            return Ok(());
        }
        if matches!(ta, T::List(_) | T::Set(_) | T::Dict(..) | T::Tup(_)) { return no(format!("`{}=` on a list", o)) }
        if ta == T::Unk && o == "+" { return no("I can't tell if this adds numbers or puts texts together") }
        let l = self.target(a)?;
        let front = self.set_front(a);
        let c = self.x(x)?;
        let tx = self.plain_t(x);
        if ta == T::Text && tx != T::Text && !self.js { return no("text and something that isn't text") }
        if ta == T::Text && o == "+" && tx != T::Text { let c = self.say(x)?; self.put(format!("{}{} += {}", front, l, c.0)); return Ok(()) }
        if front.is_empty() && matches!(o, "+" | "-" | "*" | "/") && !(self.js && o == "/" && false) {
            self.put(format!("{} {}= {}", l, o, c.0));
            return Ok(());
        }
        let c = self.x(&X::Bin(o.into(), b(a.clone()), b(x.clone())))?;
        self.put(format!("{}{} = {}", front, l, c.0));
        Ok(())
    }
    pub fn auto_of(&self, d: &X) -> Option<char> {
        match d { X::Var(n) | X::Dot(_, n) => self.autos.get(n).copied(), _ => None }
    }
    fn give(&mut self, x: Option<&X>) -> Rr<()> {
        // a small function that became a loop
        if let Some((what, name, how)) = self.back.clone() {
            if let Some(x) = x {
                match how {
                    1 => { let c = self.x(x)?; self.put(format!("add {} to {}", c.0, name)) }
                    2 => { let c = self.truth(x, true)?; self.put(format!("if {}, add {} to {}", c.0, what, name)) }
                    3 => { let c = self.x(x)?; self.put(format!("{} = {}", name, c.0)) }
                    _ => {}
                }
            }
            self.put("skip");
            return Ok(());
        }
        if self.cur == 0 { return no("`return` outside a function") }
        let t = self.funs[self.cur].gives.clone();
        match x {
            None | Some(X::None) if matches!(t, T::Nil | T::Unk) || x.is_none() && !matches!(t, T::Maybe(_)) => self.put("return"),
            None => { let c = self.none_for(&t)?; self.put(format!("return {}", c.0)) }
            Some(X::Tuple(v)) if v.len() > 1 => {
                let v: Rr<Vec<String>> = v.iter().map(|x| self.x(x).map(|c| c.0)).collect();
                self.put(format!("return {}", v?.join(", ")))
            }
            Some(x) => {
                if t == T::Mix { return no("this function gives back more than one kind of value") }
                // return [ ... ]  that needs lines of its own
                let (at, notes) = (self.out.len(), self.made.notes.len());
                self.tight += 1;
                let easy = self.want(x, &t);
                self.tight -= 1;
                let c = match easy {
                    Ok(c) => c,
                    Err(_) => { self.out.truncate(at); self.made.notes.truncate(notes); self.want(x, &t)? }
                };
                self.put(format!("return {}", c.0))
            }
        }
        Ok(())
    }
    // ---- problems ----
    fn raise(&mut self, x: Option<&X>) -> Rr<()> {
        let Some(x) = x else { self.put("fail(problem, problem_kind())"); return Ok(()) };
        if let X::Var(n) = x {
            if self.caught.iter().any(|c| c.0 == *n) { self.put("fail(problem, problem_kind())"); return Ok(()) }
        }
        let (kind, a) = match x {
            X::Call(f, a) | X::New(f, a) => (word(f).to_string(), a.clone()),
            X::Var(n) if PROBLEMS.contains(&n.as_str()) || self.class_at.contains_key(n) => (n.clone(), vec![]),
            x if self.plain_t(x) == T::Text => { let c = self.x(x)?; self.put(format!("fail({})", c.0)); return Ok(()) }
            _ => return no("this kind of problem"),
        };
        let mine = self.class_at.get(&kind).copied();
        let words = match mine {
            Some(c) => {
                if !self.classes[c].problem { return no("this isn't a kind of problem") }
                self.problem_words(c, &a)?
            }
            None => match a.first() { Some(x) => x.1.clone(), None => X::Str(if self.js { String::new() } else { kind.clone() }) },
        };
        let c = if self.plain_t(&words) == T::Text { self.x(&words)? } else { self.say(&words)? };
        if matches!(kind.as_str(), "Error" | "Exception") { self.put(format!("fail({})", c.0)) } else { self.put(format!("fail({}, \"{}\")", c.0, kind)) }
        Ok(())
    }
    // class NoMoney(Exception):  what do its words say?
    fn problem_words(&mut self, c: usize, a: &[(Option<String>, X)]) -> Rr<X> {
        let Some(i) = self.classes[c].init else {
            return match self.classes[c].base { Some(b) => self.problem_words(b, a), None => Ok(a.first().map_or(X::Str(self.classes[c].c.name.clone()), |x| x.1.clone())) };
        };
        let f = self.funs[i].f.clone();
        let mut given: HashMap<String, X> = HashMap::new();
        for (k, p) in f.inputs.iter().enumerate() {
            let x = a.iter().find(|x| x.0.as_ref() == Some(&p.name)).or_else(|| a.get(k).filter(|x| x.0.is_none())).map(|x| x.1.clone()).or_else(|| p.ready.clone());
            if let Some(x) = x { given.insert(p.name.clone(), x); }
        }
        for s in &f.body {
            if let D::Do(X::Call(g, b)) = &s.d {
                if let (X::Dot(_, m), Some((_, x))) = (&**g, b.first()) {
                    if m == "__init__" {
                        let x = swap_x(x, &|x| match x { X::Var(n) => given.get(n).cloned(), _ => None });
                        return match self.classes[c].base { Some(b) => self.problem_words(b, &[(None, x)]), None => Ok(x) };
                    }
                }
            }
        }
        no("I can't tell what this problem says")
    }
    // the kinds of problem that can come out of these lines: their own names, and * for something I can't see
    fn risks(&mut self, b: &[S], out: &mut HashSet<String>, seen: &mut HashSet<usize>) {
        let mut calls: Vec<usize> = Vec::new();
        let mut found: Vec<String> = Vec::new();
        each_s(b, &mut |s| if let D::Raise(Some(x)) = &s.d { found.push(word(x).to_string()) } else if let D::Raise(None) = &s.d { found.push("*".into()) });
        let mut xs: Vec<X> = Vec::new();
        look_all(b, &mut |x| if matches!(x, X::Call(..) | X::At(..) | X::Bin(..)) { xs.push(x.clone()) });
        for x in xs {
            match &x {
                X::Bin(o, _, d) if matches!(o.as_str(), "/" | "//" | "%") && !matches!(**d, X::Num(..)) => { found.push("ZeroDivisionError".into()); found.push("\u{1}".into()) }
                X::At(a, _) => { found.push("\u{1}".into()); found.push(if matches!(self.plain_t(a), T::Dict(..) | T::Rec(_)) { "KeyError" } else { "IndexError" }.into()) }
                X::Call(f, _) => match &**f {
                    X::Var(n) => match self.fun_at.get(n) {
                        Some(k) => calls.push(*k),
                        None if PROBLEMS.contains(&n.as_str()) => {}
                        None => match n.as_str() { "int" | "float" => { found.push("ValueError".into()); found.push("\u{1}".into()) } "open" => found.push("FileNotFoundError".into()), "print" | "len" | "str" | "range" | "sum" | "sorted" | "round" | "abs" | "min" | "max" | "input" | "list" | "enumerate" | "isinstance" => {} _ => if self.class_at.get(n).map_or(true, |c| !self.classes[*c].simple && !self.classes[*c].problem) { found.push("*".into()) } },
                    },
                    X::Dot(_, m) => {
                        let who: Vec<usize> = self.classes.iter().filter_map(|c| c.funs.get(m).copied()).collect();
                        if who.is_empty() { match m.as_str() { "index" | "remove" => found.push("ValueError".into()), "pop" => found.push("IndexError".into()), "load" | "loads" => found.push("ValueError".into()), _ => {} } }
                        calls.extend(who);
                    }
                    _ => found.push("*".into()),
                },
                _ => {}
            }
        }
        out.extend(found);
        for k in calls {
            if seen.insert(k) { let (b, was) = (self.funs[k].f.body.clone(), self.cur); self.cur = k; self.risks(&b, out, seen); self.cur = was }
        }
    }
    fn attempt(&mut self, a: &[S], catches: &[(Vec<String>, Option<String>, Vec<S>)], always: Option<&Vec<S>>) -> Rr<()> {
        const FAMILY: &[(&str, &[&str])] = &[("LookupError", &["KeyError", "IndexError"]), ("ArithmeticError", &["ZeroDivisionError", "OverflowError"]), ("OSError", &["FileNotFoundError", "PermissionError", "FileExistsError", "TimeoutError", "ConnectionError"]), ("IOError", &["FileNotFoundError", "PermissionError", "FileExistsError"]), ("ValueError", &["JSONDecodeError", "UnicodeDecodeError"])];
        let mut can = HashSet::new();
        self.risks(a, &mut can, &mut HashSet::new());
        let own_words = can.remove("\u{1}");
        self.put("try");
        self.inside(a);
        let caught = self.caught.len();
        // which kinds does each one catch, with the kinds built on them?
        let mut arms: Vec<(Vec<String>, bool)> = Vec::new();
        for (kinds, ..) in catches {
            let all = kinds.is_empty() || kinds.iter().any(|k| matches!(k.as_str(), "Exception" | "BaseException"));
            let mut v = kinds.clone();
            for k in kinds {
                v.extend(FAMILY.iter().filter(|f| f.0 == k).flat_map(|f| f.1.iter().map(|x| x.to_string())).filter(|k| can.contains(k)));
                if let Some(c) = self.class_at.get(k).copied() { for i in 0..self.classes.len() { if i != c && self.is_base(i, c) { v.push(self.classes[i].c.name.clone()) } } }
                for i in 0..self.classes.len() { if self.classes[i].c.on.iter().any(|x| word(x) == k) && !v.contains(&self.classes[i].c.name) { v.push(self.classes[i].c.name.clone()) } }
            }
            arms.push((v, all));
        }
        let covered = arms.iter().any(|a| a.1) || !can.contains("*") && can.iter().all(|k| arms.iter().any(|a| a.0.contains(k)));
        let hint = |k: &str| match k { "ZeroDivisionError" => Some("divide by zero"), "ValueError" => Some("is not a number"), "KeyError" => Some("has nothing called"), "IndexError" => Some("so there's no number"), _ => None };
        let checks: Vec<String> = arms.iter().map(|(v, _)| {
            let raised: Vec<&String> = v.iter().filter(|k| can.contains(*k) || can.contains("*")).collect();
            let mut t: Vec<String> = Vec::new();
            for k in if raised.is_empty() { v.iter().take(1).collect::<Vec<_>>() } else { raised } {
                t.push(format!("problem_kind() = \"{}\"", k));
                if let Some(h) = hint(k) { t.push(format!("problem has \"{}\"", h)) }
            }
            t.join(" or ")
        }).collect();
        let n = catches.len();
        for (_, name, _) in catches { if let Some(e) = name { self.caught.push((e.clone(), own_words)) } }
        let over = self.over.len();
        for (_, name, _) in catches { if let Some(e) = name { self.over.push(Here { name: e.clone(), t: T::Text, code: "problem".into(), off: 0, low: true }) } }
        if n == 1 && covered {
            self.put("if it fails");
            self.inside(&catches[0].2);
        } else if n > 0 {
            // the last one can take what's left, when nothing else can go wrong
            self.put("if it fails");
            self.ind += 1;
            for (i, ((_, _, body), (_, all))) in catches.iter().zip(&arms).enumerate() {
                let last = i + 1 == n && (*all || covered);
                self.put(if last && i > 0 { "else".to_string() } else { format!("{} {}", if i == 0 { "if" } else { "else if" }, checks[i]) });
                self.inside(body);
            }
            if !covered {
                self.put("else");
                self.put("  fail(problem, problem_kind())");
            }
            self.put("end if");
            self.ind -= 1;
        } else if always.is_some() {
            self.put("if it fails");
            self.put("  fail(problem, problem_kind())");
        }
        self.caught.truncate(caught);
        self.over.truncate(over);
        if let Some(b) = always {
            self.put("always");
            self.inside(b);
        }
        self.put("end try");
        Ok(())
    }
    // ---- files ----
    fn open(&mut self, name: &str, a: &[(Option<String>, X)]) -> Rr<()> {
        let Some((None, p)) = a.first() else { return no("I can't tell which file this opens") };
        let mode = match a.iter().skip(1).find(|x| x.0.is_none() || x.0.as_deref() == Some("mode")).map(|x| &x.1) { Some(X::Str(m)) => m.clone(), None => "r".into(), _ => return no("I can't tell how this opens the file") };
        let mode = mode.replace('t', "");
        if !matches!(mode.as_str(), "r" | "w" | "a") { return no(format!("a file opened with \"{}\"", mode)) }
        let mut c = self.x(p)?;
        if c.1 < 9 || c.0.contains('(') { let t = self.new_var("file_name", T::Text); self.put(format!("{} = {}", t, c.0)); c = one(t) }
        let text = if mode == "r" { String::new() } else { let t = self.new_var("file_text", T::Text); self.put(format!("{} = \"\"", t)); t };
        self.files.insert(name.to_string(), (c.0, text, mode == "a"));
        Ok(())
    }
    pub fn close(&mut self, name: &str) {
        if let Some((p, t, more)) = self.files.remove(name) {
            if t.is_empty() { return }
            if more {
                let one = self.new_name("one");
                self.put(format!("loop {one} in split({t}, newline), if {one} != \"\", append({p}, {one})"));
            } else {
                self.put(format!("save({}, {})", p, t));
            }
        }
    }
    fn with(&mut self, x: &X, n: Option<&X>, body: &[S]) -> Rr<()> {
        let (X::Call(f, a), Some(X::Var(name))) = (x, n) else { return no("`with` for something that isn't a file") };
        if !matches!(&**f, X::Var(o) if self.known(o).map_or(false, |k| k.1 == "open")) { return no("`with` for something that isn't a file") }
        // only one write:  save(path, text)
        if let ([S { d: D::Do(X::Call(g, w)), .. }], Some((None, p))) = (body, a.first()) {
            let mode = a.get(1).map(|x| &x.1);
            if let (X::Dot(o, m), Some(X::Str(mode))) = (&**g, mode) {
                if is_var(o, name) && m == "write" && mode == "w" && w.len() == 1 {
                    let (p, t) = (self.x(p)?, self.x(&w[0].1)?);
                    self.put(format!("save({}, {})", p.0, t.0));
                    return Ok(());
                }
                if is_var(o, name) && m == "write" && mode == "a" && w.len() == 1 {
                    let line = match &w[0].1 {
                        X::Fmt(b) => match b.last() { Some(Bit::Say(s)) if s.ends_with('\n') => { let mut b = b.clone(); let s = s[..s.len() - 1].to_string(); b.pop(); if !s.is_empty() { b.push(Bit::Say(s)) } Some(X::Fmt(b)) } _ => None },
                        X::Str(s) if s.ends_with('\n') => Some(X::Str(s[..s.len() - 1].to_string())),
                        X::Bin(o, a, c) if o == "+" && **c == X::Str("\n".into()) => Some((**a).clone()),
                        _ => None,
                    };
                    let Some(l) = line else { return no("this adds to a file without a new line at the end, and Lakerek's append always makes one") };
                    let (p, t) = (self.x(p)?, self.x(&l)?);
                    self.put(format!("append({}, {})", p.0, t.0));
                    return Ok(());
                }
            }
            if let (X::Dot(o, m), Some(_)) = (&**g, mode) {
                if self.module(o) == Some("json") && m == "dump" && w.len() > 1 && is_var(&w[1].1, name) {
                    let (p, t) = (self.x(p)?, self.x(&w[0].1)?);
                    if w.iter().any(|x| x.0.as_deref() == Some("indent")) { self.worth("the JSON goes on one line in the file, without the spaces") }
                    self.put(format!("save({}, json({}))", p.0, t.0));
                    return Ok(());
                }
            }
        }
        let had = self.made.todo.len();
        self.open(name, a)?;
        self.block(body);
        if self.made.todo.len() > had { self.files.remove(name); return no("not everything done with this file has a match in Lakerek") }
        self.close(name);
        Ok(())
    }

    // ---- loops ----
    // how often a name is a place in a list, and how often it's just a number
    fn places(&mut self, body: &[S], name: &str) -> (usize, usize) {
        fn near(e: &X, n: &str) -> bool { match e { X::Var(v) => v == n, X::Bin(o, a, b) => (o == "+" || o == "-") && near(a, n) && matches!(**b, X::Num(..)), _ => false } }
        let mut all = 0;
        let mut at: Vec<(X, bool)> = Vec::new();
        look_all(body, &mut |x| match x {
            X::Var(v) if v == name => all += 1,
            X::At(a, i) if near(i, name) => at.push(((**a).clone(), true)),
            X::Call(f, i) if i.len() == 1 && near(&i[0].1, name) && matches!(&**f, X::Dot(_, m) if m == "charAt" || m == "charCodeAt") => at.push((X::None, true)),
            X::Cut(a, Some(i), ..) if near(i, name) => at.push(((**a).clone(), true)),
            // i + 1  is what Lakerek counts with anyway
            X::Bin(o, a, b) if o == "+" && is_var(a, name) && matches!(&**b, X::Num(n, _) if n == "1") => at.push((X::None, true)),
            _ => {}
        });
        let mut k = 0;
        for (a, _) in at { if !matches!(self.plain_t(&a), T::Dict(..) | T::Rec(_)) { k += 1 } }
        (k, all - k.min(all))
    }
    fn used_later(&self, s: &S, name: &str) -> bool {
        let f = &self.funs[self.cur].f;
        fn go(b: &[S], line: usize, name: &str) -> bool {
            b.iter().any(|s| {
                if let D::For(t, l, b) = &s.d { let mut o = HashSet::new(); target_names(t, &mut o); if o.contains(name) { return s.line > line && uses(l, name) || s.line <= line && s.last > line && go(b, line, name) } }
                let mut y = false;
                if s.line > line { let only = S { d: match &s.d { D::Set(t, v) if t.len() == 1 && is_var(&t[0], name) => D::Do(v.clone()), d => d.clone() }, ..s.clone() }; look_line(&only, &mut |x| y |= is_var(x, name)) }
                y || inner(s).iter().any(|b| go(b, line, name))
            })
        }
        !self.js && self.back.is_none() && go(&f.body, s.last, name)
    }
    pub fn plus(&mut self, e: &X, add: i64) -> Rr<String> {
        // the code for  e + add,  with the numbers put together
        fn line(w: &mut W, e: &X) -> Rr<(Option<C>, i64)> {
            if let Some(k) = whole(e) { return Ok((None, k)) }
            match e {
                X::Bin(o, a, b) if (o == "+" || o == "-") && w.plain_t(a) != T::Text => {
                    if let Some(k) = whole(b) { let (c, m) = line(w, a)?; return Ok((c, if o == "+" { m + k } else { m - k })) }
                    if let (Some(k), "+") = (whole(a), o.as_str()) { let (c, m) = line(w, b)?; return Ok((c, m + k)) }
                    let (x, m) = line(w, a)?;
                    let (y, k) = line(w, b)?;
                    let (Some(x), Some(y)) = (x, y) else { return Ok((Some(w.x(e)?), 0)) };
                    Ok((Some((format!("{} {} {}", at_least(&x, 5), o, at_least(&y, 6)), 5)), if o == "+" { m + k } else { m - k }))
                }
                X::Var(n) => match w.over.iter().rev().find(|h| h.name == *n) { Some(h) if h.off != 0 => Ok((Some(one(h.code.clone())), h.off)), _ => Ok((Some(w.x(e)?), 0)) },
                _ => Ok((Some(w.x(e)?), 0)),
            }
        }
        let (c, k) = line(self, e)?;
        let k = k + add;
        Ok(match (c, k) { (None, k) => k.to_string(), (Some(c), 0) => c.0, (Some(c), k) if k > 0 => format!("{} + {}", at_least(&c, 5), k), (Some(c), k) => format!("{} - {}", at_least(&c, 5), -k) })
    }
    fn for_loop(&mut self, s: &S, t: &X, l: &X, body: &[S]) -> Rr<()> {
        let from = self.over.len();
        let r = self.for_in(s, t, l, body);
        self.over.truncate(from);
        r
    }
    fn round(&mut self, s: &S, head: String, first: Vec<String>, body: &[S]) {
        self.put(head);
        self.tail(s.line);
        self.shown = self.shown.max(s.line);
        self.ind += 1;
        first.iter().for_each(|l| self.put(l));
        self.block(body);
        self.ind -= 1;
        self.put("end loop");
    }
    fn known_call<'a>(&self, l: &'a X) -> Option<(String, &'a [(Option<String>, X)])> {
        let X::Call(f, a) = l else { return None };
        match &**f {
            X::Var(n) => self.known(n).map(|k| (k.1, a.as_slice())),
            X::Dot(o, m) if self.module(o) == Some("Object") => Some((format!("Object.{}", m), a)),
            _ => None,
        }
    }
    // the pairs of a dictionary:  d.items()   Object.entries(d)   a Map itself
    fn pairs<'a>(&mut self, l: &'a X) -> Option<&'a X> {
        match l {
            X::Call(f, a) => match &**f {
                X::Dot(o, m) if a.is_empty() && matches!(m.as_str(), "items" | "entries") && matches!(self.plain_t(o), T::Dict(..) | T::Rec(_)) => Some(o),
                X::Dot(o, m) if m == "entries" && self.module(o) == Some("Object") => Some(&a[0].1),
                _ => None,
            },
            X::Var(_) | X::Dot(..) if self.js && matches!(self.plain_t(l), T::Dict(..)) => Some(l),
            _ => None,
        }
    }
    // the loop's own name for each thing, and the lines that go first inside it
    fn loop_name(&mut self, s: &S, name: &str, body: &[S]) -> (String, Vec<String>) {
        let n = self.name(name);
        if name == "_" { return (self.new_name("other"), vec![]) }
        if self.over.iter().any(|h| h.name == name) { return (n, vec![]) }
        if changes_name(body, name) || self.used_later(s, name) {
            let e = self.new_name(&format!("each_{}", n));
            let front = self.set_front(&v(name));
            return (e.clone(), vec![format!("{}{} = {}", front, n, e)]);
        }
        (n, vec![])
    }
    fn for_in(&mut self, s: &S, t: &X, l: &X, body: &[S]) -> Rr<()> {
        let lt = self.ty(l);
        let one_t = self.elem(&lt);
        let low = self.low(l);
        // for i in range(10)
        if let (Some((f, a)), X::Var(name)) = (self.known_call(l).filter(|k| k.0 == "range" || k.0 == "reversed" && matches!(k.1.first(), Some((_, X::Call(f, _))) if is_var(f, "range"))), t) {
            let (a, flip) = match (&f[..], a) { ("reversed", [(_, X::Call(_, a))]) => (a.as_slice(), true), (_, a) => (a, false) };
            let v: Vec<X> = a.iter().map(|x| x.1.clone()).collect();
            let inclusive = v.len() == 4;
            // range(start, stop, step)  with a step that's a name
            if v.len() == 3 && whole(&v[2]).is_none() && !flip && self.low(&v[2]) && !changes_name(body, name) {
                let (lo, hi, by) = (self.plus(&v[0], 0)?, self.plus(&v[1], -1)?, self.x(&v[2])?);
                let (code, first) = self.loop_name(s, name, body);
                if first.is_empty() { self.over.push(Here { name: name.clone(), t: if self.js { T::Real } else { T::Int }, code: code.clone(), off: 0, low }) }
                self.round(s, format!("loop {} from {} to {} by {}", code, lo, hi, by.0), first, body);
                return Ok(());
            }
            let (a, z, by) = match v.len() { 1 => (n(0), v[0].clone(), 1), 2 => (v[0].clone(), v[1].clone(), 1), _ => (v[0].clone(), v[1].clone(), whole(&v[2]).filter(|k| *k != 0).ok_or("steps that aren't a plain number")?) };
            if flip && by != 1 { return no("`reversed` with steps") }
            // up to 7 / 2
            fn part(x: &X) -> bool { match x { X::Bin(o, a, b) => o == "/" || part(a) || part(b), X::Num(_, d) => *d, X::Call(f, _) => matches!(&**f, X::Dot(_, m) if m == "sqrt" || m == "pow" || m == "random"), _ => false } }
            let odd = if self.js { part(&z) } else { !matches!(self.ty(&z), T::Int | T::Unk) };
            if odd && !inclusive {
                if by != 1 || flip { return no("a loop up to a number that may not be whole") }
                let c = self.x(&z)?;
                let (lo, hi) = (self.plus(&a, 0)?, format!("ceiling({}) - 1", c.0));
                let (code, first) = self.loop_name(s, name, body);
                if first.is_empty() { self.over.push(Here { name: name.clone(), t: T::Real, code: code.clone(), off: 0, low }) }
                self.round(s, format!("loop {} from {} to {}", code, lo, hi), first, body);
                return Ok(());
            }
            let (k, plain) = self.places(body, name);
            let used = uses_b(body, name) || self.used_later(s, name);
            let last = if inclusive { 0 } else { -by.signum() };
            if !used && !flip {
                if by.abs() == 1 {
                    let many = if by == 1 { if whole(&a) == Some(0) { self.plus(&z, last + 1)? } else { let d = match whole(&a) { Some(k) => self.plus(&z, last + 1 - k)?, None => self.x(&X::Bin("-".into(), b(z.clone()), b(a.clone())))?.0 }; d } } else { self.x(&X::Bin("-".into(), b(a.clone()), b(z.clone())))?.0 };
                    self.round(s, format!("loop {}", if many.chars().all(|c| c.is_alphanumeric() || c == '_') { many } else { format!("({})", many) }), vec![], body);
                    return Ok(());
                }
            }
            let fixed = changes_name(body, name) || self.used_later(s, name);
            let off = if k > plain && !fixed { 1 } else { 0 };
            let (lo, hi) = (self.plus(&a, off)?, self.plus(&z, last + off)?);
            let (code, first) = self.loop_name(s, name, body);
            let head = if flip { format!("loop {} from {} down to {}", code, hi, lo) } else if by > 0 { format!("loop {} from {} to {}", code, lo, hi) } else { format!("loop {} from {} down to {}", code, lo, hi) };
            let head = if by.abs() > 1 { format!("{} by {}", head, by.abs()) } else { head };
            if first.is_empty() { self.over.push(Here { name: name.clone(), t: if self.js { T::Real } else { T::Int }, code, off: -off, low }) }
            self.round(s, head, first, body);
            return Ok(());
        }
        // for i, name in enumerate(names)
        let mut counted: Option<(X, X, X, i64)> = None;
        if let (Some((f, a)), X::Tuple(ts)) = (self.known_call(l), t) {
            if f == "enumerate" && ts.len() == 2 {
                let from = match a.get(1) { Some(x) => whole(&x.1).ok_or("an `enumerate` that starts at something I can't tell")?, None => 0 };
                counted = Some((ts[0].clone(), ts[1].clone(), a[0].1.clone(), from));
            }
        }
        // for (const [i, x] of xs.entries())
        if let (X::Call(f, a), X::Tuple(ts)) = (l, t) {
            if let X::Dot(o, m) = &**f { if m == "entries" && a.is_empty() && ts.len() == 2 && matches!(self.plain_t(o), T::List(_)) { counted = Some((ts[0].clone(), ts[1].clone(), (**o).clone(), 0)) } }
        }
        if let Some((i, x, list, from)) = counted {
            let X::Var(i) = &i else { return no("this way of giving names to a list") };
            let lt = self.ty(&list);
            let et = self.elem(&lt);
            let mut c = self.list_code(&list)?;
            if self.plain_t(&list) == T::Text { c = format!("letters_of({})", c) }
            let bad = changes_name(body, i) || self.used_later(s, i);
            let low = self.low(&list);
            let mut first = Vec::new();
            let icode = if bad { self.new_name("place") } else { self.name(i) };
            let xcode = match &x {
                X::Var(x) => { let (c, f) = self.loop_name(s, x, body); first.extend(f.clone()); if f.is_empty() { self.over.push(Here { name: x.clone(), t: et, code: c.clone(), off: 0, low }) } c }
                X::Tuple(v) => { let r = self.new_name("row"); for (k, x) in v.iter().enumerate() { let X::Var(x) = x else { return no("a list of names inside another one") }; let _ = k; if let T::Tup(ts) = &et { if ts.len() != v.len() { return no("rows that aren't all as long") } } let _ = x; } let l: Rr<Vec<String>> = v.iter().map(|x| self.target(x)).collect(); first.push(format!("{} = {}", l?.join(", "), r)); r }
                _ => return no("this way of giving names to a list"),
            };
            if bad { let front = self.set_front(&v(i)); first.insert(0, format!("{}{} = {}", front, self.name(i), if from == 1 { icode.clone() } else { format!("{} {} {}", icode, if from > 1 { "+" } else { "-" }, (from - 1).abs()) })) } else { self.over.push(Here { name: i.clone(), t: if self.js { T::Real } else { T::Int }, code: icode.clone(), off: from - 1, low: true }) }
            self.round(s, format!("loop {}, {} in {}", icode, xcode, c), first, body);
            return Ok(());
        }
        if let (Some((f, a)), X::Tuple(ts)) = (self.known_call(l), t) {
            if f == "zip" && a.len() == ts.len() {
                let mut codes = Vec::new();
                for x in a { let mut c = self.x(&x.1)?; if c.1 < 9 || c.0.contains('(') { let t = self.ty(&x.1); let n = self.new_var("side", t); self.put(format!("{} = {}", n, c.0)); c = one(n) } codes.push(c.0) }
                let i = self.new_name("place");
                let first: Rr<Vec<String>> = ts.iter().zip(&codes).map(|(t, c)| Ok(format!("{} = {}[{}]", self.target(t)?, c, i))).collect();
                let many = codes[1..].iter().fold(format!("length({})", codes[0]), |a, c| format!("min({}, length({}))", a, c));
                self.round(s, format!("loop {} from 1 to {}", i, many), first?, body);
                return Ok(());
            }
        }
        // the pairs of a dictionary, maybe sorted
        let mut order: Vec<(bool, bool)> = Vec::new(); // by value?  down?
        let mut inner = l;
        if let Some((f, a)) = self.known_call(l) {
            if f == "sorted" && !a.is_empty() && self.pairs(&a[0].1).is_some() {
                let down = a.iter().any(|x| x.0.as_deref() == Some("reverse") && x.1 == X::Yes(true));
                match a.iter().find(|x| x.0.as_deref() == Some("key")).map(|x| &x.1) {
                    None => order.push((false, down)),
                    Some(X::Fun(p, b)) => {
                        let Body::One(k) = &**b else { return no("this way of sorting") };
                        let ks = match k { X::Tuple(v) => v.clone(), k => vec![k.clone()] };
                        for k in ks {
                            let (k, minus) = match k { X::Un("-", k) => (*k, true), k => (k, false) };
                            match &k { X::At(a, i) if is_var(a, &p[0].name) && matches!(whole(i), Some(0 | 1)) => order.push((whole(i) == Some(1), down != minus)), _ => return no("this way of sorting") }
                        }
                    }
                    _ => return no("this way of sorting"),
                }
                inner = &a[0].1;
            }
        }
        if let (Some(d), X::Tuple(ts)) = (self.pairs(inner), t) {
            let d = d.clone();
            let (kt, vt) = match self.plain_t(&d) { T::Dict(k, v) => (*k, *v), _ => (T::Text, T::Unk) };
            if ts.len() == 2 {
                let (X::Var(k), X::Var(x)) = (&ts[0], &ts[1]) else {
                    // for name, (price, left) in stock.items()
                    let (X::Var(k), X::Tuple(v2)) = (&ts[0], &ts[1]) else { return no("this way of giving names to a list") };
                    let c = self.x(&d)?;
                    let r = self.new_name("row");
                    let names: Rr<Vec<String>> = v2.iter().map(|x| self.target(x)).collect();
                    if !order.is_empty() || num(&kt) { return no("this way of going through a dictionary") }
                    let k = self.name(k);
                    self.round(s, format!("loop {}, {} in {}", k, r, c.0), vec![format!("{} = {}", names?.join(", "), r)], body);
                    return Ok(());
                };
                let mut c = self.x(&d)?.0;
                for (i, (by, down)) in order.iter().enumerate().rev() {
                    let t = format!("sort {} by {}{}", c, if *by { "value" } else { "key" }, if *down { " down" } else { "" });
                    if i == 0 { c = t } else { let n = self.new_name("in_order"); self.put(format!("{} = {}", n, t)); c = n }
                }
                let (mut kc, mut first) = self.loop_name(s, k, body);
                if num(&kt) {
                    if !order.is_empty() && order.iter().any(|o| !o.0) { return no("sorting by keys that are numbers") }
                    let kt2 = self.new_name(&format!("{}_text", self.name(k)));
                    let front = self.set_front(&v(k));
                    first = vec![format!("{}{} = number({})", front, self.name(k), kt2)];
                    kc = kt2;
                } else if kt != T::Text && kt != T::Unk { return no("a dictionary whose keys aren't texts") } else if first.is_empty() { self.over.push(Here { name: k.clone(), t: T::Text, code: kc.clone(), off: 0, low: true }) }
                let (xc, f2) = self.loop_name(s, x, body);
                if f2.is_empty() { let low = self.low(&d); self.over.push(Here { name: x.clone(), t: vt, code: xc.clone(), off: 0, low }) }
                first.extend(f2);
                self.round(s, format!("loop {}, {} in {}", kc, xc, c), first, body);
                return Ok(());
            }
        }
        // everything else:  for name in names
        let c = self.list_code(l)?;
        match t {
            X::Var(name) => {
                let numeric_key = matches!(self.plain_t(l), T::Dict(k, _) if num(&k));
                if numeric_key {
                    let kt = self.new_name(&format!("{}_text", self.name(name)));
                    let front = self.set_front(t);
                    let first = vec![format!("{}{} = number({})", front, self.name(name), kt)];
                    self.round(s, format!("loop {} in {}", kt, c), first, body);
                    return Ok(());
                }
                let (code, first) = self.loop_name(s, name, body);
                if first.is_empty() { self.over.push(Here { name: name.clone(), t: one_t, code: code.clone(), off: 0, low }) }
                self.round(s, format!("loop {} in {}", code, c), first, body);
            }
            X::Tuple(v) => {
                let r = self.new_name("row");
                let l: Rr<Vec<String>> = v.iter().map(|x| self.target(x)).collect();
                self.round(s, format!("loop {} in {}", r, c), vec![format!("{} = {}", l?.join(", "), r)], body);
            }
            _ => return no("this way of giving names to a list"),
        }
        Ok(())
    }
    // something a loop can go through
    pub fn list_code(&mut self, l: &X) -> Rr<String> {
        if let X::Var(f) = l { if let Some((p, t, _)) = self.files.get(f).filter(|f| f.1.is_empty()) { let _ = t; let c = format!("readlines({})", p); self.worth("in Python each line of a file ends with a new-line sign, in Lakerek it doesn't"); return Ok(c) } }
        if let X::Call(f, a) = l { if let X::Dot(o, m) = &**f { if let X::Var(f) = &**o { if self.files.contains_key(f) && a.is_empty() && m == "readlines" { return self.list_code(o) } } } }
        // a function that changes the list while the loop goes through it gets a copy in Python too
        match self.plain_t(l) {
            T::Dict(..) | T::Rec(_) if !self.js || matches!(l, X::Call(..)) => { let c = self.x(l)?; if matches!(self.ty(l), T::Dict(..) | T::Rec(_)) { return Ok(format!("keys({})", c.0)) } Ok(c.0) }
            T::Dict(..) => no("a Map in a loop with one name"),
            T::List(_) | T::Set(_) | T::Tup(_) | T::Text => Ok(self.x(l)?.0),
            T::Unk => { let c = self.x(l)?; if matches!(l, X::Var(_) | X::Dot(..) | X::At(..)) && !self.js { return no("I can't tell if this is a list or a dictionary") } Ok(c.0) }
            T::Obj(_) => no("a loop over a thing with its own way of being gone through"),
            _ => no("I can't tell what this loop goes through"),
        }
    }
    // name = a value that needs a loop to make it. Gives back no when it doesn't know how
    pub fn fill_in(&mut self, name: &str, x: &X, front: &str) -> Rr<bool> {
        if self.tight > 0 { return Ok(false) }
        let line = self.line;
        let st = |d: D| S { line, last: line, d };
        let x = self.as_each(x);
        let n = self.name(name);
        match &x {
            X::Each(k, out, val, rounds) => {
                let push = match (k, val) {
                    ('d', Some(val)) => D::Set(vec![X::At(b(v(name)), out.clone())], (**val).clone()),
                    ('s', _) => D::If(vec![(X::Cmp(vec![(**out).clone(), v(name)], vec!["not in".into()]), vec![st(D::Do(X::Call(b(X::Dot(b(v(name)), "append".into())), vec![(None, (**out).clone())])))])], None),
                    _ => D::Do(X::Call(b(X::Dot(b(v(name)), if self.js { "push" } else { "append" }.into())), vec![(None, (**out).clone())])),
                };
                let mut body = vec![st(push)];
                for (t, l, only) in rounds.iter().rev() {
                    for c in only.iter().rev() { body = vec![st(D::If(vec![(c.clone(), body)], None))] }
                    body = vec![st(D::For(t.clone(), l.clone(), body))];
                }
                self.put(format!("{}{} = {}", front, n, if *k == 'd' { "{}" } else { "[]" }));
                self.strictly(&body)?;
                Ok(true)
            }
            // names.map(x => { ... })   and   nums.reduce((total, x) => ..., 0)
            X::Call(f, a) => {
                let X::Dot(o, m) = &**f else { return Ok(false) };
                let Some((_, X::Fun(ps, fb))) = a.first() else { return Ok(false) };
                if self.module(o).is_some() { return Ok(false) }
                let ps: Vec<String> = ps.iter().map(|p| p.name.clone()).collect();
                let how = match m.as_str() { "map" => 1, "filter" => 2, "reduce" => 3, _ => return Ok(false) };
                let skip = (how == 3) as usize;
                let Some(x) = ps.get(skip).cloned() else { return Ok(false) };
                if how == 3 && a.len() < 2 { return no("`reduce` without a first value") }
                let mut body = match &**fb { Body::One(e) => vec![st(D::Give(Some(e.clone())))], Body::Many(b) => b.clone() };
                let mut acc = n.clone();
                let lt = self.ty(o);
                let et = self.elem(&lt);
                let start = if how == 3 {
                    let t = self.ty(&X::Call(f.clone(), a.clone()));
                    let c = self.want(&a[1].1, &t)?.0;
                    let k = self.cur;
                    self.funs[k].locals.insert(ps[0].clone());
                    if ps[0] != name { self.over.push(Here { name: ps[0].clone(), t, code: n.clone(), off: 0, low: false }) }
                    acc = n.clone();
                    c
                } else { "[]".into() };
                self.put(format!("{}{} = {}", front, n, start));
                // the answer of the last line needs no `skip` after it
                let c = self.list_code(o)?;
                let xn = self.name(&x);
                self.over.push(Here { name: x.clone(), t: et, code: xn.clone(), off: 0, low: false });
                let head = match ps.get(skip + 1) { Some(i) => { let i2 = self.name(i); self.over.push(Here { name: i.clone(), t: T::Real, code: i2.clone(), off: -1, low: true }); format!("loop {}, {} in {}", i2, xn, c) } None => format!("loop {} in {}", xn, c) };
                let was = self.back.replace((xn, acc, how));
                self.put(head);
                let last = body.pop();
                self.ind += 1;
                let r = self.strictly(&body);
                let r2 = match last { Some(l) => self.strictly(&[l]), None => Ok(()) };
                self.ind -= 1;
                self.back = was;
                if self.out.last().map_or(false, |l| l.trim() == "skip") { self.out.pop(); }
                self.put("end loop");
                r?;
                r2?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }
    // these lines came from one line, so if one of them doesn't work the whole line is a TODO
    fn strictly(&mut self, b: &[S]) -> Rr<()> {
        let (n, over) = (self.made.todo.len(), self.over.len());
        self.block(b);
        self.over.truncate(over);
        if self.made.todo.len() > n { let why = self.made.todo[n].2.clone(); self.made.todo.truncate(n); return Err(why) }
        Ok(())
    }

    // ---- functions and things ----
    pub fn kind_text(&self, t: &T) -> Option<String> {
        Some(match t {
            T::Int | T::Float | T::Real => "number".into(),
            T::Text => "text".into(),
            T::Bool => "yes/no".into(),
            T::List(t) | T::Set(t) => format!("list of {}", self.kind_text(t)?),
            T::Dict(_, t) => format!("dictionary of {}", self.kind_text(t)?),
            T::Obj(c) if self.classes[*c].poly => format!("any_{}", self.fun_name(&self.classes[*c].c.name)),
            T::Obj(c) => self.fun_name(&self.classes[*c].c.name),
            _ => return None,
        })
    }
    fn input(&mut self, k: usize, p: &Par) -> Rr<String> {
        if p.rest > 0 && p.rest < 7 { return no("a function that takes any number of inputs") }
        let t = self.funs[k].kinds.get(&p.name).cloned().unwrap_or(T::Unk);
        if t == T::Mix { return no(format!("the input `{}` gets more than one kind of value", p.name)) }
        let n = self.name(&p.name);
        let plain = match &t { T::Maybe(t) => (**t).clone(), t => t.clone() };
        let mut o = n;
        let said = p.kind != Kd::Any && self.kind(&p.kind) != T::Unk;
        if said || self.is_poly(&plain) || matches!(plain, T::List(_) | T::Dict(..)) && self.funs[k].called == false {
            if let Some(kt) = self.kind_text(&plain) { o.push_str(&format!(" as {}", kt)) }
        }
        if let Some(r) = &p.ready {
            let c = self.want(r, &t)?;
            if c.1 < 5 { return no("a ready-made value that has to be worked out") }
            o.push_str(&format!(" or {}", c.0));
        }
        Ok(o)
    }
    fn fun(&mut self, k: usize) -> Rr<()> {
        let was = (self.cur, std::mem::take(&mut self.seen), std::mem::take(&mut self.over), std::mem::take(&mut self.files));
        self.cur = k;
        let r = self.fun_in(k);
        self.cur = was.0;
        self.seen = was.1;
        self.over = was.2;
        self.files = was.3;
        r
    }
    // what's sent to a route and only gets passed on is a text
    fn sent_texts(&mut self) {
        let mut any = false;
        for k in 0..self.funs.len() {
            let f = &self.funs[k].f;
            if !f.name.starts_with(crate::convert_web::OWN) { continue }
            for (n, line) in f.inputs.iter().map(|p| (p.name.clone(), f.line)).collect::<Vec<_>>() {
                if self.funs[k].kinds.get(&n).map_or(true, |t| *t == T::Unk) {
                    self.funs[k].kinds.insert(n.clone(), T::Text);
                    self.made.notes.push((line, format!("I couldn't tell what kind of value `{}` is, so it's a text here", n)));
                    any = true;
                }
            }
        }
        if any { self.learn() }
    }
    // when get "/users/:id" id as number
    fn route(&mut self, k: usize) -> Rr<()> {
        use crate::convert_web::{IN_PATH, SENT};
        let f = self.funs[k].f.clone();
        let (method, path) = f.name[1..].split_once(' ').unwrap();
        let mut path: Vec<String> = path.split('/').map(|p| p.to_string()).collect();
        let (mut ins, mut first) = (Vec::new(), Vec::new());
        for p in &f.inputs {
            let t = match self.funs[k].kinds.get(&p.name).cloned().unwrap_or(T::Unk) { T::Maybe(t) => *t, t => t };
            let t = match t {
                T::Mix => return no(format!("`{}`, which is used as more than one kind of value", p.name)),
                T::Unk => T::Text,
                t => t,
            };
            let n = self.name(&p.name);
            let kind = self.kind_text(&t).ok_or(format!("I can't tell what kind of value `{}` is", p.name))?;
            if p.rest == IN_PATH {
                path.iter_mut().for_each(|x| if *x == format!(":{}", p.name) { *x = format!(":{}", n) });
                ins.push(format!("{} as {}", n, kind));
            } else if p.rest == SENT && n == p.name {
                self.made.notes.push((f.line, format!("when `{}` isn't sent, Lakerek answers 400 by itself", n)));
                ins.push(format!("{} as {}", n, kind));
            } else {
                let ready = match &p.ready { Some(r) => Some(self.x(r)?.0).filter(|r| r != "\"\""), None => None };
                if ready.is_some() && t == T::Text { self.made.notes.push((f.line, format!("an empty `{}` counts as not sent here", p.name))) }
                first.push(match &t {
                    T::Text => format!("{} = posted(\"{}\"){}", n, p.name, ready.map_or(String::new(), |r| format!(" or {}", r))),
                    T::Bool => format!("{} = posted(\"{}\") = \"true\"", n, p.name),
                    t if num(t) => format!("{} = number(posted(\"{}\") or \"{}\")", n, p.name, ready.unwrap_or("0".into())),
                    _ => return no("a list or a thing that may not be sent"),
                });
            }
        }
        if let Some(t) = &f.said { self.said(t) }
        self.put(format!("when {} \"{}\"{}{}", method, path.join("/"), if ins.is_empty() { "" } else { " " }, ins.join(", ")));
        self.shown = self.shown.max(f.line);
        first.into_iter().for_each(|l| self.put(format!("  {}", l)));
        if self.funs[k].gives == T::Mix { return no("a route that answers with different kinds of values") }
        self.inside(&f.body);
        self.put("end when");
        Ok(())
    }
    fn fun_in(&mut self, k: usize) -> Rr<()> {
        let f = self.funs[k].f.clone();
        if f.name.starts_with(crate::convert_web::OWN) { return self.route(k) }
        let mut front = "function";
        for m in &f.marks {
            match word(m) {
                "property" | "abstractmethod" | "override" | "" | "cached_property" => {}
                "lru_cache" | "cache" => front = "remember function",
                "setter" => return no("a function that runs when a part is set"),
                "star" => return no("a function with `yield`"),
                w => return no(format!("the mark @{} above a function", w)),
            }
        }
        if f.name.starts_with("__") && f.name.ends_with("__") && self.funs[k].class.is_some() && !matches!(f.name.as_str(), "__str__" | "__repr__" | "__add__" | "__sub__" | "__mul__" | "__truediv__" | "__eq__" | "__lt__" | "__len__") {
            return no(format!("Lakerek has no `{}`", f.name));
        }
        if self.funs[k].yields {
            let mut forever = false;
            each_s(&f.body, &mut |s| forever |= matches!(&s.d, D::While(X::Yes(true), _)));
            if forever { return no("a function that gives values without ever ending") }
        }
        if any_x(&f.body, &mut |x| is_var(x, "arguments") && self.js) { return no("`arguments`") }
        let ins: Rr<Vec<String>> = f.inputs.iter().map(|p| self.input(k, p)).collect();
        let ins = ins?.join(", ");
        let name = match self.funs[k].class { Some(c) => format!("{}.{}", self.fun_name(&self.classes[c].c.name), self.method_name(c, &f.name)), None => self.fun_name(&f.name) };
        let mut gives = String::new();
        let gt = self.funs[k].gives.clone();
        let poly = self.funs[k].class.map_or(false, |c| (0..self.classes.len()).any(|b| self.classes[b].poly && self.is_base(c, b) && self.method(b, &f.name).is_some()));
        if (f.gives != Kd::Any || poly) && !self.funs[k].yields { if let Some(t) = self.kind_text(&gt) { gives = format!(" gives {}", t) } }
        if let Some(t) = &f.said { self.said(t) }
        let head = format!("{} {}{}{}{} =", front, name, if ins.is_empty() { "" } else { " " }, ins, gives);
        // function double x = x * 2
        let real: Vec<&S> = f.body.iter().filter(|s| !matches!(s.d, D::Own(_) | D::Pass)).collect();
        if let [S { d: D::Give(Some(x)), line, .. }] = real[..] {
            if !matches!(x, X::Tuple(_)) && gt != T::Mix && !self.notes.own.keys().any(|l| *l > f.line && *l <= *line) {
                let (at, notes) = (self.out.len(), self.made.notes.len());
                self.tight += 1;
                let c = self.want(x, &gt);
                self.tight -= 1;
                if let Ok(c) = c {
                    let l = format!("{} {}", head, c.0);
                    if l.len() + self.ind * 2 < 100 && !c.0.contains("\n") && !c.0.contains("sorted(") { self.put(l); let ln = *line; self.shown = self.shown.max(ln); self.tail(f.line); self.tail(ln); return Ok(()) }
                }
                self.out.truncate(at);
                self.made.notes.truncate(notes);
            }
        }
        self.put(head);
        self.tail(f.line);
        self.shown = self.shown.max(f.line);
        self.inside(&f.body);
        self.put("end function");
        Ok(())
    }
    fn said(&mut self, t: &str) {
        for l in t.trim().lines() {
            let l = l.trim();
            if !l.is_empty() { self.put(format!("# {}", l)) }
        }
    }
    fn blank(&self, t: &T) -> Rr<String> {
        Ok(match t { T::Int | T::Float | T::Real => "0".into(), T::Text => "\"\"".into(), T::Bool => "no".into(), T::List(_) | T::Set(_) | T::Tup(_) => "[]".into(), T::Dict(..) => "{}".into(), T::Obj(_) | T::Nil => "nothing".into(), T::Maybe(t) => return self.blank(t), _ => return no("I can't tell what kind of value one of its parts holds") })
    }
    fn part_line(&mut self, c: usize, f: &str, ready: Option<&X>, need: bool) -> Rr<String> {
        let t = self.field(c, f).unwrap_or(T::Unk);
        if t == T::Mix { return no(format!("the part `{}` holds more than one kind of value", f)) }
        let mut o = self.part_name(f);
        if let T::Maybe(m) = &t {
            if let T::Obj(_) = **m { return Ok(format!("{} as {} or nothing", o, self.kind_text(m).unwrap())) }
        }
        let plain = match &t { T::Maybe(t) => (**t).clone(), t => t.clone() };
        match self.kind_text(&plain) {
            Some(k) => o.push_str(&format!(" as {}", k)),
            None if matches!(plain, T::Unk | T::Nil) => return no(format!("I can't tell what kind of value the part `{}` holds", f)),
            None => {}
        }
        match ready {
            Some(x) => { let c = self.want(x, &t)?; o.push_str(&format!(" or {}", c.0)) }
            None if need => { let b = self.blank(&t)?; o.push_str(&format!(" or {}", b)) }
            None => {}
        }
        Ok(o)
    }
    // thing account has owner as text, balance as number or 0
    fn thing_line(&mut self, c: usize) -> Rr<()> {
        let k = &self.classes[c];
        let (simple, plain, inputs, make, fields) = (k.simple, k.plain, k.inputs.clone(), k.make.clone(), k.fields.clone());
        let mut parts = Vec::new();
        for (f, _) in &fields {
            let ready = if plain { inputs.iter().find(|p| p.name == *f).and_then(|p| p.ready.clone()) } else { match make.iter().find(|m| m.0 == *f).map(|m| &m.1) { Some(From::In(p)) => inputs.iter().find(|i| i.name == *p).and_then(|i| i.ready.clone()), Some(From::Fixed(x)) => Some(x.clone()), None => None } };
            let maybe = plain && self.js && matches!(self.field(c, f), Some(T::Maybe(_)));
            parts.push(self.part_line(c, f, if simple { ready.as_ref().filter(|x| !matches!(x, X::Call(..) | X::New(..))) } else { None }, !simple || maybe || matches!(ready, Some(X::Call(..) | X::New(..))))?);
        }
        let name = self.fun_name(&self.classes[c].c.name);
        let base = self.classes[c].base.filter(|b| !self.classes[*b].c.body.is_empty() || !self.classes[*b].fields.is_empty());
        let faces: Vec<String> = (0..self.classes.len()).filter(|b| self.classes[*b].poly && self.is_base(c, *b)).map(|b| format!("any_{}", self.fun_name(&self.classes[b].c.name))).collect();
        let mut is = Vec::new();
        if let Some(b) = base { is.push(format!("a {}", self.fun_name(&self.classes[b].c.name))) }
        is.extend(faces);
        if parts.is_empty() && base.map_or(true, |b| self.classes[b].fields.is_empty()) { parts.push("made as yes/no or yes".into()) }
        self.put(format!("thing {}{}{}", name, if is.is_empty() { String::new() } else { format!(" is {}", is.join(" and ")) }, if parts.is_empty() { String::new() } else { format!(" has {}", parts.join(", ")) }));
        self.tail(self.classes[c].c.line);
        Ok(())
    }
    fn class(&mut self, c: usize) -> Rr<()> {
        let k = self.classes[c].c.clone();
        if self.classes[c].problem {
            for m in &k.body { if let D::Fun(f) = &m.d { if f.name != "__init__" { return no("a kind of problem with functions of its own") } } }
            if let Some(i) = self.classes[c].init { let ins = self.funs[i].f.inputs.clone(); let a: Vec<(Option<String>, X)> = ins.iter().map(|p| (None, X::Var(p.name.clone()))).collect(); self.problem_words(c, &a)?; }
            self.shown = self.shown.max(k.line);
            return Ok(());
        }
        for m in &k.marks { if !matches!(word(m), "dataclass" | "total_ordering") { return no(format!("the mark @{} above a class", word(m))) } }
        if let Some(x) = k.on.iter().find(|x| !matches!(word(x), "object" | "ABC" | "NamedTuple" | "TypedDict") && !self.class_at.contains_key(word(x))) { return no(format!("a class built on {}", word(x))) }
        if k.on.iter().filter(|x| self.class_at.contains_key(word(x))).count() > 1 { return no("a class built on two others") }
        // different things in one list: say what they have in common first
        if self.classes[c].poly {
            let any = format!("any_{}", self.fun_name(&k.name));
            self.put(format!("interface {}", any));
            self.ind += 1;
            let mut chain = vec![c];
            while let Some(b) = self.classes[*chain.last().unwrap()].base { chain.push(b) }
            for b in chain.iter().rev() { for (f, _) in self.classes[*b].fields.clone() { let l = self.part_line(c, &f, None, false)?; self.put(format!("has {}", l)) } }
            let mut funs: Vec<usize> = Vec::new();
            for b in chain.iter().rev() { let mut v: Vec<usize> = self.classes[*b].funs.values().copied().collect(); v.sort(); for i in v { if !funs.iter().any(|f| self.funs[*f].f.name == self.funs[i].f.name) { funs.push(i) } } }
            for i in funs {
                let f = self.funs[i].f.clone();
                if f.name == "__init__" || matches!(f.name.as_str(), "__str__" | "__repr__") { continue }
                let mut ins = Vec::new();
                for p in &f.inputs { let t = self.funs[i].kinds.get(&p.name).cloned().unwrap_or(T::Unk); let Some(k) = self.kind_text(&t) else { return no(format!("I can't tell what kind of value `{}` takes", f.name)) }; ins.push(format!("{} as {}", self.name(&p.name), k)) }
                // the answer of whichever thing says what it gives
                let mut g = self.funs[i].gives.clone();
                for o in 0..self.classes.len() { if self.is_base(o, c) { if let Some(m) = self.classes[o].funs.get(&f.name).copied() { let t = self.funs[m].gives.clone(); g = self.mix(&g, &t) } } }
                for o in 0..self.classes.len() { if self.is_base(o, c) { if let Some(m) = self.classes[o].funs.get(&f.name).copied() { self.funs[m].gives = g.clone() } } }
                let g = match g { T::Nil | T::Unk => String::new(), g => format!(" gives {}", self.kind_text(&g).ok_or(format!("I can't tell what `{}` gives", f.name))?) };
                self.put(format!("can {}{}{}{}", self.method_name(c, &f.name), if ins.is_empty() { "" } else { " " }, ins.join(", "), g));
            }
            self.ind -= 1;
            self.put("end interface");
        }
        if let Some(t) = &k.said { self.said(t) }
        self.thing_line(c)?;
        self.shown = self.shown.max(k.line);
        // a constructor that does more than remember its inputs
        if !self.classes[c].simple {
            let Some(i) = self.classes[c].init else { return no("the constructor of this class is too different") };
            let f = self.funs[i].f.clone();
            self.above(f.line);
            let at = self.out.len();
            let was = (self.cur, std::mem::take(&mut self.seen), std::mem::take(&mut self.over));
            self.cur = i;
            let r = (|| -> Rr<()> {
                let ins: Rr<Vec<String>> = f.inputs.iter().map(|p| self.input(i, p)).collect();
                let ins = ins?.join(", ");
                if let Some(t) = &f.said { self.said(t) }
                self.put(format!("function {}.set_up{}{} =", self.fun_name(&k.name), if ins.is_empty() { "" } else { " " }, ins));
                self.shown = self.shown.max(f.line);
                let had = self.made.todo.len();
                self.inside(&f.body);
                self.put("end function");
                if self.made.todo.len() > had && false { return no("") }
                let names: Vec<String> = f.inputs.iter().map(|p| self.name(&p.name)).collect();
                self.put(format!("function new_{}{}{} =", self.fun_name(&k.name), if ins.is_empty() { "" } else { " " }, ins));
                self.put(format!("  made = {}()", self.fun_name(&k.name)));
                self.put(format!("  made.set_up({})", names.join(", ")));
                self.put("  return made");
                self.put("end function");
                Ok(())
            })();
            self.cur = was.0;
            self.seen = was.1;
            self.over = was.2;
            if let Err(e) = r { self.out.truncate(at); return Err(e) }
        }
        for m in &k.body {
            match &m.d {
                D::Fun(f) if f.name == "__init__" => { self.shown = self.shown.max(m.last) }
                D::Fun(f) => {
                    let i = self.classes[c].funs.get(&if mark(&f.marks, "setter").is_some() { format!("{}=", f.name) } else { f.name.clone() }).copied();
                    let Some(i) = i else { continue };
                    // def balance(self): return self._balance
                    if self.funs[i].prop { if let [S { d: D::Give(Some(X::Dot(a, p))), .. }] = &self.funs[i].f.body[..] { if **a == X::Me && self.part_name(p) == self.part_name(&f.name) { self.shown = self.shown.max(m.last); continue } } }
                    if f.name == "__repr__" && self.classes[c].funs.contains_key("__str__") { self.shown = self.shown.max(m.last); continue }
                    self.above(m.line);
                    self.line = m.line;
                    let (at, todo, notes, ind) = (self.out.len(), self.made.todo.len(), self.made.notes.len(), self.ind);
                    let stub = matches!(self.funs[i].f.body.iter().filter(|s| !matches!(s.d, D::Own(_))).map(|s| &s.d).collect::<Vec<_>>()[..], [D::Pass] | [] | [D::Raise(_)] | [D::Do(X::None)]);
                    let is_base = (0..self.classes.len()).any(|o| o != c && self.is_base(o, c) && self.classes[o].funs.contains_key(&f.name));
                    let r = if stub && is_base { self.stub(i, c) } else { self.fun(i) };
                    if let Err(why) = r {
                        self.out.truncate(at);
                        self.made.todo.truncate(todo);
                        self.made.notes.truncate(notes);
                        self.ind = ind;
                        self.tight = 0;
                        self.todo(m, why);
                    }
                    self.shown = self.shown.max(m.last);
                }
                D::Bad(why) => { self.above(m.line); self.todo(m, why.clone()) }
                _ => { self.shown = self.shown.max(m.last) }
            }
        }
        Ok(())
    }
    // a function each thing makes in its own way
    fn stub(&mut self, i: usize, c: usize) -> Rr<()> {
        let f = self.funs[i].f.clone();
        let mut g = self.funs[i].gives.clone();
        for o in 0..self.classes.len() { if self.is_base(o, c) { if let Some(m) = self.classes[o].funs.get(&f.name).copied() { let t = self.funs[m].gives.clone(); g = self.mix(&g, &t) } } }
        let was = self.cur;
        self.cur = i;
        let ins: Rr<Vec<String>> = f.inputs.iter().map(|p| self.input(i, p)).collect();
        self.cur = was;
        let ins = ins?.join(", ");
        let gives = self.kind_text(&g).filter(|_| self.classes[c].poly).map_or(String::new(), |k| format!(" gives {}", k));
        if let Some(t) = &f.said { self.said(t) } else { self.put("# each kind has its own") }
        self.put(format!("function {}.{}{}{}{} =", self.fun_name(&self.classes[c].c.name), self.method_name(c, &f.name), if ins.is_empty() { "" } else { " " }, ins, gives));
        if !matches!(g, T::Nil | T::Unk) { let b = self.blank(&g)?; self.put(format!("  return {}", b)) }
        self.put("end function");
        Ok(())
    }
    pub fn has_prop(&mut self, c: usize, f: &str) -> Option<String> {
        let m = self.method(c, f)?;
        if !self.funs[m].prop { return None }
        if let [S { d: D::Give(Some(X::Dot(a, p))), .. }] = &self.funs[m].f.body[..] { if **a == X::Me && self.part_name(p) == self.part_name(f) { return Some(self.part_name(p)) } }
        Some(format!("{}()", self.method_name(self.funs[m].class.unwrap(), f)))
    }
    pub fn method_code(&self, c: usize, m: &str) -> Option<(usize, String)> {
        let k = self.method(c, m)?;
        Some((k, self.method_name(self.funs[k].class.unwrap(), m)))
    }

    // { title, done } that comes from JSON, or that may not be found, has to be a thing of its own in Lakerek
    fn shapes(&mut self) {
        let mut found: Vec<(Vec<(String, T)>, String)> = Vec::new();
        fn inside(t: &T, name: &str, out: &mut Vec<(Vec<(String, T)>, String)>) {
            match t {
                T::Rec(f) => { out.push((f.clone(), name.to_string())); f.iter().for_each(|f| inside(&f.1, &f.0, out)) }
                T::List(t) | T::Maybe(t) | T::Dict(_, t) | T::Set(t) => inside(t, name, out),
                T::Tup(v) => v.iter().for_each(|t| inside(t, name, out)),
                _ => {}
            }
        }
        fn maybe(t: &T) -> bool { match t { T::Maybe(t) => matches!(**t, T::Rec(_)) || maybe(t), T::List(t) | T::Dict(_, t) => maybe(t), _ => false } }
        for k in 0..self.funs.len() {
            self.cur = k;
            let f = self.funs[k].f.clone();
            // values that are read from JSON
            let mut set: Vec<(X, String)> = Vec::new();
            each_s(&f.body, &mut |s| match &s.d {
                D::Set(t, x) if t.len() == 1 && reads_json(x) => set.push((t[0].clone(), word(&t[0]).to_string())),
                D::Kind(t, _, Some(x)) if reads_json(x) => set.push((t.clone(), word(t).to_string())),
                D::Give(Some(x)) if reads_json(x) => set.push((X::None, f.name.clone())),
                _ => {}
            });
            for (t, n) in set { let t = if t == X::None { self.funs[k].gives.clone() } else { self.ty(&t) }; inside(&t, &n, &mut found) }
            // things.find(...)
            let mut lists: Vec<X> = Vec::new();
            look_all(&f.body, &mut |x| if let X::Call(g, _) = x { if let X::Dot(l, m) = &**g { if m == "find" && self.js || m == "get" { lists.push((**l).clone()) } } });
            for l in lists { let t = self.ty(&l); if let T::List(e) | T::Dict(_, e) = &t { if matches!(**e, T::Rec(_)) { inside(e, word(&l), &mut found) } } }
            let kinds: Vec<(String, T)> = self.funs[k].kinds.clone().into_iter().collect();
            for (n, t) in kinds { if maybe(&t) { inside(&t, &n, &mut found) } }
            let g = self.funs[k].gives.clone();
            if maybe(&g) { inside(&g, &f.name, &mut found) }
        }
        self.cur = 0;
        for c in 0..self.classes.len() { for (n, t) in self.classes[c].fields.clone() { if maybe(&t) { inside(&t, &n, &mut found) } } }
        let mut made = false;
        for (fields, name) in found {
            let mut names: Vec<String> = fields.iter().map(|f| f.0.clone()).collect();
            names.sort();
            if self.recs.iter().any(|r| r.0 == names) { continue }
            let name = name.trim_start_matches("load_").trim_start_matches("read_").trim_start_matches("get_").trim_start_matches('_').to_string();
            let mut one = if let Some(t) = name.strip_suffix("ies") { format!("{}y", t) } else { name.strip_suffix('s').filter(|t| !t.ends_with('s')).unwrap_or(&name).to_string() };
            if one.is_empty() { one = "one".into() }
            let used: HashSet<String> = self.names.values().map(|n| n.to_lowercase()).collect();
            if used.contains(&one.to_lowercase()) || TAKEN.contains(&one.as_str()) || USED.contains(&one.as_str()) { one = format!("{}_info", one) }
            while used.contains(&one.to_lowercase()) { one.push_str("_2") }
            let at = self.classes.len();
            self.names.insert(one.clone(), one.clone());
            self.class_at.insert(one.clone(), at);
            let inputs = fields.iter().map(|f| Par { name: f.0.clone(), kind: Kd::Any, ready: None, rest: 0 }).collect();
            let c = Cl { name: one, on: vec![], body: vec![], said: None, marks: vec![], line: 0 };
            self.classes.push(Cls { c, base: None, fields: fields.clone(), ready: HashMap::new(), funs: HashMap::new(), make: vec![], simple: true, problem: false, poly: false, init: None, inputs, plain: true });
            self.recs.push((names, at));
            made = true;
        }
        if !made { return }
        fn swap(t: &T, recs: &[(Vec<String>, usize)]) -> T {
            match t {
                T::Rec(f) => { let mut n: Vec<String> = f.iter().map(|f| f.0.clone()).collect(); n.sort(); match recs.iter().find(|r| r.0 == n) { Some(r) => T::Obj(r.1), None => T::Rec(f.iter().map(|f| (f.0.clone(), swap(&f.1, recs))).collect()) } }
                T::List(t) => T::List(Box::new(swap(t, recs))),
                T::Set(t) => T::Set(Box::new(swap(t, recs))),
                T::Maybe(t) => T::Maybe(Box::new(swap(t, recs))),
                T::Dict(k, t) => T::Dict(k.clone(), Box::new(swap(t, recs))),
                T::Tup(v) => T::Tup(v.iter().map(|t| swap(t, recs)).collect()),
                t => t.clone(),
            }
        }
        let recs = self.recs.clone();
        for f in self.funs.iter_mut() { f.gives = swap(&f.gives, &recs); for t in f.kinds.values_mut() { *t = swap(t, &recs) } }
        for c in self.classes.iter_mut() { for f in c.fields.iter_mut() { f.1 = swap(&f.1, &recs) } }
        self.learn();
        // more may have turned up now that these have a name
        if self.recs.len() < 12 { self.shapes() }
    }
}
fn changes_name(body: &[S], n: &str) -> bool {
    let mut y = false;
    each_s(body, &mut |s| {
        let mut o = HashSet::new();
        match &s.d { D::Set(t, _) => t.iter().for_each(|t| target_names(t, &mut o)), D::Kind(t, _, Some(_)) | D::Op(t, ..) | D::For(t, ..) => target_names(t, &mut o), _ => {} }
        y |= o.contains(n);
    });
    y
}
fn names_same(f: &HashMap<String, usize>, c: &HashMap<String, usize>, n: &str) -> bool {
    f.contains_key(n) || c.contains_key(n)
}
fn top_comma(t: &str) -> bool {
    let (mut deep, mut q) = (0, None);
    for c in t.chars() {
        match (q, c) { (Some(x), y) if x == y => q = None, (Some(_), _) => {} (None, '"' | '\'') => q = Some(c), (None, '(' | '[' | '{') => deep += 1, (None, ')' | ']' | '}') => deep -= 1, (None, ',') if deep == 0 => return true, _ => {} }
    }
    false
}
