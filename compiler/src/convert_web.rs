// Web servers: the routes of Express (JavaScript) and Flask (Python) become   when get "/x" ... end when
// This runs before anything else and only changes the tree: every route becomes a function with a special name,
// what was sent becomes its inputs, and the answer becomes what it gives back.
use crate::convert::*;
use crate::convert_kinds::{is_var, word};
use std::collections::HashMap;

// names with this in front are Lakerek's own words, and not names of the program
pub const OWN: char = '\u{4}';
// what an input of a route is (Par.rest)
pub const IN_PATH: u8 = 7;
pub const SENT: u8 = 8;
pub const MAYBE_SENT: u8 = 9;

type Rr<T> = Result<T, String>;
fn var(n: &str) -> X {
    X::Var(n.into())
}
fn own(n: &str, a: Vec<X>) -> X {
    X::Call(Box::new(var(&format!("{}{}", OWN, n))), a.into_iter().map(|x| (None, x)).collect())
}
fn dot_of<'a>(x: &'a X, name: &str) -> Option<&'a X> {
    match x { X::Dot(a, m) if m == name => Some(a), _ => None }
}
fn called<'a>(x: &'a X, name: &str) -> Option<&'a Vec<(Option<String>, X)>> {
    match x { X::Call(f, a) if is_var(f, name) => Some(a), _ => None }
}

struct Web {
    js: bool,
    notes: Vec<(usize, String)>,
    line: usize,
}

pub fn routes(tree: Vec<S>, js: bool) -> (Vec<S>, Vec<(usize, String)>) {
    // process.env.PORT || 3000   is a text or a number, and in Lakerek a name keeps one kind
    let tree = if js { swap_all(&tree, &|x| match x { X::Or(v) => match &v[..] { [e @ X::Dot(o, _), X::Num(n, _)] if dot_of(o, "env").map_or(false, |p| is_var(p, "process")) => Some(X::Call(Box::new(var("Number")), vec![(None, X::Or(vec![e.clone(), X::Str(n.clone())]))])), _ => None }, _ => None }) } else { tree };
    // the servers of this program, and where each one's addresses start
    let mut apps: HashMap<String, String> = HashMap::new();
    for s in &tree {
        let (D::Set(_, x) | D::Kind(_, _, Some(x))) = &s.d else { continue };
        let name = match &s.d { D::Set(t, _) if t.len() == 1 => word(&t[0]), D::Kind(t, ..) => word(t), _ => continue };
        let X::Call(f, a) = x else { continue };
        let is = if js { is_var(f, "express") && a.is_empty() || matches!(&**f, X::Dot(o, m) if is_var(o, "express") && m == "Router") || is_var(f, "Router") } else { is_var(f, "Flask") || is_var(f, "Blueprint") };
        let start = a.iter().find(|a| a.0.as_deref() == Some("url_prefix")).map_or(String::new(), |a| if let X::Str(p) = &a.1 { p.clone() } else { String::new() });
        if is { apps.insert(name.to_string(), start); }
    }
    if apps.is_empty() {
        return (tree, vec![]);
    }
    let mut w = Web { js, notes: vec![], line: 0 };
    // app.use("/api", router)
    for s in &tree {
        let D::Do(X::Call(f, a)) = &s.d else { continue };
        if let (X::Dot(o, m), [(_, X::Str(p)), (_, X::Var(r))]) = (&**f, &a[..]) {
            if m == "use" && apps.contains_key(word(o)) && apps.contains_key(r) { let p = format!("{}{}", apps[word(o)], p); apps.insert(r.clone(), p); }
        }
    }
    // a handler that has a name:  app.get("/x", showAll)
    let funs: HashMap<String, F> = tree.iter().filter_map(|s| if let D::Fun(f) = &s.d { Some((f.name.clone(), f.clone())) } else { None }).collect();
    let mut gone: Vec<String> = Vec::new();
    let (mut out, mut last) = (Vec::new(), Vec::new());
    w.lines(tree, &apps, &funs, &mut gone, &mut out, &mut last);
    out.extend(last);
    let out = out.into_iter().map(|s| if matches!(&s.d, D::Fun(f) if gone.contains(&f.name)) { S { d: D::Pass, ..s } } else { s }).collect();
    (out, w.notes)
}

impl Web {
    fn say(&mut self, t: &str) {
        self.notes.push((self.line, t.to_string()));
    }
    fn lines(&mut self, tree: Vec<S>, apps: &HashMap<String, String>, funs: &HashMap<String, F>, gone: &mut Vec<String>, out: &mut Vec<S>, end: &mut Vec<S>) {
        for s in tree {
            self.line = s.line;
            let is_app = |x: &X| matches!(x, X::Var(n) if apps.contains_key(n));
            let d = match &s.d {
                D::Own(v) => D::Own(v.iter().filter(|n| !apps.contains_key(*n)).cloned().collect()),
                D::Set(t, _) if t.len() == 1 && is_app(&t[0]) => D::Pass,
                D::Kind(t, _, _) if is_app(t) => D::Pass,
                D::Set(t, x) if t.len() == 1 && is_app(x) && matches!(&t[0], X::Dot(..)) => D::Pass, // module.exports = app
                // if __name__ == "__main__":
                D::If(a, None) if !self.js && a.len() == 1 && matches!(&a[0].0, X::Cmp(v, _) if v.iter().any(|x| is_var(x, "__name__"))) => {
                    let mut inside = Vec::new();
                    self.lines(a[0].1.clone(), apps, funs, gone, &mut inside, end);
                    out.extend(inside);
                    continue;
                }
                D::Do(X::Call(f, a)) => match &**f {
                    X::Dot(o, m) if is_app(o) => {
                        let start = apps[word(o)].clone();
                        match (self.js, m.as_str()) {
                            (_, "listen" | "run") => {
                                let port = if self.js { a.first().map(|x| x.1.clone()).filter(|x| !matches!(x, X::Fun(..))) } else { Some(a.iter().find(|x| x.0.as_deref() == Some("port")).map_or(X::Num("5000".into(), false), |x| x.1.clone())) };
                                let Some(port) = port else { out.push(S { d: D::Bad("a server that doesn't say its number".into()), ..s }); continue };
                                self.say("this server only answers your own computer. For your whole network, write  , everyone  after its number");
                                end.push(S { d: D::Do(own("serve", vec![port])), ..s });
                                continue;
                            }
                            (true, "get" | "post" | "put" | "delete" | "patch") if a.len() > 1 => match self.express(m, &start, a, funs, gone, s.line) { Ok(d) => d, Err(why) => D::Bad(why) },
                            (true, "use") => match self.used(a, apps) { Ok(d) => d, Err(why) => D::Bad(why) },
                            (true, "set" | "disable" | "enable") => D::Pass,
                            _ => s.d.clone(),
                        }
                    }
                    _ => s.d.clone(),
                },
                D::Fun(f) if !self.js => {
                    let mark = f.marks.iter().find_map(|m| if let X::Call(g, a) = m { if let X::Dot(o, m) = &**g { if is_app(o) && matches!(m.as_str(), "route" | "get" | "post" | "put" | "delete" | "patch") { return Some((word(o).to_string(), m.clone(), a.clone())) } } None } else { None });
                    match mark { Some((o, m, a)) => match self.flask(&apps[&o], &m, &a, f) { Ok(d) => d, Err(why) => D::Bad(why) }, None => s.d.clone() }
                }
                _ => s.d.clone(),
            };
            out.push(S { d, ..s });
        }
    }
    // app.use(...)
    fn used(&mut self, a: &[(Option<String>, X)], apps: &HashMap<String, String>) -> Rr<D> {
        let share = |x: &X| if let X::Call(f, a) = x { if matches!(&**f, X::Dot(o, m) if is_var(o, "express") && m == "static") { a.first().map(|a| a.1.clone()) } else { None } } else { None };
        match a {
            [(_, X::Str(_)), (_, X::Var(r))] if apps.contains_key(r) => Ok(D::Pass),
            [(_, x)] if share(x).is_some() => Ok(D::Do(own("share", vec![share(x).unwrap()]))),
            [(_, X::Str(p)), (_, x)] if share(x).is_some() => Ok(D::Do(own("share", vec![share(x).unwrap(), X::Str(p.clone())]))),
            [(_, X::Call(f, _))] => match &**f {
                X::Dot(o, m) if is_var(o, "express") && matches!(m.as_str(), "json" | "urlencoded" | "text") || is_var(o, "bodyParser") => Ok(D::Pass), // Lakerek reads JSON and forms by itself
                X::Var(n) if n == "cors" => Err("letting other websites use this server (cors)".into()),
                _ => Err("a step that runs before every route".into()),
            },
            _ => Err("a step that runs before every route".into()),
        }
    }
    fn express(&mut self, method: &str, start: &str, a: &[(Option<String>, X)], funs: &HashMap<String, F>, gone: &mut Vec<String>, line: usize) -> Rr<D> {
        let X::Str(path) = &a[0].1 else { return Err("a route whose address isn't a plain text".into()) };
        if a.len() > 2 { return Err("a step that runs before this route (like a check who's logged in)".into()) }
        let (ins, body) = match &a[1].1 {
            X::Fun(p, b) => (p.clone(), match &**b { Body::Many(b) => b.clone(), Body::One(x) => vec![S { line, last: line, d: D::Do(x.clone()) }] }),
            X::Var(n) if funs.contains_key(n) => { gone.push(n.clone()); (funs[n].inputs.clone(), funs[n].body.clone()) }
            _ => return Err("a route whose function I can't see".into()),
        };
        let path = format!("{}{}", start, path);
        let path = if path.len() > 1 { path.trim_end_matches('/').to_string() } else { path };
        if path.contains(['*', '(', '?', '+', '{']) { return Err("a pattern as an address".into()) }
        let in_path: Vec<String> = path.split('/').filter_map(|p| p.strip_prefix(':')).map(|p| p.to_string()).collect();
        let req = ins.first().map_or("req".to_string(), |p| p.name.clone());
        let res = ins.get(1).map_or("res".to_string(), |p| p.name.clone());
        let mut keys: Vec<String> = Vec::new();
        // req.params.id   req.query.page   req.body.name
        let part = |x: &X| -> Option<(String, String)> {
            let (o, k) = match x { X::Dot(o, k) => (o, k.clone()), X::At(o, k) => (o, if let X::Str(k) = &**k { k.clone() } else { return None }), _ => return None };
            ["params", "query", "body", "headers"].iter().find(|w| dot_of(o, w).map_or(false, |r| is_var(r, &req))).map(|w| (w.to_string(), k))
        };
        look_all(&body, &mut |x| if let Some((w, k)) = part(x) { if (w == "query" || w == "body") && !keys.contains(&k) { keys.push(k) } });
        let body = swap_all(&body, &|x| {
            if let Some((w, k)) = part(x) { return Some(if w == "headers" { own("header", vec![X::Str(k)]) } else { var(&k) }) }
            // req.get("x-token")
            if let X::Call(f, a) = x { if let (X::Dot(r, m), [(_, k @ X::Str(_))]) = (&**f, &a[..]) { if is_var(r, &req) && (m == "get" || m == "header") { return Some(own("header", vec![k.clone()])) } } }
            None
        });
        if any_x(&body, &mut |x| dot_of(x, "body").map_or(false, |r| is_var(r, &req)) || dot_of(x, "query").map_or(false, |r| is_var(r, &req))) {
            return Err("everything that was sent, all at once. Take its parts one by one first, like  const { name } = req.body".into());
        }
        if any_x(&body, &mut |x| is_var(x, &req)) { return Err(format!("something of `{}` that Lakerek doesn't have", req)) }
        let body = self.answers(body, &res, true)?;
        if any_x(&body, &mut |x| is_var(x, &res)) { return Err("a way of answering that Lakerek doesn't have".into()) }
        if let Some(n) = ins.get(2) { if any_x(&body, &mut |x| is_var(x, &n.name)) { return Err(format!("`{}`, which goes on to another step", n.name)) } }
        self.route(method, path, in_path.into_iter().map(|p| (p, Kd::Any)).collect(), keys, HashMap::new(), body, line, None)
    }
    fn flask(&mut self, start: &str, how: &str, a: &[(Option<String>, X)], f: &F) -> Rr<D> {
        if f.marks.len() > 1 { return Err("a step that runs before this route (another @ mark)".into()) }
        let Some((None, X::Str(path))) = a.first() else { return Err("a route whose address isn't a plain text".into()) };
        let mut method = if how == "route" { "get".to_string() } else { how.to_string() };
        if let Some((_, X::List(m) | X::Tuple(m))) = a.iter().find(|x| x.0.as_deref() == Some("methods")) {
            let [X::Str(m)] = &m[..] else { return Err("a route that answers more than one way of asking (GET and POST). Make one function for each".into()) };
            method = m.to_lowercase();
        }
        // /users/<int:id>
        let mut in_path = Vec::new();
        let parts: Rr<Vec<String>> = format!("{}{}", start, path).split('/').map(|p| match p.strip_prefix('<').and_then(|p| p.strip_suffix('>')) {
            Some(p) => {
                let (k, n) = p.split_once(':').unwrap_or(("string", p));
                in_path.push((n.to_string(), match k { "int" => Kd::Is(T::Int), "float" => Kd::Is(T::Float), "string" => Kd::Is(T::Text), k => return Err(format!("a `{}` in an address", k)) }));
                Ok(format!(":{}", n))
            }
            None if p.contains('<') => Err("this way of writing an address".into()),
            None => Ok(p.to_string()),
        }).collect();
        let path = parts?.join("/");
        // data = request.get_json()
        let whole = |x: &X| -> bool {
            let x = match x { X::Or(v) if v.len() == 2 && matches!(&v[1], X::Dict(d) if d.is_empty()) => &v[0], x => x };
            matches!(x, X::Dot(r, m) if is_var(r, "request") && matches!(m.as_str(), "json" | "form" | "args")) || matches!(x, X::Call(f, _) if matches!(&**f, X::Dot(r, m) if is_var(r, "request") && m == "get_json"))
        };
        let mut other: Vec<String> = Vec::new();
        let body: Vec<S> = f.body.iter().filter(|s| if let D::Set(t, x) = &s.d { if let ([X::Var(n)], true) = (&t[..], whole(x)) { other.push(n.clone()); return false } true } else { true }).cloned().collect();
        let sent = |x: &X| whole(x) || matches!(x, X::Var(n) if other.contains(n));
        let mut keys: Vec<String> = Vec::new();
        let get = |x: &X| -> Option<(String, Option<X>, Option<X>)> {
            match x {
                X::At(o, k) if sent(o) => if let X::Str(k) = &**k { Some((k.clone(), None, None)) } else { None },
                X::Call(f, a) => match (&**f, a.first()) {
                    (X::Dot(o, m), Some((None, X::Str(k)))) if m == "get" && sent(o) => Some((k.clone(), a.iter().skip(1).find(|a| a.0.is_none() || a.0.as_deref() == Some("default")).map(|a| a.1.clone()), a.iter().find(|a| a.0.as_deref() == Some("type")).map(|a| a.1.clone()))),
                    _ => None,
                },
                X::Cmp(v, o) if v.len() == 2 && matches!(o[0].as_str(), "in" | "not in") && sent(&v[1]) => if let X::Str(k) = &v[0] { Some((k.clone(), None, None)) } else { None },
                _ => None,
            }
        };
        let mut ready: HashMap<String, X> = HashMap::new();
        let mut two = false;
        look_all(&body, &mut |x| if let Some((k, r, _)) = get(x) {
            if let Some(r) = r.filter(|r| *r != X::None) { two |= !matches!(r, X::Str(_) | X::Num(..)) || ready.insert(k.clone(), r.clone()).map_or(false, |x| x != r) }
            if !keys.contains(&k) { keys.push(k) }
        });
        if two { return Err("a ready-made value for something that wasn't sent, that has to be worked out".into()) }
        let body = swap_all(&body, &|x| {
            if let X::Cmp(v, o) = x { if v.len() == 2 && matches!(o[0].as_str(), "in" | "not in") { if let Some((k, ..)) = get(x) { let y = var(&k); return Some(if o[0] == "in" { X::Un("not", Box::new(X::Un("not", Box::new(y)))) } else { X::Un("not", Box::new(y)) }) } } }
            if let Some((k, _, kind)) = get(x) {
                let mut y = var(&k);
                if let Some(t) = kind { y = X::Call(Box::new(t), vec![(None, y)]) }
                return Some(y);
            }
            // if not data:
            if let X::Un("not", y) = x { if sent(y) { return Some(X::Yes(false)) } }
            if let X::Call(f, a) = x { if let (X::Dot(r, m), [(None, k @ X::Str(_)), ..]) = (&**f, &a[..]) { if m == "get" && dot_of(r, "headers").map_or(false, |r| is_var(r, "request")) { return Some(own("header", vec![k.clone()])) } } }
            None
        });
        if any_x(&body, &mut |x| sent(x)) { return Err("everything that was sent, all at once. Take its parts one by one first, like  name = data[\"name\"]".into()) }
        if any_x(&body, &mut |x| is_var(x, "request")) { return Err("something of `request` that Lakerek doesn't have".into()) }
        let body = self.gives(body)?;
        self.route(&method, path, in_path, keys, ready, body, f.line, f.said.clone())
    }
    // the last steps are the same for both
    fn route(&mut self, method: &str, path: String, in_path: Vec<(String, Kd)>, keys: Vec<String>, mut ready: HashMap<String, X>, body: Vec<S>, line: usize, said: Option<String>) -> Rr<D> {
        let number = |x: &X, n: &str| matches!(x, X::Call(f, a) if matches!(word(f), "Number" | "parseInt" | "parseFloat" | "int" | "float") && matches!(&**f, X::Var(_)) && a.first().map_or(false, |a| is_var(&a.1, n))) || matches!(x, X::Un("+", y) if is_var(y, n));
        let mut body = body;
        let mut inputs = Vec::new();
        let all: Vec<(String, Kd, u8)> = in_path.into_iter().map(|p| (p.0, p.1, IN_PATH)).chain(keys.into_iter().map(|k| (k, Kd::Any, SENT))).collect();
        for (i, (n, ..)) in all.iter().enumerate() { if all[..i].iter().any(|x| x.0 == *n) { return Err(format!("`{}` comes from two places", n)) } }
        for (n, mut kind, mut from) in all {
            // Number(page || 1)  is  Number(page) || 1
            body = swap_all(&body, &|x| if let X::Call(f, a) = x { if let [(_, X::Or(v)), ..] = &a[..] { if matches!(word(f), "Number" | "parseInt" | "parseFloat" | "int" | "float") && v.len() == 2 && is_var(&v[0], &n) { let r = match &v[1] { X::Str(t) if t.parse::<f64>().is_ok() => X::Num(t.clone(), t.contains('.')), r => r.clone() }; return Some(X::Or(vec![X::Call(f.clone(), vec![(None, var(&n))]), r])) } } None } else { None });
            body = tidy(drop_same(body, &n));
            // const id = Number(req.params.id):  from here on `id` is a number
            let mut early = false;
            each_s(&body, &mut |s| if let D::Set(t, x) | D::Kind(X::Tuple(t), _, Some(x)) = &s.d { if t.len() == 1 && is_var(&t[0], &n) { let mut y = number(x, &n); if let X::Or(v) = x { y |= number(&v[0], &n) } early |= y } });
            // typeof price !== "number":  Lakerek checks what was sent by itself
            let of = |x: &X| -> Option<(String, bool)> { if let X::Cmp(v, o) = x { if let ([y, X::Str(k)], "==" | "!=") = (&v[..], o[0].as_str()) { if called(y, "typeof").map_or(false, |a| is_var(&a[0].1, &n)) { return Some((k.clone(), o[0] == "==")) } } } None };
            let mut said_kind = None;
            look_all(&body, &mut |x| if let Some((k, _)) = of(x) { said_kind = Some(k) });
            if let Some(k) = said_kind {
                kind = match k.as_str() { "number" => Kd::Is(T::Real), "string" => Kd::Is(T::Text), "boolean" => Kd::Is(T::Bool), _ => return Err("this check of what was sent".into()) };
                body = swap_all(&body, &|x| of(x).map(|(_, y)| X::Yes(y)));
                self.say(&format!("when `{}` isn't a {}, Lakerek answers 400 by itself, in its own words", n, match k.as_str() { "number" => "number", "string" => "text", _ => "true or false" }));
            }
            let (mut uses, mut wrapped) = (0, 0);
            look_all(&body, &mut |x| { if is_var(x, &n) { uses += 1 } if number(x, &n) { wrapped += 1 } });
            // Number.isNaN(id)
            let odd = |x: &X| matches!(x, X::Call(f, a) if (is_var(f, "isNaN") || matches!(&**f, X::Dot(o, m) if is_var(o, "Number") && m == "isNaN")) && a.len() == 1 && (is_var(&a[0].1, &n) || number(&a[0].1, &n)));
            look_all(&body, &mut |x| if odd(x) { if let X::Call(_, a) = x { if is_var(&a[0].1, &n) { wrapped += 1 } } });
            let is_num = early || uses > 0 && wrapped == uses;
            if is_num {
                kind = Kd::Is(if self.js { T::Real } else { T::Int });
                body = swap_all(&body, &|x| if odd(x) { Some(X::Yes(false)) } else if number(x, &n) { Some(var(&n)) } else { None });
                body = drop_same(body, &n);
            } else if any_x(&body, &mut |x| odd(x)) {
                return Err(format!("`isNaN` of `{}`, which is a text", n));
            }
            body = tidy(body);
            // does the program itself look whether it was sent?
            if from == SENT {
                let mut maybe = false;
                let is = |x: &X| is_var(x, &n);
                look_all(&body, &mut |x| maybe |= match x { X::Un("not", y) => is(y), X::Or(v) | X::And(v) => v.iter().any(is), X::If(c, ..) => is(c), X::Cmp(v, _) => v.contains(&X::None) && v.iter().any(is), _ => false });
                each_s(&body, &mut |s| if let D::If(a, _) = &s.d { maybe |= a.iter().any(|a| is(&a.0)) });
                if maybe || changes(&body, &n) { from = MAYBE_SENT }
            } else if changes(&body, &n) { return Err(format!("another value for `{}`, which is in the address", n)) }
            // const name = req.query.name || "you"
            if from == MAYBE_SENT && !is_num && !ready.contains_key(&n) {
                let mut found = None;
                if let Some(s) = body.iter().find(|s| !matches!(s.d, D::Own(_))) { if let D::Set(t, X::Or(v)) = &s.d { if let ([a], [b, r @ X::Str(_)]) = (&t[..], &v[..]) { if is_var(a, &n) && is_var(b, &n) { found = Some((s.line, r.clone())) } } } }
                if let Some((l, r)) = found { body.retain(|s| s.line != l || matches!(s.d, D::Own(_))); body = drop_same(body, &n); ready.insert(n.clone(), r); }
            }
            if ready.contains_key(&n) { from = MAYBE_SENT }
            // q || ""
            body = swap_all(&body, &|x| if let X::Or(v) = x { if v.len() == 2 && is_var(&v[0], &n) && v[1] == X::Str(String::new()) { return Some(var(&n)) } None } else { None });
            body = drop_same(body, &n);
            let ready = ready.remove(&n);
            inputs.push(Par { name: n, kind, ready, rest: from });
        }
        Ok(D::Fun(F { name: format!("{}{} {}", OWN, method, path), inputs, gives: Kd::Any, body, said, marks: vec![], line }))
    }
    // an answer with a status and a value
    fn reply(&mut self, status: i64, x: Option<X>) -> Rr<D> {
        if status >= 400 {
            let said = match x {
                Some(X::Dict(d)) => match &d[..] {
                    [(X::Str(k), v)] if matches!(k.as_str(), "error" | "message" | "msg" | "detail" | "problem" | "reason") => { if k != "problem" { self.say(&format!("a refusal is {{\"problem\": ...}} in Lakerek, and not {{\"{}\": ...}}, so change the page or app that reads it", k)) } v.clone() }
                    _ => return Err(format!("an answer with status {} that has more in it than one message", status)),
                },
                Some(x) => x,
                None => X::Str(match status { 400 => "That can't be right", 401 => "Log in first", 403 => "That's not allowed", 404 => "That isn't here", _ => "Something went wrong" }.into()),
            };
            return Ok(D::Do(own("refuse", vec![X::Num(status.to_string(), false), said])));
        }
        if status >= 300 { return Err(format!("an answer with status {}", status)) }
        if status != 200 { self.say(&format!("Lakerek answers with status 200 here, and not {}", status)) }
        Ok(D::Give(match x {
            Some(X::Str(t)) if t.trim_start().starts_with('<') => Some(own("html", vec![X::Str(t)])),
            Some(X::Fmt(b)) if matches!(b.first(), Some(Bit::Say(t)) if t.trim_start().starts_with('<')) => Some(own("html", vec![X::Fmt(b)])),
            Some(X::Str(t)) if t.is_empty() => { self.say("Lakerek answers {\"ok\": true} when there's nothing to say"); None }
            None => { self.say("Lakerek answers {\"ok\": true} when there's nothing to say"); None }
            x => x,
        }))
    }
    // res.json(...)   res.status(404).json({ error: "..." })   res.send(...)
    fn answer(&mut self, x: &X, res: &str) -> Option<Rr<D>> {
        let X::Call(f, a) = x else { return None };
        let X::Dot(o, m) = &**f else { return None };
        let status = match &**o {
            r if is_var(r, res) => 200,
            X::Call(g, s) => match (&**g, s.first()) { (X::Dot(r, w), Some((_, X::Num(n, _)))) if is_var(r, res) && w == "status" => n.parse().ok()?, _ => return None },
            _ => return None,
        };
        let first = a.first().map(|a| a.1.clone());
        match m.as_str() {
            "json" | "send" | "end" => Some(self.reply(status, first)),
            "sendStatus" => if let Some(X::Num(n, _)) = first { Some(self.reply(n.parse().ok()?, None)) } else { None },
            _ => None,
        }
    }
    fn answers(&mut self, b: Vec<S>, res: &str, tail: bool) -> Rr<Vec<S>> {
        let mut out = Vec::new();
        let n = b.len();
        let mut skip = false;
        for (i, s) in b.iter().enumerate() {
            if skip { skip = false; continue }
            self.line = s.line;
            let next_ends = matches!(b.get(i + 1).map(|s| &s.d), Some(D::Give(None)));
            let end = i + 1 == n && tail || next_ends;
            let d = match &s.d {
                D::Do(x) => match self.answer(x, res) {
                    Some(d) => { if !end { return Err("an answer that's sent before the route is done".into()) } skip = next_ends; d? }
                    None => s.d.clone(),
                },
                D::Give(Some(x)) => match self.answer(x, res) { Some(d) => d?, None => return Err("a `return` without an answer".into()) },
                D::If(a, e) => {
                    let mut arms = Vec::new();
                    for (c, b) in a { arms.push((c.clone(), self.answers(b.clone(), res, end)?)) }
                    D::If(arms, match e { Some(e) => Some(self.answers(e.clone(), res, end)?), None => None })
                }
                D::While(c, b) => D::While(c.clone(), self.answers(b.clone(), res, false)?),
                D::For(t, l, b) => D::For(t.clone(), l.clone(), self.answers(b.clone(), res, false)?),
                D::Pick(x, a, e) => {
                    let mut arms = Vec::new();
                    for (c, b) in a { arms.push((c.clone(), self.answers(b.clone(), res, false)?)) }
                    D::Pick(x.clone(), arms, match e { Some(e) => Some(self.answers(e.clone(), res, end)?), None => None })
                }
                D::Try(b, c, None) => {
                    let b = self.answers(b.clone(), res, end)?;
                    if refuses(&b) { return Err("a refusal inside a `try`".into()) }
                    let mut arms = Vec::new();
                    for (k, n, b) in c { arms.push((k.clone(), n.clone(), self.answers(b.clone(), res, end)?)) }
                    D::Try(b, arms, None)
                }
                _ => s.d.clone(),
            };
            out.push(S { d, ..s.clone() });
        }
        Ok(out)
    }
    // Flask: what's given back is the answer
    fn gives(&mut self, b: Vec<S>) -> Rr<Vec<S>> {
        let mut out = Vec::new();
        for s in b {
            self.line = s.line;
            let d = match &s.d {
                D::Give(Some(x)) => {
                    let (x, status) = match x { X::Tuple(v) => match &v[..] { [x, X::Num(n, _)] => (x.clone(), n.parse().unwrap_or(200)), _ => return Err("this kind of answer".into()) }, x => (x.clone(), 200) };
                    let x = match called(&x, "jsonify") {
                        Some(a) => if let [(None, x)] = &a[..] { x.clone() } else if a.iter().all(|a| a.0.is_some()) { X::Dict(a.iter().map(|a| (X::Str(a.0.clone().unwrap()), a.1.clone())).collect()) } else { return Err("this way of using jsonify".into()) },
                        None => x,
                    };
                    self.reply(status, Some(x))?
                }
                D::Do(x) if called(x, "abort").is_some() => {
                    let a = called(x, "abort").unwrap();
                    let Some((_, X::Num(n, _))) = a.first() else { return Err("this way of using abort".into()) };
                    self.reply(n.parse().unwrap_or(500), a.get(1).map(|a| a.1.clone()))?
                }
                D::If(a, e) => {
                    let mut arms = Vec::new();
                    for (c, b) in a { arms.push((c.clone(), self.gives(b.clone())?)) }
                    D::If(arms, match e { Some(e) => Some(self.gives(e.clone())?), None => None })
                }
                D::While(c, b) => D::While(c.clone(), self.gives(b.clone())?),
                D::For(t, l, b) => D::For(t.clone(), l.clone(), self.gives(b.clone())?),
                D::With(a, n, b) => D::With(a.clone(), n.clone(), self.gives(b.clone())?),
                D::Try(b, c, None) => {
                    let b = self.gives(b.clone())?;
                    if refuses(&b) { return Err("a refusal inside a `try`".into()) }
                    let mut arms = Vec::new();
                    for (k, n, b) in c { arms.push((k.clone(), n.clone(), self.gives(b.clone())?)) }
                    D::Try(b, arms, None)
                }
                d => d.clone(),
            };
            out.push(S { d, ..s });
        }
        Ok(out)
    }
}
fn refuses(b: &[S]) -> bool {
    any_x(b, &mut |x| word(x) == "\u{4}refuse")
}
// name = name   isn't needed when it's an input already
fn drop_same(b: Vec<S>, n: &str) -> Vec<S> {
    b.into_iter().filter(|s| !matches!(&s.d, D::Set(t, x) if t.len() == 1 && is_var(&t[0], n) && is_var(x, n)) && !matches!(&s.d, D::Kind(t, _, Some(x)) if is_var(t, n) && is_var(x, n))).map(|s| match &s.d { D::Own(v) if v.iter().any(|v| v == n) => S { d: D::Own(v.iter().filter(|v| *v != n).cloned().collect()), ..s }, _ => s }).collect()
}
// checks that are always false or true go away
fn tidy(b: Vec<S>) -> Vec<S> {
    let b = swap_all(&b, &|x| match x {
        X::Or(v) if v.contains(&X::Yes(false)) => { let v: Vec<X> = v.iter().filter(|x| **x != X::Yes(false)).cloned().collect(); Some(match v.len() { 0 => X::Yes(false), 1 => v[0].clone(), _ => X::Or(v) }) }
        X::And(v) if v.contains(&X::Yes(true)) => { let v: Vec<X> = v.iter().filter(|x| **x != X::Yes(true)).cloned().collect(); Some(match v.len() { 0 => X::Yes(true), 1 => v[0].clone(), _ => X::And(v) }) }
        _ => None,
    });
    b.into_iter().filter(|s| !matches!(&s.d, D::If(a, None) if a.len() == 1 && a[0].0 == X::Yes(false))).collect()
}
