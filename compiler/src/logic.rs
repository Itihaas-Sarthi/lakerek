// The theorem prover behind  import "proof".
//
// It proves things by contradiction: take everything known, add "the promise is false", and
// show that can't happen. It only ever answers "proved" or "I don't know", never "probably".
// Numbers here are exact fractions (no rounding). If a fraction gets too big to hold exactly,
// OOPS is set and the answer becomes "I don't know".

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

thread_local! {
    static OOPS: Cell<bool> = Cell::new(false);
}
pub fn oops() -> bool {
    OOPS.with(|o| o.get())
}
pub fn set_oops(v: bool) {
    OOPS.with(|o| o.set(v))
}

// ----------------------------------------------------------------- exact fractions

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Q {
    pub n: i128,
    pub d: i128, // always > 0
}
fn gcd(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.unsigned_abs(), b.unsigned_abs());
    while b != 0 {
        if a <= u64::MAX as u128 && b <= u64::MAX as u128 {
            let (mut x, mut y) = (a as u64, b as u64);
            while y != 0 {
                (x, y) = (y, x % y);
            }
            return x as i128;
        }
        (a, b) = (b, a % b);
    }
    if a > i128::MAX as u128 {
        set_oops(true);
        return 1;
    }
    a as i128
}
fn ck(v: Option<i128>) -> i128 {
    v.unwrap_or_else(|| {
        set_oops(true);
        0
    })
}
impl Q {
    pub const ZERO: Q = Q { n: 0, d: 1 };
    pub const ONE: Q = Q { n: 1, d: 1 };
    pub fn int(n: i128) -> Q {
        Q { n, d: 1 }
    }
    pub fn new(n: i128, d: i128) -> Q {
        if d == 0 || n == i128::MIN || d == i128::MIN {
            set_oops(true);
            return Q::ZERO;
        }
        let g = gcd(n, d).max(1);
        let s = if d < 0 { -1 } else { 1 };
        Q { n: s * (n / g), d: s * (d / g) }
    }
    pub fn add(self, o: Q) -> Q {
        if self.d == 1 && o.d == 1 {
            return Q { n: ck(self.n.checked_add(o.n)), d: 1 };
        }
        let g = gcd(self.d, o.d).max(1);
        let a = ck(self.n.checked_mul(o.d / g));
        let b = ck(o.n.checked_mul(self.d / g));
        Q::new(ck(a.checked_add(b)), ck((self.d / g).checked_mul(o.d)).max(1))
    }
    pub fn neg(self) -> Q {
        Q { n: ck(self.n.checked_neg()), d: self.d }
    }
    pub fn sub(self, o: Q) -> Q {
        self.add(o.neg())
    }
    pub fn mul(self, o: Q) -> Q {
        if self.d == 1 && o.d == 1 {
            return Q { n: ck(self.n.checked_mul(o.n)), d: 1 };
        }
        let (g1, g2) = (gcd(self.n, o.d).max(1), gcd(o.n, self.d).max(1));
        Q::new(ck((self.n / g1).checked_mul(o.n / g2)), ck((self.d / g2).checked_mul(o.d / g1)).max(1))
    }
    pub fn inv(self) -> Q {
        Q::new(self.d, self.n)
    }
    pub fn div(self, o: Q) -> Q {
        self.mul(o.inv())
    }
    pub fn sign(self) -> i32 {
        self.n.signum() as i32
    }
    pub fn is_zero(self) -> bool {
        self.n == 0
    }
    pub fn is_int(self) -> bool {
        self.d == 1
    }
    pub fn floor(self) -> Q {
        Q::int(self.n.div_euclid(self.d))
    }
    pub fn ceil(self) -> Q {
        self.neg().floor().neg()
    }
    pub fn lt(self, o: Q) -> bool {
        self.sub(o).sign() < 0
    }
    // the exact value a number was written as: 0.1 means one tenth
    pub fn from_f64(v: f64) -> Q {
        let s = format!("{}", v);
        let (neg, s) = match s.strip_prefix('-') {
            Some(r) => (true, r.to_string()),
            None => (false, s),
        };
        let (a, b) = s.split_once('.').unwrap_or((&s, ""));
        if a.len() + b.len() > 30 {
            set_oops(true);
            return Q::ZERO;
        }
        match format!("{}{}", a, b).parse::<i128>() {
            Ok(n) => Q::new(if neg { -n } else { n }, 10i128.pow(b.len() as u32)),
            Err(_) => {
                set_oops(true);
                Q::ZERO
            }
        }
    }
    pub fn show(self) -> String {
        if self.d == 1 { self.n.to_string() } else { format!("{}/{}", self.n, self.d) }
    }
}

// ----------------------------------------------------------------- polynomials

pub type Mono = Vec<u32>; // x * x * y is [x, x, y], sorted

#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct Poly(pub BTreeMap<Mono, Q>);

impl Poly {
    pub fn zero() -> Poly {
        Poly::default()
    }
    pub fn c(q: Q) -> Poly {
        let mut m = BTreeMap::new();
        if !q.is_zero() {
            m.insert(vec![], q);
        }
        Poly(m)
    }
    pub fn n(v: i128) -> Poly {
        Poly::c(Q::int(v))
    }
    pub fn atom(a: u32) -> Poly {
        Poly(BTreeMap::from([(vec![a], Q::ONE)]))
    }
    fn put(&mut self, m: Mono, q: Q) {
        if q.is_zero() {
            return;
        }
        let e = self.0.entry(m).or_insert(Q::ZERO);
        *e = e.add(q);
        if e.is_zero() {
            let k = self.0.iter().find(|x| x.1.is_zero()).map(|x| x.0.clone()).unwrap();
            self.0.remove(&k);
        }
    }
    pub fn add(&self, o: &Poly) -> Poly {
        let mut r = self.clone();
        for (m, q) in &o.0 {
            r.put(m.clone(), *q);
        }
        r
    }
    pub fn scale(&self, k: Q) -> Poly {
        if k.is_zero() {
            return Poly::zero();
        }
        Poly(self.0.iter().map(|(m, q)| (m.clone(), q.mul(k))).collect())
    }
    pub fn neg(&self) -> Poly {
        self.scale(Q::int(-1))
    }
    pub fn sub(&self, o: &Poly) -> Poly {
        self.add(&o.neg())
    }
    pub fn plus(&self, k: i128) -> Poly {
        self.add(&Poly::n(k))
    }
    pub fn mul(&self, o: &Poly) -> Poly {
        let mut r = Poly::zero();
        if self.0.len() * o.0.len() > 1500 {
            set_oops(true);
            return r;
        }
        for (a, x) in &self.0 {
            for (b, y) in &o.0 {
                let mut m = a.clone();
                m.extend(b);
                m.sort();
                if m.len() > 12 {
                    set_oops(true);
                    return Poly::zero();
                }
                r.put(m, x.mul(*y));
            }
        }
        r
    }
    pub fn constant(&self) -> Option<Q> {
        match self.0.len() {
            0 => Some(Q::ZERO),
            1 => self.0.get(&vec![] as &Mono).copied(),
            _ => None,
        }
    }
    pub fn c0(&self) -> Q {
        self.0.get(&vec![] as &Mono).copied().unwrap_or(Q::ZERO)
    }
    pub fn has(&self, a: u32) -> bool {
        self.0.keys().any(|m| m.contains(&a))
    }
    pub fn degree(&self) -> usize {
        self.0.keys().map(|m| m.len()).max().unwrap_or(0)
    }
    pub fn subst(&self, a: u32, p: &Poly) -> Poly {
        if !self.has(a) {
            return self.clone();
        }
        let mut r = Poly::zero();
        for (m, q) in &self.0 {
            let k = m.iter().filter(|x| **x == a).count();
            if k == 0 {
                r.put(m.clone(), *q);
                continue;
            }
            let rest: Mono = m.iter().copied().filter(|x| *x != a).collect();
            let mut t = Poly(BTreeMap::from([(rest, *q)]));
            for _ in 0..k {
                t = t.mul(p);
            }
            r = r.add(&t);
        }
        r
    }
}

// ----------------------------------------------------------------- values and facts

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Tp {
    Lit(String),
    Atom(u32),
}
pub type Txt = Vec<Tp>; // pieces of text joined together

// a list, as the steps that made it
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Lt {
    Base(u32),
    Lit(Vec<Val>, Sort),
    Push(Rc<Lt>, Box<Val>),
    Set(Rc<Lt>, Poly, Box<Val>),
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Val {
    Num(Poly),
    Bool(F),
    Text(Txt),
    List(Rc<Lt>),
    Thing(u32, u8),
    Unit,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sort {
    Num,
    Bool,
    Text,
    Thing(u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Rel {
    Ge,
    Gt,
    Eq,
    Ne,
}

// "for every whole i from 1 to hi: body(i)"  (or its opposite when used with `false` in F::Q)
pub struct Quant {
    pub id: u64,
    pub neg: bool,
    pub hi: Poly,
    pub body: Rc<dyn Fn(&mut Pv, &Poly) -> F>,
}
impl PartialEq for Quant {
    fn eq(&self, o: &Quant) -> bool {
        self.id == o.id && self.neg == o.neg
    }
}
impl Eq for Quant {}
impl std::hash::Hash for Quant {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        (self.id, self.neg).hash(h)
    }
}
impl std::fmt::Debug for Quant {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Q{}{}", self.id, self.neg)
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum F {
    T,
    Fa,
    Cmp(Poly, Rel), // poly (>=, >, =, !=) 0
    B(u32, bool),
    TEq(Txt, Txt, bool),
    ThEq(u32, u32, bool),
    Whole(Poly, bool),
    And(Vec<F>),
    Or(Vec<F>),
    Q(Rc<Quant>, bool), // true: every, false: some
}

impl F {
    pub fn b(v: bool) -> F {
        if v { F::T } else { F::Fa }
    }
    pub fn cmp(p: Poly, r: Rel) -> F {
        match p.constant() {
            Some(q) => F::b(match r {
                Rel::Ge => q.sign() >= 0,
                Rel::Gt => q.sign() > 0,
                Rel::Eq => q.is_zero(),
                Rel::Ne => !q.is_zero(),
            }),
            None => F::Cmp(p, r),
        }
    }
    pub fn ge(a: &Poly, b: &Poly) -> F {
        F::cmp(a.sub(b), Rel::Ge)
    }
    pub fn gt(a: &Poly, b: &Poly) -> F {
        F::cmp(a.sub(b), Rel::Gt)
    }
    pub fn eq(a: &Poly, b: &Poly) -> F {
        F::cmp(a.sub(b), Rel::Eq)
    }
    pub fn whole(p: Poly) -> F {
        match p.constant() {
            Some(q) => F::b(q.is_int()),
            None => F::Whole(p, true),
        }
    }
    pub fn teq(a: Txt, b: Txt) -> F {
        if a == b {
            return F::T;
        }
        let lit = |t: &Txt| match t.as_slice() {
            [] => Some(String::new()),
            [Tp::Lit(s)] => Some(s.clone()),
            _ => None,
        };
        if let (Some(x), Some(y)) = (lit(&a), lit(&b)) {
            return F::b(x == y);
        }
        F::TEq(a, b, true)
    }
    pub fn and(v: Vec<F>) -> F {
        let mut out = Vec::new();
        for f in v {
            match f {
                F::T => {}
                F::Fa => return F::Fa,
                F::And(x) => out.extend(x),
                f => out.push(f),
            }
        }
        match out.len() {
            0 => F::T,
            1 => out.pop().unwrap(),
            _ => F::And(out),
        }
    }
    pub fn or(v: Vec<F>) -> F {
        let mut out = Vec::new();
        for f in v {
            match f {
                F::Fa => {}
                F::T => return F::T,
                F::Or(x) => out.extend(x),
                f => out.push(f),
            }
        }
        match out.len() {
            0 => F::Fa,
            1 => out.pop().unwrap(),
            _ => F::Or(out),
        }
    }
    pub fn not(&self) -> F {
        match self {
            F::T => F::Fa,
            F::Fa => F::T,
            F::Cmp(p, Rel::Ge) => F::Cmp(p.neg(), Rel::Gt),
            F::Cmp(p, Rel::Gt) => F::Cmp(p.neg(), Rel::Ge),
            F::Cmp(p, Rel::Eq) => F::Cmp(p.clone(), Rel::Ne),
            F::Cmp(p, Rel::Ne) => F::Cmp(p.clone(), Rel::Eq),
            F::B(a, v) => F::B(*a, !v),
            F::TEq(a, b, v) => F::TEq(a.clone(), b.clone(), !v),
            F::ThEq(a, b, v) => F::ThEq(*a, *b, !v),
            F::Whole(p, v) => F::Whole(p.clone(), !v),
            F::And(v) => F::or(v.iter().map(|f| f.not()).collect()),
            F::Or(v) => F::and(v.iter().map(|f| f.not()).collect()),
            F::Q(q, all) => F::Q(Rc::new(Quant { id: q.id, neg: !q.neg, hi: q.hi.clone(), body: q.body.clone() }), !all),
        }
    }
    pub fn iff(a: &F, b: &F) -> F {
        F::or(vec![F::and(vec![a.clone(), b.clone()]), F::and(vec![a.not(), b.not()])])
    }
    fn map_polys(&self, f: &dyn Fn(&Poly) -> Poly) -> F {
        match self {
            F::Cmp(p, r) => F::cmp(f(p), *r),
            F::Whole(p, true) => F::whole(f(p)),
            F::Whole(p, false) => F::whole(f(p)).not(),
            F::And(v) => F::and(v.iter().map(|x| x.map_polys(f)).collect()),
            F::Or(v) => F::or(v.iter().map(|x| x.map_polys(f)).collect()),
            x => x.clone(),
        }
    }
}

// ----------------------------------------------------------------- the prover

pub struct Atom {
    pub head: String,
    pub args: Vec<Val>,
    pub sort: Sort,
    pub int: bool,
    pub ax: Vec<F>, // facts that are always true about it
    pub deps: Rc<Vec<u32>>,
    pub depth: u32, // how many times functions were opened up to reach it
}
pub struct ListBase {
    pub name: String,
    pub sort: Sort,
    pub ax: Vec<F>,
    pub from: Option<(String, Vec<Val>)>, // the result of this function call
    pub depth: u32,
}

pub struct Pv {
    pub atoms: Vec<Atom>,
    pub index: HashMap<(String, Vec<Val>), u32>,
    pub lists: Vec<ListBase>,
    pub list_index: HashMap<(String, Vec<Val>), u32>,
    pub fresh: u64,
    pub depth: u32,
    pub fuel: i64,
    pub until: std::time::Instant, // give up on this function after this
    trig: HashMap<(u64, bool), Rc<Trig>>,
    pub w: super::prove::World,
}
#[derive(Default)]
struct Trig {
    gets: Vec<(u32, Poly, Q)>, // list base, and the index written as  k * i + rest
    roots: Vec<Poly>,
}

#[derive(Clone, Default)]
struct Ps {
    cons: Vec<(Poly, Rel)>, // Ge, Gt, Eq
    nes: Vec<Poly>,
    clauses: Vec<Vec<F>>,
    bools: HashMap<u32, bool>,
    tsub: Vec<(u32, Txt)>,
    tne: Vec<(Txt, Txt)>,
    teq: Vec<(Txt, Txt)>,
    thsub: Vec<(u32, u32)>,
    thne: Vec<(u32, u32)>,
    nwhole: Vec<Poly>,
    ints: HashSet<u32>,
    subst: Vec<(u32, Poly)>,
    alls: Vec<Rc<Quant>>,
    done: HashSet<(u64, bool, Poly)>,
    loaded: HashSet<u32>,
    lloaded: HashSet<u32>,
    opened: HashSet<u32>,
    round: u32,
    nl: u32,
    bb: u32,
}
impl Ps {
    fn norm(&self, p: &Poly) -> Poly {
        let mut r = p.clone();
        for (a, q) in &self.subst {
            r = r.subst(*a, q);
        }
        r
    }
    fn tnorm(&self, t: &Txt) -> Txt {
        let mut out: Txt = Vec::new();
        for p in t {
            match p {
                Tp::Atom(a) => match self.tsub.iter().find(|x| x.0 == *a) {
                    Some((_, r)) => out.extend(r.iter().cloned()),
                    None => out.push(p.clone()),
                },
                l => out.push(l.clone()),
            }
        }
        glue(out)
    }
    fn th(&self, a: u32) -> u32 {
        self.thsub.iter().find(|x| x.0 == a).map_or(a, |x| x.1)
    }
}
// joins neighbouring literal pieces: "a" + "b" is "ab"
pub fn glue(t: Txt) -> Txt {
    let mut out: Txt = Vec::new();
    for p in t {
        match (out.last_mut(), &p) {
            (_, Tp::Lit(s)) if s.is_empty() => {}
            (Some(Tp::Lit(a)), Tp::Lit(b)) => a.push_str(b),
            _ => out.push(p),
        }
    }
    out
}

impl Pv {
    pub fn new(w: super::prove::World) -> Pv {
        Pv { atoms: Vec::new(), index: HashMap::new(), lists: Vec::new(), list_index: HashMap::new(), fresh: 0, depth: 0, fuel: 0, until: std::time::Instant::now(), trig: HashMap::new(), w }
    }
    pub fn uid(&mut self) -> u64 {
        self.fresh += 1;
        self.fresh
    }
    // the same head with the same inputs is always the same atom
    pub fn atom(&mut self, head: &str, args: Vec<Val>, sort: Sort, int: bool) -> (u32, bool) {
        let key = (head.to_string(), args);
        if let Some(&i) = self.index.get(&key) {
            let d = self.depth;
            let a = &mut self.atoms[i as usize];
            a.depth = a.depth.min(d);
            return (i, false);
        }
        let id = self.atoms.len() as u32;
        let mut deps = BTreeSet::from([id]);
        for v in &key.1 {
            self.val_atoms(v, &mut deps);
        }
        self.atoms.push(Atom { head: key.0.clone(), args: key.1.clone(), sort, int, ax: Vec::new(), deps: Rc::new(deps.into_iter().collect()), depth: self.depth });
        self.index.insert(key, id);
        (id, true)
    }
    pub fn fresh_atom(&mut self, name: &str, sort: Sort, int: bool) -> u32 {
        let u = self.uid();
        self.atom(&format!("{}#{}", name, u), vec![], sort, int).0
    }
    pub fn new_list(&mut self, name: &str, sort: Sort) -> u32 {
        self.lists.push(ListBase { name: name.to_string(), sort, ax: Vec::new(), from: None, depth: self.depth });
        let id = self.lists.len() as u32 - 1;
        self.len(&Lt::Base(id));
        id
    }
    fn poly_atoms(&self, p: &Poly, out: &mut BTreeSet<u32>) {
        for m in p.0.keys() {
            for a in m {
                if !out.contains(a) {
                    out.extend(self.atoms[*a as usize].deps.iter());
                }
            }
        }
    }
    fn txt_atoms(&self, t: &Txt, out: &mut BTreeSet<u32>) {
        for p in t {
            if let Tp::Atom(a) = p {
                out.extend(self.atoms[*a as usize].deps.iter());
            }
        }
    }
    fn lt_atoms(&self, l: &Lt, out: &mut BTreeSet<u32>) {
        match l {
            Lt::Base(_) => {}
            Lt::Lit(v, _) => v.iter().for_each(|x| self.val_atoms(x, out)),
            Lt::Push(l, x) => {
                self.lt_atoms(l, out);
                self.val_atoms(x, out);
            }
            Lt::Set(l, i, x) => {
                self.lt_atoms(l, out);
                self.poly_atoms(i, out);
                self.val_atoms(x, out);
            }
        }
    }
    fn val_atoms(&self, v: &Val, out: &mut BTreeSet<u32>) {
        match v {
            Val::Num(p) => self.poly_atoms(p, out),
            Val::Bool(f) => self.f_atoms(f, out),
            Val::Text(t) => self.txt_atoms(t, out),
            Val::List(l) => self.lt_atoms(l, out),
            Val::Thing(a, _) => out.extend(self.atoms[*a as usize].deps.iter()),
            Val::Unit => {}
        }
    }
    pub fn f_atoms(&self, f: &F, out: &mut BTreeSet<u32>) {
        match f {
            F::T | F::Fa => {}
            F::Cmp(p, _) | F::Whole(p, _) => self.poly_atoms(p, out),
            F::B(a, _) => out.extend(self.atoms[*a as usize].deps.iter()),
            F::TEq(a, b, _) => {
                self.txt_atoms(a, out);
                self.txt_atoms(b, out);
            }
            F::ThEq(a, b, _) => out.extend([*a, *b]),
            F::And(v) | F::Or(v) => v.iter().for_each(|x| self.f_atoms(x, out)),
            F::Q(q, _) => self.poly_atoms(&q.hi, out),
        }
    }

    // ---- building values ----
    pub fn wrap(&self, a: u32) -> Val {
        match self.atoms[a as usize].sort {
            Sort::Num => Val::Num(Poly::atom(a)),
            Sort::Bool => Val::Bool(F::B(a, true)),
            Sort::Text => Val::Text(vec![Tp::Atom(a)]),
            Sort::Thing(t) => Val::Thing(a, t),
        }
    }
    pub fn len(&mut self, l: &Lt) -> Poly {
        match l {
            Lt::Base(_) => {
                let (a, new) = self.atom("len", vec![Val::List(Rc::new(l.clone()))], Sort::Num, true);
                if new {
                    self.atoms[a as usize].ax.push(F::Cmp(Poly::atom(a), Rel::Ge));
                }
                Poly::atom(a)
            }
            Lt::Lit(v, _) => Poly::n(v.len() as i128),
            Lt::Push(l, _) => self.len(l).plus(1),
            Lt::Set(l, _, _) => self.len(l),
        }
    }
    pub fn lt_sort(&self, l: &Lt) -> Sort {
        match l {
            Lt::Base(b) => self.lists[*b as usize].sort,
            Lt::Lit(_, s) => *s,
            Lt::Push(l, _) | Lt::Set(l, _, _) => self.lt_sort(l),
        }
    }
    pub fn get(&mut self, l: &Lt, i: &Poly) -> Val {
        match l {
            Lt::Base(_) => {
                let s = self.lt_sort(l);
                let a = self.atom("get", vec![Val::List(Rc::new(l.clone())), Val::Num(i.clone())], s, false).0;
                self.wrap(a)
            }
            Lt::Lit(v, s) => {
                if let Some(q) = i.constant() {
                    if q.is_int() && q.n >= 0 && q.n < v.len() as i128 {
                        return v[q.n as usize].clone();
                    }
                }
                let a = self.atom("nothing", vec![Val::List(Rc::new(l.clone())), Val::Num(i.clone())], *s, false).0;
                let mut out = self.wrap(a);
                if v.len() <= 12 {
                    for (k, x) in v.iter().enumerate().rev() {
                        out = self.ite(&F::eq(i, &Poly::n(k as i128)), x, &out);
                    }
                }
                out
            }
            Lt::Push(r, x) => {
                let n = self.len(r);
                match F::eq(i, &n) {
                    F::T => (**x).clone(),
                    F::Fa => self.get(r, i),
                    c => {
                        let e = self.get(r, i);
                        self.ite(&c, x, &e)
                    }
                }
            }
            Lt::Set(r, j, x) => match F::eq(i, j) {
                F::T => (**x).clone(),
                F::Fa => self.get(r, i),
                c => {
                    let e = self.get(r, i);
                    self.ite(&c, x, &e)
                }
            },
        }
    }
    pub fn ite(&mut self, c: &F, a: &Val, b: &Val) -> Val {
        if a == b || *c == F::T {
            return a.clone();
        }
        if *c == F::Fa {
            return b.clone();
        }
        if let (Val::Bool(x), Val::Bool(y)) = (a, b) {
            return Val::Bool(F::or(vec![F::and(vec![c.clone(), x.clone()]), F::and(vec![c.not(), y.clone()])]));
        }
        let sort = match a {
            Val::Num(_) => Sort::Num,
            Val::Text(_) => Sort::Text,
            Val::Thing(_, t) => Sort::Thing(*t),
            _ => return a.clone(), // lists are never built with ite
        };
        let (id, new) = self.atom("ite", vec![Val::Bool(c.clone()), a.clone(), b.clone()], sort, false);
        let v = self.wrap(id);
        if new {
            let (x, y) = (self.val_eq(&v, a), self.val_eq(&v, b));
            self.atoms[id as usize].ax.push(F::or(vec![F::and(vec![c.clone(), x]), F::and(vec![c.not(), y])]));
        }
        v
    }
    pub fn quant(&mut self, hi: Poly, all: bool, body: Rc<dyn Fn(&mut Pv, &Poly) -> F>) -> F {
        if let Some(q) = hi.constant() {
            if q.sign() <= 0 || q.lt(Q::ONE) {
                return F::b(all);
            }
        }
        let id = self.uid();
        F::Q(Rc::new(Quant { id, neg: false, hi, body }), all)
    }
    fn qbody(&mut self, q: &Quant, i: &Poly) -> F {
        let f = (q.body)(self, i);
        if q.neg { f.not() } else { f }
    }
    pub fn val_eq(&mut self, a: &Val, b: &Val) -> F {
        match (a, b) {
            (Val::Num(x), Val::Num(y)) => F::eq(x, y),
            (Val::Bool(x), Val::Bool(y)) => F::iff(x, y),
            (Val::Text(x), Val::Text(y)) => F::teq(x.clone(), y.clone()),
            (Val::Thing(x, _), Val::Thing(y, _)) => if x == y { F::T } else { F::ThEq(*x, *y, true) },
            (Val::List(x), Val::List(y)) => {
                if x == y {
                    return F::T;
                }
                let (n, m) = (self.len(x), self.len(y));
                let (x, y) = (x.clone(), y.clone());
                let q = self.quant(n.clone(), true, Rc::new(move |p, i| {
                    let (a, b) = (p.get(&x, i), p.get(&y, i));
                    p.val_eq(&a, &b)
                }));
                F::and(vec![F::eq(&n, &m), q])
            }
            (Val::Unit, Val::Unit) => F::T,
            _ => F::Fa,
        }
    }
    pub fn text_len(&mut self, t: &Txt) -> Poly {
        let mut n = Poly::zero();
        for p in t {
            match p {
                Tp::Lit(s) => n = n.plus(s.chars().count() as i128),
                Tp::Atom(_) => {
                    let (a, new) = self.atom("tlen", vec![Val::Text(vec![p.clone()])], Sort::Num, true);
                    if new {
                        self.atoms[a as usize].ax.push(F::Cmp(Poly::atom(a), Rel::Ge));
                    }
                    n = n.add(&Poly::atom(a));
                }
            }
        }
        n
    }
    // floor(x): a whole number f with f <= x < f + 1
    pub fn floor(&mut self, x: &Poly) -> Poly {
        if let Some(q) = x.constant() {
            return Poly::c(q.floor());
        }
        let (a, new) = self.atom("floor", vec![Val::Num(x.clone())], Sort::Num, true);
        let f = Poly::atom(a);
        if new {
            self.atoms[a as usize].ax = vec![F::ge(x, &f), F::gt(&f.plus(1), x)];
        }
        f
    }
    // x / y for y that isn't a plain number: d with d * y = x
    pub fn div(&mut self, x: &Poly, y: &Poly) -> Poly {
        if let Some(q) = y.constant() {
            if !q.is_zero() {
                return x.scale(q.inv());
            }
        }
        if x == y {
            // still unknown when y is 0
        }
        let (a, new) = self.atom("div", vec![Val::Num(x.clone()), Val::Num(y.clone())], Sort::Num, false);
        let d = Poly::atom(a);
        if new {
            self.atoms[a as usize].ax = vec![F::or(vec![F::cmp(y.clone(), Rel::Eq), F::eq(&d.mul(y), x)])];
        }
        d
    }
    // x % y keeps the sign of x:  x = y * q + r,  |r| < |y|
    pub fn rem(&mut self, x: &Poly, y: &Poly) -> Poly {
        if let (Some(a), Some(b)) = (x.constant(), y.constant()) {
            if !b.is_zero() {
                let q = a.div(b);
                let t = if q.sign() < 0 { q.ceil() } else { q.floor() };
                return Poly::c(a.sub(b.mul(t)));
            }
        }
        let args = vec![Val::Num(x.clone()), Val::Num(y.clone())];
        let (r, new) = self.atom("rem", args.clone(), Sort::Num, false);
        let rp = Poly::atom(r);
        if new {
            let q = Poly::atom(self.atom("quot", args, Sort::Num, true).0);
            let zero = Poly::zero();
            let small = |s: &Poly| {
                // |s| < |y|, where s >= 0
                F::or(vec![F::and(vec![F::gt(y, &zero), F::gt(y, s)]), F::and(vec![F::gt(&zero, y), F::gt(&y.neg(), s)])])
            };
            let ax = F::or(vec![
                F::cmp(y.clone(), Rel::Eq),
                F::and(vec![
                    F::eq(x, &y.mul(&q).add(&rp)),
                    F::or(vec![
                        F::and(vec![F::ge(x, &zero), F::ge(&rp, &zero), small(&rp)]),
                        F::and(vec![F::gt(&zero, x), F::ge(&zero, &rp), small(&rp.neg())]),
                    ]),
                ]),
            ]);
            let whole = F::or(vec![F::Whole(x.clone(), true).not(), F::Whole(y.clone(), true).not(), F::cmp(y.clone(), Rel::Eq), F::Whole(rp.clone(), true)]);
            let whole = whole.map_polys(&|p| p.clone());
            self.atoms[r as usize].ax = vec![ax, whole];
        }
        rp
    }

    // ---- the search for a contradiction ----
    pub fn prove(&mut self, hyps: &[F], goal: &F, fuel: i64) -> bool {
        if oops() || std::time::Instant::now() > self.until {
            return false;
        }
        match goal {
            F::T => return true,
            F::And(v) => return v.iter().all(|g| self.prove(hyps, g, fuel)),
            _ => {}
        }
        let outer = std::mem::replace(&mut self.fuel, fuel);
        let mut st = Ps::default();
        let ok = 'a: {
            for h in hyps {
                if !self.assume(&mut st, h) {
                    break 'a true;
                }
            }
            if !self.assume(&mut st, &goal.not()) {
                break 'a true;
            }
            self.refute(st, 0)
        };
        self.fuel = outer;
        ok && !oops()
    }
    pub fn clear_triggers(&mut self) {
        self.trig.clear();
    }
    // is this impossible? (used to skip branches that can't happen; quick)
    pub fn impossible(&mut self, hyps: &[F], fuel: i64) -> bool {
        self.prove(hyps, &F::Fa, fuel)
    }

    // adds a fact; false means it contradicts what's known
    fn assume(&mut self, st: &mut Ps, f: &F) -> bool {
        match f {
            F::T => true,
            F::Fa => false,
            F::Cmp(p, r) => match F::cmp(st.norm(p), *r) {
                F::T => true,
                F::Cmp(p, Rel::Ne) => {
                    if !st.nes.contains(&p) {
                        st.nes.push(p);
                    }
                    true
                }
                F::Cmp(p, r) => {
                    if !st.cons.iter().any(|c| c.1 == r && c.0 == p) {
                        st.cons.push((p, r));
                    }
                    true
                }
                _ => false,
            },
            F::B(a, v) => *st.bools.entry(*a).or_insert(*v) == *v,
            F::TEq(a, b, v) => {
                let (x, y) = (st.tnorm(a), st.tnorm(b));
                match (F::teq(x.clone(), y.clone()), v) {
                    (F::T, v) => *v,
                    (F::Fa, v) => !*v,
                    (_, false) => {
                        st.tne.push((x, y));
                        true
                    }
                    (_, true) => {
                        let e = F::eq(&self.text_len(&x), &self.text_len(&y));
                        let (one, other) = match (x.as_slice(), y.as_slice()) {
                            ([Tp::Atom(a)], _) if !y.contains(&Tp::Atom(*a)) => (Some(*a), y),
                            (_, [Tp::Atom(b)]) if !x.contains(&Tp::Atom(*b)) => (Some(*b), x),
                            _ => {
                                st.teq.push((x, y));
                                return self.assume(st, &e);
                            }
                        };
                        let a = one.unwrap();
                        for s in st.tsub.iter_mut() {
                            s.1 = glue(s.1.iter().flat_map(|p| if *p == Tp::Atom(a) { other.clone() } else { vec![p.clone()] }).collect());
                        }
                        st.tsub.push((a, other));
                        let ne = std::mem::take(&mut st.tne);
                        for (x, y) in ne {
                            if !self.assume(st, &F::TEq(x, y, false)) {
                                return false;
                            }
                        }
                        let eq = std::mem::take(&mut st.teq);
                        for (x, y) in eq {
                            if !self.assume(st, &F::TEq(x, y, true)) {
                                return false;
                            }
                        }
                        self.assume(st, &e)
                    }
                }
            }
            F::ThEq(a, b, v) => {
                let (x, y) = (st.th(*a), st.th(*b));
                if !v {
                    st.thne.push((x, y));
                    return x != y;
                }
                if x != y {
                    for s in st.thsub.iter_mut() {
                        if s.1 == x {
                            s.1 = y;
                        }
                    }
                    st.thsub.push((x, y));
                    let ne = std::mem::take(&mut st.thne);
                    for (p, q) in ne {
                        if !self.assume(st, &F::ThEq(p, q, false)) {
                            return false;
                        }
                    }
                }
                true
            }
            F::Whole(p, true) => {
                let p = st.norm(p);
                if let Some(q) = p.constant() {
                    return q.is_int();
                }
                if self.integral(st, &p) {
                    return true;
                }
                let k0 = p.c0();
                let rest = p.sub(&Poly::c(k0));
                if let (1, Some((m, q))) = (rest.0.len(), rest.0.iter().next()) {
                    if m.len() == 1 && k0.is_int() && (*q == Q::ONE || *q == Q::int(-1)) {
                        st.ints.insert(m[0]);
                        return true;
                    }
                }
                let k = self.atom("wh", vec![Val::Num(p.clone())], Sort::Num, true).0;
                self.assume(st, &F::eq(&p, &Poly::atom(k)))
            }
            F::Whole(p, false) => {
                let p = st.norm(p);
                if self.integral(st, &p) {
                    return false;
                }
                st.nwhole.push(p);
                true
            }
            F::And(v) => v.iter().all(|x| self.assume(st, x)),
            F::Or(v) => {
                let s = st.subst.clone();
                let v: Vec<F> = if s.is_empty() { v.clone() } else { v.iter().map(|x| x.map_polys(&|p| st.norm(p))).collect() };
                match F::or(v) {
                    F::Or(v) => {
                        if !st.clauses.contains(&v) {
                            st.clauses.push(v);
                        }
                        true
                    }
                    f => self.assume(st, &f),
                }
            }
            F::Q(q, all) => {
                let small = st.norm(&q.hi).constant().map(|c| c.floor().n).filter(|n| *n <= 6);
                if let Some(n) = small {
                    let parts: Vec<F> = (0..n).map(|i| self.qbody(q, &Poly::n(i))).collect();
                    return if *all { parts.iter().all(|x| self.assume(st, x)) } else { let f = F::or(parts); self.assume(st, &f) };
                }
                if *all {
                    if !st.alls.contains(q) {
                        st.alls.push(q.clone());
                    }
                    return true;
                }
                // "some": give the one that works a name
                let k = Poly::atom(self.atom(&format!("some{}{}", q.id, q.neg), vec![], Sort::Num, true).0);
                let b = self.qbody(q, &k);
                self.assume(st, &F::ge(&k, &Poly::zero())) && self.assume(st, &F::ge(&q.hi, &k.plus(1))) && self.assume(st, &b)
            }
        }
    }

    fn is_int(&self, st: &Ps, a: u32) -> bool {
        self.atoms[a as usize].int || st.ints.contains(&a)
    }
    // is this polynomial certainly a whole number?
    fn integral(&self, st: &Ps, p: &Poly) -> bool {
        if p.0.keys().flatten().any(|a| !self.is_int(st, *a)) {
            return false;
        }
        let d = p.0.values().fold(1i128, |d, q| if d > 1000 { d } else { d / gcd(d, q.d).max(1) * q.d });
        if d == 1 {
            return true;
        }
        // n * (n + 1) / 2: try every remainder when dividing by d
        let vars: Vec<u32> = p.0.keys().flatten().copied().collect::<BTreeSet<_>>().into_iter().collect();
        if d > 60 || (d as f64).powi(vars.len() as i32) > 4000.0 {
            return false;
        }
        let terms: Vec<(Vec<usize>, i128)> = p.0.iter().map(|(m, q)| (m.iter().map(|a| vars.iter().position(|v| v == a).unwrap()).collect(), (q.n % d * (d / q.d)).rem_euclid(d))).collect();
        let mut r = vec![0i128; vars.len()];
        loop {
            let s = terms.iter().fold(0i128, |s, (m, c)| (s + m.iter().fold(*c, |x, i| x * r[*i] % d)) % d);
            if s != 0 {
                return false;
            }
            let mut i = 0;
            loop {
                if i == r.len() {
                    return true;
                }
                r[i] += 1;
                if r[i] < d {
                    break;
                }
                r[i] = 0;
                i += 1;
            }
        }
    }

    // finds a contradiction, or gives up (false)
    fn refute(&mut self, mut st: Ps, depth: u32) -> bool {
        loop {
            if self.fuel <= 0 || oops() || depth > 60 || std::time::Instant::now() > self.until {
                return false;
            }
            if self.theory(&mut st) {
                return true;
            }
            if st.round == 0 {
                st.round = 1;
                match self.grow(&mut st) {
                    None => return true,
                    Some(true) => continue,
                    _ => {}
                }
            }
            // split on the shortest "this or that"
            if let Some(i) = (0..st.clauses.len()).min_by_key(|i| st.clauses[*i].len()) {
                let c = st.clauses.swap_remove(i);
                let mut before: Vec<F> = Vec::new();
                for lit in &c {
                    let mut s = st.clone();
                    let mut ok = true;
                    for x in &before {
                        ok = ok && self.assume(&mut s, x);
                    }
                    if ok && self.assume(&mut s, lit) && !self.refute(s, depth + 1) {
                        return false;
                    }
                    if matches!(lit, F::Cmp(..) | F::B(..) | F::Whole(..) | F::TEq(..) | F::ThEq(..)) {
                        before.push(lit.not());
                    }
                }
                return true;
            }
            if st.nl == 0 && self.products(&mut st) {
                st.nl = 1;
                continue;
            }
            st.nl = st.nl.max(1);
            if st.round < 4 {
                st.round += 1;
                match self.grow(&mut st) {
                    None => return true,
                    Some(true) => continue,
                    _ => {}
                }
            }
            if let Some(p) = st.nes.pop() {
                st.clauses.push(vec![F::Cmp(p.clone(), Rel::Gt), F::Cmp(p.neg(), Rel::Gt)]);
                continue;
            }
            if st.nl < 3 {
                st.nl += 1;
                if self.products(&mut st) {
                    continue;
                }
            }
            // whole numbers: if the maths only works with a fraction, look on both sides of it
            if st.bb < 6 {
                if let Some(Some(m)) = self.solve(&st, &[]) {
                    let frac = m.iter().find(|(m, v)| !v.is_int() && m.iter().all(|a| self.is_int(&st, *a)));
                    if let Some((m, v)) = frac {
                        let p = Poly(BTreeMap::from([(m.clone(), Q::ONE)]));
                        st.bb += 1;
                        st.clauses.push(vec![F::ge(&Poly::c(v.floor()), &p), F::ge(&p, &Poly::c(v.ceil()))]);
                        continue;
                    }
                }
            }
            return false;
        }
    }

    fn present(&self, st: &Ps) -> BTreeSet<u32> {
        let mut out = BTreeSet::new();
        for (p, _) in &st.cons {
            self.poly_atoms(p, &mut out);
        }
        for p in st.nes.iter().chain(st.nwhole.iter()) {
            self.poly_atoms(p, &mut out);
        }
        for (a, p) in &st.subst {
            out.extend(self.atoms[*a as usize].deps.iter());
            self.poly_atoms(p, &mut out);
        }
        for c in &st.clauses {
            c.iter().for_each(|f| self.f_atoms(f, &mut out));
        }
        for a in st.bools.keys() {
            out.extend(self.atoms[*a as usize].deps.iter());
        }
        for (a, b) in st.tne.iter().chain(st.teq.iter()) {
            self.txt_atoms(a, &mut out);
            self.txt_atoms(b, &mut out);
        }
        for (a, t) in &st.tsub {
            out.extend(self.atoms[*a as usize].deps.iter());
            self.txt_atoms(t, &mut out);
        }
        for q in &st.alls {
            self.poly_atoms(&q.hi, &mut out);
        }
        out
    }

    // works out everything that follows directly; true = contradiction
    fn theory(&mut self, st: &mut Ps) -> bool {
        for _ in 0..40 {
            if self.fuel <= 0 || oops() {
                return false;
            }
            // facts that come with each atom
            let mut more = true;
            while more {
                more = false;
                for a in self.present(st) {
                    if st.loaded.insert(a) {
                        for f in self.atoms[a as usize].ax.clone() {
                            more = true;
                            if !self.assume(st, &f) {
                                return true;
                            }
                        }
                        if let Some(Val::List(l)) = self.atoms[a as usize].args.first() {
                            if let Lt::Base(b) = **l {
                                if st.lloaded.insert(b) {
                                    for f in self.lists[b as usize].ax.clone() {
                                        more = true;
                                        if !self.assume(st, &f) {
                                            return true;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            // x = something: use the something instead of x everywhere
            if self.eliminate(st) {
                return true;
            }
            for p in &st.nwhole {
                if self.integral(st, p) {
                    return true;
                }
            }
            if st.nes.iter().any(|p| p.constant().map_or(false, |q| q.is_zero())) {
                return true;
            }
            // same function, same inputs: same answer
            match self.congruent(st) {
                None => return true,
                Some(true) => continue,
                _ => {}
            }
            match self.solve(st, &[]) {
                None => return false,
                Some(None) => return true,
                _ => {}
            }
            // an "or" with only one possible side left
            let mut changed = false;
            let mut i = 0;
            while i < st.clauses.len() {
                let c = st.clauses[i].clone();
                let mut left: Vec<F> = Vec::new();
                let mut sat = false;
                for l in &c {
                    if left.len() + 1 < c.len() && self.lit_false(st, &l.not()) && !matches!(l, F::Or(_) | F::And(_)) {
                        sat = true;
                        break;
                    }
                    if !self.lit_false(st, l) {
                        left.push(l.clone());
                    }
                    if self.fuel <= 0 {
                        return false;
                    }
                }
                if sat {
                    st.clauses.swap_remove(i);
                    continue;
                }
                match left.len() {
                    0 => return true,
                    1 => {
                        st.clauses.swap_remove(i);
                        if !self.assume(st, &left[0]) {
                            return true;
                        }
                        changed = true;
                        continue;
                    }
                    n if n < c.len() => st.clauses[i] = left,
                    _ => {}
                }
                i += 1;
            }
            // not equal, and one side is impossible: it's the other side
            let mut k = 0;
            while k < st.nes.len() {
                let p = st.nes[k].clone();
                let up = self.lit_false(st, &F::Cmp(p.clone(), Rel::Gt));
                let down = self.lit_false(st, &F::Cmp(p.neg(), Rel::Gt));
                if up && down {
                    return true;
                }
                if up || down {
                    st.nes.swap_remove(k);
                    if !self.assume(st, &F::Cmp(if up { p.neg() } else { p }, Rel::Gt)) {
                        return true;
                    }
                    changed = true;
                    continue;
                }
                k += 1;
            }
            if !changed {
                return false;
            }
        }
        false
    }

    fn lit_false(&mut self, st: &Ps, l: &F) -> bool {
        match l {
            F::T => false,
            F::Fa => true,
            F::B(a, v) => st.bools.get(a).map_or(false, |x| x != v),
            F::Cmp(p, r) => {
                let p = st.norm(p);
                match F::cmp(p.clone(), *r) {
                    F::T => false,
                    F::Fa => true,
                    _ if *r == Rel::Ne => false,
                    _ => matches!(self.solve(st, &[(p, *r)]), Some(None)),
                }
            }
            F::Whole(p, false) => self.integral(st, &st.norm(p)),
            F::Whole(p, true) => st.norm(p).constant().map_or(false, |q| !q.is_int()),
            F::TEq(a, b, v) => {
                let (x, y) = (st.tnorm(a), st.tnorm(b));
                match F::teq(x.clone(), y.clone()) {
                    F::T => !v,
                    F::Fa => *v,
                    _ => *v && st.tne.iter().any(|(p, q)| (*p == x && *q == y) || (*p == y && *q == x)),
                }
            }
            F::ThEq(a, b, v) => {
                let (x, y) = (st.th(*a), st.th(*b));
                if *v { st.thne.iter().any(|&(p, q)| { let (p, q) = (st.th(p), st.th(q)); (p, q) == (x, y) || (p, q) == (y, x) }) } else { x == y }
            }
            F::And(v) => {
                if v.iter().any(|x| !matches!(x, F::Cmp(..)) && self.lit_false(st, x)) {
                    return true;
                }
                let nums: Vec<(Poly, Rel)> = v.iter().filter_map(|x| match x { F::Cmp(p, r) if *r != Rel::Ne => Some((st.norm(p), *r)), _ => None }).collect();
                !nums.is_empty() && matches!(self.solve(st, &nums), Some(None))
            }
            F::Or(v) => v.iter().all(|x| self.lit_false(st, x)),
            F::Q(..) => false,
        }
    }

    fn eliminate(&mut self, st: &mut Ps) -> bool {
        loop {
            let mut pick: Option<(usize, u32, Poly)> = None;
            'find: for (i, (p, r)) in st.cons.iter().enumerate() {
                if *r != Rel::Eq {
                    continue;
                }
                if p.constant().is_some() {
                    continue;
                }
                // newest atoms first: they are usually the ones defined by this equation
                for (m, q) in p.0.iter().rev() {
                    if m.len() != 1 || p.0.keys().any(|o| o != m && o.contains(&m[0])) {
                        continue;
                    }
                    let a = m[0];
                    let mut rest = p.clone();
                    rest.0.remove(m);
                    let rest = rest.scale(q.inv().neg());
                    if self.is_int(st, a) && !self.integral(st, &rest) && rest.0.values().any(|q| !q.is_int()) {
                        continue;
                    }
                    pick = Some((i, a, rest));
                    break 'find;
                }
            }
            let Some((i, a, rest)) = pick else { return false };
            st.cons.swap_remove(i);
            let int = self.is_int(st, a);
            for s in st.subst.iter_mut() {
                s.1 = s.1.subst(a, &rest);
            }
            st.subst.push((a, rest.clone()));
            let old = std::mem::take(&mut st.cons);
            for (p, r) in old {
                if !self.assume(st, &F::Cmp(p.subst(a, &rest), r)) {
                    return true;
                }
            }
            for p in st.nes.iter_mut().chain(st.nwhole.iter_mut()) {
                *p = p.subst(a, &rest);
            }
            let cl = std::mem::take(&mut st.clauses);
            for c in cl {
                let f = F::or(c.iter().map(|x| x.map_polys(&|p| p.subst(a, &rest))).collect());
                if !self.assume(st, &f) {
                    return true;
                }
            }
            if int && !self.assume(st, &F::Whole(rest, true)) {
                return true;
            }
        }
    }

    fn same(&self, st: &Ps, a: &Val, b: &Val) -> bool {
        match (a, b) {
            (Val::Num(x), Val::Num(y)) => x == y || st.norm(&x.sub(y)).0.is_empty(),
            (Val::Text(x), Val::Text(y)) => st.tnorm(x) == st.tnorm(y),
            (Val::Thing(x, _), Val::Thing(y, _)) => st.th(*x) == st.th(*y),
            (Val::List(x), Val::List(y)) => x == y || match (&**x, &**y) {
                (Lt::Lit(p, _), Lt::Lit(q, _)) => p.len() == q.len() && p.iter().zip(q).all(|(a, b)| self.same(st, a, b)),
                (Lt::Push(p, a), Lt::Push(q, b)) => self.same(st, &Val::List(p.clone()), &Val::List(q.clone())) && self.same(st, a, b),
                _ => false,
            },
            _ => a == b,
        }
    }
    // None = contradiction, Some(true) = learned something
    fn congruent(&mut self, st: &mut Ps) -> Option<bool> {
        let mut groups: HashMap<&str, Vec<u32>> = HashMap::new();
        let here = self.present(st);
        for a in &here {
            let at = &self.atoms[*a as usize];
            if !at.args.is_empty() && at.head != "ite" && at.head != "wh" {
                groups.entry(at.head.as_str()).or_default().push(*a);
            }
        }
        let mut found = Vec::new();
        for g in groups.values() {
            for i in 0..g.len() {
                for j in 0..i {
                    let (x, y) = (&self.atoms[g[i] as usize], &self.atoms[g[j] as usize]);
                    if x.args.len() == y.args.len() && x.args.iter().zip(&y.args).all(|(a, b)| self.same(st, a, b)) {
                        found.push((g[j], g[i]));
                    }
                }
            }
        }
        found.sort();
        let mut news = false;
        for (a, b) in found {
            let known = match self.atoms[a as usize].sort {
                Sort::Num => st.norm(&Poly::atom(a).sub(&Poly::atom(b))).0.is_empty(),
                Sort::Text => st.tnorm(&vec![Tp::Atom(a)]) == st.tnorm(&vec![Tp::Atom(b)]),
                Sort::Thing(_) => st.th(a) == st.th(b),
                Sort::Bool => {
                    match (st.bools.get(&a).copied(), st.bools.get(&b).copied()) {
                        (Some(x), Some(y)) if x != y => return None,
                        (Some(x), None) => { st.bools.insert(b, x); news = true; }
                        (None, Some(x)) => { st.bools.insert(a, x); news = true; }
                        _ => {}
                    }
                    true
                }
            };
            if !known {
                let (x, y) = (self.wrap(a), self.wrap(b));
                let f = self.val_eq(&x, &y);
                if !self.assume(st, &f) {
                    return None;
                }
                news = true;
            }
        }
        Some(news)
    }

    // uses every "for every ..." at the places that matter, and opens up functions.
    // None = contradiction, Some(true) = learned something
    fn grow(&mut self, st: &mut Ps) -> Option<bool> {
        let mut news = false;
        let here = self.present(st);
        // two lookups in the same list whose places must be equal, even if that isn't written down
        let gets: Vec<(u32, u32, Poly)> = here.iter().filter_map(|a| {
            let at = &self.atoms[*a as usize];
            match (at.head.as_str(), at.args.as_slice()) {
                ("get", [Val::List(l), Val::Num(i)]) => match **l { Lt::Base(b) => Some((*a, b, st.norm(i))), _ => None },
                _ => None,
            }
        }).collect();
        if gets.len() <= 14 && st.round > 1 {
            for i in 0..gets.len() {
                for j in 0..i {
                    if gets[i].1 != gets[j].1 {
                        continue;
                    }
                    let d = gets[i].2.sub(&gets[j].2);
                    if d.constant().is_some() || !matches!(self.solve(st, &[(d.clone(), Rel::Gt)]), Some(None)) || !matches!(self.solve(st, &[(d.neg(), Rel::Gt)]), Some(None)) {
                        continue;
                    }
                    if !self.assume(st, &F::Cmp(d, Rel::Eq)) {
                        return None;
                    }
                    news = true;
                }
            }
        }
        let somes: Vec<Poly> = here.iter().filter(|a| { let h = &self.atoms[**a as usize].head; h.starts_with("some") || h.starts_with("count") }).map(|a| Poly::atom(*a)).collect();
        for q in st.alls.clone() {
            let t = self.triggers(&q);
            let mut at: Vec<Poly> = Vec::new();
            for (b, rest, k) in &t.gets {
                for (_, b2, i) in &gets {
                    if b == b2 {
                        at.push(i.sub(rest).scale(k.inv()));
                    }
                }
            }
            at.extend(t.roots.iter().cloned());
            at.push(q.hi.plus(-1));
            if t.gets.is_empty() {
                at.extend(somes.iter().cloned());
                at.push(Poly::zero());
                at.extend(gets.iter().map(|g| g.2.clone()));
            }
            let mut n = 0;
            for i in at {
                let i = st.norm(&i);
                if n >= 24 || st.done.len() > 260 {
                    break;
                }
                if !self.integral(st, &i) && !matches!(self.lit_false(st, &F::whole(i.clone()).not()), true) {
                    // it only talks about whole places
                    if i.constant().is_some() {
                        continue;
                    }
                }
                if !st.done.insert((q.id, q.neg, i.clone())) {
                    continue;
                }
                n += 1;
                let b = self.qbody(&q, &i);
                let f = F::or(vec![F::whole(i.clone()).not(), F::gt(&Poly::zero(), &i), F::gt(&i.plus(1), &q.hi), b]);
                news = true;
                if !self.assume(st, &f) {
                    return None;
                }
            }
        }
        for a in here {
            if self.atoms[a as usize].head.starts_with("f:") && !st.opened.contains(&a) && self.atoms[a as usize].depth < 3 && st.opened.len() < 14 {
                st.opened.insert(a);
                for f in self.open_function(a, st.round >= 1) {
                    news = true;
                    if !self.assume(st, &f) {
                        return None;
                    }
                }
            }
        }
        let bases: BTreeSet<u32> = gets.iter().map(|g| g.1).collect();
        for b in bases {
            if self.lists[b as usize].from.is_some() && st.opened.insert(1_000_000 + b) {
                for f in self.open_list(b) {
                    news = true;
                    if !self.assume(st, &f) {
                        return None;
                    }
                }
            }
        }
        Some(news)
    }

    // where a "for every" could be used: the list places its body looks at
    fn triggers(&mut self, q: &Quant) -> Rc<Trig> {
        if let Some(t) = self.trig.get(&(q.id, q.neg)) {
            return t.clone();
        }
        let d = self.atom("place", vec![], Sort::Num, true).0;
        let f = self.qbody(q, &Poly::atom(d));
        let mut at = BTreeSet::new();
        self.f_atoms(&f, &mut at);
        let mut t = Trig::default();
        let lone = |p: &Poly| -> Option<(Q, Poly)> {
            let k = *p.0.get(&vec![d])?;
            let mut r = p.clone();
            r.0.remove(&vec![d]);
            if r.has(d) { None } else { Some((k, r)) }
        };
        for a in at {
            let atom = &self.atoms[a as usize];
            if atom.head == "get" {
                if let [Val::List(l), Val::Num(i)] = atom.args.as_slice() {
                    if let (Lt::Base(b), Some((k, r))) = (&**l, lone(i)) {
                        if !r.0.keys().flatten().any(|x| self.atoms[*x as usize].deps.contains(&d)) {
                            t.gets.push((*b, r, k));
                        }
                    }
                }
            }
            if atom.head == "ite" {
                if let Some(Val::Bool(F::Cmp(p, Rel::Eq))) = atom.args.first() {
                    if let Some((k, r)) = lone(p) {
                        if !r.0.keys().flatten().any(|x| self.atoms[*x as usize].deps.contains(&d)) {
                            t.roots.push(r.scale(k.inv().neg()));
                        }
                    }
                }
            }
        }
        let t = Rc::new(t);
        self.trig.insert((q.id, q.neg), t.clone());
        t
    }

    // multiplying things: squares are never negative, and (a >= 0) * (b >= 0) is >= 0
    fn products(&mut self, st: &mut Ps) -> bool {
        let was = oops();
        let monos: BTreeSet<Mono> = st.cons.iter().map(|c| &c.0).chain(st.nes.iter()).flat_map(|p| p.0.keys().cloned()).filter(|m| m.len() >= 2).collect();
        if monos.is_empty() {
            return false;
        }
        let rel: BTreeSet<u32> = monos.iter().flatten().copied().collect();
        let mut new: Vec<(Poly, Rel)> = Vec::new();
        let v: Vec<u32> = rel.iter().copied().collect();
        for (i, a) in v.iter().enumerate() {
            let x = Poly::atom(*a);
            new.push((x.mul(&x), Rel::Ge));
            for b in &v[..i] {
                if monos.contains(&vec![*b, *a]) {
                    let y = Poly::atom(*b);
                    let (d, s) = (x.sub(&y), x.add(&y));
                    new.push((d.mul(&d), Rel::Ge));
                    new.push((s.mul(&s), Rel::Ge));
                }
            }
        }
        for m in &monos {
            if m.len() == 4 && m[0] == m[1] && m[2] == m[3] {
                new.push((Poly(BTreeMap::from([(m.clone(), Q::ONE)])), Rel::Ge));
            }
        }
        // facts about the numbers being multiplied (whole-number facts in their sharpest form)
        let mut facts: Vec<(Poly, Rel)> = Vec::new();
        for (p, r) in &st.cons {
            if p.0.keys().flatten().all(|a| rel.contains(a)) && p.degree() <= 3 && *r != Rel::Eq {
                if let Some(t) = self.tighten(st, p, *r) {
                    facts.push(t);
                }
            }
        }
        facts.sort_by_key(|f| (f.0.degree(), f.0 .0.len()));
        facts.truncate(26);
        for i in 0..facts.len() {
            for j in 0..=i {
                if facts[i].0.degree() + facts[j].0.degree() > 4 {
                    continue;
                }
                let p = facts[i].0.mul(&facts[j].0);
                if p.0.keys().any(|m| monos.contains(m)) {
                    new.push((p, if facts[i].1 == Rel::Gt && facts[j].1 == Rel::Gt { Rel::Gt } else { Rel::Ge }));
                }
            }
        }
        // equations times a number they talk about
        let eqs: Vec<Poly> = st.cons.iter().filter(|c| c.1 == Rel::Eq && c.0.degree() <= 2).map(|c| c.0.clone()).collect();
        for e in eqs.iter().take(6) {
            for a in v.iter().take(8) {
                let p = e.mul(&Poly::atom(*a));
                if p.0.keys().any(|m| monos.contains(m)) {
                    new.push((p, Rel::Eq));
                }
            }
        }
        if oops() && !was {
            set_oops(false);
            return false;
        }
        let mut any = false;
        for (p, r) in new.into_iter().take(160) {
            if p.constant().is_some() || st.cons.iter().any(|c| c.0 == p && c.1 == r) {
                continue;
            }
            if r == Rel::Eq {
                // kept as two sides, so it isn't used to rewrite things
                st.cons.push((p.neg(), Rel::Ge));
                st.cons.push((p, Rel::Ge));
            } else {
                st.cons.push((p, r));
            }
            any = true;
        }
        any
    }

    // whole numbers: 2x + 1 > 0 means x >= 0
    fn tighten(&self, st: &Ps, p: &Poly, r: Rel) -> Option<(Poly, Rel)> {
        if p.0.keys().flatten().any(|a| !self.is_int(st, *a)) {
            return Some((p.clone(), r));
        }
        let mut l = 1i128;
        let mut g = 0i128;
        for (m, q) in &p.0 {
            if !m.is_empty() {
                l = ck((l / gcd(l, q.d).max(1)).checked_mul(q.d));
            }
        }
        for (m, q) in &p.0 {
            if !m.is_empty() {
                g = gcd(g, ck(q.n.checked_mul(l / q.d)));
            }
        }
        if g == 0 {
            return Some((p.clone(), r));
        }
        let mut s = p.scale(Q::new(l, g));
        let c = s.c0();
        s.0.remove(&vec![] as &Mono);
        match r {
            Rel::Eq if !c.is_int() => None,
            Rel::Eq => Some((s.add(&Poly::c(c)), Rel::Eq)),
            Rel::Ge => Some((s.add(&Poly::c(c.floor())), Rel::Ge)),
            Rel::Gt => Some((s.add(&Poly::c(c.ceil().sub(Q::ONE))), Rel::Ge)),
            Rel::Ne => Some((p.clone(), r)),
        }
    }

    // can all of these be true at once?  Some(None) = no, never.  None = gave up.
    fn solve(&mut self, st: &Ps, extra: &[(Poly, Rel)]) -> Option<Option<Vec<(Mono, Q)>>> {
        self.fuel -= 1;
        if self.fuel <= 0 || oops() {
            return None;
        }
        let mut cs: Vec<(Poly, Rel)> = Vec::new();
        for (p, r) in st.cons.iter().chain(extra) {
            let Some((p, r)) = self.tighten(st, p, *r) else { return if oops() { None } else { Some(None) } };
            match F::cmp(p.clone(), r) {
                F::T => {}
                F::Fa => return if oops() { None } else { Some(None) },
                _ => cs.push((p, r)),
            }
        }
        if oops() {
            return None;
        }
        // of several facts that only differ in the constant, keep the strongest
        let mut best: HashMap<Vec<(Mono, Q)>, (Q, Rel)> = HashMap::new();
        let mut order: Vec<Vec<(Mono, Q)>> = Vec::new();
        let mut keep: Vec<(Poly, Rel)> = Vec::new();
        for (p, r) in cs {
            if r == Rel::Eq {
                keep.push((p, r));
                continue;
            }
            let c = p.c0();
            let k: Vec<(Mono, Q)> = p.0.into_iter().filter(|x| !x.0.is_empty()).collect();
            match best.get_mut(&k) {
                Some(b) => {
                    if c.lt(b.0) || (c == b.0 && r == Rel::Gt) {
                        *b = (c, r);
                    }
                }
                None => {
                    best.insert(k.clone(), (c, r));
                    order.push(k);
                }
            }
        }
        for k in order {
            let (c, r) = best[&k];
            let mut p = Poly(k.into_iter().collect());
            p = p.add(&Poly::c(c));
            keep.push((p, r));
        }
        let res = simplex(&keep);
        if oops() {
            set_oops(false); // nothing was kept from this attempt: just "I don't know"
            return None;
        }
        Some(res?)
    }
}

// ----------------------------------------------------------------- simplex
// Finds numbers that make every line true, or shows there are none.
// Values are pairs (a, b) meaning a + b * (a tiny amount), so  x > 0  is  x >= tiny.

type D = (Q, Q);
fn dlt(a: D, b: D) -> bool {
    a.0.lt(b.0) || (a.0 == b.0 && a.1.lt(b.1))
}

fn simplex(cs: &[(Poly, Rel)]) -> Option<Option<Vec<(Mono, Q)>>> {
    let mut cols: BTreeMap<Mono, usize> = BTreeMap::new();
    for (p, _) in cs {
        for m in p.0.keys().filter(|m| !m.is_empty()) {
            let n = cols.len();
            cols.entry(m.clone()).or_insert(n);
        }
    }
    let (n, k) = (cols.len(), cs.len());
    // variable numbers: 0..n are the unknowns, n..n+k one per line
    let mut rows: Vec<Vec<Q>> = Vec::with_capacity(k);
    let mut low: Vec<Option<D>> = vec![None; n + k];
    let mut high: Vec<Option<D>> = vec![None; n + k];
    for (i, (p, r)) in cs.iter().enumerate() {
        let mut row = vec![Q::ZERO; n];
        for (m, q) in p.0.iter().filter(|x| !x.0.is_empty()) {
            row[cols[m]] = *q;
        }
        let b = p.c0().neg();
        low[n + i] = Some((b, if *r == Rel::Gt { Q::ONE } else { Q::ZERO }));
        if *r == Rel::Eq {
            high[n + i] = Some((b, Q::ZERO));
        }
        rows.push(row);
    }
    let mut basic: Vec<usize> = (n..n + k).collect();
    let mut non: Vec<usize> = (0..n).collect();
    let mut val: Vec<D> = vec![(Q::ZERO, Q::ZERO); n + k];
    for _ in 0..400 {
        if oops() {
            return None;
        }
        let bad = (0..k)
            .filter(|i| low[basic[*i]].map_or(false, |l| dlt(val[basic[*i]], l)) || high[basic[*i]].map_or(false, |h| dlt(h, val[basic[*i]])))
            .min_by_key(|i| basic[*i]);
        let Some(r) = bad else {
            return Some(Some(cols.into_iter().map(|(m, c)| (m, val[c].0)).collect()));
        };
        let b = basic[r];
        let up = low[b].map_or(false, |l| dlt(val[b], l));
        let target = if up { low[b].unwrap() } else { high[b].unwrap() };
        let col = (0..n)
            .filter(|j| {
                let a = rows[r][*j].sign();
                let grow = if up { a > 0 } else { a < 0 };
                let x = non[*j];
                a != 0 && if grow { high[x].map_or(true, |h| dlt(val[x], h)) } else { low[x].map_or(true, |l| dlt(l, val[x])) }
            })
            .min_by_key(|j| non[*j]);
        let Some(c) = col else { return if oops() { None } else { Some(None) } };
        // swap basic[r] with non[c]
        let a = rows[r][c];
        let x = non[c];
        let step = {
            let d = (target.0.sub(val[b].0), target.1.sub(val[b].1));
            (d.0.div(a), d.1.div(a))
        };
        val[b] = target;
        val[x] = (val[x].0.add(step.0), val[x].1.add(step.1));
        for i in 0..k {
            if i != r && !rows[i][c].is_zero() {
                let y = basic[i];
                val[y] = (val[y].0.add(rows[i][c].mul(step.0)), val[y].1.add(rows[i][c].mul(step.1)));
            }
        }
        let inv = a.inv();
        for j in 0..n {
            rows[r][j] = if j == c { inv } else { rows[r][j].mul(inv).neg() };
        }
        let pr = rows[r].clone();
        for i in 0..k {
            if i == r || rows[i][c].is_zero() {
                continue;
            }
            let f = rows[i][c];
            for j in 0..n {
                rows[i][j] = if j == c { f.mul(pr[c]) } else if pr[j].is_zero() { rows[i][j] } else { rows[i][j].add(f.mul(pr[j])) };
            }
        }
        basic[r] = x;
        non[c] = b;
    }
    None
}
