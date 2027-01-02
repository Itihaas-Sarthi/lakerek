// Runs functions on lots of small real inputs, while checking everything they promise.
// Used to find an example that breaks a promise ("when a = 3, b = 5 it gives back 3"),
// and to double-check finished proofs.

use crate::prove::Fun;
use crate::{dg, Diag, Expr, St, Ty, E, S};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone)]
enum V {
    N(f64),
    T(String),
    B(bool),
    L(Rc<RefCell<Vec<V>>>),
    O(Rc<RefCell<(u8, Vec<V>)>>),
    U,
}
enum Stop {
    Broken(usize, String), // line, what went wrong
    Skip,                  // ran too long, or used something I can't run here
}
enum Fl {
    Next,
    Break,
    Ret(V),
}
type Rs<T> = Result<T, Stop>;

fn same(a: &V, b: &V) -> bool {
    match (a, b) {
        (V::N(x), V::N(y)) => x == y,
        (V::T(x), V::T(y)) => x == y,
        (V::B(x), V::B(y)) => x == y,
        (V::L(x), V::L(y)) => Rc::ptr_eq(x, y) || { let (x, y) = (x.borrow(), y.borrow()); x.len() == y.len() && x.iter().zip(y.iter()).all(|(a, b)| same(a, b)) },
        (V::O(x), V::O(y)) => Rc::ptr_eq(x, y),
        (V::U, V::U) => true,
        _ => false,
    }
}
fn numtxt(x: f64) -> String {
    if x.is_finite() && x.fract() == 0.0 && x.abs() < 1e15 { (x as i64).to_string() } else { x.to_string() }
}
fn copy(v: &V) -> V {
    match v {
        V::L(l) => V::L(Rc::new(RefCell::new(l.borrow().iter().map(copy).collect()))),
        V::O(o) => { let o = o.borrow(); V::O(Rc::new(RefCell::new((o.0, o.1.iter().map(copy).collect())))) }
        v => v.clone(),
    }
}

#[derive(Clone, Default)]
struct Env {
    vars: HashMap<String, V>,
    counts: Vec<f64>,
    items: Vec<V>,
    result: Option<V>,
    old: Option<Rc<Env>>,
}

struct Run<'a> {
    funs: &'a HashMap<String, Rc<Fun>>,
    consts: &'a HashMap<String, Expr>,
    things: &'a [(String, Vec<String>)],
    src: &'a [String],
    steps: usize,
    depth: usize,
    line: usize,
    seed: u64,
}

impl<'a> Run<'a> {
    fn show(&self, v: &V) -> String {
        match v {
            V::N(x) => numtxt(*x),
            V::T(s) => format!("\"{}\"", s),
            V::B(b) => b.to_string(),
            V::L(l) => format!("list({})", l.borrow().iter().map(|x| self.show(x)).collect::<Vec<_>>().join(", ")),
            V::O(o) => { let o = o.borrow(); format!("{}({})", self.things[o.0 as usize].0, o.1.iter().map(|x| self.show(x)).collect::<Vec<_>>().join(", ")) }
            V::U => "nothing".into(),
        }
    }
    fn plain(&self, v: &V) -> Rs<String> {
        Ok(match v {
            V::T(s) => s.clone(),
            V::N(x) => numtxt(*x),
            V::B(b) => b.to_string(),
            _ => return Err(Stop::Skip),
        })
    }
    fn src(&self, line: usize) -> String {
        let l = self.src.get(line.wrapping_sub(1)).map(|s| crate::split_comment(s).0.trim().to_string()).unwrap_or_default();
        for w in ["promise ", "needs ", "always ", "prove ", "expect "] {
            if let Some(r) = l.strip_prefix(w) {
                return r.trim().to_string();
            }
        }
        l
    }
    fn rnd(&mut self, n: usize) -> usize {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed % n.max(1) as u64) as usize
    }
    fn n(&mut self, e: &Expr, s: &mut Env) -> Rs<f64> {
        match self.ev(e, s)? { V::N(x) => Ok(x), _ => Err(Stop::Skip) }
    }
    fn b(&mut self, e: &Expr, s: &mut Env) -> Rs<bool> {
        match self.ev(e, s)? { V::B(x) => Ok(x), _ => Err(Stop::Skip) }
    }
    fn broken<T>(&self, m: impl Into<String>) -> Rs<T> {
        Err(Stop::Broken(self.line, m.into()))
    }
    // None: the check itself doesn't make sense here (like a place outside a list)
    fn spec(&mut self, e: &Expr, s: &Env) -> Option<bool> {
        let (l, d) = (self.line, self.depth);
        let r = self.b(e, &mut s.clone());
        self.line = l;
        self.depth = d;
        r.ok()
    }
    fn ev(&mut self, e: &Expr, s: &mut Env) -> Rs<V> {
        self.steps += 1;
        if self.steps > 60_000 {
            return Err(Stop::Skip);
        }
        let line = self.line;
        Ok(match e {
            Expr::Num(v) => V::N(*v),
            Expr::Str(t) => V::T(t.clone()),
            Expr::Bool(b) => V::B(*b),
            Expr::Var(n) => {
                if let ("result", Some(r)) = (n.as_str(), &s.result) {
                    return Ok(r.clone());
                }
                if let Some(v) = s.vars.get(n) {
                    return Ok(v.clone());
                }
                match n.as_str() {
                    "count" if !s.counts.is_empty() => V::N(*s.counts.last().unwrap()),
                    "item" if !s.items.is_empty() => s.items.last().unwrap().clone(),
                    _ => match self.consts.get(n) { Some(c) => return self.ev(c, s), None => return Err(Stop::Skip) },
                }
            }
            Expr::Neg(a) => V::N(-self.n(a, s)?),
            Expr::Not(a) => V::B(!self.b(a, s)?),
            Expr::Bin("and", a, b) => V::B(self.b(a, s)? && self.b(b, s)?),
            Expr::Bin("or", a, b) => V::B(self.b(a, s)? || self.b(b, s)?),
            Expr::Bin(op, a, b) => {
                let x = self.ev(a, s)?;
                let y = self.ev(b, s)?;
                self.line = line;
                match (*op, &x, &y) {
                    ("==", _, _) => V::B(same(&x, &y)),
                    ("!=", _, _) => V::B(!same(&x, &y)),
                    ("has", V::L(l), _) => V::B(l.borrow().iter().any(|v| same(v, &y))),
                    ("has", V::T(t), _) => V::B(t.contains(&self.plain(&y)?)),
                    ("+", V::T(_), _) | ("+", _, V::T(_)) => V::T(self.plain(&x)? + &self.plain(&y)?),
                    ("<", V::T(a), V::T(b)) => V::B(a < b),
                    (">", V::T(a), V::T(b)) => V::B(a > b),
                    ("<=", V::T(a), V::T(b)) => V::B(a <= b),
                    (">=", V::T(a), V::T(b)) => V::B(a >= b),
                    (op, V::N(a), V::N(b)) => {
                        let (a, b) = (*a, *b);
                        match op {
                            "+" => V::N(a + b),
                            "-" => V::N(a - b),
                            "*" => V::N(a * b),
                            "/" if b == 0.0 => return self.broken("this divides by zero"),
                            "%" if b == 0.0 => return self.broken("this uses % with zero"),
                            "/" => V::N(a / b),
                            "%" => V::N(a % b),
                            "<" => V::B(a < b),
                            ">" => V::B(a > b),
                            "<=" => V::B(a <= b),
                            ">=" => V::B(a >= b),
                            _ => return Err(Stop::Skip),
                        }
                    }
                    _ => return Err(Stop::Skip),
                }
            }
            Expr::Index(o, i) => {
                let o = self.ev(o, s)?;
                let i = self.n(i, s)?;
                self.line = line;
                let n = match &o { V::L(l) => l.borrow().len(), V::T(t) => t.chars().count(), _ => return Err(Stop::Skip) };
                if i.fract() != 0.0 || i < 0.0 || i >= n as f64 {
                    return self.broken(format!("this looks for number {}, but there {} {}", numtxt(i), if n == 1 { "is only" } else { "are only" }, n));
                }
                match o {
                    V::L(l) => l.borrow()[i as usize].clone(),
                    V::T(t) => V::T(t.chars().nth(i as usize).unwrap().to_string()),
                    _ => unreachable!(),
                }
            }
            Expr::Each(..) => return Err(Stop::Skip),
            Expr::Quant(all, r, body) => {
                let r = self.ev(r, s)?;
                let (n, list) = match r { V::N(x) => (x as i64, None), V::L(l) => (l.borrow().len() as i64, Some(l.borrow().clone())), _ => return Err(Stop::Skip) };
                let mut t = s.clone();
                t.vars.remove("count");
                t.vars.remove("item");
                let mut out = *all;
                for k in 0..n {
                    t.counts.push(k as f64);
                    if let Some(l) = &list {
                        t.items.push(l[k as usize].clone());
                    }
                    let v = self.b(body, &mut t)?;
                    t.counts.pop();
                    if list.is_some() {
                        t.items.pop();
                    }
                    if v != *all {
                        out = v;
                        break;
                    }
                }
                V::B(out)
            }
            Expr::Dot(o, n, args) => {
                let o = self.ev(o, s)?;
                let V::O(t) = &o else { return Err(Stop::Skip) };
                let ti = t.borrow().0 as usize;
                let low = n.to_lowercase();
                let key = format!("{}.{}", self.things[ti].0, low);
                if let Some(f) = self.funs.get(&key).cloned() {
                    let mut vals = vec![o.clone()];
                    for a in args.iter().flatten() {
                        vals.push(self.ev(a, s)?);
                    }
                    self.line = line;
                    return self.call(&f, vals);
                }
                let k = self.things[ti].1.iter().position(|p| *p == low).ok_or(Stop::Skip)?;
                let v = t.borrow().1[k].clone();
                v
            }
            Expr::Call(n, args) if n == "before" => {
                let old = s.old.clone().ok_or(Stop::Skip)?;
                let mut o = (*old).clone();
                o.counts = s.counts.clone();
                o.items = s.items.clone();
                self.ev(&args[0], &mut o)?
            }
            Expr::Call(n, args) => {
                let mut a = Vec::new();
                for x in args {
                    a.push(self.ev(x, s)?);
                }
                self.line = line;
                if let Some(ti) = self.things.iter().position(|t| t.0 == *n) {
                    return Ok(V::O(Rc::new(RefCell::new((ti as u8, a)))));
                }
                if let Some(f) = self.funs.get(n).cloned() {
                    return self.call(&f, a);
                }
                let num = |i: usize| match a.get(i) { Some(V::N(x)) => Ok(*x), _ => Err(Stop::Skip) };
                match (n.as_str(), a.as_slice()) {
                    ("whole", _) => { let x = num(0)?; V::B(x.fract() == 0.0 && x.abs() < 9007199254740992.0) }
                    ("abs", _) => V::N(num(0)?.abs()),
                    ("min", _) => V::N(num(0)?.min(num(1)?)),
                    ("max", _) => V::N(num(0)?.max(num(1)?)),
                    ("floor", _) => V::N(num(0)?.floor()),
                    ("ceiling", _) => V::N(num(0)?.ceil()),
                    ("round", [_]) => V::N(num(0)?.round()),
                    ("sqrt", _) => {
                        let x = num(0)?;
                        if x < 0.0 {
                            return self.broken(format!("this takes the square root of {}", numtxt(x)));
                        }
                        V::N(x.sqrt())
                    }
                    ("sin", _) => V::N(num(0)?.to_radians().sin()),
                    ("cos", _) => V::N(num(0)?.to_radians().cos()),
                    ("power", _) => V::N(num(0)?.powf(num(1)?)),
                    ("length", [V::L(l)]) => V::N(l.borrow().len() as f64),
                    ("length", [V::T(t)]) => V::N(t.chars().count() as f64),
                    ("text", [v]) => V::T(self.plain(v)?),
                    ("number", [V::N(x)]) => V::N(*x),
                    ("list", _) => V::L(Rc::new(RefCell::new(a))),
                    ("part", [v, V::N(x), V::N(y)]) => {
                        let cut = |n: usize| {
                            let p = x.max(0.0).floor().min(n as f64) as usize;
                            let q = y.min(n as f64).floor().max(0.0) as usize;
                            if p >= q { (0, 0) } else { (p, q) }
                        };
                        match v {
                            V::L(l) => { let l = l.borrow(); let (p, q) = cut(l.len()); V::L(Rc::new(RefCell::new(l[p..q].to_vec()))) }
                            V::T(t) => { let c: Vec<char> = t.chars().collect(); let (p, q) = cut(c.len()); V::T(c[p..q].iter().collect()) }
                            _ => return Err(Stop::Skip),
                        }
                    }
                    ("reverse", [V::L(l)]) => { l.borrow_mut().reverse(); V::U }
                    ("sort", [V::L(l)]) => {
                        l.borrow_mut().sort_by(|a, b| match (a, b) { (V::N(x), V::N(y)) => x.partial_cmp(y).unwrap(), (V::T(x), V::T(y)) => x.cmp(y), _ => std::cmp::Ordering::Equal });
                        V::U
                    }
                    ("random", _) => { let (x, y) = (num(0)?, num(1)?); let (lo, hi) = (x.min(y).ceil() as i64, x.max(y).floor() as i64); if hi <= lo { V::N(lo as f64) } else { V::N((lo + self.rnd((hi - lo + 1) as usize) as i64) as f64) } }
                    ("pick", [V::L(l)]) => {
                        let n = l.borrow().len();
                        if n == 0 {
                            return self.broken("this picks from an empty list");
                        }
                        let k = self.rnd(n);
                        let v = l.borrow()[k].clone();
                        v
                    }
                    ("upper", [V::T(t)]) => V::T(t.to_uppercase()),
                    ("lower", [V::T(t)]) => V::T(t.to_lowercase()),
                    ("trim", [V::T(t)]) => V::T(t.trim().to_string()),
                    ("replace", [V::T(x), V::T(y), V::T(z)]) => V::T(if y.is_empty() { x.clone() } else { x.replace(y.as_str(), z) }),
                    ("isnumber", [V::T(t)]) => V::B(t.trim().parse::<f64>().map_or(false, |v| v.is_finite())),
                    ("find", [V::L(l), v]) => V::N(l.borrow().iter().position(|x| same(x, v)).map_or(-1.0, |p| p as f64)),
                    ("find", [V::T(t), V::T(x)]) => V::N(t.find(x.as_str()).map_or(-1.0, |p| t[..p].chars().count() as f64)),
                    ("print" | "wait" | "beep" | "sound" | "clear", _) => V::U,
                    _ => return Err(Stop::Skip),
                }
            }
        })
    }
    fn call(&mut self, f: &Rc<Fun>, args: Vec<V>) -> Rs<V> {
        let line = self.line;
        self.depth += 1;
        if self.depth > 60 || args.len() != f.params.len() {
            return Err(Stop::Skip);
        }
        let mut s = Env { vars: f.params.iter().cloned().zip(args).collect(), ..Default::default() };
        for (l, e) in &f.needs {
            if self.spec(e, &s) == Some(false) {
                let vals: Vec<String> = f.params.iter().map(|p| format!("{} = {}", p, self.show(&s.vars[p]))).collect();
                return self.broken(format!("`{}` is used with {}, but it needs: {}", f.name.split('.').last().unwrap(), vals.join(", "), self.src(*l)));
            }
        }
        for (n, t) in &f.locals {
            s.vars.insert(n.clone(), default(*t));
        }
        let r = match &f.one {
            Some(e) => { self.line = f.line; self.ev(e, &mut s)? }
            None => match self.block(&f.body, &mut s)? { Fl::Ret(v) => v, _ => default(f.ret) },
        };
        self.depth -= 1;
        self.line = line;
        Ok(r)
    }
    fn block(&mut self, b: &[St], s: &mut Env) -> Rs<Fl> {
        for st in b {
            match self.st(st, b, s)? {
                Fl::Next => {}
                f => return Ok(f),
            }
        }
        Ok(Fl::Next)
    }
    fn list(&mut self, n: &str, s: &Env) -> Rs<Rc<RefCell<Vec<V>>>> {
        match s.vars.get(n) { Some(V::L(l)) => Ok(l.clone()), _ => Err(Stop::Skip) }
    }
    fn st(&mut self, st: &St, _b: &[St], s: &mut Env) -> Rs<Fl> {
        self.line = st.line;
        self.steps += 1;
        match &st.s {
            S::Assign(n, e) => {
                let v = self.ev(e, s)?;
                s.vars.insert(n.clone(), v);
            }
            S::Do(e) => {
                self.ev(e, s)?;
            }
            S::Prove(e) | S::Expect(e) => {
                if self.spec(e, s) == Some(false) {
                    return self.broken(format!("this isn't true: {}", self.src(st.line)));
                }
            }
            S::If(arms, els) => {
                for (l, c, b) in arms {
                    self.line = *l;
                    if self.b(c, s)? {
                        return self.block(b, s);
                    }
                }
                if let Some(b) = els {
                    return self.block(b, s);
                }
            }
            S::Break(c) => {
                if match c { Some(c) => self.b(c, s)?, None => true } {
                    return Ok(Fl::Break);
                }
            }
            S::Return(e) => return Ok(Fl::Ret(match e { Some(e) => self.ev(e, s)?, None => V::U })),
            S::Add(e, n) | S::Remove(e, n) if s.vars.get(n).map_or(false, |v| !matches!(v, V::L(_))) => {
                let op = if matches!(st.s, S::Add(..)) { "+" } else { "-" };
                let v = self.ev(&Expr::Bin(op, Box::new(Expr::Var(n.clone())), Box::new(e.clone())), s)?;
                s.vars.insert(n.clone(), v);
            }
            S::Add(e, n) => {
                let v = self.ev(e, s)?;
                self.list(n, s)?.borrow_mut().push(v);
            }
            S::Remove(e, n) => {
                let v = self.ev(e, s)?;
                let l = self.list(n, s)?;
                let p = l.borrow().iter().position(|x| same(x, &v));
                if let Some(p) = p {
                    l.borrow_mut().remove(p);
                }
            }
            S::SetItem(n, i, e) => {
                let i = self.n(i, s)?;
                let v = self.ev(e, s)?;
                let l = self.list(n, s)?;
                let m = l.borrow().len();
                if i.fract() != 0.0 || i < 0.0 || i >= m as f64 {
                    return self.broken(format!("this changes number {}, but the list only has {}", numtxt(i), m));
                }
                l.borrow_mut()[i as usize] = v;
            }
            S::SetField(n, f, e) => {
                let v = self.ev(e, s)?;
                let Some(V::O(o)) = s.vars.get(n).cloned() else { return Err(Stop::Skip) };
                let k = self.things[o.borrow().0 as usize].1.iter().position(|p| *p == f.to_lowercase()).ok_or(Stop::Skip)?;
                o.borrow_mut().1[k] = v;
            }
            S::Loop(c, body) => {
                let (n, list) = match c {
                    None => (f64::INFINITY, None),
                    Some(c) => match self.ev(c, s)? { V::N(x) => (x.trunc(), None), V::L(l) => (0.0, Some(l)), _ => return Err(Stop::Skip) },
                };
                let mut k = 0.0;
                loop {
                    let more = match &list { Some(l) => k < l.borrow().len() as f64, None => k < n };
                    if c.is_some() {
                        s.counts.push(k);
                    }
                    for x in body {
                        if let S::Always(e) = &x.s {
                            if self.spec(e, s) == Some(false) {
                                self.line = x.line;
                                let when = if !more { "after the last round".to_string() } else { format!("at the start of round {}", numtxt(k + 1.0)) };
                                return self.broken(format!("{} this isn't true: {}", when, self.src(x.line)));
                            }
                        }
                    }
                    if !more {
                        s.counts.pop();
                        break;
                    }
                    if let Some(l) = &list {
                        let v = l.borrow()[k as usize].clone();
                        s.items.push(v);
                    }
                    let f = self.block(body, s)?;
                    if c.is_some() {
                        s.counts.pop();
                    }
                    if list.is_some() {
                        s.items.pop();
                    }
                    match f {
                        Fl::Next => {}
                        Fl::Break => break,
                        r => return Ok(r),
                    }
                    k += 1.0;
                    self.steps += 1;
                    if self.steps > 60_000 {
                        return Err(Stop::Skip);
                    }
                }
            }
            S::Needs(_) | S::Promise(_) | S::Always(_) | S::Shrinks(_) | S::Pause => {}
            _ => return Err(Stop::Skip),
        }
        Ok(Fl::Next)
    }

    // runs f once. Ok(true): fine. Ok(false): these inputs aren't allowed, or it can't be run here.
    fn check(&mut self, f: &Rc<Fun>, args: &[V]) -> Result<bool, (usize, String)> {
        self.steps = 0;
        self.depth = 0;
        // things given twice must stay the same thing in the copy
        let mut seen: Vec<(*const RefCell<(u8, Vec<V>)>, V)> = Vec::new();
        let mut twin = |v: &V| match v {
            V::O(o) => {
                let p = Rc::as_ptr(o);
                if let Some(x) = seen.iter().find(|x| x.0 == p) {
                    return x.1.clone();
                }
                let c = copy(v);
                seen.push((p, c.clone()));
                c
            }
            v => copy(v),
        };
        let args: Vec<V> = args.iter().map(|a| twin(a)).collect();
        let entry = Env { vars: f.params.iter().cloned().zip(args.iter().cloned()).collect(), ..Default::default() };
        for (_, e) in &f.needs {
            if self.spec(e, &entry) != Some(true) {
                return Ok(false);
            }
        }
        let mut seen2: Vec<(*const RefCell<(u8, Vec<V>)>, V)> = Vec::new();
        let old = Env {
            vars: entry.vars.iter().map(|(k, v)| (k.clone(), match v {
                V::O(o) => {
                    let p = Rc::as_ptr(o);
                    match seen2.iter().find(|x| x.0 == p) { Some(x) => x.1.clone(), None => { let c = copy(v); seen2.push((p, c.clone())); c } }
                }
                v => copy(v),
            })).collect(),
            ..Default::default()
        };
        let old = Rc::new(old);
        self.line = f.line;
        let mut s = entry.clone();
        s.old = Some(old.clone());
        for (n, t) in &f.locals {
            s.vars.insert(n.clone(), default(*t));
        }
        let r = match &f.one {
            Some(e) => self.ev(e, &mut s),
            None => self.block(&f.body, &mut s).map(|x| match x { Fl::Ret(v) => v, _ => default(f.ret) }),
        };
        let r = match r {
            Ok(v) => v,
            Err(Stop::Skip) => return Ok(false),
            Err(Stop::Broken(l, m)) => return Err((l, m)),
        };
        let mut end = entry;
        end.old = Some(old);
        end.result = Some(r.clone());
        for (l, e) in &f.promises {
            self.steps = 0;
            if self.spec(e, &end) == Some(false) {
                let gives = if f.ret == Ty::Unit { "that isn't true afterwards".to_string() } else { format!("it gives back {}", self.show(&r)) };
                return Err((*l, format!("{}, which breaks this promise: {}", gives, self.src(*l))));
            }
        }
        Ok(true)
    }
}

fn default(t: Ty) -> V {
    match t {
        Ty::Num => V::N(0.0),
        Ty::Text => V::T(String::new()),
        Ty::Bool => V::B(false),
        Ty::List(_) => V::L(Rc::new(RefCell::new(vec![]))),
        _ => V::U,
    }
}

const NUMS: &[f64] = &[1.0, 0.0, 2.0, -1.0, 3.0, 4.0, 5.0, -2.0, 0.5, 6.0, 7.0, 1.5, -3.0, 10.0, -0.5, 9.0, 12.0, 100.0, -10.0, 2.25];
const TEXTS: &[&str] = &["", "a", "b", "ab", "hi", "Sam"];

fn make(r: &mut Run, t: Ty, tf: &[Vec<Option<Ty>>], size: usize) -> Option<V> {
    Some(match t {
        Ty::Num => V::N(NUMS[r.rnd(size.min(NUMS.len()))]),
        Ty::Text => V::T(TEXTS[r.rnd(size.min(TEXTS.len()))].to_string()),
        Ty::Bool => V::B(r.rnd(2) == 1),
        Ty::List(e) => {
            let n = r.rnd(2 + size / 4);
            let k = match e { E::Text => Ty::Text, E::Bool => Ty::Bool, E::Thing(i) => Ty::Thing(i), _ => Ty::Num };
            let mut v = Vec::new();
            for _ in 0..n {
                v.push(make(r, k, tf, size)?);
            }
            V::L(Rc::new(RefCell::new(v)))
        }
        Ty::Thing(i) => {
            let mut v = Vec::new();
            for p in &tf[i as usize] {
                v.push(make(r, (*p)?, tf, size)?);
            }
            V::O(Rc::new(RefCell::new((i, v))))
        }
        _ => return None,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn hunt(funs: &HashMap<String, Rc<Fun>>, consts: &HashMap<String, Expr>, things: &[(String, Vec<String>)], tf: &[Vec<Option<Ty>>], src: &[String], f: &Rc<Fun>, tries: usize, tried: &mut usize) -> Option<Diag> {
    let mut r = Run { funs, consts, things, src, steps: 0, depth: 0, line: 0, seed: 0x9E3779B97F4A7C15 };
    let clock = std::time::Instant::now();
    for k in 0..tries {
        if clock.elapsed().as_millis() > 1500 {
            break;
        }
        let size = 3 + k * NUMS.len() / tries.max(1);
        let mut args: Vec<V> = Vec::new();
        for (i, t) in f.ptys.iter().enumerate() {
            // the same thing given twice is a classic way to break a function
            let twin = if matches!(t, Ty::Thing(_)) && r.rnd(4) == 0 { (0..i).find(|j| f.ptys[*j] == *t) } else { None };
            args.push(match twin { Some(j) => args[j].clone(), None => make(&mut r, *t, tf, size)? });
        }
        let (l, m) = match r.check(f, &args) {
            Ok(ok) => {
                *tried += ok as usize;
                if f.ptys.is_empty() && k > 20 {
                    return None;
                }
                continue;
            }
            Err(e) => e,
        };
        // make the example as simple as possible
        let (mut line, mut msg) = (l, m);
        for i in 0..args.len() {
            let V::N(was) = args[i] else { continue };
            for x in NUMS.iter().take_while(|x| **x != was) {
                args[i] = V::N(*x);
                match r.check(f, &args) {
                    Err((l2, m2)) if l2 == line => {
                        msg = m2;
                        break;
                    }
                    _ => args[i] = V::N(was),
                }
            }
        }
        line = l.min(line).max(l);
        let vals: Vec<String> = f.params.iter().zip(&args).map(|(p, v)| format!("{} = {}", p, r.show(v))).collect();
        let short = f.name.split('.').last().unwrap();
        let when = if vals.is_empty() { format!("When `{}` runs", short) } else { format!("When {}", vals.join(", ")) };
        return Some(dg(line, format!("{}, {}.", when, msg), "change the function, or change what it needs or promises."));
    }
    None
}
