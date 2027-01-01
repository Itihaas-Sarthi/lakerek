// Loops that fill a table, on every core at once. That's allowed when no round needs anything from another round, and each round
// writes places of its own, like  next[y * size + x] = ...  in a loop over y. Whether the places are its own is worked out when the
// program runs, from the sizes it really has (Reach, in the prelude).
use super::numbers::{Ex, K, Name, Part, St2, Uses, T, V};
use super::*;

// what one loop does
#[derive(Default)]
struct Did { no: bool, made: HashSet<usize>, sets: HashMap<usize, Vec<Option<Ex>>>, adds: HashMap<usize, usize>, spots: Vec<(usize, Ex, bool)>, whole_lists: HashSet<usize>, defs: HashMap<usize, Def>, again: bool }
#[derive(Clone)]
enum Def { Is(Ex), Round(Ex, Ex), Start, End(Ex) }

const PURE: &[&str] = &[
    "div", "rem", "rem_by", "rem_whole", "rem_by_whole", "span", "span_at", "upto", "clamp3", "mix3", "round_to", "rround", "deep_enough", "used_at", "Cs::at", "numtxt", "whole_text", "to_whole", "String::new", "true", "false",
];
const PURE_METH: &[&str] = &["floor", "ceil", "round", "trunc", "abs", "sqrt", "sin", "cos", "tan", "min", "max", "powf", "powi", "to_radians", "to_degrees", "fract", "atan2", "ln", "exp", "log10", "log2", "signum"];

pub struct Shape<'a> { pub names: &'a [Name], pub funs: &'a HashMap<String, (usize, T)>, pub quiet: &'a HashSet<String>, pub lends: &'a HashMap<usize, usize>, pub at: &'a HashMap<usize, V>, pub whole: &'a HashSet<usize>, pub uses: &'a HashMap<usize, usize> }

fn var(e: &Ex) -> Option<usize> { match &e.k { K::Var(i) => Some(*i), K::Paren(a) | K::Un("&", a) => var(a), _ => None } }
impl<'a> Shape<'a> {
    fn plain_list(&self, i: usize) -> bool { matches!(self.names[i].kind.trim_start_matches('&'), "Lst<f64>" | "Lst<bool>") }
    fn plain_kind(&self, i: usize) -> bool { matches!(self.names[i].t, T::F | T::Long | T::Size | T::Yes) || self.names[i].kind == "String" }
    fn ex(&self, e: &Ex, d: &mut Did) {
        if d.no { return; }
        match &e.k {
            K::Num(..) | K::Text(_) => {}
            K::Var(i) => if !self.plain_kind(*i) { d.no = true },
            K::Paren(a) | K::As(a, _) => self.ex(a, d),
            K::Un(op, a) => if matches!(*op, "-" | "!") || *op == "&" && var(a).map_or(false, |i| self.names[i].kind == "String") { self.ex(a, d) } else { d.no = true },
            K::Bin(_, a, b) => { self.ex(a, d); self.ex(b, d); }
            K::Field(a, _) => if !matches!(&a.k, K::Text(g) if g == "g") || !matches!(e.t, T::F | T::Yes) { d.no = true },
            K::Tuple(a) => for x in a { self.ex(x, d); },
            K::Meth(a, n, more) => {
                if !(a.t == T::F && PURE_METH.contains(&&n[..]) || n == "clone" && matches!(a.t, T::F | T::Yes | T::Long)) { d.no = true; return; }
                self.ex(a, d);
                for x in more { self.ex(x, d); }
            }
            K::Call(n, a) => match &n[..] {
                "lget" | "lget_at" | "lset" | "lset_at" => {
                    let Some(l) = var(&a[0]).filter(|i| self.plain_list(*i)) else { d.no = true; return };
                    d.spots.push((l, a[1].clone(), n.starts_with("lset")));
                    for x in &a[1..] { self.ex(x, d); }
                }
                "llen" | "llen_whole" => if var(&a[0]).is_none() { d.no = true },
                _ if PURE.contains(&&n[..]) => for x in a { if !matches!(&x.k, K::Text(_)) { self.ex(x, d); } },
                _ if self.quiet.contains(n) => for x in a.iter().skip(1) {
                    match var(x).and_then(|i| self.lends.get(&i)) { Some(l) if self.plain_list(*l) => { d.whole_lists.insert(*l); } Some(_) => d.no = true, None => self.ex(x, d) }
                },
                _ => d.no = true,
            },
            K::Block(l, z) => { for s in l { self.st(s, d); } if let Some(z) = z { self.ex(z, d); } }
            K::If(c, a, z) => { self.ex(c, d); self.ex(a, d); if let Some(z) = z { self.ex(z, d); } }
            _ => d.no = true,
        }
    }
    fn st(&self, s: &St2, d: &mut Did) {
        if d.no { return; }
        match s {
            St2::Let(_, id, _, e) => {
                d.made.insert(*id);
                if self.lends.contains_key(id) { return; }
                if let Some(e) = e { if self.names[*id].said != "_c" { self.ex(e, d); } d.defs.insert(*id, Def::Is(e.clone())); }
            }
            St2::Set(a, op, e) => {
                let Some(i) = var(a) else { d.no = true; return };
                if op != "=" || !self.plain_kind(i) { d.no = true; return; }
                // x = x + something
                let mut b = e;
                while let K::Paren(x) = &b.k { b = x; }
                if let K::Bin("+", x, y) = &b.k { if var(x) == Some(i) && !holds(y, i) { *d.adds.entry(i).or_default() += 1; } }
                d.sets.entry(i).or_default().push(Some(e.clone()));
                self.ex(e, d);
            }
            St2::Do(e) => self.ex(e, d),
            St2::Loop(c, b) => { if let Some(c) = c { self.ex(c, d); } self.ex(b, d); }
            St2::For(i, a, b, all, c) => {
                d.made.insert(*i);
                if !*all { d.defs.insert(*i, Def::Round(a.clone(), b.clone())); }
                self.ex(a, d); self.ex(b, d); self.ex(c, d);
            }
            St2::Return(_) | St2::Each(..) | St2::Part(..) | St2::Raw(..) => d.no = true,
            St2::Break | St2::Again => {}
        }
    }
    // does every round set x before it looks at it? Some(true): and it's always set at the end
    fn first(&self, e: &Ex, x: usize, set: &mut bool) -> bool {
        match &e.k {
            K::Num(..) | K::Text(_) => true,
            K::Var(i) => *i != x || *set,
            K::Paren(a) | K::As(a, _) | K::Un(_, a) | K::Field(a, _) => self.first(a, x, set),
            K::Bin(op, a, b) => { if !self.first(a, x, set) { return false; } if matches!(*op, "&&" | "||") { let mut s = *set; self.first(b, x, &mut s) } else { self.first(b, x, set) } }
            K::At(a, b) => self.first(a, x, set) && self.first(b, x, set),
            K::Call(_, a) | K::Tuple(a) | K::List(_, a, ..) => a.iter().all(|y| self.first(y, x, set)),
            K::Meth(a, _, m) => self.first(a, x, set) && m.iter().all(|y| self.first(y, x, set)),
            K::Make(_, a) => a.iter().all(|y| self.first(&y.1, x, set)),
            K::Block(l, z) => l.iter().all(|s| self.first_st(s, x, set)) && z.as_ref().map_or(true, |z| self.first(z, x, set)),
            K::If(c, a, z) => {
                if !self.first(c, x, set) { return false; }
                let (mut p, mut q) = (*set, *set);
                if !self.first(a, x, &mut p) || !z.as_ref().map_or(true, |z| self.first(z, x, &mut q)) { return false; }
                *set = p && q;
                true
            }
        }
    }
    fn first_st(&self, s: &St2, x: usize, set: &mut bool) -> bool {
        match s {
            St2::Let(_, _, _, e) => e.as_ref().map_or(true, |e| self.first(e, x, set)),
            St2::Set(a, _, e) => { if !self.first(e, x, set) { return false; } if var(a) == Some(x) { *set = true; true } else { self.first(a, x, set) } }
            St2::Do(e) => self.first(e, x, set),
            St2::Loop(c, b) => { let mut s = *set; c.as_ref().map_or(true, |c| self.first(c, x, &mut s)) && self.first(b, x, &mut s) }
            St2::For(_, a, b, _, c) => self.first(a, x, set) && self.first(b, x, set) && { let mut s = *set; self.first(c, x, &mut s) },
            // what comes after these isn't reached, or only in another round
            St2::Break | St2::Again => true,
            _ => false,
        }
    }
    // where a place can be, in the words of the prelude's Reach. Only from things that stay the same while the loop runs
    fn reach(&self, e: &Ex, me: usize, d: &Did, deep: usize) -> Option<String> {
        let known = || match self.at.get(&e.id) { Some(V::Whole(a, b)) if *a > -1e15 && *b < 1e15 => Some(format!("Reach::from({}, {})", *a as i64, *b as i64)), _ => None };
        if deep > 40 { return None; }
        match &e.k {
            K::Num(x, _) if x.fract() == 0.0 && x.abs() < 1e15 => Some(format!("Reach::from({0}, {0})", *x as i64)),
            K::Paren(a) | K::As(a, _) => self.reach(a, me, d, deep + 1),
            K::Var(i) if *i == me => Some("Reach::round()".into()),
            K::Var(i) => {
                if !d.made.contains(i) && !d.sets.contains_key(i) { return if self.whole.contains(i) || self.names[*i].t == T::Long { Some(format!("Reach::from({0}, {0})", self.names[*i].said)) } else { known() }; }
                let def = match (d.defs.get(i), d.sets.get(i)) { (Some(x), None) => Some(x.clone()), (None, Some(s)) if s.len() == 1 => s[0].clone().map(Def::Is), _ => None };
                match def {
                    Some(Def::Is(x)) => self.reach(&x, me, d, deep + 1).or_else(known),
                    Some(Def::Round(a, b)) => match (self.reach(&a, me, d, deep + 1), self.reach(&b, me, d, deep + 1)) { (Some(a), Some(b)) => Some(format!("{}.to({})", a, b)), _ => known() },
                    _ => known(),
                }
            }
            K::Un("-", a) => Some(format!("Reach::from(0, 0).less({})", self.reach(a, me, d, deep + 1)?)),
            K::Bin("+", a, b) => Some(format!("{}.more({})", self.reach(a, me, d, deep + 1)?, self.reach(b, me, d, deep + 1)?)),
            K::Bin("-", a, b) => Some(format!("{}.less({})", self.reach(a, me, d, deep + 1)?, self.reach(b, me, d, deep + 1)?)),
            K::Bin("*", a, b) => Some(format!("{}.times({})", self.reach(a, me, d, deep + 1)?, self.reach(b, me, d, deep + 1)?)),
            K::Call(n, a) => match &n[..] {
                "upto" => self.reach(&a[0], me, d, deep + 1),
                "span_at" => {
                    let step = format!("{}.times({})", self.reach(&a[1], me, d, deep + 1)?, self.reach(&a[2], me, d, deep + 1)?);
                    match &a[3].k { K::Text(t) if t == "true" => Some(format!("{}.less({})", self.reach(&a[0], me, d, deep + 1)?, step)), K::Text(t) if t == "false" => Some(format!("{}.more({})", self.reach(&a[0], me, d, deep + 1)?, step)), _ => known() }
                }
                "span" if matches!(self.at.get(&a[2].id), Some(V::Whole(x, y)) if *x == 1.0 && *y == 1.0) => {
                    let (x, y) = (self.reach(&a[0], me, d, deep + 1)?, self.reach(&a[1], me, d, deep + 1)?);
                    match &a[3].k { K::Text(t) if t == "true" => Some(format!("{}.less({}).more(Reach::from(1, 1))", x, y)), K::Text(t) if t == "false" => Some(format!("{}.less({}).more(Reach::from(1, 1))", y, x)), _ => known() }
                }
                _ => known(),
            },
            _ => known(),
        }
    }
    fn weight(&self, e: &Ex) -> f64 {
        match &e.k {
            K::Num(..) | K::Text(_) | K::Var(_) => 0.2,
            K::Paren(a) | K::As(a, _) | K::Un(_, a) | K::Field(a, _) => self.weight(a),
            K::Bin(_, a, b) | K::At(a, b) => 1.0 + self.weight(a) + self.weight(b),
            K::Call(n, a) => (if n.starts_with("f_") { 20.0 } else { 2.0 }) + a.iter().map(|x| self.weight(x)).sum::<f64>(),
            K::Meth(a, _, m) => 3.0 + self.weight(a) + m.iter().map(|x| self.weight(x)).sum::<f64>(),
            K::Tuple(a) | K::List(_, a, ..) => a.iter().map(|x| self.weight(x)).sum(),
            K::Make(..) => 10.0,
            K::Block(l, z) => l.iter().map(|s| match s {
                St2::Let(_, _, _, Some(e)) | St2::Do(e) => self.weight(e),
                St2::Set(_, _, e) => 1.0 + self.weight(e),
                St2::Loop(_, b) => 50.0 * self.weight(b),
                St2::For(_, a, b, _, c) => {
                    let many = match (self.at.get(&a.id), self.at.get(&b.id)) { (Some(V::Whole(p, _)), Some(V::Whole(_, q))) if *q - *p < 1e6 => (*q - *p).max(1.0), _ => 50.0 };
                    many * (1.0 + self.weight(c))
                }
                _ => 1.0,
            }).sum::<f64>() + z.as_ref().map_or(0.0, |z| self.weight(z)),
            K::If(c, a, z) => 1.0 + self.weight(c) + self.weight(a) + z.as_ref().map_or(0.0, |z| self.weight(z)),
        }
    }
}
fn holds(e: &Ex, x: usize) -> bool { let mut u = Uses::default(); u.ex(e); u.all.contains_key(&x) }
// a break or a skip that belongs to this very loop
fn leaves(e: &Ex, again: bool) -> bool {
    match &e.k {
        K::Block(l, z) => l.iter().any(|s| match s { St2::Break => !again, St2::Again => again, St2::Do(e) | St2::Set(_, _, e) | St2::Let(_, _, _, Some(e)) => leaves(e, again), _ => false }) || z.as_ref().map_or(false, |z| leaves(z, again)),
        K::If(_, a, z) => leaves(a, again) || z.as_ref().map_or(false, |z| leaves(z, again)),
        K::Paren(a) => leaves(a, again),
        _ => false,
    }
}

// functions that only work something out: no printing, no changing of anything that others can see
pub fn quiet(all: &[Part], trees: &[Option<&Ex>], params: &[&[usize]], names: &[Name], funs: &HashMap<String, (usize, T)>, lends: &HashMap<usize, usize>, lent: &[Vec<bool>]) -> HashSet<String> {
    let mut ok: HashSet<String> = (1..all.len()).filter(|i| trees[*i].is_some() && matches!(&all[*i].gives[..], "f64" | "bool") && params[*i].iter().enumerate().all(|(k, p)| matches!(names[*p].t, T::F | T::Yes) || lent[*i][k])).map(|i| all[i].name.clone()).collect();
    let (at, whole, uses) = (HashMap::new(), HashSet::new(), HashMap::new());
    loop {
        let bad: Vec<String> = ok.iter().filter(|n| {
            let i = funs[*n].0;
            let s = Shape { names, funs, quiet: &ok, lends, at: &at, whole: &whole, uses: &uses };
            let mut d = Did::default();
            let t = no_return(trees[i].unwrap());
            s.ex(&t, &mut d);
            d.no || d.spots.iter().any(|x| x.2)
        }).cloned().collect();
        if bad.is_empty() { return ok; }
        for b in bad { ok.remove(&b); }
    }
}
// the same code, with every  return x;  as just  x;
fn no_return(e: &Ex) -> Ex {
    let b = |e: &Ex| Box::new(no_return(e));
    let k = match &e.k {
        K::Block(l, z) => K::Block(l.iter().map(|s| match s {
            St2::Return(Some(e)) => St2::Do(no_return(e)),
            St2::Return(None) => St2::Again,
            St2::Do(e) => St2::Do(no_return(e)),
            St2::Loop(c, e) => St2::Loop(c.clone(), b(e)),
            St2::For(i, x, y, a, e) => St2::For(*i, x.clone(), y.clone(), *a, b(e)),
            s => s.clone(),
        }).collect(), z.as_ref().map(|z| b(z))),
        K::If(c, a, z) => K::If(c.clone(), b(a), z.as_ref().map(|z| b(z))),
        k => k.clone(),
    };
    Ex { id: e.id, t: e.t, k }
}

pub struct Plan { pub least: i64, pub checks: Vec<String>, pub keep: Vec<(usize, bool)>, pub own: Vec<usize>, pub sums: Vec<usize>, pub last: Vec<usize> }
pub fn plan(s: &Shape, me: usize, body: &Ex) -> Option<Plan> {
    if leaves(body, false) { return None; }
    let mut d = Did::default();
    s.ex(body, &mut d);
    if d.no { return None; }
    let mut here = Uses::default();
    here.ex(body);
    // only loops that write into a list that was there before. The others are shared out in quick.rs, when that helps
    let wrote: HashSet<usize> = d.spots.iter().filter(|x| x.2).map(|x| x.0).collect();
    if wrote.is_empty() || wrote.iter().any(|l| d.made.contains(l) || d.whole_lists.contains(l)) { return None; }
    let (mut own, mut sums, mut last) = (Vec::new(), Vec::new(), Vec::new());
    let skips = leaves(body, true);
    let mut ids: Vec<usize> = d.sets.keys().filter(|i| !d.made.contains(i)).copied().collect();
    ids.sort();
    for i in ids {
        if s.names[i].fixed { return None; }
        let (n, adds) = (d.sets[&i].len(), d.adds.get(&i).copied().unwrap_or(0));
        // total = total + 1, and not looked at anywhere else
        if adds == n && here.all.get(&i) == Some(&(2 * n)) && s.whole.contains(&i) { sums.push(i); continue; }
        let mut set = false;
        if !s.first(body, i, &mut set) { return None; }
        own.push(i);
        if s.uses.get(&i) != here.all.get(&i) { if !set || skips { return None; } last.push(i); }
    }
    let mut checks = Vec::new();
    let mut keep = Vec::new();
    let mut lists: Vec<usize> = wrote.iter().copied().collect();
    lists.sort();
    let others: HashSet<usize> = d.spots.iter().map(|x| x.0).chain(d.whole_lists.iter().copied()).collect();
    let mut others: Vec<usize> = others.into_iter().collect();
    others.sort();
    for l in lists {
        let all: Option<Vec<String>> = d.spots.iter().filter(|x| x.0 == l).map(|x| s.reach(&x.1, me, &d, 0)).collect();
        let mut all = all?;
        all.sort();
        all.dedup();
        checks.push(format!("apart(&[{}])", all.join(", ")));
        for o in &others { if *o != l && !(wrote.contains(o) && *o < l) { checks.push(format!("!same_list(&{}, &{})", s.names[l].said, s.names[*o].said)); } }
        keep.push((l, d.spots.iter().any(|x| x.0 == l && !x.2)));
    }
    if others.iter().any(|o| d.made.contains(o)) { return None; }
    let least = (100_000.0 / s.weight(body).max(0.5)).clamp(1.0, 1e6) as i64;
    Some(Plan { least, checks, keep, own, sums, last })
}
