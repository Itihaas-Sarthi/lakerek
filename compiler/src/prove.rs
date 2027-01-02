// import "proof": reads functions that make promises, and proves the promises hold for every
// input there could ever be. It runs the function with symbols instead of numbers, down every
// path, and asks the prover in logic.rs about each step.

use crate::logic::*;
use crate::{dg, Diag, Expr, Func, St, Ty, E, R, S};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

const FUEL: i64 = 2600; // how hard to try on a real question
const TRY: i64 = 260; // ... and on a guess

pub struct Fun {
    pub name: String,
    pub params: Vec<String>,
    pub ptys: Vec<Ty>,
    pub locals: Vec<(String, Ty)>,
    pub ret: Ty,
    pub needs: Vec<(usize, Expr)>,
    pub promises: Vec<(usize, Expr)>,
    pub shrinks: Vec<(usize, Expr)>,
    pub body: Vec<St>,
    pub one: Option<Expr>,
    pub line: usize,
    pub contract: bool,
    pub nondet: Option<String>, // the word that makes its answer change from call to call
    pub heapy: bool,            // looks at the parts of a thing
    pub writes: Vec<(usize, u8, String)>, // parts it changes: input number, kind of thing, part
    pub muts: Vec<usize>,       // lists it changes
    pub fresh: bool,            // the list it gives back is a brand new one
    pub scc: usize,             // functions that call each other share this number
    pub rec: bool,
}

#[derive(Default)]
pub struct World {
    pub funs: HashMap<String, Rc<Fun>>,
    pub things: Vec<(String, Vec<String>)>,
    pub tf: Vec<Vec<Option<Ty>>>,
    pub consts: HashMap<String, Expr>,
    pub src: Vec<String>,
    proven: HashSet<String>,
    cur: Option<Rc<Fun>>,
    entry: Option<Rc<Sx>>,
    quiet: bool,
    lenient: bool, // the main program: things that can't be followed are "unknown", not mistakes
    fails: Vec<Diag>,
    inexact: Option<usize>,
    helpers: HashSet<(String, String)>,
    sites: Vec<(String, Vec<F>, Vec<Val>, usize)>,
    found: Vec<(usize, String)>,
    inline: usize,
    at: usize,
}

#[derive(Clone, Default)]
struct Heap {
    base: u64,
    stores: Vec<(u32, Val)>,
}
#[derive(Clone, Default)]
pub struct Sx {
    env: HashMap<String, Val>,
    hyps: Vec<F>,
    heap: HashMap<(u8, String), Heap>,
    counts: Vec<Poly>,
    items: Vec<Val>,
    result: Option<Val>,
    old: Option<Rc<Sx>>,
    known: Vec<(u32, u8)>,
}
enum Flow {
    Next,
    Break,
    Ret(Val, usize),
}
type Paths = Vec<(Sx, Flow)>;

#[derive(Clone)]
struct Cand {
    f: Rc<dyn Fn(&mut Pv, &Sx) -> F>,
    line: Option<usize>,
    desc: String,
}

// what `lakerek prove` shows for one function
#[derive(Clone)]
pub struct Item {
    pub name: String,
    pub line: usize,
    pub ok: bool,
    pub exact: bool,
    pub needs: Vec<String>,
    pub promises: Vec<String>,
    pub found: Vec<(usize, String)>,
    pub secs: f64,
}
#[derive(Default)]
pub struct Report {
    pub items: Vec<Item>,
    pub mistakes: Vec<Diag>,
    pub exact: HashMap<String, bool>, // function -> are its numbers always exact in the real program
}

// ----------------------------------------------------------------- walking over programs

pub fn walk(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    f(e);
    match e {
        Expr::Bin(_, a, b) | Expr::Index(a, b) | Expr::Quant(_, a, b) | Expr::Each(_, a, b) => {
            walk(a, f);
            walk(b, f);
        }
        Expr::Not(a) | Expr::Neg(a) => walk(a, f),
        Expr::Call(_, v) => v.iter().for_each(|x| walk(x, f)),
        Expr::Dot(o, _, v) => {
            walk(o, f);
            v.iter().flatten().for_each(|x| walk(x, f));
        }
        _ => {}
    }
}
fn is_spec(s: &S) -> bool {
    matches!(s, S::Needs(_) | S::Promise(_) | S::Always(_) | S::Shrinks(_) | S::Prove(_))
}
// every statement, and every expression with `true` if it's only there for the proof
pub fn walk_b(b: &[St], fs: &mut dyn FnMut(&St), fe: &mut dyn FnMut(&Expr, bool)) {
    for st in b {
        fs(st);
        let spec = is_spec(&st.s);
        match &st.s {
            S::Assign(_, e) | S::Do(e) | S::Add(e, _) | S::Remove(e, _) | S::SetField(_, _, e) | S::Expect(e) | S::Start(e) | S::Needs(e) | S::Promise(e) | S::Always(e) | S::Shrinks(e) | S::Prove(e) => walk(e, &mut |x| fe(x, spec)),
            S::Break(Some(e)) | S::Skip(Some(e)) | S::Return(Some(e)) => walk(e, &mut |x| fe(x, false)),
            S::Live(_, e) => walk(e, &mut |x| fe(x, spec)),
            S::SetItem(_, a, b) | S::Put(a, b) | S::AddAt(a, b, _) | S::SortBy(a, b, _) | S::Leave(a, b) => {
                walk(a, &mut |x| fe(x, false));
                walk(b, &mut |x| fe(x, false));
            }
            S::If(arms, els) => {
                for a in arms {
                    walk(&a.1, &mut |x| fe(x, false));
                    walk_b(&a.2, fs, fe);
                }
                if let Some(e) = els {
                    walk_b(e, fs, fe);
                }
            }
            S::Loop(c, body) => {
                if let Some(c) = c {
                    walk(c, &mut |x| fe(x, false));
                }
                walk_b(body, fs, fe);
            }
            S::Ui(u, body) => {
                u.args.iter().for_each(|x| walk(x, &mut |x| fe(x, false)));
                walk_b(body, fs, fe);
            }
            S::Try(a, b) => {
                walk_b(a, fs, fe);
                walk_b(b, fs, fe);
            }
            _ => {}
        }
    }
}
fn sub(e: &Expr, f: &dyn Fn(&Expr) -> Option<Expr>) -> Expr {
    if let Some(r) = f(e) {
        return r;
    }
    let s = |x: &Expr| Box::new(sub(x, f));
    match e {
        Expr::Bin(o, a, b) => Expr::Bin(o, s(a), s(b)),
        Expr::Index(a, b) => Expr::Index(s(a), s(b)),
        Expr::Quant(q, a, b) => Expr::Quant(*q, s(a), s(b)),
        Expr::Each(q, a, b) => Expr::Each(*q, s(a), s(b)),
        Expr::Not(a) => Expr::Not(s(a)),
        Expr::Neg(a) => Expr::Neg(s(a)),
        Expr::Call(n, v) => Expr::Call(n.clone(), v.iter().map(|x| sub(x, f)).collect()),
        Expr::Dot(o, n, v) => Expr::Dot(s(o), n.clone(), v.as_ref().map(|v| v.iter().map(|x| sub(x, f)).collect())),
        x => x.clone(),
    }
}
fn uses(e: &Expr, name: &str) -> bool {
    let mut y = false;
    walk(e, &mut |x| y |= matches!(x, Expr::Var(n) if n == name));
    y
}
fn var(n: &str) -> Expr {
    Expr::Var(n.to_string())
}
fn num(v: f64) -> Expr {
    Expr::Num(v)
}
fn bin(o: &'static str, a: Expr, b: Expr) -> Expr {
    Expr::Bin(o, Box::new(a), Box::new(b))
}
// a user function call hiding in this expression: its full name
fn callee(e: &Expr, funs: &HashMap<String, Rc<Fun>>) -> Option<Rc<Fun>> {
    match e {
        Expr::Call(n, _) => funs.get(n).cloned(),
        Expr::Dot(_, n, _) => funs.iter().find(|(k, _)| k.ends_with(&format!(".{}", n.to_lowercase()))).map(|x| x.1.clone()),
        _ => None,
    }
}
// words whose answer can be different every time
const CHANGING: &[&str] = &[
    "ask", "input", "int.input", "random", "pick", "shuffle", "load", "readlines", "now", "seconds", "key", "pressed", "mousex", "mousey", "click", "rightclick", "visitor", "method", "posted", "fetch", "request", "env", "files", "exists", "command", "try_command", "command_worked", "command_mistake", "try_request", "answer_code", "answer_header", "args", "send", "dig", "dig_all", "json", "header", "visit", "html",
];
// words that only do something, and don't change any value
const DOING: &[&str] = &["print", "wait", "clear", "beep", "sound", "effect", "sparks", "triangle", "camera_follow", "camera_off", "save", "append", "show", "window", "color", "circle", "box", "line", "write", "camera", "cube", "ball", "block", "cone", "tube", "spin", "light", "fog"];

fn list_kind(e: E) -> Option<Sort> {
    match e {
        E::Num | E::Unknown => Some(Sort::Num),
        E::Text => Some(Sort::Text),
        E::Bool => Some(Sort::Bool),
        E::Thing(t) => Some(Sort::Thing(t)),
        E::Of(_) | E::No => None,
    }
}

fn too_hard(line: usize, what: impl Into<String>, fix: impl Into<String>) -> Diag {
    dg(line, format!("I can't prove things about this line: {}.", what.into()), fix)
}

impl Pv {
    fn src(&self, line: usize) -> String {
        let l = self.w.src.get(line.wrapping_sub(1)).map(|s| crate::split_comment(s).0.trim().to_string()).unwrap_or_default();
        for w in ["promise ", "needs ", "always ", "prove ", "shrinks "] {
            if let Some(r) = l.strip_prefix(w) {
                return r.trim().to_string();
            }
        }
        l
    }
    fn hard<T>(&self, what: impl Into<String>, fix: impl Into<String>) -> R<T> {
        Err(too_hard(self.w.at, what, fix))
    }
    // something that has to be true for the program to be safe here
    fn must(&mut self, s: &mut Sx, f: F, d: impl FnOnce(&Pv) -> Diag) {
        if f == F::T {
            return;
        }
        if !self.w.quiet && !self.w.lenient && !self.prove(&s.hyps, &f, FUEL) {
            let d = d(self);
            self.fail(d);
        }
        s.hyps.push(f);
    }
    fn fail(&mut self, d: Diag) {
        if !self.w.fails.iter().any(|x| x.line == d.line) {
            self.w.fails.push(d);
        }
    }
    fn fresh_val(&mut self, name: &str, t: Ty) -> Option<Val> {
        Some(match t {
            Ty::Num => Val::Num(Poly::atom(self.fresh_atom(name, Sort::Num, false))),
            Ty::Bool => Val::Bool(F::B(self.fresh_atom(name, Sort::Bool, false), true)),
            Ty::Text => Val::Text(vec![Tp::Atom(self.fresh_atom(name, Sort::Text, false))]),
            Ty::List(e) => Val::List(Rc::new(Lt::Base(self.new_list(name, list_kind(e)?)))),
            Ty::Thing(t) => Val::Thing(self.fresh_atom(name, Sort::Thing(t), false), t),
            Ty::Unit => Val::Unit,
            _ => return None,
        })
    }
    fn like(&mut self, name: &str, v: &Val) -> Val {
        match v {
            Val::Num(_) => self.fresh_val(name, Ty::Num).unwrap(),
            Val::Bool(_) => self.fresh_val(name, Ty::Bool).unwrap(),
            Val::Text(_) => self.fresh_val(name, Ty::Text).unwrap(),
            Val::Thing(_, t) => self.fresh_val(name, Ty::Thing(*t)).unwrap(),
            Val::List(l) => {
                let k = self.lt_sort(l);
                Val::List(Rc::new(Lt::Base(self.new_list(name, k))))
            }
            Val::Unit => Val::Unit,
        }
    }
    fn null(&mut self, t: u8) -> u32 {
        self.atom("nothing-thing", vec![Val::Num(Poly::n(t as i128))], Sort::Thing(t), false).0
    }
    fn default_val(&mut self, t: Ty) -> Option<Val> {
        Some(match t {
            Ty::Num => Val::Num(Poly::zero()),
            Ty::Bool => Val::Bool(F::Fa),
            Ty::Text => Val::Text(vec![]),
            Ty::List(e) => Val::List(Rc::new(Lt::Lit(vec![], list_kind(e)?))),
            Ty::Thing(i) => Val::Thing(self.null(i), i),
            Ty::Unit => Val::Unit,
            _ => return None,
        })
    }

    // ---- things: the part `f` of the thing `t`, after every change so far ----
    fn part_ty(&self, t: u8, f: &str) -> R<Sort> {
        let k = self.w.things[t as usize].1.iter().position(|p| p == f);
        match k.and_then(|k| self.w.tf[t as usize][k]) {
            Some(Ty::Num) => Ok(Sort::Num),
            Some(Ty::Text) => Ok(Sort::Text),
            Some(Ty::Bool) => Ok(Sort::Bool),
            _ => self.hard(format!("I can only follow number, text and true/false parts of a thing, and `{}` isn't one", f), "give the function the value it needs as its own input."),
        }
    }
    fn read_part(&mut self, s: &Sx, t: u32, ti: u8, f: &str) -> R<Val> {
        let sort = self.part_ty(ti, f)?;
        let h = s.heap.get(&(ti, f.to_string())).cloned().unwrap_or_default();
        let a = self.atom(&format!("part:{}.{}:{}", ti, f, h.base), vec![Val::Thing(t, ti)], sort, false).0;
        let mut v = self.wrap(a);
        for (r, x) in &h.stores {
            let c = if *r == t { F::T } else { F::ThEq(t, *r, true) };
            v = self.ite(&c, x, &v);
        }
        Ok(v)
    }
    fn not_empty(&mut self, s: &mut Sx, t: u32, ti: u8) {
        let n = self.null(ti);
        let f = F::ThEq(t, n, false);
        if s.hyps.contains(&f) {
            return;
        }
        let line = self.w.at;
        self.must(s, f, |_| dg(line, "This thing might not have been made yet.", "give it a value first, like: hero = player(\"Sam\", 100)"));
    }

    // ---- values ----
    fn as_num(&self, v: Val) -> R<Poly> {
        match v {
            Val::Num(p) => Ok(p),
            Val::Text(_) => self.hard("text is used as a number, and it might not be one", "pass numbers in as numbers."),
            _ => self.hard("I expected a number here", "use a number."),
        }
    }
    fn as_txt(&mut self, v: Val) -> R<Txt> {
        Ok(match v {
            Val::Text(t) => t,
            v @ (Val::Num(_) | Val::Bool(_)) => vec![Tp::Atom(self.atom("text", vec![v], Sort::Text, false).0)],
            Val::List(l) => vec![Tp::Atom(self.atom("text", vec![Val::List(l)], Sort::Text, false).0)],
            // what a thing looks like changes when its parts do
            _ => vec![Tp::Atom(self.fresh_atom("text", Sort::Text, false))],
        })
    }
    fn as_bool(&self, v: Val) -> R<F> {
        match v {
            Val::Bool(f) => Ok(f),
            _ => self.hard("I expected something true or false here", "use a check, like: n > 0"),
        }
    }
    // the real program works these numbers out exactly only when they're whole
    fn exactly(&mut self, s: &Sx, ps: &[&Poly]) {
        if self.w.quiet || self.w.lenient || self.w.inexact.is_some() {
            return;
        }
        for p in ps {
            let easy = p.0.iter().all(|(m, q)| q.is_int() && m.iter().all(|a| self.atoms[*a as usize].int));
            if !easy && !s.hyps.contains(&F::Whole((*p).clone(), true)) && !self.prove(&s.hyps, &F::whole((*p).clone()), 300) {
                self.w.inexact = Some(self.w.at);
                return;
            }
        }
    }
    // a check that's only there for the proof
    fn spec(&mut self, e: &Expr, s: &Sx) -> F {
        let mut s = s.clone();
        let r = self.ev(e, &mut s, false, false).and_then(|v| self.as_bool(v));
        r.unwrap_or_else(|_| F::B(self.fresh_atom("unknown", Sort::Bool, false), true))
    }
    fn spec_num(&mut self, e: &Expr, s: &Sx) -> Option<Poly> {
        let mut s = s.clone();
        self.ev(e, &mut s, false, false).and_then(|v| self.as_num(v)).ok()
    }

    // works out an expression. `code`: it's in the real program, so it must be safe to run.
    // `top`: it's the whole line, so a call here may change things.
    fn ev(&mut self, e: &Expr, s: &mut Sx, code: bool, top: bool) -> R<Val> {
        let line = self.w.at;
        Ok(match e {
            Expr::Num(v) => {
                let q = Q::from_f64(*v);
                if code && !self.w.quiet && q.d & (q.d - 1) != 0 {
                    self.w.inexact.get_or_insert(line); // 0.1 can't be stored exactly
                }
                Val::Num(Poly::c(q))
            }
            Expr::Str(t) => Val::Text(glue(vec![Tp::Lit(t.clone())])),
            Expr::Bool(v) => Val::Bool(F::b(*v)),
            Expr::Var(n) => {
                if n == "result" {
                    if let Some(v) = &s.result {
                        return Ok(v.clone());
                    }
                }
                if let Some(v) = s.env.get(n) {
                    return Ok(v.clone());
                }
                if n == "count" {
                    if let Some(c) = s.counts.last() {
                        return Ok(Val::Num(c.clone()));
                    }
                }
                if n == "item" {
                    if let Some(v) = s.items.last() {
                        return Ok(v.clone());
                    }
                }
                if let Some(c) = self.w.consts.get(n).cloned() {
                    return self.ev(&c, s, code, false);
                }
                if n == "nothing" {
                    return self.hard("proofs don't know about `nothing` yet", "check for it before you call this function.");
                }
                return self.hard(format!("`{}` is shared with the rest of the program, so it could be anything", n), "give it to the function as an input, or make it  fixed  at the top of the file.");
            }
            Expr::Neg(a) => {
                let a = self.ev(a, s, code, false)?;
                Val::Num(self.as_num(a)?.neg())
            }
            Expr::Not(a) => {
                let a = self.ev(a, s, code, false)?;
                Val::Bool(self.as_bool(a)?.not())
            }
            Expr::Bin(op @ ("and" | "or"), a, b) => {
                let a = self.ev(a, s, code, false)?;
                let a = self.as_bool(a)?;
                // the second half only runs when the first half didn't settle it
                let go = if *op == "and" { a.clone() } else { a.not() };
                let n = s.hyps.len();
                s.hyps.push(go.clone());
                let b = self.ev(b, s, code, false)?;
                let extra = s.hyps.split_off(n);
                for f in extra.into_iter().skip(1) {
                    s.hyps.push(F::or(vec![go.not(), f]));
                }
                let b = self.as_bool(b)?;
                Val::Bool(if *op == "and" { F::and(vec![a, b]) } else { F::or(vec![a, b]) })
            }
            Expr::Bin(op, a, b) => {
                let a = self.ev(a, s, code, false)?;
                let b = self.ev(b, s, code, false)?;
                self.w.at = line;
                return self.bin_ev(op, a, b, s, code, false);
            }
            Expr::Index(o, i) => {
                let o = self.ev(o, s, code, false)?;
                let i = self.ev(i, s, code, false)?;
                let i = self.as_num(i)?;
                self.w.at = line;
                let n = match &o {
                    Val::List(l) => self.len(l),
                    Val::Text(t) => self.text_len(t),
                    _ => return self.hard("I can't follow dictionaries", "use a list instead."),
                };
                if code {
                    let ok = F::and(vec![F::whole(i.clone()), F::ge(&i, &Poly::zero()), F::ge(&n, &i.plus(1))]);
                    self.must(s, ok, |p| dg(line, format!("I can't prove this place is always inside the list or text: {}", p.src(line)), "check the place first, or add a  needs  line, like: needs length(nums) > 0"));
                }
                match o {
                    Val::List(l) => self.get(&l, &i),
                    Val::Text(t) => {
                        let (a, new) = self.atom("letter", vec![Val::Text(t.clone()), Val::Num(i.clone())], Sort::Text, false);
                        if new {
                            let one = self.text_len(&vec![Tp::Atom(a)]);
                            let bad = F::or(vec![F::gt(&Poly::zero(), &i), F::ge(&i, &n), F::whole(i.clone()).not(), F::eq(&one, &Poly::n(1))]);
                            self.atoms[a as usize].ax.push(bad);
                        }
                        self.wrap(a)
                    }
                    _ => unreachable!(),
                }
            }
            Expr::Each(pick, ..) => return self.hard(format!("I can't follow `{}` yet", if *pick { "only" } else { "each" }), "use a loop that adds to a new list instead."),
            Expr::Quant(all, r, body) => {
                let r = self.ev(r, s, code, false)?;
                let (hi, list) = match r {
                    Val::Num(p) => (p, None),
                    Val::List(l) => (self.len(&l), Some(l)),
                    _ => return self.hard("`every` and `some` go over a list or a number of rounds", "like: every nums, item > 0"),
                };
                if code {
                    // running the check itself has to be safe too
                    let k = Poly::atom(self.fresh_atom("count", Sort::Num, true));
                    let mut t = s.clone();
                    t.hyps.extend([F::ge(&k, &Poly::zero()), F::ge(&hi, &k.plus(1))]);
                    t.env.remove("count");
                    t.env.remove("item");
                    t.counts.push(k.clone());
                    if let Some(l) = &list {
                        let it = self.get(l, &k);
                        t.items.push(it);
                    }
                    self.ev(body, &mut t, true, false)?;
                }
                let (body, base) = (body.clone(), Rc::new(s.clone()));
                Val::Bool(self.quant(hi, *all, Rc::new(move |p, i| {
                    let mut t = (*base).clone();
                    t.env.remove("count");
                    t.env.remove("item");
                    t.counts.push(i.clone());
                    if let Some(l) = &list {
                        let it = p.get(l, i);
                        t.items.push(it);
                    }
                    p.spec(&body, &t)
                })))
            }
            Expr::Dot(o, name, args) => {
                let o = self.ev(o, s, code, false)?;
                let Val::Thing(t, ti) = o else { return self.hard("I can't follow Python values", "keep Python out of functions that make promises.") };
                let low = name.to_lowercase();
                let key = format!("{}.{}", self.w.things[ti as usize].0, low);
                if self.w.funs.contains_key(&key) {
                    let mut vals = vec![Val::Thing(t, ti)];
                    for a in args.iter().flatten() {
                        let v = self.ev(a, s, code, false)?;
                        vals.push(v);
                    }
                    self.w.at = line;
                    if code {
                        self.not_empty(s, t, ti);
                    }
                    let mut ax: Vec<Expr> = vec![Expr::Bool(true)];
                    ax.extend(args.iter().flatten().cloned());
                    return self.call_user(&key, vals, &ax, s, code, top);
                }
                if code {
                    self.not_empty(s, t, ti);
                }
                self.read_part(s, t, ti, &low)?
            }
            Expr::Call(n, args) if n == "before" => {
                let Some(old) = s.old.clone() else { return self.hard("`before` only works in promises", "use it in a  promise  line.") };
                let mut o = (*old).clone();
                o.counts = s.counts.clone();
                o.items = s.items.clone();
                self.ev(&args[0], &mut o, false, false)?
            }
            Expr::Call(n, args) => {
                // floor(a / b) of whole numbers comes out exactly right even when a / b gets rounded
                if let (true, "floor", [Expr::Bin("/", a, b)]) = (code, n.as_str(), args.as_slice()) {
                    let a = self.ev(a, s, code, false)?;
                    let b = self.ev(b, s, code, false)?;
                    let q = self.bin_ev("/", a, b, s, code, true)?;
                    let q = self.as_num(q)?;
                    return Ok(Val::Num(self.floor(&q)));
                }
                let mut vals = Vec::new();
                for a in args {
                    let v = self.ev(a, s, code, false)?;
                    vals.push(v);
                }
                self.w.at = line;
                if self.w.things.iter().any(|t| t.0 == *n) {
                    return self.make(n, vals, s, code);
                }
                if self.w.funs.contains_key(n) {
                    return self.call_user(n, vals, args, s, code, top);
                }
                return self.builtin(n, vals, args, s, code, top);
            }
        })
    }

    fn bin_ev(&mut self, op: &str, a: Val, b: Val, s: &mut Sx, code: bool, floored: bool) -> R<Val> {
        let line = self.w.at;
        if matches!(op, "==" | "!=") {
            let f = match (&a, &b) {
                (Val::Num(_), Val::Text(_)) | (Val::Text(_), Val::Num(_)) => return self.hard("text is compared with a number", "compare numbers with numbers."),
                _ => self.val_eq(&a, &b),
            };
            return Ok(Val::Bool(if op == "==" { f } else { f.not() }));
        }
        if op == "has" {
            return Ok(Val::Bool(match a {
                Val::List(l) => {
                    let n = self.len(&l);
                    self.quant(n, false, Rc::new(move |p, i| {
                        let x = p.get(&l, i);
                        p.val_eq(&x, &b)
                    }))
                }
                Val::Text(t) => {
                    let b = self.as_txt(b)?;
                    F::B(self.atom("inside", vec![Val::Text(t), Val::Text(b)], Sort::Bool, false).0, true)
                }
                _ => return self.hard("I can't follow dictionaries", "use a list instead."),
            }));
        }
        if op == "+" && (matches!(a, Val::Text(_)) || matches!(b, Val::Text(_))) {
            let mut t = self.as_txt(a)?;
            t.extend(self.as_txt(b)?);
            return Ok(Val::Text(glue(t)));
        }
        if let (Val::Text(x), Val::Text(y)) = (&a, &b) {
            // which text comes first in the alphabet: the same question always has the same answer
            let (x, y, no) = match op { "<" => (x, y, false), ">" => (y, x, false), ">=" => (x, y, true), _ => (y, x, true) };
            let at = self.atom("comes-before", vec![Val::Text(x.clone()), Val::Text(y.clone())], Sort::Bool, false).0;
            return Ok(Val::Bool(F::B(at, !no)));
        }
        let (x, y) = (self.as_num(a)?, self.as_num(b)?);
        Ok(match op {
            "<" => Val::Bool(F::gt(&y, &x)),
            ">" => Val::Bool(F::gt(&x, &y)),
            "<=" => Val::Bool(F::ge(&y, &x)),
            ">=" => Val::Bool(F::ge(&x, &y)),
            "+" | "-" | "*" => {
                if code {
                    self.exactly(s, &[&x, &y]);
                }
                Val::Num(match op { "+" => x.add(&y), "-" => x.sub(&y), _ => x.mul(&y) })
            }
            "/" | "%" => {
                if code {
                    self.must(s, F::cmp(y.clone(), Rel::Ne), |p| {
                        dg(line, format!("I can't prove this never {}: {}", if op == "/" { "divides by zero" } else { "uses % with zero" }, p.src(line)), "check the number isn't 0 first, or add a  needs  line, like: needs b != 0")
                    });
                    self.exactly(s, &[&x, &y]);
                }
                if op == "%" {
                    Val::Num(self.rem(&x, &y))
                } else {
                    let d = self.div(&x, &y);
                    if code && !floored {
                        self.exactly(s, &[&d]);
                    }
                    Val::Num(d)
                }
            }
            _ => return self.hard(format!("I don't know `{}`", op), "write it another way."),
        })
    }

    fn builtin(&mut self, n: &str, mut a: Vec<Val>, ax: &[Expr], s: &mut Sx, code: bool, top: bool) -> R<Val> {
        let line = self.w.at;
        let one = Poly::n(1);
        Ok(match n {
            "whole" => {
                let x = self.as_num(a.remove(0))?;
                Val::Bool(F::whole(x))
            }
            "abs" => {
                let x = self.as_num(a.remove(0))?;
                self.ite(&F::cmp(x.clone(), Rel::Ge), &Val::Num(x.clone()), &Val::Num(x.neg()))
            }
            "min" | "max" => {
                let x = self.as_num(a.remove(0))?;
                let y = self.as_num(a.remove(0))?;
                let c = if n == "min" { F::ge(&y, &x) } else { F::ge(&x, &y) };
                self.ite(&c, &Val::Num(x), &Val::Num(y))
            }
            "floor" => {
                let x = self.as_num(a.remove(0))?;
                Val::Num(self.floor(&x))
            }
            "ceiling" => {
                let x = self.as_num(a.remove(0))?;
                Val::Num(self.floor(&x.neg()).neg())
            }
            "round" if a.len() == 2 => return self.hard("I can't follow rounding to a number of places", "round to a whole number instead."),
            "round" => {
                // halves go away from zero
                let x = self.as_num(a.remove(0))?;
                let h = Poly::c(Q::new(1, 2));
                let up = self.floor(&x.add(&h));
                let down = self.floor(&h.sub(&x)).neg();
                self.ite(&F::cmp(x, Rel::Ge), &Val::Num(up), &Val::Num(down))
            }
            "sqrt" => {
                let x = self.as_num(a.remove(0))?;
                if code && self.w.lenient && !self.prove(&s.hyps, &F::cmp(x.clone(), Rel::Ge), 300) {
                    return self.hard("this could be the square root of a negative number", "check it with an `if` first.");
                }
                if code {
                    self.must(s, F::cmp(x.clone(), Rel::Ge), |_| dg(line, "I can't prove this is never the square root of a negative number.", "check it first, or add a  needs  line, like: needs n >= 0"));
                    self.w.inexact.get_or_insert(line);
                }
                let (r, new) = self.atom("sqrt", vec![Val::Num(x.clone())], Sort::Num, false);
                let p = Poly::atom(r);
                if new {
                    self.atoms[r as usize].ax = vec![F::or(vec![F::gt(&Poly::zero(), &x), F::and(vec![F::cmp(p.clone(), Rel::Ge), F::eq(&p.mul(&p), &x)])])];
                }
                Val::Num(p)
            }
            "sin" | "cos" => {
                let x = self.as_num(a.remove(0))?;
                if code {
                    self.w.inexact.get_or_insert(line);
                }
                let (r, new) = self.atom(n, vec![Val::Num(x)], Sort::Num, false);
                let p = Poly::atom(r);
                if new {
                    self.atoms[r as usize].ax = vec![F::ge(&p, &Poly::n(-1)), F::ge(&one, &p)];
                }
                Val::Num(p)
            }
            "power" => {
                let x = self.as_num(a.remove(0))?;
                let y = self.as_num(a.remove(0))?;
                match y.constant() {
                    Some(k) if k.is_int() && (0..=6).contains(&k.n) => {
                        if code {
                            self.exactly(s, &[&x]);
                        }
                        Val::Num((0..k.n).fold(Poly::n(1), |p, _| p.mul(&x)))
                    }
                    _ => {
                        if code {
                            let ok = F::or(vec![F::cmp(x.clone(), Rel::Gt), F::and(vec![F::cmp(y.clone(), Rel::Ge), F::whole(y.clone())])]);
                            if self.w.lenient && !self.prove(&s.hyps, &ok, 300) {
                                return self.hard("`power` might not have an answer here", "check the numbers first.");
                            }
                            self.must(s, ok, |_| dg(line, "I can't prove this `power` always has an answer.", "add a  needs  line, like: needs whole(n) and n >= 0"));
                            self.w.inexact.get_or_insert(line);
                        }
                        let r = self.atom("power", vec![Val::Num(x), Val::Num(y)], Sort::Num, false).0;
                        self.wrap(r)
                    }
                }
            }
            "length" => match a.remove(0) {
                Val::List(l) => Val::Num(self.len(&l)),
                v => {
                    let t = self.as_txt(v)?;
                    Val::Num(self.text_len(&t))
                }
            },
            "text" => Val::Text(self.as_txt(a.remove(0))?),
            "number" => match a.remove(0) {
                Val::Num(p) => Val::Num(p),
                Val::Text(_) if self.w.lenient && code => self.fresh_val("number", Ty::Num).unwrap(),
                _ => return self.hard("the text might not be a number, and then the program would stop", "pass the number in as an input."),
            },
            "list" => {
                let k = match a.first() {
                    Some(Val::Text(_)) => Sort::Text,
                    Some(Val::Bool(_)) => Sort::Bool,
                    Some(Val::Thing(_, t)) => Sort::Thing(*t),
                    _ => Sort::Num,
                };
                Val::List(Rc::new(Lt::Lit(a, k)))
            }
            "part" => {
                let v = a.remove(0);
                let x = self.as_num(a.remove(0))?;
                let y = self.as_num(a.remove(0))?;
                let Val::List(l) = v else {
                    let t = self.as_txt(v)?;
                    let r = self.atom("part", vec![Val::Text(t), Val::Num(x), Val::Num(y)], Sort::Text, false).0;
                    return Ok(self.wrap(r));
                };
                let key = ("part".to_string(), vec![Val::List(l.clone()), Val::Num(x.clone()), Val::Num(y.clone())]);
                if let Some(b) = self.list_index.get(&key) {
                    return Ok(Val::List(Rc::new(Lt::Base(*b))));
                }
                let k = self.lt_sort(&l);
                let b = self.new_list("part", k);
                self.list_index.insert(key, b);
                let new = Lt::Base(b);
                let (n, m) = (self.len(&new), self.len(&l));
                let fits = F::and(vec![F::whole(x.clone()), F::whole(y.clone()), F::ge(&x, &Poly::zero()), F::ge(&m, &y), F::ge(&y, &x)]);
                let same = {
                    let (l, x, new) = (l.clone(), x.clone(), new.clone());
                    self.quant(n.clone(), true, Rc::new(move |p, i| {
                        let (a, b) = (p.get(&new, i), p.get(&l, &i.add(&x)));
                        p.val_eq(&a, &b)
                    }))
                };
                self.lists[b as usize].ax = vec![F::ge(&m, &n), F::or(vec![fits.not(), F::and(vec![F::eq(&n, &y.sub(&x)), same])])];
                Val::List(Rc::new(new))
            }
            "sort" | "reverse" => {
                let (Some(Expr::Var(v)), true, true) = (ax.first(), code, top) else { return self.hard(format!("`{}` changes a list, so it needs its own line and the list's own name", n), "write it on its own line.") };
                let Some(Val::List(l)) = s.env.get(v).cloned() else { return self.hard("I need the list's own name here", "write it on its own line.") };
                let k = self.lt_sort(&l);
                let new = Lt::Base(self.new_list(v, k));
                let (m, old) = (self.len(&new), self.len(&l));
                s.hyps.push(F::eq(&m, &old));
                let r = new.clone();
                if n == "reverse" {
                    let m2 = m.clone();
                    let q = self.quant(m, true, Rc::new(move |p, i| {
                        let (a, b) = (p.get(&r, i), p.get(&l, &m2.sub(i).plus(-1)));
                        p.val_eq(&a, &b)
                    }));
                    s.hyps.push(q);
                } else if k == Sort::Num {
                    let q = self.quant(m.plus(-1), true, Rc::new(move |p, i| match (p.get(&r, i), p.get(&r, &i.plus(1))) {
                        (Val::Num(a), Val::Num(b)) => F::ge(&b, &a),
                        _ => F::T,
                    }));
                    s.hyps.push(q);
                }
                s.env.insert(v.clone(), Val::List(Rc::new(new)));
                Val::Unit
            }
            "random" if code => {
                let x = self.as_num(a.remove(0))?;
                let y = self.as_num(a.remove(0))?;
                let r = Poly::atom(self.fresh_atom("random", Sort::Num, true));
                let whole = F::and(vec![F::whole(x.clone()), F::whole(y.clone())]);
                s.hyps.push(F::or(vec![whole.not(), F::gt(&x, &y), F::and(vec![F::ge(&r, &x), F::ge(&y, &r)])]));
                Val::Num(r)
            }
            "pick" if code => {
                let Val::List(l) = a.remove(0) else { return self.hard("`pick` needs a list", "like: pick(names)") };
                let m = self.len(&l);
                self.must(s, F::ge(&m, &one), |_| dg(line, "I can't prove this list always has something in it to pick.", "add a  needs  line, like: needs length(names) > 0"));
                let k = Poly::atom(self.fresh_atom("pick", Sort::Num, true));
                s.hyps.extend([F::ge(&k, &Poly::zero()), F::ge(&m, &k.plus(1))]);
                self.get(&l, &k)
            }
            "int.input" if code => Val::Num(Poly::atom(self.fresh_atom("typed", Sort::Num, true))),
            "ask" | "input" | "load" | "now" if code => self.fresh_val(n, Ty::Text).unwrap(),
            "seconds" if code => self.fresh_val(n, Ty::Num).unwrap(),
            "readlines" if code => self.fresh_val(n, Ty::List(E::Text)).unwrap(),
            _ if DOING.contains(&n) && code => {
                if matches!(n, "save" | "append") && !self.w.lenient {
                    return self.hard(format!("`{}` can fail if the disk is full or the folder is missing", n), "do the saving outside this function.");
                }
                Val::Unit
            }
            // always the same answer for the same inputs, but I don't know what it is
            "replace" | "safe" | "join" | "upper" | "lower" | "trim" | "red" | "green" | "yellow" | "blue" | "purple" | "cyan" => {
                let r = self.atom(n, a, Sort::Text, false).0;
                self.wrap(r)
            }
            "isnumber" => {
                let r = self.atom(n, a, Sort::Bool, false).0;
                self.wrap(r)
            }
            "split" => {
                let b = self.new_list("split", Sort::Text);
                Val::List(Rc::new(Lt::Base(b)))
            }
            "find" => {
                let v = a.remove(0);
                let x = a.remove(0);
                let Val::List(l) = v else {
                    let t = self.as_txt(v)?;
                    let y = self.as_txt(x)?;
                    let m = self.text_len(&t);
                    let (r, new) = self.atom("find", vec![Val::Text(t), Val::Text(y)], Sort::Num, true);
                    let p = Poly::atom(r);
                    if new {
                        self.atoms[r as usize].ax = vec![F::ge(&p, &Poly::n(-1)), F::ge(&m, &p)];
                    }
                    return Ok(Val::Num(p));
                };
                // -1 when it isn't there, otherwise the first place it is
                let m = self.len(&l);
                let (r, new) = self.atom("find", vec![Val::List(l.clone()), x.clone()], Sort::Num, true);
                let p = Poly::atom(r);
                if new {
                    let at = self.get(&l, &p);
                    let hit = self.val_eq(&at, &x);
                    let mk = |pv: &mut Pv, hi: Poly| {
                        let (l, x) = (l.clone(), x.clone());
                        pv.quant(hi, true, Rc::new(move |p, i| {
                            let y = p.get(&l, i);
                            p.val_eq(&y, &x).not()
                        }))
                    };
                    let none = mk(self, m.clone());
                    let earlier = mk(self, p.clone());
                    self.atoms[r as usize].ax = vec![F::or(vec![F::and(vec![F::eq(&p, &Poly::n(-1)), none]), F::and(vec![F::ge(&p, &Poly::zero()), F::ge(&m, &p.plus(1)), hit, earlier])])];
                }
                Val::Num(p)
            }
            _ => return self.hard(format!("I don't know enough about `{}` to prove anything with it", n), "keep it outside functions that make promises."),
        })
    }

    fn make(&mut self, n: &str, vals: Vec<Val>, s: &mut Sx, code: bool) -> R<Val> {
        if !code {
            return self.hard("a promise can't make a new thing", "talk about its parts instead, like: result.health = 100");
        }
        let ti = self.w.things.iter().position(|t| t.0 == n).unwrap() as u8;
        let t = self.fresh_atom(n, Sort::Thing(ti), false);
        let nul = self.null(ti);
        s.hyps.push(F::ThEq(t, nul, false));
        for (k, kt) in &s.known {
            if *kt == ti {
                s.hyps.push(F::ThEq(t, *k, false));
            }
        }
        s.known.push((t, ti));
        let parts = self.w.things[ti as usize].1.clone();
        for (p, v) in parts.into_iter().zip(vals) {
            if !matches!(v, Val::List(_) | Val::Thing(..)) {
                s.heap.entry((ti, p)).or_default().stores.push((t, v));
            }
        }
        Ok(Val::Thing(t, ti))
    }

    fn call_user(&mut self, n: &str, vals: Vec<Val>, ax: &[Expr], s: &mut Sx, code: bool, top: bool) -> R<Val> {
        let f = self.w.funs[n].clone();
        let line = self.w.at;
        let short = n.split('.').last().unwrap().to_string();
        if !f.contract {
            if let (Some(e), false) = (&f.one, f.rec) {
                if self.w.inline > 12 {
                    return self.hard("too many functions inside each other", "give one of them a promise.");
                }
                if code {
                    if let Some(c) = &self.w.cur {
                        let k = (c.name.clone(), n.to_string());
                        self.w.helpers.insert(k);
                    }
                }
                let mut t = Sx { env: f.params.iter().cloned().zip(vals).collect(), hyps: std::mem::take(&mut s.hyps), heap: s.heap.clone(), known: s.known.clone(), ..Default::default() };
                self.w.inline += 1;
                let r = self.ev(e, &mut t, code, false);
                self.w.inline -= 1;
                self.w.at = line;
                s.hyps = t.hyps;
                s.known = t.known;
                s.heap = t.heap;
                return r;
            }
            if self.w.lenient && code {
                // it could do anything to the shared variables
                self.forget_all(s);
                return match self.fresh_val(&short, f.ret) {
                    Some(v) => Ok(v),
                    None => self.hard("I can't follow this kind of value", "use numbers, text or lists."),
                };
            }
            return self.hard(format!("`{}` makes no promises, so I don't know what it does", short), format!("give `{}` a  promise  line too, saying what it gives back.", short));
        }
        let changes = !f.muts.is_empty() || !f.writes.is_empty();
        if !code {
            if let Some(w) = &f.nondet {
                return self.hard(format!("`{}` uses `{}`, so its answer changes from call to call", short, w), "promises can only use functions that always give the same answer.");
            }
            if changes || f.heapy {
                return self.hard(format!("`{}` looks at or changes the parts of a thing", short), "in promises, use a one-line function, or the parts themselves.");
            }
        }
        if code && changes && !top {
            return self.hard(format!("`{}` changes something, so it needs a line of its own", short), format!("put it in a name first, like: x = {}(...)", short));
        }
        let mut cs = Sx { env: f.params.iter().cloned().zip(vals.iter().cloned()).collect(), heap: s.heap.clone(), known: s.known.clone(), ..Default::default() };
        if code {
            for (v, p) in vals.iter().zip(&f.params) {
                if let (Val::Thing(t, ti), true) = (v, p != "me") {
                    self.not_empty(s, *t, *ti);
                }
            }
            for (nl, e) in f.needs.clone() {
                let g = self.spec(&e, &cs);
                self.must(s, g, |p| dg(line, format!("I can't prove `{}` gets what it needs here. It needs: {}", short, p.src(nl)), "check it with an `if` first, or add a  needs  line to this function too."));
            }
            if !self.w.quiet && self.w.cur.as_ref().map_or(false, |c| c.scc == f.scc) {
                self.w.sites.push((n.to_string(), s.hyps.clone(), vals.clone(), line));
            }
        }
        let old = Rc::new(cs.clone());
        for i in &f.muts {
            let Some(Expr::Var(v)) = ax.get(*i) else { return self.hard(format!("`{}` changes this list, so give it the list's own name", short), "put the list in a name first.") };
            let new = self.like(v, &vals[*i]);
            s.env.insert(v.clone(), new.clone());
            cs.env.insert(f.params[*i].clone(), new);
        }
        for (i, ti, p) in &f.writes {
            let Val::Thing(t, _) = vals[*i] else { continue };
            let sort = self.part_ty(*ti, p)?;
            let x = self.fresh_atom(p, sort, false);
            let v = self.wrap(x);
            s.heap.entry((*ti, p.clone())).or_default().stores.push((t, v));
        }
        cs.heap = s.heap.clone();
        cs.old = Some(old);
        let r = if f.ret == Ty::Unit {
            Val::Unit
        } else {
            let mut key = vals.clone();
            if f.nondet.is_some() || changes || f.heapy {
                let u = self.uid();
                key.push(Val::Num(Poly::n(u as i128)));
            }
            let head = format!("f:{}", n);
            match f.ret {
                Ty::Num | Ty::Bool | Ty::Text | Ty::Thing(_) => {
                    let sort = match f.ret { Ty::Num => Sort::Num, Ty::Bool => Sort::Bool, Ty::Text => Sort::Text, Ty::Thing(t) => Sort::Thing(t), _ => unreachable!() };
                    let a = self.atom(&head, key, sort, false).0;
                    self.wrap(a)
                }
                Ty::List(e) => match self.list_index.get(&(head.clone(), key.clone())) {
                    Some(b) => Val::List(Rc::new(Lt::Base(*b))),
                    None => {
                        let Some(k) = list_kind(e) else { return self.hard("I can't follow this kind of list", "use a list of numbers or text.") };
                        let b = self.new_list(&short, k);
                        if key.len() == vals.len() {
                            self.lists[b as usize].from = Some((n.to_string(), vals.clone()));
                        }
                        self.list_index.insert((head, key), b);
                        Val::List(Rc::new(Lt::Base(b)))
                    }
                },
                _ => return self.hard("I can't follow this kind of value", "use numbers, text or lists."),
            }
        };
        if code {
            cs.result = Some(r.clone());
            for (_, e) in f.promises.clone() {
                let g = self.spec(&e, &cs);
                s.hyps.push(g);
            }
        }
        Ok(r)
    }

    // called by the prover: what's known about  f(inputs)  for a function that's already proven
    pub fn open_function(&mut self, a: u32, unfold: bool) -> Vec<F> {
        let at = &self.atoms[a as usize];
        let (name, args, depth) = (at.head[2..].to_string(), at.args.clone(), at.depth);
        let v = self.wrap(a);
        let saved = (self.depth, self.w.quiet, self.w.at);
        self.depth = depth + 1;
        self.w.quiet = true;
        let out = self.facts_of(&name, args, v, unfold);
        (self.depth, self.w.quiet, self.w.at) = saved;
        out
    }
    pub fn open_list(&mut self, b: u32) -> Vec<F> {
        let Some((name, args)) = self.lists[b as usize].from.clone() else { return vec![] };
        let saved = (self.depth, self.w.quiet, self.w.at);
        self.depth = self.lists[b as usize].depth + 1;
        self.w.quiet = true;
        let out = if self.depth > 3 { vec![] } else { self.facts_of(&name, args, Val::List(Rc::new(Lt::Base(b))), false) };
        (self.depth, self.w.quiet, self.w.at) = saved;
        out
    }
    fn facts_of(&mut self, name: &str, args: Vec<Val>, v: Val, unfold: bool) -> Vec<F> {
        let Some(f) = self.w.funs.get(name).cloned() else { return vec![] };
        if !self.w.proven.contains(name) || args.len() != f.params.len() || f.nondet.is_some() || f.heapy || !f.muts.is_empty() || !f.writes.is_empty() {
            return vec![];
        }
        let mut cs = Sx { env: f.params.iter().cloned().zip(args).collect(), ..Default::default() };
        cs.old = Some(Rc::new(cs.clone()));
        let needs: Vec<F> = f.needs.iter().map(|(_, e)| self.spec(e, &cs)).collect();
        let no = F::and(needs.clone()).not();
        let mut rs = cs.clone();
        rs.result = Some(v.clone());
        let mut out: Vec<F> = Vec::new();
        for (_, e) in &f.promises {
            let g = self.spec(e, &rs);
            out.push(F::or(vec![no.clone(), g]));
        }
        // and what its code works out, one step deep
        let mut simple = unfold && !matches!(v, Val::List(_));
        walk_b(&f.body, &mut |st| simple &= !matches!(st.s, S::Loop(..) | S::Try(..) | S::Start(_) | S::Ui(..)), &mut |_, _| {});
        if simple {
            for (n, t) in &f.locals {
                if let Some(d) = self.default_val(*t) {
                    cs.env.insert(n.clone(), d);
                }
            }
            cs.hyps = needs;
            let k = cs.hyps.len();
            if let Ok(paths) = self.exec_block(&f.body, cs) {
                let mut arms = vec![no];
                for (s, fl) in paths {
                    let r = match fl { Flow::Ret(r, _) => r, _ => match self.default_val(f.ret) { Some(d) => d, None => return out } };
                    let e = self.val_eq(&v, &r);
                    let mut c: Vec<F> = s.hyps[k..].to_vec();
                    c.push(e);
                    arms.push(F::and(c));
                }
                out.push(F::or(arms));
            }
        }
        out
    }

    // ---- running code with symbols ----
    fn exec_block(&mut self, b: &[St], s: Sx) -> R<Paths> {
        let mut live = vec![s];
        let mut out: Paths = Vec::new();
        for st in b {
            let mut next = Vec::new();
            for s in live {
                for (s, f) in self.exec(st, s)? {
                    if let Flow::Next = f { next.push(s) } else { out.push((s, f)) }
                }
            }
            live = next;
            if live.len() + out.len() > 400 {
                return Err(too_hard(st.line, "there are too many different paths to follow", "split this function into smaller ones, each with its own promise."));
            }
        }
        out.extend(live.into_iter().map(|s| (s, Flow::Next)));
        Ok(out)
    }
    fn forget_all(&mut self, s: &mut Sx) {
        let names: Vec<String> = s.env.keys().cloned().collect();
        for n in names {
            let v = self.like(&n, &s.env[&n].clone());
            s.env.insert(n, v);
        }
        let ks: Vec<(u8, String)> = self.w.things.iter().enumerate().flat_map(|(i, t)| t.1.iter().map(move |p| (i as u8, p.clone()))).collect();
        for k in ks {
            let u = self.uid();
            s.heap.insert(k, Heap { base: u, stores: vec![] });
        }
    }
    fn exec(&mut self, st: &St, s: Sx) -> R<Paths> {
        let keep = if self.w.lenient { Some(s.clone()) } else { None };
        self.w.at = st.line;
        match self.exec1(st, s) {
            Err(d) if self.w.lenient => {
                if let S::Prove(_) = st.s {
                    self.fail(d);
                }
                // can't follow this line of the main program: anything could have changed
                let mut s = keep.unwrap();
                self.forget_all(&mut s);
                Ok(vec![(s, Flow::Next)])
            }
            r => r,
        }
    }
    fn exec1(&mut self, st: &St, mut s: Sx) -> R<Paths> {
        let line = st.line;
        match &st.s {
            S::Assign(n, e) => {
                let v = self.ev(e, &mut s, true, true)?;
                s.env.insert(n.clone(), v);
            }
            S::Do(e) => {
                self.ev(e, &mut s, true, true)?;
            }
            S::Needs(_) | S::Promise(_) | S::Shrinks(_) | S::Always(_) | S::Pause => {}
            S::Prove(e) | S::Expect(e) => {
                let mut t = s.clone();
                if t.old.is_none() {
                    t.old = self.w.entry.clone();
                }
                let v = self.ev(e, &mut t, false, false)?;
                let f = self.as_bool(v)?;
                if !self.w.quiet && f != F::T && !self.prove(&s.hyps, &f, FUEL) {
                    let d = dg(line, format!("I can't prove this is always true here: {}", self.src(line)), "check it's really always true. If it is, a  prove  line above with a smaller step can help.");
                    self.fail(d);
                }
                s.hyps.push(f);
            }
            S::If(arms, els) => {
                let mut out: Paths = Vec::new();
                let mut rest = Some(s);
                for (ln, c, body) in arms {
                    let Some(mut s) = rest.take() else { break };
                    self.w.at = *ln;
                    let c = self.ev(c, &mut s, true, false)?;
                    let c = self.as_bool(c)?;
                    if c != F::Fa {
                        let mut a = s.clone();
                        a.hyps.push(c.clone());
                        if c == F::T || !self.impossible(&a.hyps, 25) {
                            out.extend(self.exec_block(body, a)?);
                        }
                    }
                    let n = c.not();
                    if n != F::Fa {
                        s.hyps.push(n.clone());
                        if n == F::T || !self.impossible(&s.hyps, 25) {
                            rest = Some(s);
                        }
                    }
                }
                if let Some(s) = rest {
                    match els {
                        Some(b) => out.extend(self.exec_block(b, s)?),
                        None => out.push((s, Flow::Next)),
                    }
                }
                return Ok(out);
            }
            S::Break(None) => return Ok(vec![(s, Flow::Break)]),
            S::Break(Some(c)) => {
                let c = self.ev(c, &mut s, true, false)?;
                let c = self.as_bool(c)?;
                let mut out: Paths = Vec::new();
                if c != F::Fa {
                    let mut a = s.clone();
                    a.hyps.push(c.clone());
                    out.push((a, Flow::Break));
                }
                if c != F::T {
                    s.hyps.push(c.not());
                    out.push((s, Flow::Next));
                }
                return Ok(out);
            }
            S::Return(e) => {
                let v = match e {
                    Some(e) => self.ev(e, &mut s, true, true)?,
                    None => Val::Unit,
                };
                return Ok(vec![(s, Flow::Ret(v, line))]);
            }
            // add 50 to bill  is  bill = bill + 50
            S::Add(e, n) | S::Remove(e, n) if s.env.get(n).map_or(false, |v| !matches!(v, Val::List(_))) => {
                let op = if matches!(st.s, S::Add(..)) { "+" } else { "-" };
                let sum = Expr::Bin(op, Box::new(Expr::Var(n.clone())), Box::new(e.clone()));
                return self.exec1(&St { line, s: S::Assign(n.clone(), sum) }, s);
            }
            S::Add(e, n) => {
                let v = self.ev(e, &mut s, true, false)?;
                let Some(Val::List(l)) = s.env.get(n).cloned() else { return self.hard(format!("I can't follow the list `{}` here", n), "give it to the function as an input.") };
                s.env.insert(n.clone(), Val::List(Rc::new(Lt::Push(l, Box::new(v)))));
            }
            S::Remove(e, n) => {
                self.ev(e, &mut s, true, false)?;
                let Some(Val::List(l)) = s.env.get(n).cloned() else { return self.hard(format!("I can't follow the list `{}` here", n), "give it to the function as an input.") };
                let k = self.lt_sort(&l);
                let new = Lt::Base(self.new_list(n, k));
                let (a, b) = (self.len(&new), self.len(&l));
                s.hyps.extend([F::ge(&b, &a), F::ge(&a.plus(1), &b)]);
                s.env.insert(n.clone(), Val::List(Rc::new(new)));
            }
            S::SetItem(n, i, e) => {
                let i = self.ev(i, &mut s, true, false)?;
                let v = self.ev(e, &mut s, true, false)?;
                let Some(Val::List(l)) = s.env.get(n).cloned() else { return self.hard(format!("I can't follow `{}` here", n), "use a list that's an input, or one made in this function.") };
                let i = self.as_num(i)?;
                let m = self.len(&l);
                let ok = F::and(vec![F::whole(i.clone()), F::ge(&i, &Poly::zero()), F::ge(&m, &i.plus(1))]);
                self.must(&mut s, ok, |p| dg(line, format!("I can't prove this place is always inside the list: {}", p.src(line)), "check the place first, or add a  needs  line."));
                s.env.insert(n.clone(), Val::List(Rc::new(Lt::Set(l, i, Box::new(v)))));
            }
            S::SetField(n, f, e) => {
                let v = self.ev(e, &mut s, true, false)?;
                let o = self.ev(&var(n), &mut s, true, false)?;
                let Val::Thing(t, ti) = o else { return self.hard("this isn't a thing", "make a thing first.") };
                self.not_empty(&mut s, t, ti);
                let f = f.to_lowercase();
                self.part_ty(ti, &f)?;
                s.heap.entry((ti, f)).or_default().stores.push((t, v));
            }
            S::Loop(c, body) => return self.exec_loop(line, c.as_ref(), body, s),
            S::Ui(..) => return self.hard("pages can't be followed", "keep the page outside functions that make promises."),
            S::Put(..) | S::AddAt(..) => return self.hard("I can only follow changes to a list or thing by its own name", "put the inner list or thing in a function of its own."),
            S::SortBy(..) => return self.hard("I can't follow  sort ... by", "use  sort(nums)  on a list of numbers, or keep this outside functions that make promises."),
            S::Name(n) | S::Span(n, _) => return self.hard(format!("I can't follow a named loop yet (`{}`)", n), "use  loop nums  with  item  and  count  here."),
            S::Live(..) | S::Leave(..) => return self.hard("Other people can change shared values at any moment", "keep this outside functions that make promises."),
            S::Skip(_) => return self.hard("I can't follow `skip` in a proof yet", "put the rest of the loop inside an  if  instead."),
            S::Try(..) => return self.hard("I can't follow  try  blocks", "a proven function never has problems, so take out the try."),
            S::Start(_) | S::WaitAll => return self.hard("things running at the same time can't be followed", "use `start` outside functions that make promises."),
            S::Import(..) => return self.hard("Python can't be followed", "keep Python outside functions that make promises."),
        }
        Ok(vec![(s, Flow::Next)])
    }

    // everything a loop body can change. true = it could change anything
    fn touched(&self, b: &[St], s: &Sx, vars: &mut BTreeSet<String>, parts: &mut BTreeSet<(u8, String)>) -> bool {
        let mut all = false;
        let (v, p) = (std::cell::RefCell::new(vars), std::cell::RefCell::new(parts));
        walk_b(
            b,
            &mut |st| match &st.s {
                S::Assign(n, _) | S::Add(_, n) | S::Remove(_, n) | S::SetItem(n, _, _) => {
                    v.borrow_mut().insert(n.clone());
                }
                S::SetField(n, f, _) => match s.env.get(n) {
                    Some(Val::Thing(_, t)) => {
                        p.borrow_mut().insert((*t, f.to_lowercase()));
                    }
                    _ => {
                        for i in 0..self.w.things.len() {
                            p.borrow_mut().insert((i as u8, f.to_lowercase()));
                        }
                    }
                },
                S::Try(..) | S::Start(_) | S::WaitAll | S::Ui(..) | S::Import(..) | S::Put(..) | S::AddAt(..) | S::SortBy(..) | S::Name(_) | S::Span(..) | S::Live(..) | S::Leave(..) => all = true,
                _ => {}
            },
            &mut |e, spec| {
                if spec {
                    return;
                }
                if let Expr::Call(n, a) = e {
                    if let (true, Some(Expr::Var(l))) = (["sort", "reverse", "shuffle", "take", "insert"].contains(&n.as_str()), a.first()) {
                        v.borrow_mut().insert(l.clone());
                    }
                    // making a thing gives its parts a value
                    if let Some(t) = self.w.things.iter().position(|t| t.0 == *n) {
                        for f in &self.w.things[t].1 {
                            p.borrow_mut().insert((t as u8, f.clone()));
                        }
                    }
                }
                if let Some(f) = callee(e, &self.w.funs) {
                    if !f.contract && f.one.is_none() {
                        p.borrow_mut().insert((255, String::new())); // marks "anything"
                    }
                    for (_, t, x) in &f.writes {
                        p.borrow_mut().insert((*t, x.clone()));
                    }
                    for i in &f.muts {
                        let a = match e { Expr::Call(_, a) => a.get(*i), Expr::Dot(_, _, Some(a)) => a.get(i.wrapping_sub(1)), _ => None };
                        if let Some(Expr::Var(l)) = a {
                            v.borrow_mut().insert(l.clone());
                        }
                    }
                }
            },
        );
        let parts = p.into_inner();
        all || parts.remove(&(255, String::new()))
    }

    fn exec_loop(&mut self, line: usize, cnt: Option<&Expr>, body: &[St], mut s: Sx) -> R<Paths> {
        // what does it go over?
        let (hi, list) = match cnt {
            None => (None, None),
            Some(c) => match self.ev(c, &mut s, true, false)? {
                Val::Num(p) => (Some(p), None),
                Val::List(l) => (Some(self.len(&l)), Some(l)),
                _ => return self.hard("I can only follow loops over a number or a list", "loop over a list instead."),
            },
        };
        let mut vars = BTreeSet::new();
        let mut parts = BTreeSet::new();
        let anything = self.touched(body, &s, &mut vars, &mut parts);
        if let (Some(Expr::Var(l)), Some(_)) = (cnt, &list) {
            if vars.contains(l) || anything {
                return self.hard(format!("the loop changes `{}` while going through it", l), "go through a copy:  loop part(nums, 0, length(nums))");
            }
        }
        let zero_or_more = hi.as_ref().map_or(false, |h| self.prove(&s.hyps, &F::and(vec![F::whole(h.clone()), F::cmp(h.clone(), Rel::Ge)]), 400));

        // the loop at the start of any round: everything it changes could be anything...
        let head = |p: &mut Pv, s: &Sx| -> (Sx, Option<Poly>) {
            let mut h = s.clone();
            if anything {
                p.forget_all(&mut h);
            }
            for v in &vars {
                if let Some(x) = s.env.get(v) {
                    let n = p.like(v, x);
                    h.env.insert(v.clone(), n);
                }
            }
            for k in &parts {
                let u = p.uid();
                h.heap.insert(k.clone(), Heap { base: u, stores: vec![] });
            }
            let c = hi.as_ref().map(|_| {
                let c = Poly::atom(p.fresh_atom("count", Sort::Num, true));
                h.hyps.push(F::ge(&c, &Poly::zero()));
                c
            });
            (h, c)
        };
        let enter = |p: &mut Pv, h: &Sx, c: &Option<Poly>| -> Sx {
            let mut h = h.clone();
            if let (Some(c), Some(hi)) = (c, &hi) {
                h.hyps.push(F::ge(hi, &c.plus(1)));
                h.counts.push(c.clone());
                if let Some(l) = &list {
                    let it = p.get(l, c);
                    h.items.push(it);
                }
            }
            h
        };
        // ...except for the facts that stay true from round to round
        let at_count = |s: &Sx, c: Option<Poly>| -> Sx {
            let mut t = s.clone();
            if let Some(c) = c {
                t.counts.push(c);
            }
            t
        };
        let mut user: Vec<Cand> = Vec::new();
        let mut shrinks: Option<Expr> = None;
        for st in body {
            match &st.s {
                S::Always(e) => {
                    let e = e.clone();
                    let old = self.w.entry.clone();
                    self.w.at = st.line;
                    // make sure I understand it before relying on it
                    let mut t = at_count(&s, hi.as_ref().map(|_| Poly::zero()));
                    t.old = old.clone();
                    self.ev(&e, &mut t, false, false)?;
                    user.push(Cand { f: Rc::new(move |p, s| { let mut s = s.clone(); if s.old.is_none() { s.old = old.clone(); } p.spec(&e, &s) }), line: Some(st.line), desc: String::new() });
                }
                S::Shrinks(e) => shrinks = Some(e.clone()),
                _ => {}
            }
        }
        self.w.at = line;
        let start = at_count(&s, hi.as_ref().map(|_| Poly::zero()));
        if !self.w.quiet {
            for c in &user {
                let f = (c.f)(self, &start);
                if !self.prove(&s.hyps, &f, FUEL) {
                    let l = c.line.unwrap();
                    let d = dg(l, format!("This isn't always true when the loop starts: {}", self.src(l)), "`always` has to be true at the start of every round, even the first one.");
                    self.fail(d);
                }
            }
        }
        let was_quiet = std::mem::replace(&mut self.w.quiet, true);
        let mut guesses: Vec<Cand> = Vec::new();
        for c in self.guess(line, cnt, body, &s, &vars, &parts, &head, &enter) {
            let f = (c.f)(self, &start);
            if f != F::Fa && self.prove(&s.hyps, &f, TRY) {
                guesses.push(c);
            }
        }
        // keep only the guesses that really do stay true
        let mut rounds = 0;
        let (h, c, runs) = loop {
            rounds += 1;
            let (mut h, c) = head(self, &s);
            let t = at_count(&h, c.clone());
            for g in user.iter().chain(&guesses) {
                let f = (g.f)(self, &t);
                h.hyps.push(f);
            }
            let start = enter(self, &h, &c);
            let runs = self.exec_block(body, start);
            let runs = match runs {
                Ok(r) => r,
                Err(d) => {
                    self.w.quiet = was_quiet;
                    return Err(d);
                }
            };
            let before = guesses.len();
            let mut keep = Vec::new();
            for g in std::mem::take(&mut guesses) {
                let ok = runs.iter().filter(|r| matches!(r.1, Flow::Next)).all(|(e, _)| {
                    let t = self.after_round(e, &c, list.is_some());
                    let f = (g.f)(self, &t);
                    self.prove(&e.hyps, &f, TRY)
                });
                if ok {
                    keep.push(g);
                }
            }
            guesses = keep;
            if guesses.len() == before {
                break (h, c, runs);
            }
            if rounds > 25 {
                guesses.clear();
            }
        };
        self.w.quiet = was_quiet;
        let runs = if was_quiet { runs } else { { let start = enter(self, &h, &c); self.exec_block(body, start)? } };
        self.w.at = line;
        if !was_quiet {
            for u in &user {
                for (e, fl) in &runs {
                    if !matches!(fl, Flow::Next) {
                        continue;
                    }
                    let t = self.after_round(e, &c, list.is_some());
                    let f = (u.f)(self, &t);
                    if !self.prove(&e.hyps, &f, FUEL) {
                        let l = u.line.unwrap();
                        let d = dg(l, format!("I can't prove this stays true after each round of the loop: {}", self.src(l)), "check it's really true at the start of every round. If it is, it may need another  always  line to help it.");
                        self.fail(d);
                        break;
                    }
                }
            }
            for g in &guesses {
                if !g.desc.is_empty() && !self.w.found.iter().any(|f| f.0 == line && f.1 == g.desc) {
                    self.w.found.push((line, g.desc.clone()));
                }
            }
            if cnt.is_none() && !self.w.lenient {
                self.ends(line, body, &h, &runs, shrinks.as_ref(), &vars);
            }
        }
        // after the loop
        let mut out: Paths = Vec::new();
        for (mut e, fl) in runs {
            match fl {
                Flow::Next => {}
                Flow::Break => {
                    e.counts.truncate(s.counts.len());
                    e.items.truncate(s.items.len());
                    out.push((e, Flow::Next));
                }
                r => out.push((e, r)),
            }
        }
        if let (Some(hi), Some(_)) = (&hi, &c) {
            if zero_or_more {
                // it ran exactly `hi` times, so count would be hi
                let (mut x, _) = head(self, &s);
                let done = hi.clone();
                x.hyps.pop();
                let t = at_count(&x, Some(done));
                for g in user.iter().chain(&guesses) {
                    let f = (g.f)(self, &t);
                    x.hyps.push(f);
                }
                out.push((x, Flow::Next));
            } else {
                let mut x = h;
                let c = c.unwrap();
                x.hyps.push(F::gt(&c.plus(1), hi));
                x.hyps.push(F::or(vec![F::eq(&c, &Poly::zero()), F::ge(hi, &c)]));
                out.push((x, Flow::Next));
            }
        }
        Ok(out)
    }
    fn after_round(&mut self, e: &Sx, c: &Option<Poly>, items: bool) -> Sx {
        let mut t = e.clone();
        if let Some(c) = c {
            t.counts.pop();
            t.counts.push(c.plus(1));
        }
        if items {
            t.items.pop();
        }
        t
    }

    // a forever loop has to stop: something must get smaller every round, and never go below 0
    fn ends(&mut self, line: usize, body: &[St], h: &Sx, runs: &Paths, user: Option<&Expr>, vars: &BTreeSet<String>) {
        let nexts: Vec<&Sx> = runs.iter().filter(|r| matches!(r.1, Flow::Next)).map(|r| &r.0).collect();
        let mut ms: Vec<Expr> = Vec::new();
        if let Some(u) = user {
            ms.push(u.clone());
        } else {
            for e in conditions(body) {
                if let Expr::Bin("<" | ">" | "<=" | ">=" | "==" | "!=", a, b) = e {
                    ms.push(bin("-", (*a).clone(), (*b).clone()));
                    ms.push(bin("-", (*b).clone(), (*a).clone()));
                    ms.push(bin("+", bin("-", (*a).clone(), (*b).clone()), num(1.0)));
                    ms.push(bin("+", bin("-", (*b).clone(), (*a).clone()), num(1.0)));
                }
            }
            for v in vars {
                if let Some(Val::Num(_)) = h.env.get(v) {
                    ms.push(var(v));
                }
            }
        }
        for m in &ms {
            let Some(m0) = self.spec_num(m, h) else { continue };
            let ok = nexts.iter().all(|e| {
                let Some(m1) = self.spec_num(m, e) else { return false };
                let f = F::and(vec![F::cmp(m0.clone(), Rel::Ge), F::ge(&m0.plus(-1), &m1)]);
                self.prove(&e.hyps, &f, if user.is_some() { FUEL } else { TRY * 2 })
            });
            if ok {
                return;
            }
        }
        let d = if user.is_some() {
            dg(line, "I can't prove this loop always stops: the `shrinks` value has to get at least 1 smaller every round, and never go below 0 before the loop ends.", "check the  shrinks  line.")
        } else {
            dg(line, "I can't prove this loop always stops.", "say what gets smaller every round, like:  shrinks n - i   (put it first inside the loop)")
        };
        self.fail(d.hl("loop"));
    }

    // ---- guessing what stays true in a loop. Wrong guesses are harmless: each one gets proved or dropped ----
    #[allow(clippy::too_many_arguments)]
    fn guess(&mut self, _line: usize, cnt: Option<&Expr>, body: &[St], s: &Sx, vars: &BTreeSet<String>, parts: &BTreeSet<(u8, String)>, head: &dyn Fn(&mut Pv, &Sx) -> (Sx, Option<Poly>), enter: &dyn Fn(&mut Pv, &Sx, &Option<Poly>) -> Sx) -> Vec<Cand> {
        let mut out: Vec<Cand> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let nums: Vec<(String, Poly)> = vars.iter().filter_map(|v| match s.env.get(v) { Some(Val::Num(p)) => Some((v.clone(), p.clone())), _ => None }).collect();
        // simple facts about each number
        for (v, v0) in &nums {
            let n = v.clone();
            out.push(Cand { f: Rc::new(move |p, s| match s.env.get(&n) { Some(Val::Num(x)) => { let _ = &p; F::whole(x.clone()) } _ => F::Fa }), line: None, desc: String::new() });
            for up in [true, false] {
                let (n, v0) = (v.clone(), v0.clone());
                out.push(Cand { f: Rc::new(move |_, s| match s.env.get(&n) { Some(Val::Num(x)) => if up { F::ge(x, &v0) } else { F::ge(&v0, x) }, _ => F::Fa }), line: None, desc: String::new() });
            }
        }
        // lists: how long they are now
        for v in vars {
            if let Some(Val::List(l0)) = s.env.get(v) {
                let n0 = self.len(l0);
                for k in 0..3 {
                    let (n, n0) = (v.clone(), n0.clone());
                    let has_count = cnt.is_some();
                    if !has_count && k == 1 {
                        continue;
                    }
                    out.push(Cand {
                        f: Rc::new(move |p, s| {
                            let Some(Val::List(l)) = s.env.get(&n) else { return F::Fa };
                            let m = p.len(l);
                            match k {
                                0 => F::eq(&m, &n0),
                                1 => F::eq(&m, &n0.add(s.counts.last().unwrap())),
                                _ => F::ge(&m, &n0),
                            }
                        }),
                        line: None,
                        desc: String::new(),
                    });
                    if has_count && k == 1 {
                        let (n, n0) = (v.clone(), self.len(l0));
                        out.push(Cand { f: Rc::new(move |p, s| { let Some(Val::List(l)) = s.env.get(&n) else { return F::Fa }; let m = p.len(l); F::ge(&n0.add(s.counts.last().unwrap()), &m) }), line: None, desc: String::new() });
                    }
                }
            }
        }
        // v = v + (something with count) every round: add it all up exactly
        if cnt.is_some() && !nums.is_empty() {
            let (h, c) = head(self, s);
            let at = enter(self, &h, &c);
            if let (Ok(runs), Some(c)) = (self.exec_block(body, at), c) {
                let nexts: Vec<&Sx> = runs.iter().filter(|r| matches!(r.1, Flow::Next)).map(|r| &r.0).collect();
                if let [e] = nexts.as_slice() {
                    let ca = *c.0.keys().next().unwrap().first().unwrap();
                    let moved: BTreeSet<u32> = h.env.iter().filter(|(k, _)| vars.contains(*k)).filter_map(|(_, v)| match v { Val::Num(p) => p.0.keys().next().and_then(|m| m.first().copied()), _ => None }).collect();
                    for (v, v0) in &nums {
                        let (Some(Val::Num(x)), Some(Val::Num(y))) = (h.env.get(v), e.env.get(v)) else { continue };
                        let d = y.sub(x);
                        let fixed = d.0.keys().flatten().all(|a| *a == ca || (self.atoms[*a as usize].args.is_empty() && !moved.contains(a)));
                        if !fixed || d.degree() > 6 {
                            continue;
                        }
                        if let Some(t) = add_up(&d, ca) {
                            let total = v0.add(&t);
                            let desc = format!("{} = {}", v, self.show_poly(&total));
                            let n = v.clone();
                            out.push(Cand { f: Rc::new(move |_, s| match (s.env.get(&n), s.counts.last()) { (Some(Val::Num(x)), Some(c)) => F::eq(x, &total.subst(ca, c)), _ => F::Fa }), line: None, desc });
                        }
                    }
                }
            }
        }
        // the function's own promises, with "so far" in place of "all"
        let mut es: Vec<(Expr, bool)> = Vec::new();
        let mut push = |e: Expr, show: bool, es: &mut Vec<(Expr, bool)>| {
            if seen.insert(format!("{:?}", e)) {
                es.push((e, show));
            }
        };
        if let Some(f) = self.w.cur.clone() {
            for (_, e) in &f.needs {
                push(e.clone(), false, &mut es);
            }
            let mut rets: Vec<Expr> = Vec::new();
            walk_b(&f.body, &mut |st| if let S::Return(Some(e)) = &st.s { rets.push(e.clone()) }, &mut |_, _| {});
            if f.ret == Ty::Unit {
                rets.push(num(0.0));
            }
            rets.retain(|r| f.ret == Ty::Unit || matches!(r, Expr::Num(_) | Expr::Bool(_) | Expr::Str(_)) || vars.iter().any(|v| uses(r, v)));
            for r in rets.iter().take(4) {
                for (_, pr) in &f.promises {
                    let p = sub(pr, &|e| matches!(e, Expr::Var(n) if n == "result").then(|| r.clone()));
                    push(p.clone(), false, &mut es);
                    // "so far" for a counting loop is count; for your own counter i it's i - 1 or i
                    let mut done: Vec<Expr> = Vec::new();
                    if cnt.is_some() {
                        done.push(var("count"));
                    }
                    for (v, _) in &nums {
                        done.push(bin("-", var(v), num(1.0)));
                        done.push(var(v));
                    }
                    for d in done.iter().take(7) {
                        // for every/some over a list: only the ones looked at so far
                        let q = sub(&p, &|e| match e {
                            Expr::Quant(all, r, b) if matches!(&**r, Expr::Var(_)) => {
                                let b2 = sub(b, &|x| matches!(x, Expr::Var(n) if n == "item").then(|| Expr::Index(r.clone(), Box::new(var("count")))));
                                Some(Expr::Quant(*all, Box::new(d.clone()), Box::new(b2)))
                            }
                            Expr::Quant(all, r, b) => Some(Expr::Quant(*all, Box::new(match &**r {
                                Expr::Bin("-", _, k) if matches!(&**k, Expr::Num(_)) => bin("-", d.clone(), (**k).clone()),
                                _ => d.clone(),
                            }), b.clone())),
                            _ => None,
                        });
                        push(q, true, &mut es);
                        // for a formula about n: the same formula about the rounds done so far
                        for b in f.params.iter().chain(f.locals.iter().map(|l| &l.0)) {
                            if vars.contains(b) || !matches!(s.env.get(b), Some(Val::Num(_))) || !uses(&p, b) {
                                continue;
                            }
                            push(sub(&p, &|e| matches!(e, Expr::Var(n) if n == b).then(|| d.clone())), true, &mut es);
                        }
                    }
                }
            }
        }
        // the checks inside the loop, a little looser
        for e in conditions(body) {
            if let Expr::Bin(op @ ("<" | ">" | "<=" | ">=" | "==" | "!="), a, b) = &e {
                let (a, b) = ((**a).clone(), (**b).clone());
                push(e.clone(), false, &mut es);
                push(Expr::Not(Box::new(e.clone())), false, &mut es);
                if *op != "==" {
                    push(bin("<=", a.clone(), bin("+", b.clone(), num(1.0))), false, &mut es);
                    push(bin("<=", b, bin("+", a, num(1.0))), false, &mut es);
                } else {
                    push(bin("<=", a.clone(), b.clone()), false, &mut es);
                    push(bin("<=", b, a), false, &mut es);
                }
            }
        }
        // how the numbers compare with each other
        let mut all: Vec<String> = s.env.iter().filter(|x| matches!(x.1, Val::Num(_))).map(|x| x.0.clone()).collect();
        all.sort();
        for (v, _) in nums.iter().take(4) {
            push(bin(">=", var(v), num(0.0)), false, &mut es);
            for o in all.iter().filter(|o| *o != v).take(6) {
                push(bin("<=", var(v), var(o)), false, &mut es);
                push(bin(">=", var(v), var(o)), false, &mut es);
            }
            for (l, x) in s.env.iter() {
                if let Val::List(_) = x {
                    push(bin("<=", var(v), Expr::Call("length".into(), vec![var(l)])), false, &mut es);
                }
            }
            if cnt.is_some() {
                push(bin("<=", var(v), var("count")), false, &mut es);
            }
        }
        for (t, p) in parts {
            for (n, v) in &s.env {
                if matches!(v, Val::Thing(_, x) if x == t) {
                    push(bin(">=", Expr::Dot(Box::new(var(n)), p.clone(), None), num(0.0)), false, &mut es);
                }
            }
        }
        for (e, show) in es {
            // skip guesses I can't make sense of
            let mut t = s.clone();
            if cnt.is_some() {
                t.counts.push(Poly::zero());
            }
            t.old = t.old.or(self.w.entry.clone());
            match self.ev(&e, &mut t, false, false) {
                Ok(Val::Bool(f)) if f != F::Fa => {}
                _ => continue,
            }
            let desc = if show { show_expr(&e) } else { String::new() };
            let old = self.w.entry.clone();
            out.push(Cand { f: Rc::new(move |p, s| { let mut s = s.clone(); if s.old.is_none() { s.old = old.clone(); } p.spec(&e, &s) }), line: None, desc });
        }
        out
    }

    fn show_poly(&self, p: &Poly) -> String {
        if p.0.is_empty() {
            return "0".into();
        }
        let mut out = String::new();
        for (m, q) in p.0.iter().rev() {
            let names: Vec<String> = m.iter().map(|a| { let at = &self.atoms[*a as usize]; if at.head == "len" { "length".into() } else { at.head.split('#').next().unwrap_or("?").to_string() } }).collect();
            let (neg, q) = (q.sign() < 0, if q.sign() < 0 { q.neg() } else { *q });
            out.push_str(match (out.is_empty(), neg) { (true, true) => "-", (true, false) => "", (false, true) => " - ", (false, false) => " + " });
            let body = names.join(" * ");
            out.push_str(&if body.is_empty() { q.show() } else if q == Q::ONE { body } else if q.n == 1 { format!("{} / {}", body, q.d) } else { format!("{} * {}", q.show(), body) });
        }
        out
    }

    // ---- one whole function ----
    fn verify(&mut self, f: &Rc<Fun>) -> R<()> {
        self.w.at = f.line;
        let mut s = Sx::default();
        for (p, t) in f.params.iter().zip(&f.ptys) {
            let Some(v) = self.fresh_val(p, *t) else {
                return self.hard(format!("I can't follow the kind of value `{}` holds", p), "use numbers, text, true/false, lists or things.");
            };
            if let Val::Thing(a, t) = v {
                let n = self.null(t);
                s.hyps.push(F::ThEq(a, n, false));
                s.known.push((a, t));
            }
            s.env.insert(p.clone(), v);
        }
        for (n, t) in &f.locals {
            if let Some(v) = self.default_val(*t) {
                s.env.insert(n.clone(), v);
            }
        }
        s.old = None;
        for (l, e) in &f.needs {
            self.w.at = *l;
            let mut t = s.clone();
            let v = self.ev(e, &mut t, false, false)?;
            let g = self.as_bool(v)?;
            s.hyps.push(g);
        }
        if !f.needs.is_empty() && self.prove(&s.hyps, &F::Fa, FUEL) {
            self.fail(dg(f.needs[0].0, "Nothing can ever fit what this function needs.", "the  needs  lines fight each other, like n > 5 and n < 3. Change one of them."));
            return Ok(());
        }
        let entry = Rc::new(s.clone());
        self.w.entry = Some(entry.clone());
        // read every promise once first, so a promise I can't follow is a clear mistake
        for (l, e) in &f.promises {
            self.w.at = *l;
            let mut t = s.clone();
            t.old = Some(entry.clone());
            t.result = self.fresh_val("result", f.ret);
            let v = self.ev(e, &mut t, false, false)?;
            self.as_bool(v)?;
        }
        let paths = match &f.one {
            Some(e) => {
                self.w.at = f.line;
                let v = self.ev(e, &mut s, true, true)?;
                vec![(s, Flow::Ret(v, f.line))]
            }
            None => self.exec_block(&f.body, s)?,
        };
        let mut bad: HashSet<usize> = HashSet::new();
        for (s, fl) in paths {
            let (r, rl) = match fl {
                Flow::Ret(v, l) => (v, l),
                // the end was reached without a return: the real program gives back 0 / "" / an empty list
                _ => (self.default_val(f.ret).unwrap_or(Val::Unit), 0),
            };
            let mut t = s.clone();
            for (i, p) in f.params.iter().enumerate() {
                if !f.muts.contains(&i) {
                    t.env.insert(p.clone(), entry.env[p].clone());
                }
            }
            t.counts.clear();
            t.items.clear();
            t.old = Some(entry.clone());
            t.result = Some(r);
            for (l, e) in &f.promises {
                if bad.contains(l) {
                    continue;
                }
                self.w.at = *l;
                let g = self.spec(e, &t);
                if !self.prove(&s.hyps, &g, FUEL) {
                    bad.insert(*l);
                    let at = match rl {
                        0 if f.ret != Ty::Unit => " when the function ends without a `return`".to_string(),
                        0 => String::new(),
                        n if n == f.line => String::new(),
                        n => format!(" for the `return` on line {}", n),
                    };
                    let d = dg(*l, format!("I couldn't prove this promise{}: {}", at, self.src(*l)), "I found no example that breaks it either. If it's true, help me with an  always  line in the loop, or a  prove  line before the return.");
                    self.w.fails.push(d);
                }
            }
        }
        // does it always finish? each call to itself must be on something smaller
        let sites = std::mem::take(&mut self.w.sites);
        if !sites.is_empty() {
            let mut ms: Vec<Option<Expr>> = Vec::new();
            if f.shrinks.is_empty() {
                for (i, p) in f.params.iter().enumerate() {
                    match f.ptys[i] {
                        Ty::Num => {
                            ms.push(Some(var(p)));
                            for (j, q) in f.params.iter().enumerate() {
                                if i != j && f.ptys[j] == Ty::Num {
                                    ms.push(Some(bin("-", var(p), var(q))));
                                    ms.push(Some(bin("+", bin("-", var(p), var(q)), num(1.0))));
                                }
                            }
                        }
                        Ty::List(_) => ms.push(Some(Expr::Call("length".into(), vec![var(p)]))),
                        _ => {}
                    }
                }
            }
            // what each function in a group shrinks: its  shrinks  line, or else its first number
            let usual = |g: &Rc<Fun>| match g.shrinks.first() {
                Some(e) => Some(e.1.clone()),
                None => g.params.iter().zip(&g.ptys).find(|(_, t)| **t == Ty::Num).map(|(p, _)| var(p)),
            };
            ms.insert(0, None);
            let ok = ms.iter().any(|m| {
                let Some(own) = m.clone().or_else(|| usual(f)) else { return false };
                let Some(m0) = self.spec_num(&own, &entry) else { return false };
                sites.iter().all(|(n, hyps, args, _)| {
                    let g = self.w.funs[n].clone();
                    let e = match (m, g.shrinks.first()) {
                        (Some(e), None) if g.name == f.name => e.clone(),
                        (None, _) => match usual(&g) {
                            Some(e) => e,
                            None => return false,
                        },
                        _ => return false,
                    };
                    let cs = Sx { env: g.params.iter().cloned().zip(args.iter().cloned()).collect(), ..Default::default() };
                    let Some(m1) = self.spec_num(&e, &cs) else { return false };
                    self.prove(hyps, &F::and(vec![F::cmp(m0.clone(), Rel::Ge), F::ge(&m0.plus(-1), &m1)]), FUEL)
                })
            });
            if !ok {
                let l = sites[0].3;
                let short = f.name.split('.').last().unwrap();
                self.fail(dg(l, format!("I can't prove `{}` ever stops calling itself.", short), format!("each call has to be on something smaller that never goes below 0. Say what gets smaller at the top of `{}`, like:  shrinks n", short)));
            }
        }
        Ok(())
    }

    fn reset(&mut self) {
        self.until = std::time::Instant::now() + std::time::Duration::from_secs(8);
        self.atoms.clear();
        self.index.clear();
        self.lists.clear();
        self.list_index.clear();
        self.clear_triggers();
        self.w.fails.clear();
        self.w.sites.clear();
        self.w.found.clear();
        self.w.inexact = None;
        self.w.quiet = false;
        self.w.inline = 0;
        self.depth = 0;
        set_oops(false);
    }
}

// every check used in a loop's own body: `loopend if a > b`, `if a > b`
fn conditions(b: &[St]) -> Vec<Expr> {
    let mut out = Vec::new();
    let mut add = |e: &Expr| walk(e, &mut |x| if matches!(x, Expr::Bin("<" | ">" | "<=" | ">=" | "==" | "!=", ..)) { out.push(x.clone()) });
    for st in b {
        match &st.s {
            S::Break(Some(c)) => add(c),
            S::If(arms, _) => arms.iter().for_each(|a| add(&a.1)),
            _ => {}
        }
    }
    out.truncate(8);
    out
}

// d is what gets added in round `c`. Gives the total after c - 1 rounds, using the school formulas
// for 1 + 2 + ... + m,  1 + 4 + ... + m*m  and so on.
fn add_up(d: &Poly, c: u32) -> Option<Poly> {
    // rounds 0 up to c - 1
    let m = Poly::atom(c).plus(-1);
    let m1 = Poly::atom(c);
    let mut out = Poly::zero();
    for (mono, q) in &d.0 {
        let k = mono.iter().filter(|a| **a == c).count();
        let rest: Mono = mono.iter().copied().filter(|a| *a != c).collect();
        let s = match k {
            0 => m1.clone(),
            1 => m.mul(&m1).scale(Q::new(1, 2)),
            2 => m.mul(&m1).mul(&m.scale(Q::int(2)).plus(1)).scale(Q::new(1, 6)),
            3 => { let t = m.mul(&m1).scale(Q::new(1, 2)); t.mul(&t) }
            _ => return None,
        };
        out = out.add(&s.mul(&Poly([(rest, *q)].into_iter().collect())));
    }
    Some(out)
}

pub fn show_expr(e: &Expr) -> String {
    fn lvl(e: &Expr) -> u8 {
        match e {
            Expr::Quant(..) | Expr::Bin("or", ..) => 1,
            Expr::Bin("and", ..) => 2,
            Expr::Not(_) => 3,
            Expr::Bin("==" | "!=" | "<" | ">" | "<=" | ">=" | "has", ..) => 4,
            Expr::Bin("+" | "-", ..) => 5,
            Expr::Bin(..) => 6,
            _ => 8,
        }
    }
    let wrap = |x: &Expr, min: u8| if lvl(x) < min { format!("({})", show_expr(x)) } else { show_expr(x) };
    match e {
        Expr::Num(v) => format!("{}", v),
        Expr::Str(s) => format!("\"{}\"", s),
        Expr::Bool(b) => b.to_string(),
        Expr::Var(n) => n.clone(),
        Expr::Bin(o, a, b) => {
            let l = lvl(e);
            let right = if matches!(*o, "and" | "or") { l } else { l + 1 };
            format!("{} {} {}", wrap(a, l), if *o == "==" { "=" } else { o }, wrap(b, right))
        }
        Expr::Not(a) => format!("not {}", wrap(a, 3)),
        Expr::Neg(a) => format!("-{}", wrap(a, 7)),
        Expr::Call(n, v) => format!("{}({})", n, v.iter().map(show_expr).collect::<Vec<_>>().join(", ")),
        Expr::Dot(o, n, None) => format!("{}.{}", show_expr(o), n),
        Expr::Dot(o, n, Some(v)) => format!("{}.{}({})", show_expr(o), n, v.iter().map(show_expr).collect::<Vec<_>>().join(", ")),
        Expr::Index(a, b) => format!("{} {}", show_expr(a), if lvl(b) < 8 { format!("({})", show_expr(b)) } else { show_expr(b) }),
        Expr::Quant(all, r, b) => format!("{}({}, {})", if *all { "every" } else { "some" }, show_expr(r), show_expr(b)),
        Expr::Each(pick, r, b) => format!("{}({}, {})", if *pick { "only" } else { "each" }, show_expr(r), show_expr(b)),
    }
}

// ----------------------------------------------------------------- lists that share the same memory
// In Lakerek two names can be the same list. Proofs treat lists as separate values, which is only
// right when a list that changes has exactly one name. This makes sure of that.
fn one_name_each(f: &Fun, funs: &HashMap<String, Rc<Fun>>, main: bool) -> R<()> {
    let kind = |n: &str| f.params.iter().zip(&f.ptys).find(|p| p.0 == n).map(|p| *p.1).or_else(|| f.locals.iter().find(|l| l.0 == n).map(|l| l.1));
    let is_list = |n: &str| matches!(kind(n), Some(Ty::List(_)));
    let mut changed: BTreeSet<String> = BTreeSet::new();
    let mut set_parts: Vec<(usize, String)> = Vec::new();
    let mut assigns: Vec<(usize, String, Expr)> = Vec::new();
    {
        let ch = std::cell::RefCell::new(&mut changed);
        let at = std::cell::Cell::new(f.line);
        let sp = std::cell::RefCell::new(&mut set_parts);
        walk_b(
            &f.body,
            &mut |st| {
                at.set(st.line);
                match &st.s {
                    S::Add(_, n) | S::Remove(_, n) | S::SetItem(n, _, _) => {
                        ch.borrow_mut().insert(n.clone());
                    }
                    S::SetField(n, _, _) => sp.borrow_mut().push((st.line, n.clone())),
                    S::Assign(n, e) => assigns.push((st.line, n.clone(), e.clone())),
                    _ => {}
                }
            },
            &mut |e, spec| {
                if spec {
                    return;
                }
                if let Expr::Call(n, a) = e {
                    if let (true, Some(Expr::Var(l))) = (["sort", "reverse", "shuffle", "take", "insert"].contains(&n.as_str()), a.first()) {
                        ch.borrow_mut().insert(l.clone());
                    }
                }
                if let Some(g) = callee(e, funs) {
                    let arg = |i: usize| match e { Expr::Call(_, a) => a.get(i).cloned(), Expr::Dot(o, _, a) => if i == 0 { Some((**o).clone()) } else { a.as_ref().and_then(|a| a.get(i - 1).cloned()) }, _ => None };
                    for i in &g.muts {
                        if let Some(Expr::Var(l)) = arg(*i) {
                            ch.borrow_mut().insert(l);
                        }
                    }
                    for (i, _, _) in &g.writes {
                        sp.borrow_mut().push((at.get(), match arg(*i) { Some(Expr::Var(l)) => l, _ => "?".into() }));
                    }
                }
            },
        );
    }
    if !changed.is_empty() {
        for (l, n, e) in &assigns {
            if !is_list(n) {
                continue;
            }
            let fresh = match e {
                Expr::Call(c, _) if ["list", "part", "split", "readlines"].contains(&c.as_str()) => true,
                e => callee(e, funs).map_or(false, |g| g.fresh),
            };
            if !fresh {
                return Err(too_hard(*l, format!("`{}` may become a second name for a list that changes", n), "make a copy instead, like:  copy = part(nums, 0, length(nums))"));
            }
        }
        let mine: Vec<&String> = f.params.iter().filter(|p| is_list(p)).collect();
        if let (Some(c), true) = (mine.iter().find(|p| changed.contains(**p)), mine.len() > 1) {
            return Err(too_hard(f.line, format!("it changes the list `{}`, and another input could be that same list", c), "work on a copy, and give that back instead."));
        }
        if let Some((l, n, _)) = assigns.iter().find(|a| f.params.contains(&a.1) && changed.contains(&a.1)) {
            return Err(too_hard(*l, format!("`{}` is an input list that changes, and here it becomes a different list", n), "use a new name for the new list."));
        }
    }
    if !main {
        if let Some((l, n, _)) = assigns.iter().find(|a| kind(&a.1).is_none()) {
            return Err(too_hard(*l, format!("`{}` is shared with the rest of the program, so other code could change it", n), "use a name that's only used in this function, and give the answer back with return."));
        }
        for (l, n) in &set_parts {
            let own = f.params.contains(n) && !assigns.iter().any(|a| a.1 == *n);
            let made = !f.params.contains(n) && assigns.iter().any(|a| a.1 == *n) && assigns.iter().filter(|a| a.1 == *n).all(|a| matches!(&a.2, Expr::Call(c, _) if !funs.contains_key(c)));
            if !own && !made {
                return Err(too_hard(*l, "I can't tell which thing this changes", "change the parts of an input, or of a thing made in this function."));
            }
        }
    }
    Ok(())
}

// ----------------------------------------------------------------- the whole program

pub struct Input {
    pub defs: Vec<Func>,
    pub top: Vec<St>,
    pub fp: HashMap<String, Vec<Option<Ty>>>,
    pub fr: HashMap<String, Option<Ty>>,
    pub vars: HashMap<String, Ty>,
    pub things: Vec<(String, Vec<String>)>,
    pub tf: Vec<Vec<Option<Ty>>>,
    pub fixed: HashSet<String>,
    pub src: Vec<String>,
    pub tasks: bool,
}

fn build(i: &Input) -> World {
    let mut w = World { things: i.things.clone(), tf: i.tf.clone(), src: i.src.clone(), ..Default::default() };
    let mut raw: Vec<Fun> = Vec::new();
    for d in &i.defs {
        let p = &i.fp[&d.name];
        if p[..d.params.len()].iter().any(|t| t.is_none()) {
            continue;
        }
        let (mut needs, mut promises, mut shrinks) = (vec![], vec![], vec![]);
        for st in &d.body {
            match &st.s {
                S::Needs(e) => needs.push((st.line, e.clone())),
                S::Promise(e) => promises.push((st.line, e.clone())),
                S::Shrinks(e) => shrinks.push((st.line, e.clone())),
                _ => {}
            }
        }
        raw.push(Fun {
            name: d.name.clone(),
            params: d.params.clone(),
            ptys: p[..d.params.len()].iter().map(|t| t.unwrap()).collect(),
            locals: d.locals.iter().cloned().zip(p[d.params.len()..].iter().map(|t| t.unwrap_or(Ty::Num))).collect(),
            ret: i.fr[&d.name].unwrap_or(Ty::Unit),
            contract: !needs.is_empty() || !promises.is_empty(),
            needs,
            promises,
            shrinks,
            body: d.body.clone(),
            one: d.one.clone(),
            line: d.line,
            nondet: None,
            heapy: false,
            writes: vec![],
            muts: vec![],
            fresh: false,
            scc: 0,
            rec: false,
        });
    }
    // who uses whom
    let index: HashMap<String, usize> = raw.iter().enumerate().map(|(i, f)| (f.name.clone(), i)).collect();
    let target = |e: &Expr| -> Option<usize> {
        match e {
            Expr::Call(n, _) => index.get(n).copied(),
            Expr::Dot(_, n, _) => index.iter().find(|(k, _)| k.ends_with(&format!(".{}", n.to_lowercase()))).map(|x| *x.1),
            _ => None,
        }
    };
    let n = raw.len();
    let mut reach = vec![vec![false; n]; n];
    for (k, f) in raw.iter_mut().enumerate() {
        let mut nd: Option<String> = None;
        let mut heapy = f.ptys.iter().any(|t| matches!(t, Ty::Thing(_)));
        let mut see = |e: &Expr| {
            if let Some(j) = target(e) {
                reach[k][j] = true;
            }
            if let Expr::Call(c, _) = e {
                if CHANGING.contains(&c.as_str()) {
                    nd.get_or_insert(c.clone());
                }
                if i.things.iter().any(|t| t.0 == *c) {
                    heapy = true;
                }
            }
        };
        walk_b(&f.body, &mut |_| {}, &mut |e, _| see(e));
        if let Some(e) = &f.one {
            walk(e, &mut |x| see(x));
        }
        f.nondet = nd;
        f.heapy = heapy;
        // what it changes directly
        let (mut muts, mut writes) = (BTreeSet::new(), BTreeSet::new());
        let pos = |n: &str| f.params.iter().position(|p| p == n);
        walk_b(
            &f.body,
            &mut |st| match &st.s {
                S::Add(_, n) | S::Remove(_, n) | S::SetItem(n, _, _) => muts.extend(pos(n)),
                S::SetField(n, p, _) => {
                    if let Some(k) = pos(n) {
                        if let Ty::Thing(t) = f.ptys[k] {
                            writes.insert((k, t, p.to_lowercase()));
                        }
                    }
                }
                _ => {}
            },
            &mut |_, _| {},
        );
        let mut sorts = Vec::new();
        walk_b(&f.body, &mut |_| {}, &mut |e, _| {
            if let Expr::Call(c, a) = e {
                if let ("sort" | "reverse" | "shuffle" | "take" | "insert", Some(Expr::Var(l))) = (c.as_str(), a.first()) {
                    sorts.push(l.clone());
                }
            }
        });
        muts.extend(sorts.iter().filter_map(|l| pos(l)));
        f.muts = muts.into_iter().collect();
        f.writes = writes.into_iter().collect();
    }
    for k in 0..n {
        for a in 0..n {
            if reach[a][k] {
                for b in 0..n {
                    if reach[k][b] {
                        reach[a][b] = true;
                    }
                }
            }
        }
    }
    for k in 0..n {
        raw[k].rec = reach[k][k];
        raw[k].scc = (0..n).find(|j| *j == k || (reach[k][*j] && reach[*j][k])).unwrap();
        for j in 0..n {
            if reach[k][j] {
                if let (None, Some(w)) = (&raw[k].nondet, raw[j].nondet.clone()) {
                    raw[k].nondet = Some(w);
                }
                if raw[j].heapy {
                    raw[k].heapy = true;
                }
            }
        }
    }
    // changes made through other functions, and which functions give back brand new lists
    loop {
        let mut grew = false;
        for k in 0..n {
            let mut more: Vec<(bool, usize, u8, String)> = Vec::new();
            walk_b(&raw[k].body, &mut |_| {}, &mut |e, spec| {
                let (Some(j), false) = (target(e), spec) else { return };
                let arg = |i: usize| match e { Expr::Call(_, a) => a.get(i), Expr::Dot(o, _, a) => if i == 0 { Some(&**o) } else { a.as_ref().and_then(|a| a.get(i - 1)) }, _ => None };
                for m in &raw[j].muts {
                    if let Some(Expr::Var(v)) = arg(*m) {
                        if let Some(p) = raw[k].params.iter().position(|p| p == v) {
                            more.push((true, p, 0, String::new()));
                        }
                    }
                }
                for (m, t, x) in &raw[j].writes {
                    if let Some(Expr::Var(v)) = arg(*m) {
                        if let Some(p) = raw[k].params.iter().position(|p| p == v) {
                            more.push((false, p, *t, x.clone()));
                        }
                    }
                }
            });
            for (list, p, t, x) in more {
                if list && !raw[k].muts.contains(&p) {
                    raw[k].muts.push(p);
                    grew = true;
                }
                if !list && !raw[k].writes.contains(&(p, t, x.clone())) {
                    raw[k].writes.push((p, t, x));
                    grew = true;
                }
            }
            if !raw[k].fresh && matches!(raw[k].ret, Ty::List(_)) {
                let ok = |e: &Expr| match e {
                    Expr::Call(c, _) if ["list", "part", "split", "readlines"].contains(&c.as_str()) => true,
                    e => target(e).map_or(false, |j| raw[j].fresh),
                };
                let mut all = raw[k].one.as_ref().map_or(true, |e| ok(e));
                let f = &raw[k];
                let mut rets = Vec::new();
                walk_b(&f.body, &mut |st| if let S::Return(Some(e)) = &st.s { rets.push(e.clone()) }, &mut |_, _| {});
                for r in &rets {
                    all &= ok(r) || match r {
                        Expr::Var(v) if f.locals.iter().any(|l| l.0 == *v) => {
                            let mut good = true;
                            walk_b(&f.body, &mut |st| if let S::Assign(n, e) = &st.s { if n == v { good &= ok(e) } }, &mut |_, _| {});
                            good
                        }
                        _ => false,
                    };
                }
                if all {
                    raw[k].fresh = true;
                    grew = true;
                }
            }
        }
        if !grew {
            break;
        }
    }
    // fixed values that are set before anything else can run
    for st in &i.top {
        match &st.s {
            S::Assign(n, e @ (Expr::Num(_) | Expr::Str(_) | Expr::Bool(_))) if i.fixed.contains(n) => {
                w.consts.insert(n.clone(), e.clone());
            }
            S::Assign(n, Expr::Neg(e)) if i.fixed.contains(n) && matches!(**e, Expr::Num(_)) => {
                w.consts.insert(n.clone(), Expr::Neg(e.clone()));
            }
            S::Assign(_, Expr::Num(_) | Expr::Str(_) | Expr::Bool(_)) => {}
            _ => break,
        }
    }
    w.funs = raw.into_iter().map(|f| (f.name.clone(), Rc::new(f))).collect();
    w
}

// the proven functions this one uses, directly or through one-line helpers
fn leans_on(f: &Rc<Fun>, funs: &HashMap<String, Rc<Fun>>) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut stack = vec![f.clone()];
    let mut seen = HashSet::new();
    while let Some(g) = stack.pop() {
        let mut see = |e: &Expr| if let Some(h) = callee(e, funs) {
            if h.contract {
                out.insert(h.name.clone());
            } else if seen.insert(h.name.clone()) {
                stack.push(h);
            }
        };
        walk_b(&g.body, &mut |_| {}, &mut |e, _| see(e));
        if let Some(e) = &g.one {
            walk(e, &mut |e| see(e));
        }
    }
    out
}

pub fn prove_program(i: &Input) -> Report {
    let mut rep = Report::default();
    let w = build(i);
    let funs = w.funs.clone();
    let consts = w.consts.clone();
    let mut pv = Pv::new(w);
    let mut todo: Vec<Rc<Fun>> = funs.values().filter(|f| f.contract).cloned().collect();
    todo.sort_by_key(|f| f.line);
    // functions others rely on go first
    let mut order: Vec<Rc<Fun>> = Vec::new();
    fn visit(f: &Rc<Fun>, funs: &HashMap<String, Rc<Fun>>, seen: &mut HashSet<String>, order: &mut Vec<Rc<Fun>>) {
        if !seen.insert(f.name.clone()) {
            return;
        }
        let mut next = Vec::new();
        walk_b(&f.body, &mut |_| {}, &mut |e, _| next.extend(callee(e, funs)));
        if let Some(e) = &f.one {
            walk(e, &mut |x| next.extend(callee(x, funs)));
        }
        for g in next {
            visit(&g, funs, seen, order);
        }
        order.push(f.clone());
    }
    let mut seen = HashSet::new();
    for f in &todo {
        visit(f, &funs, &mut seen, &mut order);
    }
    order.retain(|f| f.contract);
    let mut group: Vec<(usize, Vec<Rc<Fun>>)> = Vec::new();
    for f in order {
        match group.iter_mut().find(|g| g.0 == f.scc) {
            Some(g) => g.1.push(f),
            None => group.push((f.scc, vec![f])),
        }
    }
    let texts = |pv: &Pv, v: &[(usize, Expr)]| v.iter().map(|x| pv.src(x.0)).collect::<Vec<_>>();
    for (_, fs) in group {
        let mut all_ok = true;
        for f in &fs {
            let clock = std::time::Instant::now();
            pv.reset();
            pv.w.lenient = false;
            pv.w.cur = Some(f.clone());
            let shape = one_name_each(f, &funs, false).and_then(|_| {
                if let Some(n) = ["count", "item", "result"].iter().find(|n| i.vars.contains_key(**n)) {
                    return Err(too_hard(f.line, format!("the main program has its own variable called `{}`, which hides the built-in one", n), format!("rename it in the main program, like: my_{}", n)));
                }
                let shared = f.ptys.iter().any(|t| matches!(t, Ty::List(_) | Ty::Thing(_)));
                if i.tasks && shared {
                    return Err(too_hard(f.line, "this program uses `start` or a `page`, so something else could change its list or thing halfway through", "take those out, or only give proven functions numbers and text."));
                }
                Ok(())
            });
            let r = shape.and_then(|_| pv.verify(f));
            let mut fails = std::mem::take(&mut pv.w.fails);
            if let Err(d) = r {
                fails.push(d);
            }
            if std::time::Instant::now() > pv.until && !fails.is_empty() {
                fails.truncate(1);
                fails[0].fix = "this one is too hard for me: I stopped after 8 seconds. Split it into smaller functions, or add  always  and  prove  lines to help.".into();
            }
            if oops() && fails.is_empty() {
                fails.push(dg(f.line, "The numbers in this proof got too big for me to work out exactly.", "try a smaller, simpler promise."));
            }
            set_oops(false);
            // using a function that's only right in exact maths makes this one the same
            if leans_on(f, &funs).iter().any(|g| rep.exact.get(g) == Some(&false)) {
                pv.w.inexact.get_or_insert(f.line);
            }
            // no proof? look for a real example that goes wrong
            let mut tried = 0;
            if !fails.is_empty() {
                if let Some(d) = crate::tryout::hunt(&funs, &consts, &pv.w.things, &pv.w.tf, &i.src, f, 4000, &mut tried) {
                    let same = fails.iter().position(|x| x.line == d.line);
                    match same {
                        Some(k) => fails[k] = d,
                        None => fails.insert(0, d),
                    }
                }
            } else if pv.w.inexact.is_none() && leans_on(f, &funs).iter().all(|g| pv.w.proven.contains(g) || fs.iter().any(|x| x.name == *g)) {
                // belt and braces: run the proven function on lots of real inputs too
                if let Some(d) = crate::tryout::hunt(&funs, &consts, &pv.w.things, &pv.w.tf, &i.src, f, 600, &mut tried) {
                    fails.push(Diag { msg: format!("My proof and a real test disagree, so I don't trust the proof (this is a Lakerek bug, please report it). {}", d.msg), ..d });
                }
            }
            all_ok &= fails.is_empty();
            rep.exact.insert(f.name.clone(), pv.w.inexact.is_none());
            rep.items.push(Item { name: f.name.clone(), line: f.line, ok: fails.is_empty(), exact: pv.w.inexact.is_none(), needs: texts(&pv, &f.needs), promises: texts(&pv, &f.promises), found: pv.w.found.clone(), secs: clock.elapsed().as_secs_f64() });
            rep.mistakes.extend(fails);
        }
        // functions that call each other are only proven together
        for f in &fs {
            if all_ok {
                pv.w.proven.insert(f.name.clone());
            } else if let Some(x) = rep.items.iter_mut().find(|x| x.name == f.name) {
                x.ok = false;
            }
        }
    }
    // a proof that leans on something unproven isn't a proof yet
    loop {
        let bad: HashSet<String> = rep.items.iter().filter(|x| !x.ok).map(|x| x.name.clone()).collect();
        let mut more = false;
        for x in rep.items.iter_mut().filter(|x| x.ok) {
            let f = &funs[&x.name];
            if leans_on(f, &funs).iter().any(|g| bad.contains(g)) {
                x.ok = false;
                more = true;
            }
        }
        if !more {
            break;
        }
    }
    // a one-line helper is exact only if everyone using it is, and a function only if everything it uses is
    let helpers = pv.w.helpers.clone();
    let uses: Vec<(String, HashSet<String>)> = rep.items.iter().map(|x| (x.name.clone(), funs.get(&x.name).map(|f| leans_on(f, &funs)).unwrap_or_default())).collect();
    loop {
        let mut more = false;
        for (f, gs) in &uses {
            if rep.exact.get(f) == Some(&true) && gs.iter().any(|g| rep.exact.get(g) != Some(&true)) {
                rep.exact.insert(f.clone(), false);
                more = true;
            }
        }
        for (f, h) in &helpers {
            let fe = rep.exact.get(f).copied().unwrap_or(false);
            let he = *rep.exact.entry(h.clone()).or_insert(true);
            if fe != he && (fe || he) {
                rep.exact.insert(f.clone(), false);
                rep.exact.insert(h.clone(), false);
                more = true;
            }
        }
        if !more {
            break;
        }
    }
    for x in rep.items.iter_mut() {
        x.exact = rep.exact[&x.name];
    }
    // `prove` lines in the main program
    let mut any = Vec::new();
    walk_b(&i.top, &mut |st| if let S::Prove(_) = st.s { any.push(st.line) }, &mut |_, _| {});
    if !any.is_empty() {
        pv.reset();
        pv.w.lenient = true;
        pv.w.cur = None;
        pv.w.entry = None;
        let main = Fun {
            name: String::new(), params: vec![], ptys: vec![], locals: i.vars.iter().map(|(k, v)| (k.clone(), *v)).collect(), ret: Ty::Unit, needs: vec![], promises: vec![], shrinks: vec![], body: i.top.clone(), one: None, line: 0, contract: false, nondet: None, heapy: false, writes: vec![], muts: vec![], fresh: false, scc: usize::MAX, rec: false,
        };
        let r = one_name_each(&main, &funs, true).and_then(|_| {
            if i.tasks {
                return Err(too_hard(any[0], "this program uses `start` or a `page`, so anything could change at any moment", "put the maths in a function with a  promise  instead."));
            }
            let mut s = Sx::default();
            for (n, t) in &i.vars {
                if let Some(v) = pv.default_val(*t) {
                    s.env.insert(n.clone(), v);
                }
            }
            pv.exec_block(&i.top, s).map(|_| ())
        });
        let mut fails = std::mem::take(&mut pv.w.fails);
        if let Err(d) = r {
            fails.push(Diag { line: any[0], ..d });
        }
        if oops() && fails.is_empty() {
            fails.push(dg(any[0], "The numbers in this proof got too big for me to work out exactly.", "try something simpler."));
        }
        set_oops(false);
        rep.items.push(Item { name: String::new(), line: any[0], ok: fails.is_empty(), exact: false, needs: vec![], promises: any.iter().map(|l| pv.src(*l)).collect(), found: pv.w.found.clone(), secs: 0.0 });
        rep.mistakes.extend(fails);
    }
    rep.items.sort_by_key(|x| x.line);
    rep.mistakes.sort_by_key(|d| d.line);
    rep
}
