// function find name as text gives user or nothing =
// Whoever uses the answer has to check it first, and this finds the places that forgot:
//   u = find("Zed")
//   print(u.age)          <- u may be nothing here
// It follows the program line by line, and knows what each check rules out.
use crate::*;
type Set = std::collections::HashSet<String>;

pub fn check(maybe: &Set, defs: &[Func], main: &[St]) -> R<()> {
    if maybe.is_empty() {
        return Ok(());
    }
    let m = Maybe { all: maybe };
    m.block(main, &mut Set::new())?;
    for f in defs {
        m.block(&f.body, &mut Set::new())?;
        if let Some(e) = &f.one {
            m.uses(e, &Set::new(), f.line)?;
        }
    }
    Ok(())
}
struct Maybe<'a> {
    all: &'a Set,
}
// which names a check says something about:  (not nothing if it's true, not nothing if it's false)
fn rules_out(e: &Expr) -> (Set, Set) {
    let none = || (Set::new(), Set::new());
    match e {
        Expr::Bin(op @ ("==" | "!="), a, b) => {
            let n = match (&**a, &**b) {
                (Expr::Var(n), Expr::Var(x)) if x == "nothing" => n,
                (Expr::Var(x), Expr::Var(n)) if x == "nothing" => n,
                _ => return none(),
            };
            let one: Set = [n.clone()].into_iter().collect();
            if *op == "!=" { (one, Set::new()) } else { (Set::new(), one) }
        }
        Expr::Not(a) => {
            let (t, f) = rules_out(a);
            (f, t)
        }
        Expr::Bin("and", a, b) => {
            let (a, b) = (rules_out(a), rules_out(b));
            (&a.0 | &b.0, &a.1 & &b.1)
        }
        Expr::Bin("or", a, b) => {
            let (a, b) = (rules_out(a), rules_out(b));
            (&a.0 & &b.0, &a.1 | &b.1)
        }
        _ => none(),
    }
}
impl Maybe<'_> {
    fn gives(&self, e: &Expr) -> Option<String> {
        match e {
            Expr::Call(n, _) if self.all.contains(plain(n)) => Some(plain(n).to_string()),
            Expr::Dot(_, n, Some(_)) => self.all.iter().find(|f| f.split_once('.').map_or(false, |x| x.1 == n)).map(|_| n.clone()),
            _ => None,
        }
    }
    fn uses(&self, e: &Expr, set: &Set, ln: usize) -> R<()> {
        match e {
            Expr::Bin(op @ ("and" | "or"), a, b) => {
                self.uses(a, set, ln)?;
                let (t, f) = rules_out(a);
                self.uses(b, &(set - if *op == "and" { &t } else { &f }), ln)
            }
            // if u is nothing then "nobody" else u.name
            Expr::Call(n, v) if n == "either__" && v.len() == 3 => {
                self.uses(&v[0], set, ln)?;
                let (t, f) = rules_out(&v[0]);
                self.uses(&v[1], &(set - &t), ln)?;
                self.uses(&v[2], &(set - &f), ln)
            }
            Expr::Bin(_, a, b) | Expr::Index(a, b) | Expr::Quant(_, a, b) | Expr::Each(_, a, b) => {
                self.uses(a, set, ln)?;
                self.uses(b, set, ln)
            }
            Expr::Not(a) | Expr::Neg(a) => self.uses(a, set, ln),
            Expr::Call(_, v) => v.iter().try_for_each(|x| self.uses(x, set, ln)),
            Expr::Dot(o, part, v) => {
                match &**o {
                    Expr::Var(n) if set.contains(n) => {
                        return Err(dg(ln, format!("`{}` may be nothing here, and then it has no `{}`.", plain(n), plain(part)), format!("check first, like:  if {0} is not nothing, ...   or on a line above:  if {0} is nothing, return", plain(n))).hl(plain(n)));
                    }
                    o if self.gives(o).is_some() => {
                        let f = self.gives(o).unwrap();
                        return Err(dg(ln, format!("`{}` may give nothing, and then there's no `{}`.", f, plain(part)), format!("keep the answer in a name and check it first, like:  x = {}(...)   and   if x is not nothing, ...", f)).hl(&f));
                    }
                    _ => {}
                }
                self.uses(o, set, ln)?;
                v.iter().flatten().try_for_each(|x| self.uses(x, set, ln))
            }
            _ => Ok(()),
        }
    }
    // gives true when nothing after this block runs, because it always leaves
    fn block(&self, b: &[St], set: &mut Set) -> R<bool> {
        for st in b {
            let ln = st.line;
            match &st.s {
                S::Assign(n, e) => {
                    self.uses(e, set, ln)?;
                    let may = self.gives(e).is_some() || matches!(e, Expr::Var(v) if set.contains(v));
                    if may { set.insert(n.clone()); } else { set.remove(n); }
                }
                S::SetField(n, part, e) => {
                    self.uses(e, set, ln)?;
                    self.uses(&Expr::Dot(Box::new(Expr::Var(n.clone())), part.clone(), None), set, ln)?;
                }
                S::Do(e) => {
                    self.uses(e, set, ln)?;
                    if matches!(e, Expr::Call(n, _) if ["fail", "refuse", "quit"].contains(&plain(n))) {
                        return Ok(true);
                    }
                }
                S::Return(e) => {
                    if let Some(e) = e {
                        self.uses(e, set, ln)?;
                    }
                    return Ok(true);
                }
                S::Break(Some(e)) | S::Skip(Some(e)) => {
                    self.uses(e, set, ln)?;
                    *set = &*set - &rules_out(e).1;
                }
                S::Break(None) | S::Skip(None) => return Ok(true),
                S::If(arms, els) => {
                    let mut now = set.clone();
                    let mut after = Set::new();
                    let mut all_leave = true;
                    for (l, c, body) in arms {
                        self.uses(c, &now, *l)?;
                        let (t, f) = rules_out(c);
                        let mut inside = &now - &t;
                        if !self.block(body, &mut inside)? {
                            all_leave = false;
                            after = &after | &inside;
                        }
                        now = &now - &f;
                    }
                    let left = match els { Some(e) => self.block(e, &mut now)?, None => false };
                    if !left {
                        after = &after | &now;
                    }
                    *set = after;
                    if all_leave && left {
                        return Ok(true);
                    }
                }
                S::Loop(c, body) => {
                    // twice, because a round can start with what the round before left
                    let mut now = set.clone();
                    for _ in 0..2 {
                        let mut inside = now.clone();
                        if let Some(c) = c {
                            self.uses(c, &inside, ln)?;
                            inside = &inside - &rules_out(c).0;
                        }
                        self.block(body, &mut inside)?;
                        now = &now | &inside;
                    }
                    *set = now;
                }
                S::Try(a, z) => {
                    let mut one = set.clone();
                    let l = self.block(a, &mut one)?;
                    let mut two = &*set | &one;
                    let r = self.block(z, &mut two)?;
                    *set = match (l, r) { (true, _) => two, (_, true) => one, _ => &one | &two };
                }
                S::Ui(u, body) => {
                    u.args.iter().try_for_each(|x| self.uses(x, set, ln))?;
                    self.block(body, &mut set.clone())?;
                }
                S::Add(e, _) | S::Remove(e, _) | S::Expect(e) | S::Start(e) | S::Live(_, e) => self.uses(e, set, ln)?,
                S::SetItem(_, a, b) | S::Put(a, b) | S::AddAt(a, b, _) | S::SortBy(a, b, _) | S::Leave(a, b) => {
                    self.uses(a, set, ln)?;
                    self.uses(b, set, ln)?;
                }
                _ => {}
            }
        }
        Ok(false)
    }
}
