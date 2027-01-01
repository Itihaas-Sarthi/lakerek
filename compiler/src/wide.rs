// Functions that work with any kind of value, and functions given to other functions.
//   function last_of things = return things[length(things)]        last_of([1, 2])   last_of(["a", "b"])
//   function twice job, x = return job(job(x))                     twice(add_one, 3)   twice(item * 2, 3)
// Each use gets a copy of the function for its own kinds, so everything is still checked before the program runs, and
// nothing gets slower. Copies for the same kinds are made only once. People never see the copies: their names have a mark
use super::*;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

type Line = (usize, Vec<Tok>);
thread_local! {
    static WIDE: RefCell<HashSet<String>> = RefCell::new(HashSet::new());       // functions that got more than one kind
    static SAME: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new()); // copies that turned out the same
    static MADE: RefCell<Vec<(String, String, String)>> = const { RefCell::new(Vec::new()) }; // key, name, function and what it was given
    static OURS: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}
const FROM: usize = 1000; // the numbers of the copies start here, so they're never one of the easy words'
fn base(n: &str) -> &str {
    match n.rsplit_once(MARK) {
        Some((a, d)) if d.parse::<usize>().map_or(false, |x| x >= FROM) => a,
        _ => n,
    }
}
pub fn begin() {
    WIDE.with(|w| w.borrow_mut().clear());
    SAME.with(|w| w.borrow_mut().clear());
}
// is this a function that needs more copies?  Then the program is worth reading again
pub fn again(d: &Diag) -> bool {
    if !d.msg.contains(" before, but here it gets ") { return false; }
    let Some(n) = d.hl.as_deref().map(base) else { return false };
    OURS.with(|o| o.borrow().contains(n)) && WIDE.with(|w| w.borrow_mut().insert(n.to_string()))
}
// the kinds every copy got. Says yes when some of them are the same
pub fn settle(kinds: impl Fn(&str) -> Option<String>) {
    let mut seen: HashMap<(String, String), String> = HashMap::new();
    SAME.with(|s| {
        let mut s = s.borrow_mut();
        if !s.is_empty() { return; }
        MADE.with(|m| for (key, name, what) in m.borrow().iter() {
            let Some(k) = kinds(name) else { continue };
            let first = seen.entry((what.clone(), k)).or_insert_with(|| key.clone());
            if first != key { s.insert(key.clone(), first.clone()); }
        });
    });
}
pub fn some_same() -> bool { SAME.with(|s| !s.borrow().is_empty()) }

fn id(t: &[Tok], k: usize) -> Option<String> { t.get(k).and_then(|x| x.id()).map(|x| x.to_lowercase()) }
fn is(t: &[Tok], k: usize, w: &str) -> bool { t.get(k).and_then(|x| x.id()).map_or(false, |x| x.eq_ignore_ascii_case(w)) }
fn deep(x: &Tok) -> i32 { if x.is("(") || x.is("[") || x.is("[i") || x.is("{") { 1 } else if x.is(")") || x.is("]") || x.is("}") { -1 } else { 0 } }
fn close(t: &[Tok], open: usize) -> Option<usize> {
    let mut d = 0;
    (open..t.len()).find(|k| { d += deep(&t[*k]); d == 0 })
}
fn commas(t: &[Tok]) -> Vec<Vec<Tok>> {
    let (mut out, mut d) = (vec![Vec::new()], 0);
    for x in t {
        d += deep(x);
        if d == 0 && x.is(",") { out.push(Vec::new()); } else { out.last_mut().unwrap().push(x.clone()); }
    }
    if out.len() == 1 && out[0].is_empty() { out.clear(); }
    out
}

#[derive(Clone)]
struct Fun {
    at: usize,
    end: usize,
    name: usize, // where its name is on the line
    inputs: Vec<(String, usize, usize)>,
    eq: usize,
}
// function f a, b as list of number, c or 2 gives number =
fn read(lines: &[Line], at: usize) -> Option<(String, Fun)> {
    let t = &lines[at].1;
    let f = (0..2).find(|k| is(t, *k, "function"))?;
    if f == 1 && !matches!(id(t, 0)?.as_str(), "remember" | "private") { return None; }
    let n = id(t, f + 1)?;
    if t.get(f + 2).map_or(false, |x| x.is(".")) || t.get(f + 1)?.is("=") { return None; }
    let (mut k, mut d, mut eq) = (f + 2, 0, None);
    while k < t.len() { d += deep(&t[k]); if d == 0 && t[k].is("=") { eq = Some(k); break; } k += 1; }
    let eq = eq?;
    let stop = (f + 2..eq).find(|k| is(t, *k, "gives")).unwrap_or(eq);
    let mut inputs = Vec::new();
    let mut k = f + 2;
    while k < stop {
        let Some(p) = id(t, k) else { k += 1; continue };
        let from = k;
        k += 1;
        if is(t, k, "as") {
            k += 2;
            while is(t, k, "of") { k += 2; }
            if t.get(k).map_or(false, |x| x.is("/")) { k += 2; }
        }
        if is(t, k, "or") { while k < stop && !t[k].is(",") { k += 1; } }
        inputs.push((p, from, k.min(stop)));
    }
    let end = if eq + 1 < t.len() { at } else { (at + 1..lines.len()).find(|j| is(&lines[*j].1, 0, "end") && is(&lines[*j].1, 1, "function"))? };
    Some((n, Fun { at, end, name: f + 1, inputs, eq }))
}

#[derive(Clone)]
struct Given { name: String, with: Vec<String> } // a function, and the values it takes along
#[derive(Clone, Default)]
struct Here { key: String, given: BTreeMap<String, Given>, chain: HashMap<(String, String), String> }
struct Job { base: String, name: String, here: Here, drop: BTreeSet<usize>, more: Vec<String> }
struct Work {
    funs: HashMap<String, Fun>,
    takes: HashMap<String, BTreeSet<usize>>, // which inputs are functions
    wide: HashSet<String>,
    vars: HashSet<String>,
    names: HashMap<String, String>, // key -> the copy's name
    todo: Vec<Job>,
    extra: Vec<Line>, // small functions made from  item * 2
    n: usize,
}
impl Work {
    fn template(&self, n: &str) -> bool { self.wide.contains(n) || self.takes.get(n).map_or(false, |t| !t.is_empty()) }
    fn callable(&self, n: &str) -> bool { self.funs.contains_key(n) || !self.vars.contains(n) && !KEYWORDS.contains(&n) && (one_builtin(n).is_some() || lib_at(n).is_some()) }
    fn fresh(&mut self, n: &str) -> String { self.n += 1; format!("{}{}{}", n, MARK, FROM + self.n) }
    // what was given where a function is needed
    fn given(&mut self, ln: usize, f: &str, input: &str, a: &[Tok], here: &Here, spot: &str) -> R<Given> {
        if let ([x], Some(n)) = (a, id(a, 0)) {
            if let Some(g) = here.given.get(&n) { return Ok(g.clone()); }
            if self.callable(&n) || self.funs.contains_key(&n) { let _ = x; return Ok(Given { name: n, with: vec![] }); }
        }
        if !a.iter().any(|x| x.id() == Some("item") || matches!(x, Tok::Tpl(s) if s.contains("item"))) {
            let shown: String = a.iter().map(|x| x.show()).collect::<Vec<_>>().join(" ");
            let d = dg(ln, format!("`{}` needs a function for `{}`, because it calls it.", plain(f), plain(input)), "give it the name of a function, or say what to do with each one, like:  item * 2");
            return Err(if a.len() == 1 { d.hl(&shown) } else { d.hl(plain(f)) });
        }
        let mut t = self.line(ln, a.to_vec(), here, spot)?;
        // `item` is this small function's own input. Inside  each(names, item.age)  it's still that word's
        let mut with: Vec<String> = Vec::new();
        let inner = ["each", "only", "first_where", "place_where", "every", "some", "sort", "sorted"];
        let mut k = 0;
        while k < t.len() {
            if t[k].id().map_or(false, |n| inner.contains(&n)) && t.get(k + 1).map_or(false, |x| x.is("(")) {
                if let Some(z) = close(&t, k + 1) { k = z + 1; continue; }
            }
            let after = k > 0 && t[k - 1].is(".");
            let open = t.get(k + 1).map_or(false, |x| x.is("("));
            let mut see = |n: &str, open: bool| -> Option<String> {
                if n == "item" { return Some("item_given".into()); }
                if !open && (self.vars.contains(n) || !KEYWORDS.contains(&n) && one_builtin(n).is_none() && lib_at(n).is_none() && !self.funs.contains_key(n) && !matches!(n, "yes" | "no" | "true" | "false" | "nothing" | "and" | "or" | "not" | "is" | "in" | "pi")) && !with.contains(&n.to_string()) { with.push(n.to_string()); }
                None
            };
            match &t[k] {
                Tok::Id(n) if !after => { if let Some(x) = see(&n.to_lowercase(), open) { t[k] = Tok::Id(x); } }
                Tok::Tpl(_) => swap_words(std::slice::from_mut(&mut t[k]), &mut see),
                _ => {}
            }
            k += 1;
        }
        let name = self.fresh("given_here");
        let mut head = lex("function", ln)?;
        head.push(Tok::Id(name.clone()));
        head.push(Tok::Id("item_given".into()));
        for w in &with { head.push(Tok::Sym(",")); head.push(Tok::Id(w.clone())); }
        head.push(Tok::Sym("="));
        head.extend(t);
        self.extra.push((ln, head));
        Ok(Given { name, with })
    }
    // the copy of `n` for this place
    fn copy(&mut self, ln: usize, n: &str, given: BTreeMap<usize, Given>, here: &Here, spot: &str) -> R<String> {
        let what = given.iter().map(|(k, g)| format!("{}={}", k, g.name)).collect::<Vec<_>>().join(",");
        if let Some(x) = here.chain.get(&(n.to_string(), what.clone())) { return Ok(x.clone()); }
        let key = if self.wide.contains(n) { format!("{}>{}[{}]", spot, n, what) } else { format!("{}[{}]", n, what) };
        let key = SAME.with(|s| s.borrow().get(&key).cloned()).unwrap_or(key);
        if let Some(x) = self.names.get(&key) { return Ok(x.clone()); }
        if self.names.len() > 3000 {
            return Err(dg(ln, format!("`{}` would need a new version of itself every time it calls itself, without an end.", plain(n)), "give it the same kinds of values, and the same function, when it calls itself.").hl(plain(n)).stop());
        }
        let name = self.fresh(n);
        self.names.insert(key.clone(), name.clone());
        MADE.with(|m| m.borrow_mut().push((key.clone(), name.clone(), format!("{}[{}]", n, what))));
        let f = &self.funs[n];
        let mut chain = here.chain.clone();
        chain.insert((n.to_string(), what), name.clone());
        let mut more = Vec::new();
        let mut inside = BTreeMap::new();
        for (k, g) in &given {
            // the values a small function takes along come in as inputs of the copy
            let with: Vec<String> = g.with.iter().enumerate().map(|(i, _)| format!("along_{}_{}", k, i + 1)).collect();
            more.extend(with.iter().cloned());
            inside.insert(f.inputs[*k].0.clone(), Given { name: g.name.clone(), with });
        }
        self.todo.push(Job { base: n.to_string(), name: name.clone(), here: Here { key, given: inside, chain }, drop: given.keys().copied().collect(), more });
        Ok(name)
    }
    fn line(&mut self, ln: usize, t: Vec<Tok>, here: &Here, spot: &str) -> R<Vec<Tok>> {
        let mut out: Vec<Tok> = Vec::new();
        let mut k = 0;
        while k < t.len() {
            let after = k > 0 && t[k - 1].is(".");
            let open = t.get(k + 1).map_or(false, |x| x.is("("));
            let place = format!("{}:{}", spot, k);
            match &t[k] {
                Tok::Id(n) if !after => {
                    let n = n.to_lowercase();
                    if let Some(g) = here.given.get(&n).cloned() {
                        if !open {
                            return Err(dg(ln, format!("`{}` is a function here, so it needs ( ) after it.", plain(&n)), format!("like: {}(5)", plain(&n))).hl(plain(&n)));
                        }
                        let Some(z) = close(&t, k + 1) else { out.push(t[k].clone()); k += 1; continue };
                        let mut args: Vec<Vec<Tok>> = Vec::new();
                        for (i, a) in commas(&t[k + 2..z]).into_iter().enumerate() { args.push(self.line(ln, a, here, &format!("{}.{}", place, i))?); }
                        args.extend(g.with.iter().map(|w| vec![Tok::Id(w.clone())]));
                        let to = if self.template(&g.name) { self.call(ln, &g.name, args, here, &place)? } else { (g.name.clone(), args) };
                        put(&mut out, to.0, to.1, true);
                        k = z + 1;
                        continue;
                    }
                    if self.template(&n) && !(self.vars.contains(&n) && !open) {
                        let takes = self.takes.get(&n).map_or(false, |t| !t.is_empty());
                        // the inputs:  in brackets, or the rest of the line
                        let given = matches!(t.get(k + 1), Some(Tok::Num(_) | Tok::Str(_) | Tok::Tpl(_) | Tok::Id(_)) | Some(Tok::Sym("[")));
                        let (from, z) = if open { (k + 2, match close(&t, k + 1) { Some(z) => z, None => { out.push(t[k].clone()); k += 1; continue } }) } else if given && takes { (k + 1, t.len()) } else {
                            let to = self.copy(ln, &n, BTreeMap::new(), here, &place)?;
                            out.push(Tok::Id(to));
                            k += 1;
                            continue;
                        };
                        let args = commas(&t[from..z]);
                        let (to, args) = self.call_raw(ln, &n, args, here, &place)?;
                        put(&mut out, to, args, open);
                        k = z + if open { 1 } else { 0 };
                        continue;
                    }
                    out.push(t[k].clone());
                }
                Tok::Tpl(s) if s.contains('{') => {
                    let c: Vec<char> = s.chars().collect();
                    let mut new = String::new();
                    let mut i = 0;
                    while i < c.len() {
                        if c[i] != '{' { new.push(c[i]); i += 1; continue; }
                        let (mut d, mut q, mut z) = (0, None, None);
                        for (j, x) in c.iter().enumerate().skip(i) {
                            match (q, *x) { (Some(o), x) if x == o => q = None, (None, '"' | '\'') if d > 0 => q = Some(*x), (None, '{') => d += 1, (None, '}') => { d -= 1; if d == 0 { z = Some(j); break; } } _ => {} }
                        }
                        let Some(z) = z else { new.extend(&c[i..]); break };
                        let inner: String = c[i + 1..z].iter().collect();
                        let toks = lex(&inner, ln).unwrap_or_default();
                        let mut words = Vec::new();
                        free_words(&toks, &mut words);
                        if words.iter().any(|w| here.given.contains_key(w) || self.template(w)) {
                            let l = self.line(ln, toks, here, &format!("{}.{}", place, i))?;
                            let shown: Vec<String> = l.iter().map(|x| match x { Tok::Str(s) | Tok::Tpl(s) if s.contains('"') => format!("'{}'", s), x => x.show() }).collect();
                            new.push_str(&format!("{{{}}}", tight(&shown)));
                        } else {
                            new.push_str(&format!("{{{}}}", inner));
                        }
                        i = z + 1;
                    }
                    out.push(Tok::Tpl(new));
                }
                _ => out.push(t[k].clone()),
            }
            k += 1;
        }
        Ok(out)
    }
    // args that are still as they were written
    fn call_raw(&mut self, ln: usize, n: &str, args: Vec<Vec<Tok>>, here: &Here, place: &str) -> R<(String, Vec<Vec<Tok>>)> {
        let takes = self.takes.get(n).cloned().unwrap_or_default();
        let f = self.funs[n].clone();
        let mut given: BTreeMap<usize, Given> = BTreeMap::new();
        let mut rest: Vec<Vec<Tok>> = Vec::new();
        for (i, a) in args.into_iter().enumerate() {
            // by name:  twice(job = add_one, x = 3)
            let named = if a.get(1).map_or(false, |x| x.is("=")) { id(&a, 0).and_then(|p| f.inputs.iter().position(|x| x.0 == p)) } else { None };
            let k = named.unwrap_or(i);
            if takes.contains(&k) {
                let g = self.given(ln, n, &f.inputs[k].0, if named.is_some() { &a[2..] } else { &a }, here, &format!("{}.{}", place, i))?;
                given.insert(k, g);
            } else {
                rest.push(self.line(ln, a, here, &format!("{}.{}", place, i))?);
            }
        }
        if let Some(k) = takes.iter().find(|k| !given.contains_key(k)) {
            return Err(dg(ln, format!("`{}` needs a function for `{}`, because it calls it.", plain(n), plain(&f.inputs[*k].0)), "give it the name of a function, or say what to do with each one, like:  item * 2").hl(plain(n)));
        }
        for g in given.values() { rest.extend(g.with.iter().map(|w| vec![Tok::Id(w.clone())])); }
        let to = self.copy(ln, n, given, here, place)?;
        Ok((to, rest))
    }
    // the same, for inputs that were already worked out
    fn call(&mut self, ln: usize, n: &str, args: Vec<Vec<Tok>>, _here: &Here, place: &str) -> R<(String, Vec<Vec<Tok>>)> {
        self.call_raw(ln, n, args, &Here { key: _here.key.clone(), given: BTreeMap::new(), chain: _here.chain.clone() }, place)
    }
}
fn put(out: &mut Vec<Tok>, name: String, args: Vec<Vec<Tok>>, open: bool) {
    out.push(Tok::Id(name));
    if open { out.push(Tok::Sym("(")); }
    for (i, a) in args.into_iter().enumerate() {
        if i > 0 { out.push(Tok::Sym(",")); }
        out.extend(a);
    }
    if open { out.push(Tok::Sym(")")); }
}
// words apart, signs like they were
fn tight(l: &[String]) -> String {
    let mut out = String::new();
    for (i, x) in l.iter().enumerate() {
        let p = if i > 0 { l[i - 1].as_str() } else { "" };
        let near = i == 0 || matches!(x.as_str(), "(" | ")" | "." | "," | "]" | "[") || matches!(p, "(" | "." | "[");
        if !near { out.push(' '); }
        out.push_str(x);
    }
    out
}

// job(x)  calls it.  nums (x)  is what's at that place in a list, like  nums 2
fn joined(raw: &str, p: &str) -> bool {
    let c = raw.to_lowercase();
    c.match_indices(p).any(|(i, _)| c[i + p.len()..].starts_with('(') && !c[..i].ends_with(|x: char| x.is_alphanumeric() || x == '_' || x == '.'))
}
pub fn copies(lines: &mut Vec<Line>, raw: &[String]) -> R<()> {
    MADE.with(|m| m.borrow_mut().clear());
    let mut funs: HashMap<String, Fun> = HashMap::new();
    let mut vars: HashSet<String> = HashSet::new();
    let mut told: HashSet<(String, String)> = HashSet::new();
    // `as anything` and `as function` are only for people:  function show_all things as anything
    for (_, t) in lines.iter_mut() {
        if !(0..2).any(|k| is(t, k, "function")) || !t.iter().any(|x| matches!(x.id(), Some("anything" | "function"))) { continue; }
        while let Some(k) = (2..t.len()).find(|k| matches!(id(t, *k).as_deref(), Some("anything" | "function")) && (is(t, k - 1, "as") || is(t, k - 1, "gives") || is(t, k - 1, "of"))) {
            if is(t, k, "function") {
                // function twice job as function, x
                let from = if is(t, 0, "function") { 1 } else { 2 };
                if let (Some(n), Some(p)) = (id(t, from), id(t, k - 2)) { told.insert((n, p)); }
            }
            let mut a = k - 1;
            while is(t, a, "of") && a > 2 { a -= 2; }
            t.drain(a..=k);
        }
    }
    let mut k = 0;
    while k < lines.len() {
        if let Some((n, f)) = read(lines, k) {
            let z = f.end;
            vars.extend(f.inputs.iter().map(|i| i.0.clone()));
            for (_, t) in &lines[k + 1..=z.max(k)] { vars.extend(names::makes(t)); }
            funs.entry(n).or_insert(f);
            k = z + 1;
            continue;
        }
        vars.extend(names::makes(&lines[k].1));
        k += 1;
    }
    for n in funs.keys() { vars.remove(n); }
    OURS.with(|o| *o.borrow_mut() = funs.keys().cloned().collect());
    // an input that's called, or given on to a function that calls it
    let mut takes: HashMap<String, BTreeSet<usize>> = HashMap::new();
    let things: HashSet<String> = lines.iter().filter(|(_, t)| is(t, 0, "thing")).filter_map(|(_, t)| id(t, 1)).collect();
    loop {
        let mut more = false;
        for (n, f) in &funs {
            for (i, (p, _, _)) in f.inputs.iter().enumerate() {
                if takes.get(n).map_or(false, |t| t.contains(&i)) || funs.contains_key(p) || things.contains(p) || KEYWORDS.contains(&p.as_str()) || one_builtin(p).is_some() || lib_at(p).is_some() || soft_word(p) { continue; }
                let mut hit = false;
                for (j, (ln, t)) in lines[f.at..=f.end].iter().enumerate() {
                    let t = if j == 0 { &t[f.eq..] } else { &t[..] };
                    hit |= calls(t, p, &takes, raw.get(ln - 1).map_or(false, |r| joined(r, plain(p))));
                }
                // job()  with nothing in it is never a place in a list
                if lines[f.at..=f.end].iter().any(|(_, t)| t.windows(3).any(|x| x[0].id().map_or(false, |a| a.eq_ignore_ascii_case(p)) && x[1].is("(") && x[2].is(")"))) { hit = true; told.insert((n.clone(), p.clone())); }
                if hit { takes.entry(n.clone()).or_default().insert(i); more = true; }
            }
        }
        if !more { break; }
    }
    // nums(2)  can be a place in a list too. It's a function when one is given to it somewhere, or when it says so
    if !takes.is_empty() {
        let mut sure: HashSet<(String, usize)> = takes.iter().flat_map(|(n, s)| s.iter().map(|i| (n.clone(), *i))).filter(|(n, i)| told.contains(&(n.clone(), funs[n].inputs[*i].0.clone()))).collect();
        let home: Vec<Option<&String>> = (0..lines.len()).map(|k| funs.iter().find(|(_, f)| f.at <= k && k <= f.end).map(|x| x.0)).collect();
        loop {
            let was = sure.len();
            for (k, (_, t)) in lines.iter().enumerate() {
                let mine = home[k];
                each_call(t, &takes, &mut |n, i, a| {
                    let one = if a.len() == 1 { id(a, 0) } else { None };
                    let from_input = one.as_ref().zip(mine).map_or(false, |(p, m)| funs[m].inputs.iter().position(|x| x.0 == *p).map_or(false, |j| sure.contains(&(m.clone(), j))));
                    let a_function = one.as_ref().map_or(false, |x| funs.contains_key(x) || !vars.contains(x) && !KEYWORDS.contains(&x.as_str()) && (one_builtin(x).is_some() || lib_at(x).is_some()));
                    let what_to_do = a.iter().any(|x| x.id() == Some("item") || matches!(x, Tok::Tpl(s) if s.contains("item")));
                    if from_input || a_function || what_to_do { sure.insert((n.to_string(), i)); }
                });
            }
            if sure.len() == was { break; }
        }
        for (n, s) in takes.iter_mut() { s.retain(|i| sure.contains(&(n.clone(), *i))); }
        takes.retain(|_, s| !s.is_empty());
        // what's given on to a function that turned out to want a value is a value too
    }
    let wide = WIDE.with(|w| w.borrow().clone());
    // f = shout
    for (ln, t) in lines.iter() {
        if t.len() == 3 && t[1].is("=") && id(t, 2).map_or(false, |n| funs.get(&n).map_or(false, |f| !f.inputs.is_empty())) && !is(t, 0, "function") {
            let n = id(t, 2).unwrap();
            return Err(dg(*ln, format!("`{}` is a function, so it can't be kept in a name.", plain(&n)), format!("call it, like: {}(...)   or give it to another function that calls it", plain(&n))).hl(plain(&n)));
        }
    }
    if wide.is_empty() && takes.is_empty() { return Ok(()); }
    let mut w = Work { funs, takes, wide, vars, names: HashMap::new(), todo: Vec::new(), extra: Vec::new(), n: 0 };
    let was = lines.clone();
    let hidden: Vec<(usize, usize)> = w.funs.iter().filter(|(n, _)| w.template(n)).map(|(_, f)| (f.at, f.end)).collect();
    for (i, l) in lines.iter_mut().enumerate() {
        if hidden.iter().any(|h| h.0 <= i && i <= h.1) { l.1.clear(); continue; }
        let head = (0..2).any(|k| is(&l.1, k, "function"));
        let t = std::mem::take(&mut l.1);
        l.1 = if head {
            let e = t.iter().position(|x| x.is("=")).unwrap_or(t.len());
            let mut a = t[..e].to_vec();
            a.extend(w.line(l.0, t[e..].to_vec(), &Here::default(), &i.to_string())?);
            a
        } else { w.line(l.0, t, &Here::default(), &i.to_string())? };
    }
    let mut at = 0;
    while at < w.todo.len() {
        let j = Job { base: w.todo[at].base.clone(), name: w.todo[at].name.clone(), here: w.todo[at].here.clone(), drop: w.todo[at].drop.clone(), more: w.todo[at].more.clone() };
        at += 1;
        let f = w.funs[&j.base].clone();
        let t = &was[f.at].1;
        let mut head = t[..f.name].to_vec();
        head.push(Tok::Id(j.name.clone()));
        let mut inputs: Vec<Vec<Tok>> = f.inputs.iter().enumerate().filter(|(i, _)| !j.drop.contains(i)).map(|(_, (_, a, z))| t[*a..*z].to_vec()).collect();
        inputs.extend(j.more.iter().map(|m| vec![Tok::Id(m.clone())]));
        for (i, x) in inputs.into_iter().enumerate() { if i > 0 { head.push(Tok::Sym(",")); } head.extend(x); }
        if let Some(g) = (f.name + 1..f.eq).find(|k| is(t, *k, "gives")) { head.extend(t[g..f.eq].iter().cloned()); }
        head.push(Tok::Sym("="));
        let rest = t[f.eq + 1..].to_vec();
        head.extend(w.line(was[f.at].0, rest, &j.here, &format!("{}/{}", j.here.key, f.at))?);
        lines.push((was[f.at].0, head));
        for (n, (ln, t)) in was.iter().enumerate().take(f.end + 1).skip(f.at + 1) {
            let t = w.line(*ln, t.clone(), &j.here, &format!("{}/{}", j.here.key, n))?;
            lines.push((*ln, t));
        }
    }
    lines.append(&mut w.extra);
    Ok(())
}
fn calls(t: &[Tok], p: &str, takes: &HashMap<String, BTreeSet<usize>>, near: bool) -> bool {
    for k in 0..t.len() {
        match &t[k] {
            Tok::Id(n) if !(k > 0 && t[k - 1].is(".")) => {
                let n = n.to_lowercase();
                let open = t.get(k + 1).map_or(false, |x| x.is("("));
                if n == p && open && near { return true; }
                if let Some(s) = takes.get(&n) {
                    let args = if open { close(t, k + 1).map(|z| commas(&t[k + 2..z])) } else { Some(commas(&t[k + 1..])) }.unwrap_or_default();
                    if s.iter().any(|i| args.get(*i).map_or(false, |a| a.len() == 1 && is(a, 0, p))) { return true; }
                }
            }
            Tok::Tpl(s) => for (i, _) in s.match_indices('{') {
                let inner = &s[i + 1..];
                if calls(&lex(&inner[..inner.find('}').unwrap_or(0)], 0).unwrap_or_default(), p, takes, near) { return true; }
            },
            _ => {}
        }
    }
    false
}
// every input that's given to a function that may call it
fn each_call(t: &[Tok], takes: &HashMap<String, BTreeSet<usize>>, f: &mut dyn FnMut(&str, usize, &[Tok])) {
    for k in 0..t.len() {
        match &t[k] {
            Tok::Id(n) if !(k > 0 && (t[k - 1].is(".") || is(t, k - 1, "function"))) => {
                let n = n.to_lowercase();
                let Some(s) = takes.get(&n) else { continue };
                let open = t.get(k + 1).map_or(false, |x| x.is("("));
                let args = if open { close(t, k + 1).map(|z| commas(&t[k + 2..z])) } else { Some(commas(&t[k + 1..])) }.unwrap_or_default();
                for i in s {
                    if let Some(a) = args.get(*i) { f(&n, *i, a); }
                }
                // by name:  twice(x = 3, job = add_one)
                for a in args.iter().filter(|a| a.len() > 2 && a[1].is("=")) { for i in s { f(&n, *i, &a[2..]); } }
            }
            Tok::Tpl(s) => for (i, _) in s.match_indices('{') {
                let inner = &s[i + 1..];
                each_call(&lex(&inner[..inner.find('}').unwrap_or(0)], 0).unwrap_or_default(), takes, f);
            },
            _ => {}
        }
    }
}
