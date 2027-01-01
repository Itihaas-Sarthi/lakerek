// things that aren't mistakes, but probably aren't what was meant: "Worth a look"
use super::*;

thread_local! {
    static ODD: std::cell::RefCell<Vec<Diag>> = std::cell::RefCell::new(Vec::new()); // { } that are shown as they stand
    static STAYS: std::cell::RefCell<HashMap<String, f64>> = std::cell::RefCell::new(HashMap::new()); // numbers that never change: burger = 250
    static SEEN: std::cell::RefCell<Vec<Diag>> = std::cell::RefCell::new(Vec::new());
}

// "you have {score +}"  is shown just like that, with its { }
pub fn braces(line: usize, inner: &str, known: &HashSet<String>) {
    let first = inner.trim_start().split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("").to_lowercase();
    if known.contains(&first) && !inner.contains([':', ';', '"', '\n']) || inner.trim_start().starts_with(&format!("{}(", first)) && !first.is_empty() && (builtin(&first).is_some() || inner.trim_end().ends_with(')')) {
        ODD.with(|o| o.borrow_mut().push(dg(line, if inner.trim() == first { format!("The `{{` before `{}` has no `}}` after it, so it's shown just like that.", first) } else { format!("I can't work out what's in `{{{}}}`, so it's shown just like that.", inner) }, "check it for a missing `}`, bracket or value.").hl(inner.trim())));
    }
}

// a function and the main program that count with the same name
pub fn two_names(d: Vec<Diag>) { ODD.with(|o| { let mut o = o.borrow_mut(); for x in d { if !o.iter().any(|y| y.line == x.line && y.msg == x.msg) { o.push(x); } } }) }

// what a line can change
fn changes(b: &[St], out: &mut HashSet<String>) {
    let base = |e: &Expr| {
        let mut e = e;
        loop {
            match e {
                Expr::Index(a, _) | Expr::Dot(a, _, _) => e = a,
                Expr::Var(n) => return Some(n.clone()),
                _ => return None,
            }
        }
    };
    prove::walk_b(b, &mut |st| change(st, &base, out), &mut |_, _| {});
}
fn change(st: &St, base: &dyn Fn(&Expr) -> Option<String>, out: &mut dyn Extend1) {
    match &st.s {
        S::Assign(n, _) | S::Live(n, _) | S::Import(_, n) | S::Add(_, n) | S::Remove(_, n) | S::SetItem(n, _, _) | S::SetField(n, _, _) | S::Span(n, _) | S::Name(n) => {
            out.one(n.clone());
        }
        S::Put(p, _) | S::AddAt(_, p, _) | S::SortBy(p, _, _) => { base(p).map(|n| out.one(n)); }
        S::Ui(u, _) => {
            u.bind.clone().map(|n| out.one(n));
            u.place.as_ref().and_then(|p| base(p)).map(|n| out.one(n));
        }
        _ => {}
    }
}
trait Extend1 {
    fn one(&mut self, n: String);
}
impl Extend1 for HashSet<String> {
    fn one(&mut self, n: String) {
        self.insert(n);
    }
}
impl Extend1 for Vec<String> {
    fn one(&mut self, n: String) {
        self.push(n);
    }
}
// the names that get one number at the top of the program and keep it
fn stays(top: &[St], defs: &[Func]) -> HashMap<String, f64> {
    let mut all: Vec<String> = Vec::new();
    let of = |e: &Expr| match e { Expr::Index(a, _) | Expr::Dot(a, _, _) => match &**a { Expr::Var(n) => Some(n.clone()), _ => None }, Expr::Var(n) => Some(n.clone()), _ => None };
    for b in std::iter::once(top).chain(defs.iter().map(|f| &f.body[..])) {
        prove::walk_b(b, &mut |st| change(st, &of, &mut all), &mut |_, _| {});
    }
    all.extend(defs.iter().flat_map(|f| f.params.iter().cloned()));
    top.iter().filter_map(|s| match &s.s { S::Assign(n, e) if all.iter().filter(|x| *x == n).count() == 1 => Some((n.clone(), num(e)?)), _ => None }).collect()
}
fn names(e: &Expr) -> HashSet<String> {
    let mut out = HashSet::new();
    prove::walk(e, &mut |x| if let Expr::Var(n) = x {
        out.insert(n.clone());
    });
    out
}
// the same answer every time, until a variable changes
fn steady(e: &Expr) -> bool {
    let mut ok = true;
    prove::walk(e, &mut |x| match x {
        Expr::Call(n, _) => ok &= matches!(n.as_str(), "length" | "round" | "abs" | "upper" | "lower" | "min" | "max" | "sum" | "floor" | "sqrt"),
        Expr::Dot(_, _, Some(_)) => ok = false,
        Expr::Var(n) => ok &= !matches!(n.as_str(), "count" | "item" | "clock" | "time" | "dt" | "pi" | "people"),
        _ => {}
    });
    ok
}
fn num(e: &Expr) -> Option<f64> {
    match e {
        Expr::Num(n) => Some(*n),
        Expr::Neg(x) => num(x).map(|n| -n),
        Expr::Var(n) => STAYS.with(|s| s.borrow().get(n).copied()),
        Expr::Bin("+", a, b) => Some(num(a)? + num(b)?),
        Expr::Bin("-", a, b) => Some(num(a)? - num(b)?),
        Expr::Bin("*", a, b) => Some(num(a)? * num(b)?),
        _ => None,
    }
}
// x > 3   as   x, >, 3
fn against(e: &Expr) -> Option<(String, &'static str, f64)> {
    let Expr::Bin(op, a, b) = e else { return None };
    if let (Some(n), true) = (num(b), steady(a)) {
        return Some((format!("{:?}", a), op, n));
    }
    let op = match *op { ">" => "<", "<" => ">", ">=" => "<=", "<=" => ">=", "==" => "==", "!=" => "!=", _ => return None };
    Some((format!("{:?}", b), op, num(a).filter(|_| steady(b))?))
}
fn fits(x: f64, op: &str, n: f64) -> bool {
    match op { ">" => x > n, "<" => x < n, ">=" => x >= n, "<=" => x <= n, "==" => x == n, "!=" => x != n, _ => true }
}
// is there no number, or every number, that both checks let through?
fn both(op: &str, a: &Expr, b: &Expr) -> Option<bool> {
    if let (Expr::Bin(o1 @ ("==" | "!="), a1, b1), Expr::Bin(o2, a2, b2)) = (a, b) {
        if let (Expr::Str(s1), Expr::Str(s2)) = (&**b1, &**b2) {
            if o1 == o2 && s1 != s2 && steady(a1) && !s1.contains('{') && !s2.contains('{') && format!("{:?}", a1) == format!("{:?}", a2) {
                return match (op, *o1) { ("and", "==") => Some(false), ("or", "!=") => Some(true), _ => None };
            }
        }
    }
    let ((v1, o1, n1), (v2, o2, n2)) = (against(a)?, against(b)?);
    if v1 != v2 {
        return None;
    }
    let mut spots = vec![n1, n2, (n1 + n2) / 2.0, n1.min(n2) - 1.0, n1.max(n2) + 1.0];
    spots.dedup();
    let ok = |x: &f64| if op == "and" { fits(*x, o1, n1) && fits(*x, o2, n2) } else { fits(*x, o1, n1) || fits(*x, o2, n2) };
    if op == "and" && !spots.iter().any(ok) {
        return Some(false);
    }
    if op == "or" && spots.iter().all(ok) {
        return Some(true);
    }
    None
}

// where JSON written in a text goes wrong:  '[{"name": "Tea" "price": 40}]'
fn json_slip(s: &str) -> Option<String> {
    let c: Vec<char> = s.chars().collect();
    fn gap(c: &[char], i: &mut usize) {
        while c.get(*i).map_or(false, |x| x.is_whitespace()) {
            *i += 1;
        }
    }
    fn text(c: &[char], i: &mut usize) -> Result<(), usize> {
        let from = *i;
        *i += 1;
        while let Some(x) = c.get(*i) {
            *i += 1 + (*x == '\\') as usize;
            if *x == '"' {
                return Ok(());
            }
        }
        Err(from)
    }
    fn value(c: &[char], i: &mut usize) -> Result<(), usize> {
        gap(c, i);
        match c.get(*i) {
            Some('"') => text(c, i),
            Some(&o @ ('[' | '{')) => {
                let z = if o == '[' { ']' } else { '}' };
                *i += 1;
                gap(c, i);
                if c.get(*i) == Some(&z) {
                    *i += 1;
                    return Ok(());
                }
                loop {
                    if o == '{' {
                        gap(c, i);
                        if c.get(*i) != Some(&'"') {
                            return Err(*i);
                        }
                        text(c, i)?;
                        gap(c, i);
                        if c.get(*i) != Some(&':') {
                            return Err(*i);
                        }
                        *i += 1;
                    }
                    value(c, i)?;
                    gap(c, i);
                    match c.get(*i) {
                        Some(',') => *i += 1,
                        Some(x) if *x == z => {
                            *i += 1;
                            return Ok(());
                        }
                        _ => return Err(*i),
                    }
                }
            }
            _ => {
                let from = *i;
                while c.get(*i).map_or(false, |x| x.is_alphanumeric() || "+-.".contains(*x)) {
                    *i += 1;
                }
                let w: String = c[from..*i].iter().collect();
                if ["true", "false", "null"].contains(&w.as_str()) || w.parse::<f64>().is_ok() { Ok(()) } else { Err(from) }
            }
        }
    }
    let mut i = 0;
    let at = match value(&c, &mut i) {
        Ok(()) => {
            gap(&c, &mut i);
            if i == c.len() { return None } else { i }
        }
        Err(at) => at,
    };
    let from = at.saturating_sub(12);
    Some(c[from..(at + 6).min(c.len())].iter().collect())
}

struct Look<'a> {
    defs: &'a [Func],
    out: Vec<Diag>,
}
impl Look<'_> {
    fn say(&mut self, line: usize, msg: impl Into<String>, fix: impl Into<String>, hl: &str) {
        self.out.push(dg(line, msg, fix).hl(hl));
    }
    fn check(&mut self, line: usize, e: &Expr) {
        let mut found = Vec::new();
        prove::walk(e, &mut |x| match x {
            // age >= 18 and age >= 18
            Expr::Bin(op @ ("and" | "or"), a, b) if format!("{:?}", a) == format!("{:?}", b) && steady(a) => {
                found.push(if *op == "and" { ("and", "Both sides of this `and` are the same.", "take one out, or check something else on that side.") } else { ("or", "Both sides of this `or` are the same.", "take one out, or check something else on that side.") });
            }
            Expr::Bin(op @ ("and" | "or"), a, b) => {
                if let Some(yes) = both(op, a, b) {
                    found.push(if yes {
                        ("or", "This check is always true: every value passes one side of the `or`.", "if both have to be true, write `and` instead of `or`.")
                    } else {
                        ("and", "This check can never be true: no value passes both sides of the `and`.", "if one of them is enough, write `or` instead of `and`.")
                    });
                }
            }
            Expr::Bin(op @ ("==" | "!=" | "<" | ">" | "<=" | ">="), a, b) if matches!(**a, Expr::Var(_)) && format!("{:?}", a) == format!("{:?}", b) && steady(a) => {
                found.push((if *op == "==" { "=" } else { op }, "This compares something with itself, so the answer is always the same.", "check the name on one of the sides."));
            }
            Expr::Bin("/" | "%", _, b) if num(b) == Some(0.0) => found.push(("0", "This divides by 0, and nothing can be divided by 0.", "divide by another number.")),
            _ => {}
        });
        for (hl, m, f) in found {
            self.say(line, m, f, hl);
        }
    }
    // if order = burger  with  if order = pizza  inside it:  both can't be true, so the inner lines never run
    fn inside(&mut self, b: &[St], sure: &[(usize, &Expr)]) {
        let mut sure: Vec<(usize, &Expr)> = sure.to_vec();
        for st in b {
            if let S::If(arms, els) = &st.s {
                for (i, (line, c, body)) in arms.iter().enumerate() {
                    let hit = if i == 0 && steady(c) { sure.iter().find(|s| both("and", s.1, c) == Some(false)) } else { None };
                    if let Some((l, _)) = hit {
                        self.say(*line, format!("This check can never be yes, because it's inside the one on line {}, and both can't be true.", l), "to check one after the other, write  else if  in line with the first one.", "");
                    }
                    let mut more = sure.clone();
                    if steady(c) {
                        more.push((*line, c));
                    }
                    self.inside(body, &more);
                }
                if let Some(e) = els {
                    self.inside(e, &sure);
                }
            } else {
                for body in match &st.s { S::Loop(_, b) | S::Ui(_, b) => vec![b], S::Try(a, b) => vec![a, b], _ => vec![] } {
                    self.inside(body, &[]);
                }
            }
            // what changes here isn't sure any more
            let mut now = HashSet::new();
            let one = std::slice::from_ref(st);
            changes(one, &mut now);
            let mut calls = false;
            prove::walk_b(one, &mut |_| {}, &mut |e, _| calls |= match e { Expr::Call(n, _) => self.defs.iter().any(|f| f.name == *n), Expr::Dot(_, _, Some(_)) => true, _ => false });
            sure.retain(|s| !calls && !names(s.1).iter().any(|n| now.contains(n)));
        }
    }
    fn block(&mut self, b: &[St]) {
        for (k, st) in b.iter().enumerate() {
            let what = match &st.s {
                S::Return(_) => "return",
                S::Break(None) => "loopend",
                S::Skip(None) => "skip",
                _ => "",
            };
            if let (false, Some(n)) = (what.is_empty(), b.get(k + 1).filter(|n| n.line > st.line)) {
                self.say(n.line, format!("This line never runs: `{}` on line {} leaves before it.", what, st.line), format!("move it above line {}, or take it out.", st.line), "");
            }
            match &st.s {
                // print(bill = "250")
                S::Do(Expr::Call(p, a)) if p == "print" && matches!(&a[..], [Expr::Bin("==", v, x)] if matches!(**v, Expr::Var(_)) && matches!(**x, Expr::Str(_) | Expr::Num(_))) => {
                    let [Expr::Bin(_, v, x)] = &a[..] else { continue };
                    let (Expr::Var(n), x) = (&**v, match &**x { Expr::Str(s) if s.trim().parse::<f64>().is_err() => format!("\"{}\"", s), Expr::Str(s) => s.trim().to_string(), Expr::Num(x) => format!("{}", x), _ => continue }) else { continue };
                    self.say(st.line, "This prints true or false, because `=` inside print( ) is a check.", format!("to put it in `{n}` and show it, use two lines:  {n} = {x}   and   print({n})"), "=");
                }
                S::Do(e) | S::Add(e, _) | S::Remove(e, _) | S::SetField(_, _, e) | S::Put(_, e) | S::SetItem(_, _, e) => self.check(st.line, e),
                S::Assign(n, e) => {
                    self.check(st.line, e);
                    if matches!(e, Expr::Var(m) if m == n) {
                        self.say(st.line, format!("This gives `{}` the value it already has, so nothing changes.", n), "check the name on one of the sides.", n);
                    }
                }
                S::If(arms, els) => {
                    for (i, a) in arms.iter().enumerate() {
                        self.check(a.0, &a.1);
                        let me = format!("{:?}", a.1);
                        if let Some(p) = arms[..i].iter().find(|p| steady(&p.1) && p.0 != a.0 && format!("{:?}", p.1) == me) {
                            self.say(a.0, format!("This asks the same as line {}, so these lines never run.", p.0), "change one of the two checks.", "");
                        }
                        self.block(&a.2);
                    }
                    if let Some(e) = els {
                        self.block(e);
                    }
                }
                S::Loop(c, body) => {
                    if let Some(c) = c {
                        self.check(st.line, c);
                    }
                    // loop while x < 5   is a loop that starts with   loopend if not x < 5
                    if let (None, Some(St { line, s: S::Break(Some(e)) })) = (c, body.first()) {
                        if *line == st.line {
                            self.forever(st.line, if let Expr::Not(c) = e { c } else { e }, &body[1..]);
                        }
                    }
                    self.block(body);
                }
                S::Ui(_, body) => self.block(body),
                S::Try(a, b) => {
                    self.block(a);
                    self.block(b);
                }
                S::Break(Some(e)) | S::Skip(Some(e)) => self.check(st.line, e),
                S::Return(Some(e)) => self.check(st.line, e),
                _ => {}
            }
        }
    }
    // loop while x < 5   with nothing inside that changes x
    fn forever(&mut self, line: usize, c: &Expr, body: &[St]) {
        if !matches!(c, Expr::Bin("<" | ">" | "<=" | ">=" | "==" | "!=" | "and" | "or", ..) | Expr::Not(_)) || !steady(c) {
            return;
        }
        let mut can = HashSet::new();
        changes(body, &mut can);
        let (mut out, mut todo, mut done) = (false, Vec::new(), HashSet::new());
        let see = |b: &[St], todo: &mut Vec<String>, top: bool| {
            let (mut leaves, mut quits) = (false, false);
            prove::walk_b(b, &mut |s| leaves |= top && matches!(s.s, S::Break(_) | S::Return(_)), &mut |e, _| match e {
                Expr::Call(n, _) => {
                    quits |= matches!(n.as_str(), "quit" | "stop");
                    todo.push(n.clone());
                }
                Expr::Dot(_, n, Some(_)) => todo.push(n.clone()),
                _ => {}
            });
            leaves || quits
        };
        out |= see(body, &mut todo, true);
        while let Some(n) = todo.pop() {
            if !done.insert(n.clone()) {
                continue;
            }
            // sort(names) and swap change what's given to them
            for f in self.defs.iter().filter(|f| f.name == n || f.name.ends_with(&format!(".{}", n))) {
                changes(&f.body, &mut can);
                out |= see(&f.body, &mut todo, false);
            }
        }
        let need = names(c);
        if out || need.is_empty() || need.iter().any(|n| can.contains(n)) {
            return;
        }
        let mut need: Vec<String> = need.into_iter().collect();
        need.sort();
        let list = need.iter().map(|n| format!("`{}`", n)).collect::<Vec<_>>().join(" or ");
        self.say(line, format!("This loop may never end: nothing inside it changes {}.", list), format!("change it inside the loop, like:  {} += 1", need[0]), &need[0]);
    }
}

// random.randnit(1, 6)   import numy as np
pub fn python(top: &[St], defs: &[Func]) -> R<()> {
    let mut mods: HashMap<String, String> = HashMap::new();
    let mut wrong: Option<Diag> = None;
    let mut wide: Vec<&[St]> = vec![top];
    wide.extend(defs.iter().map(|f| &f.body[..]));
    for b in &wide {
        prove::walk_b(b, &mut |st| if let S::Import(m, a) = &st.s {
            mods.insert(a.to_lowercase(), m.clone());
            let sure = ["numpy", "pandas", "random", "matplotlib", "datetime", "statistics", "itertools", "collections", "calendar", "tkinter", "turtle", "pygame", "requests"];
            let base = m.split('.').next().unwrap_or(m);
            if pynames::KNOWN.split(' ').all(|k| k != base) {
                if let Some(k) = sure.iter().find(|k| lev(k, base) == 1) {
                    wrong.get_or_insert(dg(st.line, format!("There's no Python library called `{}` that I know of.", base), format!("did you mean `{}`?", k)).hl(base).swap(*k));
                }
            }
        }, &mut |_, _| {});
    }
    if mods.is_empty() {
        return Ok(());
    }
    let line = std::cell::Cell::new(0);
    let mut see = |e: &Expr| {
        let Expr::Dot(o, n, _) = e else { return };
        let Expr::Var(v) = &**o else { return };
        let Some((m, list)) = mods.get(&v.to_lowercase()).and_then(|m| pynames::LIBS.iter().find(|l| l.0 == m)) else { return };
        let n = n.to_lowercase();
        if list.split(' ').any(|x| x.to_lowercase() == n) || n.len() < 3 {
            return;
        }
        if let Some(x) = list.split(' ').filter(|x| lev(&x.to_lowercase(), &n) <= 1 + (n.len() > 6) as usize).min_by_key(|x| (lev(&x.to_lowercase(), &n), *x)) {
            wrong.get_or_insert(dg(line.get(), format!("Python's `{}` has no `{}`.", m, n), format!("did you mean `{}`?", x)).hl(&n).swap(x));
        }
    };
    for b in &wide {
        prove::walk_b(b, &mut |st| line.set(st.line), &mut |e, _| see(e));
    }
    for f in defs {
        line.set(f.line);
        if let Some(e) = &f.one {
            prove::walk(e, &mut |e| see(e));
        }
    }
    wrong.map_or(Ok(()), Err)
}

// called when every type is known and nothing is wrong
pub fn find(top: &[St], defs: &[Func], unused: &[String]) {
    let mut slips = Vec::new();
    let line = std::cell::Cell::new(0);
    let mut see = |e: &Expr| if let Expr::Call(n, a) = e {
        if !matches!(n.as_str(), "read_things" | "read_thing" | "dig" | "dig_all" | "dig_number") {
            return;
        }
        for s in a.iter().filter_map(|x| match x { Expr::Str(s) if s.trim_start().starts_with(['[', '{']) => Some(s), _ => None }) {
            if let Some(w) = json_slip(s) {
                slips.push(dg(line.get(), format!("The JSON in this text has a mistake in it, near  {}", w), "check for a missing comma, quote mark or bracket."));
            }
        }
    };
    for b in std::iter::once(top).chain(defs.iter().map(|f| &f.body[..])) {
        prove::walk_b(b, &mut |st| line.set(st.line), &mut |e, _| see(e));
    }
    explain::keep(top, defs);
    let mut l = Look { defs, out: ODD.with(|o| std::mem::take(&mut *o.borrow_mut())) };
    l.out.extend(slips);
    STAYS.with(|s| *s.borrow_mut() = stays(top, defs));
    l.block(top);
    l.inside(top, &[]);
    for f in defs {
        l.block(&f.body);
        l.inside(&f.body, &[]);
        if let Some(e) = &f.one {
            l.check(f.line, e);
        }
    }
    // a file that only holds functions is there for other programs
    if let (Some(f), true) = (defs.iter().find(|f| unused.contains(&f.name)), top.iter().any(|s| !matches!(s.s, S::Assign(..) | S::Import(..)))) {
        let short = |n: &String| n.rsplit('.').next().unwrap_or(n).to_string();
        l.say(f.line, match unused.len() {
            1 => format!("Nothing uses the function `{}`, so I couldn't check the lines inside it.", short(&f.name)),
            n => format!("Nothing uses {} of the functions, like `{}`, so I couldn't check the lines inside them.", n, short(&f.name)),
        }, "use it once, or take it out.", &short(&f.name));
    }
    SEEN.with(|s| *s.borrow_mut() = l.out);
}

// everything worth a look in the main file
pub fn all(src: &str, joined: &Joined) -> Vec<Diag> {
    let mut out: Vec<Diag> = SEEN.with(|s| s.borrow().clone()).into_iter().filter(|d| joined.from.get(d.line.wrapping_sub(1)).map_or(false, |f| f.0 == 0)).collect();
    out = remap(out, joined).into_iter().map(clean_diag).collect();
    for (l, n, o) in mend::worth_a_look(src) {
        out.push(dg(l, format!("`{}` gets a value here and nothing uses it.", n), format!("if you meant `{}`, change it.", o)).hl(&n));
    }
    out.sort_by_key(|d| d.line);
    out.dedup_by(|a, b| a.line == b.line && a.msg == b.msg);
    out
}
// the ones in this file, when the program has no mistakes
pub fn here(joined: &Joined, file: usize) -> Vec<Diag> {
    SEEN.with(|s| s.borrow().iter().filter_map(|d| joined.from.get(d.line.wrapping_sub(1)).filter(|f| f.0 == file).map(|f| Diag { line: f.1, ..d.clone() })).collect())
}
pub fn show(list: &[Diag]) {
    for d in list {
        eprintln!("\nWorth a look, line {}: {}\n  {}", d.line, d.msg, cap(&d.fix));
    }
}
fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
