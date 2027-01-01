// Saying what kind of value something is, like Java, C++ and TypeScript do:
//   function tax price as number, rate as number gives number =
//   thing order has id as number, name as text, items as list of item
//   cart as list of item = []
// and interfaces, so different things can be used the same way:
//   interface payable has total as number, can pay amount as number gives text
//   thing invoice is payable has total as number, paid or 0
use crate::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Num,
    Text,
    Bool,
    List(Box<Kind>),
    Dict(Box<Kind>),
    Thing(String),
}
impl Kind {
    pub fn say(&self) -> String {
        match self {
            Kind::Num => "number".into(),
            Kind::Text => "text".into(),
            Kind::Bool => "yes/no".into(),
            Kind::List(k) => format!("list of {}", k.say()),
            Kind::Dict(k) => format!("dictionary of {}", k.say()),
            Kind::Thing(n) => n.clone(),
        }
    }
}
#[derive(Clone, Default, Debug)]
pub struct Said {
    pub inputs: Vec<(String, Kind)>,
    pub gives: Option<Kind>,
    pub line: usize,
}
#[derive(Clone, Default, Debug)]
pub struct Face {
    pub line: usize,
    pub parts: Vec<(String, Kind)>,
    pub can: Vec<(String, Vec<(String, Kind)>, Option<Kind>)>,
    pub by: Vec<String>,           // the things that said they can do it
    pub at: Vec<(String, usize)>,  // and where they said so
}
#[derive(Default)]
pub struct Kinds {
    pub functions: HashMap<String, Said>,
    pub parts: HashMap<String, Said>,
    pub vars: Vec<(usize, String, Kind)>,
    pub parent: HashMap<String, String>,
    pub faces: Vec<(String, Face)>,
    pub maybe: std::collections::HashSet<String>, // functions that give a thing or nothing
}
thread_local! {
    static TOLD: std::cell::RefCell<HashSet<(String, String)>> = Default::default(); // the inputs with a kind the program said
    pub static KINDS: std::cell::RefCell<Kinds> = Default::default();
}

fn w(t: &[Tok], k: usize) -> Option<&str> {
    t.get(k).and_then(|x| x.id())
}
// the kind that's written from place `k`, and where it ends
fn read(t: &[Tok], k: usize, ln: usize) -> R<(Kind, usize)> {
    let how = "kinds are: number, text, yes/no, list of number, dictionary of text, or the name of a thing";
    let Some(n) = w(t, k) else { return Err(dg(ln, "Write what kind of value it is after `as` or `gives`.", how).stop()) };
    let of = |f: fn(Box<Kind>) -> Kind| -> R<(Kind, usize)> {
        if w(t, k + 1) != Some("of") {
            return Err(dg(ln, format!("Say what's in the {}.", n), format!("like: {} of number", n)).hl(n).stop());
        }
        let (i, z) = read(t, k + 2, ln)?;
        Ok((f(Box::new(i)), z))
    };
    Ok(match n.to_lowercase().as_str() {
        "number" | "numbers" | "int" | "integer" | "float" | "double" | "decimal" => (Kind::Num, k + 1),
        "text" | "string" | "str" | "word" => (Kind::Text, k + 1),
        "yes" | "true" if t.get(k + 1).map_or(false, |x| x.is("/")) => (Kind::Bool, k + 3),
        "bool" | "boolean" | "yesno" | "check" => (Kind::Bool, k + 1),
        "list" => of(Kind::List)?,
        "dictionary" => of(Kind::Dict)?,
        x if KEYWORDS.contains(&x) => return Err(dg(ln, format!("`{}` isn't a kind of value.", x), how).hl(x).stop()),
        x => (Kind::Thing(x.to_string()), k + 1),
    })
}
// takes the  as number  parts out of a line, and gives them back by name
fn take(t: &[Tok], ln: usize) -> R<(Vec<Tok>, Vec<(String, Kind)>)> {
    let (mut out, mut said): (Vec<Tok>, Vec<(String, Kind)>) = (Vec::new(), Vec::new());
    let mut k = 0;
    while k < t.len() {
        if w(t, k) == Some("as") && k > 0 {
            if let Some(n) = out.last().and_then(|x| x.id()).map(|n| n.to_lowercase()) {
                let (kind, z) = read(t, k + 1, ln)?;
                said.push((n, kind));
                k = z;
                // a number, then the next one
                if t.get(k).map_or(false, |x| x.id().map_or(false, |n| n != "or")) {
                    out.push(Tok::Sym(","));
                }
                continue;
            }
        }
        out.push(t[k].clone());
        k += 1;
    }
    Ok((out, said))
}
// everything between the commas that aren't inside brackets
fn split(t: &[Tok]) -> Vec<Vec<Tok>> {
    let mut out = vec![Vec::new()];
    for x in t {
        if x.is(",") {
            out.push(Vec::new());
        } else {
            out.last_mut().unwrap().push(x.clone());
        }
    }
    out.into_iter().filter(|p| !p.is_empty()).collect()
}
// has total as number, name as text, can pay amount as number, tip as number gives text, can show
fn face_words(t: &[Tok], ln: usize, face: &mut Face) -> R<()> {
    let mut can = false;
    for p in split(t) {
        let p = match w(&p, 0) {
            Some("has") => { can = false; &p[1..] }
            Some("can") => { can = true; &p[..] }
            _ => &p[..],
        };
        // has total as number can pay amount as number
        let cut = p.iter().skip(1).position(|x| x.id() == Some("can")).map(|k| k + 1);
        let rest = cut.map(|c| p[c..].to_vec());
        let p = &p[..cut.unwrap_or(p.len())];
        if w(p, 0) == Some("can") || can && w(p, 0) != Some("can") {
            // can area gives number, name gives text:   a new one starts once the last one has said what it gives
            let next = face.can.last().map_or(false, |c| c.2.is_some()) && w(p, 0) != Some("can") && w(p, 0).is_some();
            let more = [&[Tok::Id("can".into())][..], p].concat();
            let p = if next { &more[..] } else { p };
            let start = w(p, 0) == Some("can");
            let g = p.iter().position(|x| x.id() == Some("gives"));
            let gives = match g { Some(g) => Some(read(p, g + 1, ln)?.0), None => None };
            let (_, said) = take(&p[..g.unwrap_or(p.len())], ln)?;
            if start {
                let Some(n) = w(p, 1) else { return Err(dg(ln, "Write what it can do after `can`.", "like: can pay amount as number gives text").hl("can").stop()) };
                face.can.push((n.to_lowercase(), said, gives));
            } else if let Some(c) = face.can.last_mut() {
                c.1.extend(said);
                c.2 = gives.or(c.2.take());
            }
        } else if !p.is_empty() {
            let (_, said) = take(p, ln)?;
            if said.is_empty() {
                let n = p[0].show();
                return Err(dg(ln, format!("Say what kind of value `{}` is.", n), format!("like: {} as number", n)).hl(&n).stop());
            }
            face.parts.extend(said);
        }
        if let Some(r) = rest {
            face_words(&r, ln, face)?;
            can = true;
        }
    }
    Ok(())
}

// when get "/orders/:id" id as number      when post "/orders" new as order      when get "/health" return "ok"
fn routes(lines: Vec<(usize, Vec<Tok>)>) -> R<Vec<(usize, Vec<Tok>)>> {
    if !lines.iter().any(|(_, t)| w(t, 0) == Some("when") && t.len() > 2) {
        return Ok(lines);
    }
    let mut out = Vec::with_capacity(lines.len());
    for (ln, mut t) in lines {
        if w(&t, 0) != Some("when") || !matches!(t.get(2), Some(Tok::Str(p) | Tok::Tpl(p)) if p.starts_with('/')) {
            out.push((ln, t));
            continue;
        }
        let (Tok::Str(p) | Tok::Tpl(p)) = &t[2] else { unreachable!() };
        let mut path: Vec<String> = p.split('/').map(|s| match s.strip_prefix(':') {
            Some(n) if !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_') => format!("{{{}}}", n.to_lowercase()),
            _ => s.to_string(),
        }).collect();
        // the answer on the same line
        let mut tail = None;
        if let Some(k) = (3..t.len()).find(|k| w(&t, *k) == Some("return")) {
            tail = Some(t.split_off(k));
            if t.last().map_or(false, |x| x.is(",")) {
                t.pop();
            }
        }
        let mut k = 3;
        while k + 2 < t.len() {
            if w(&t, k + 1) != Some("as") || w(&t, k).is_none() {
                k += 1;
                continue;
            }
            let name = w(&t, k).unwrap().to_lowercase();
            let (kind, end) = match w(&t, k + 2).map(|s| s.to_lowercase()).as_deref() {
                Some("yes") if t.get(k + 3).map_or(false, |x| x.is("/")) => ("yesno".to_string(), k + 5),
                Some("list") if w(&t, k + 3) == Some("of") => ("list".to_string(), k + 5),
                Some(o) => (o.to_string(), k + 3),
                None => return Err(dg(ln, format!("Say what kind `{}` is after `as`.", name), format!("like: {} as number", name)).hl(&name).stop()),
            };
            let end = end.min(t.len());
            if let Some(s) = path.iter_mut().find(|s| **s == format!("{{{}}}", name)) {
                *s = format!("{{{} {}}}", kind, name);
                t.drain(k..end);
                if t.get(k).map_or(false, |x| x.is(",")) {
                    t.remove(k);
                }
            } else {
                t.splice(k..end, [Tok::Id(kind), Tok::Id(name)]);
                k += 2;
            }
        }
        t[2] = Tok::Str(path.join("/"));
        out.push((ln, t));
        if let Some(r) = tail {
            out.push((ln, r));
            out.push((ln, vec![Tok::Id("end".into()), Tok::Id("when".into())]));
        }
    }
    Ok(out)
}
thread_local! { static HIDDEN: std::cell::RefCell<Vec<(String, String)>> = Default::default(); }
// thing account has owner as text, private balance as number or 0
fn hide(lines: &mut [(usize, Vec<Tok>)]) {
    let mut all = Vec::new();
    for (_, t) in lines.iter_mut().filter(|(_, t)| w(t, 0) == Some("thing") && t.iter().any(|x| x.id() == Some("private"))) {
        let Some(n) = w(t, 1).map(|n| n.to_lowercase()) else { continue };
        let mut k = 2;
        while k + 1 < t.len() {
            if w(t, k) == Some("private") && (t[k - 1].is(",") || w(t, k - 1) == Some("has")) && w(t, k + 1).map_or(false, |p| p != "as" && p != "or") {
                all.push((n.clone(), w(t, k + 1).unwrap().to_lowercase()));
                t.remove(k);
            }
            k += 1;
        }
    }
    HIDDEN.with(|h| *h.borrow_mut() = all);
}
// only a thing's own functions can use its private parts
pub fn keep_hidden(things: &[(String, Vec<String>)], defs: &[Func], main: &[St]) -> R<()> {
    let hidden = HIDDEN.with(|h| h.borrow().clone());
    if hidden.is_empty() {
        return Ok(());
    }
    // a part with the same name that another thing doesn't hide can't be told apart here
    let shut = |p: &str| {
        let p = plain(p);
        let who = hidden.iter().find(|h| h.1 == p)?;
        things.iter().filter(|t| t.1.iter().any(|q| plain(q) == p)).all(|t| hidden.iter().any(|h| h.1 == p && h.0 == plain(&t.0)) || KINDS.with(|k| k.borrow().parent.get(plain(&t.0)) == Some(&who.0))).then(|| who.0.clone())
    };
    let no = |ln: usize, thing: String, part: &str| dg(ln, format!("`{}` is a private part of {}, so only its own functions can use it.", plain(part), thing), format!("make a function for it, like:  function {}.see_{} = me.{}", thing, plain(part), plain(part))).hl(plain(part));
    let mut bodies: Vec<(&str, &[St], Option<&Expr>, usize)> = vec![("", main, None, 0)];
    bodies.extend(defs.iter().map(|f| (f.name.split_once('.').map_or("", |x| x.0), &f.body[..], f.one.as_ref(), f.line)));
    for (of, body, one, line) in bodies {
        let mut bad = None;
        let ln = std::cell::Cell::new(line);
        let mut look = |e: &Expr, at: usize| {
            if let Expr::Dot(_, p, None) = e {
                if let Some(t) = shut(p).filter(|t| t != plain(of)) {
                    bad.get_or_insert_with(|| no(at, t, p));
                }
            }
        };
        if let Some(e) = one {
            crate::prove::walk(e, &mut |e| look(e, line));
        }
        let set = std::cell::RefCell::new(None);
        crate::prove::walk_b(body, &mut |st| {
            ln.set(st.line);
            if let S::SetField(_, p, _) = &st.s {
                if let Some(t) = shut(p).filter(|t| t != plain(of)) {
                    set.borrow_mut().get_or_insert_with(|| no(st.line, t, p));
                }
            }
        }, &mut |e, _| look(e, ln.get()));
        if let Some(d) = bad.or(set.into_inner()) {
            return Err(d);
        }
    }
    Ok(())
}
// if it fails "missing"    ...    if it fails "bad price"    ...    if it fails      a part for each kind of problem
fn catches(lines: Vec<(usize, Vec<Tok>)>) -> Vec<(usize, Vec<Tok>)> {
    let fails = |t: &[Tok]| w(t, 0) == Some("if") && w(t, 1) == Some("it") && w(t, 2) == Some("fails");
    if !lines.iter().any(|(_, t)| fails(t) && matches!(t.get(3), Some(Tok::Str(_) | Tok::Num(_)))) {
        return lines;
    }
    let id = |s: &str| Tok::Id(s.to_string());
    let mut out = Vec::with_capacity(lines.len() + 8);
    // for each open try:  has it a part by kind, and one for everything else?
    let mut open: Vec<(bool, bool)> = Vec::new();
    for (ln, t) in lines {
        if w(&t, 0) == Some("try") && t.len() == 1 {
            open.push((false, false));
        } else if fails(&t) && !open.is_empty() {
            let o = open.last_mut().unwrap();
            let kind = match t.get(3) { Some(Tok::Str(s)) => Some(s.clone()), Some(Tok::Num(n)) => Some(format!("{}", n)), _ => None };
            let first = !o.0;
            if let Some(k) = kind {
                if first {
                    out.push((ln, t[..3].to_vec()));
                }
                let test = [id("problem_kind"), Tok::Sym("("), Tok::Sym(")"), Tok::Sym("="), Tok::Str(k)];
                out.push((ln, [if first { vec![id("if")] } else { vec![id("else"), id("if")] }, test.to_vec()].concat()));
                o.0 = true;
                continue;
            }
            if o.0 {
                o.1 = true;
                out.push((ln, vec![id("else")]));
                continue;
            }
        } else if w(&t, 0) == Some("end") && w(&t, 1) == Some("try") {
            if let Some((true, rest)) = open.pop() {
                // a kind nobody named goes on to whoever called this
                if !rest {
                    out.push((ln, vec![id("else")]));
                    out.push((ln, vec![id("fail"), Tok::Sym("("), id("problem"), Tok::Sym(","), id("problem_kind"), Tok::Sym("("), Tok::Sym(")"), Tok::Sym(")")]));
                }
                out.push((ln, vec![id("end"), id("if")]));
            }
        }
        out.push((ln, t));
    }
    out
}
// try  ...  if it fails  ...  always  ...  end try        the last part runs whether it worked or not
fn finals(mut lines: Vec<(usize, Vec<Tok>)>) -> R<Vec<(usize, Vec<Tok>)>> {
    let is_try = |t: &[Tok]| t.len() == 1 && w(t, 0) == Some("try");
    let is_end = |t: &[Tok]| t.len() == 2 && w(t, 0) == Some("end") && w(t, 1) == Some("try");
    let id = |s: &str| Tok::Id(s.to_string());
    // the innermost ones come first, so a try inside another is ready by then
    let mut at = lines.len();
    while at > 0 {
        at -= 1;
        if !is_try(&lines[at].1) {
            continue;
        }
        let (mut deep, mut last, mut end) = (0, None, None);
        for (k, (_, t)) in lines.iter().enumerate().skip(at) {
            if is_try(t) {
                deep += 1;
            } else if is_end(t) {
                deep -= 1;
                if deep == 0 {
                    end = Some(k);
                    break;
                }
            } else if deep == 1 && t.len() == 1 && w(t, 0) == Some("always") {
                last = Some(k);
            }
        }
        let (Some(k), Some(z)) = (last, end) else { continue };
        let ln = lines[k].0;
        if let Some((l, t)) = lines[at..k].iter().find(|(_, t)| t.iter().any(|x| x.id() == Some("return"))) {
            let _ = t;
            return Err(dg(*l, "A `return` in here would skip the `always` part.", "keep the answer in a name, and return it after  end try").hl("return").stop());
        }
        let fails = lines[at..k].iter().any(|(_, t)| w(t, 0) == Some("if") && w(t, 1) == Some("it") && w(t, 2) == Some("fails"));
        let body = lines[at + 1..k].to_vec();
        let after = lines[k + 1..z].to_vec();
        let mut new = vec![lines[at].clone()];
        if fails {
            new.push(lines[at].clone());
            new.extend(body);
            new.push((ln, vec![id("end"), id("try")]));
        } else {
            new.extend(body);
        }
        new.push((ln, vec![id("if"), id("it"), id("fails")]));
        new.push((ln, vec![id("lw_said"), Tok::Sym("="), id("problem")]));
        new.push((ln, vec![id("lw_kind"), Tok::Sym("="), id("problem_kind"), Tok::Sym("("), Tok::Sym(")")]));
        new.extend(after.clone());
        new.push((ln, vec![id("fail"), Tok::Sym("("), id("lw_said"), Tok::Sym(","), id("lw_kind"), Tok::Sym(")")]));
        new.push((ln, vec![id("end"), id("try")]));
        new.extend(after);
        lines.splice(at..z + 1, new);
    }
    Ok(lines)
}
pub fn kinds(lines: Vec<(usize, Vec<Tok>)>) -> R<Vec<(usize, Vec<Tok>)>> {
    let mut lines = catches(finals(routes(lines)?)?);
    hide(&mut lines);
    KINDS.with(|k| *k.borrow_mut() = Kinds::default());
    TOLD.with(|x| x.borrow_mut().clear());
    let used = lines.iter().any(|(_, t)| matches!(w(t, 0), Some("interface")) || w(t, 1) == Some("as") || matches!(w(t, 0), Some("function" | "thing")) && t.iter().any(|x| matches!(x.id(), Some("as" | "gives"))));
    if !used {
        return Ok(lines);
    }
    let mut all = Kinds::default();
    let mut out: Vec<(usize, Vec<Tok>)> = Vec::with_capacity(lines.len());
    // 1. interfaces
    let mut open: Option<(String, Face)> = None;
    for (ln, t) in lines {
        if let Some((name, mut f)) = open.take() {
            if w(&t, 0) == Some("end") {
                if w(&t, 1) != Some("interface") && t.len() > 1 {
                    return Err(dg(ln, format!("This ends something else, but `{}` is still open.", name), "finish it with  end interface").stop());
                }
                all.faces.push((name, f));
            } else {
                face_words(&t, ln, &mut f)?;
                open = Some((name, f));
            }
            out.push((ln, Vec::new()));
            continue;
        }
        if w(&t, 0) == Some("interface") && w(&t, 1).is_some() && !t[1].is("=") {
            let name = w(&t, 1).unwrap().to_lowercase();
            let mut f = Face { line: ln, ..Default::default() };
            if t.len() > 2 {
                if !matches!(w(&t, 2), Some("has" | "can")) {
                    return Err(dg(ln, "An interface says what a thing `has` and what it `can` do.", format!("like: interface {} has total as number, can pay amount as number gives text", name)).hl(&name).stop());
                }
                face_words(&t[2..], ln, &mut f)?;
                all.faces.push((name, f));
            } else {
                open = Some((name, f));
            }
            out.push((ln, Vec::new()));
            continue;
        }
        out.push((ln, t));
    }
    if let Some((name, f)) = open {
        return Err(dg(f.line, format!("The interface `{}` never ends.", name), "add a line with  end interface").stop());
    }
    // 2. what's said about functions, things and variables
    for (ln, t) in out.iter_mut() {
        let ln = *ln;
        match w(t, 0) {
            Some("function") => {
                let dot = t.get(2).map_or(false, |x| x.is("."));
                let Some(eq) = t.iter().position(|x| x.is("=")) else {
                    if t.iter().any(|x| x.id() == Some("gives")) {
                        return Err(dg(ln, "Put `=` at the end of this line, after the kind it gives.", "like: function tax price as number gives number =").stop());
                    }
                    continue;
                };
                let Some(n) = w(t, 1).map(|n| if dot { format!("{}.{}", n.to_lowercase(), w(t, 3).unwrap_or("").to_lowercase()) } else { n.to_lowercase() }) else { continue };
                let from = if dot { 4 } else { 2 };
                if from > eq {
                    continue;
                }
                // (price as number, rate as number)
                let mut head = t[from..eq].to_vec();
                let g = head.iter().position(|x| x.id() == Some("gives")).filter(|g| head.get(g + 1).is_some());
                let mut gives = None;
                if let Some(g) = g {
                    let (k, mut z) = read(&head, g + 1, ln)?;
                    // gives user or nothing
                    if z + 2 == head.len() && w(&head, z) == Some("or") && w(&head, z + 1) == Some("nothing") {
                        if !matches!(k, Kind::Thing(_)) {
                            return Err(dg(ln, format!("Only a thing can be nothing, and this gives {}.", k.say()), "give back an empty one, like \"\" or [], and check for that. Or put it in a thing").hl("nothing").stop());
                        }
                        all.maybe.insert(n.clone());
                        z += 2;
                    }
                    if z != head.len() {
                        return Err(dg(ln, format!("I don't understand `{}` after what this function gives.", head[z].show()), "the kind it gives comes last, like: function tax price as number gives number =").hl(&head[z].show()).stop());
                    }
                    gives = Some(k);
                    head.truncate(g);
                }
                let (head, said) = take(&head, ln)?;
                if said.is_empty() && gives.is_none() {
                    continue;
                }
                let new = [&t[..from], &head, &t[eq..]].concat();
                *t = new;
                TOLD.with(|x| x.borrow_mut().extend(said.iter().map(|i| (n.clone(), plain(&i.0).to_string()))));
                all.functions.insert(n, Said { inputs: said, gives, line: ln });
            }
            Some("thing") => {
                for f in all.faces.iter_mut() {
                    if t.iter().take_while(|x| x.id() != Some("has")).skip(3).any(|x| x.id().map(|x| x.to_lowercase()) == Some(f.0.clone())) {
                        f.1.at.push((w(t, 1).unwrap_or("").to_lowercase(), ln));
                    }
                }
                let Some(n) = w(t, 1).map(|n| n.to_lowercase()) else { continue };
                let has = t.iter().position(|x| x.id() == Some("has")).unwrap_or(t.len());
                // thing invoice is payable, printable has ...      thing boss is a monster and payable has ...
                if w(t, 2) == Some("is") && has > 3 {
                    let mut left: Vec<Tok> = Vec::new();
                    for x in &t[3..has] {
                        match x.id().map(|x| x.to_lowercase()) {
                            Some(x) if all.faces.iter().any(|f| f.0 == x) => all.faces.iter_mut().find(|f| f.0 == x).unwrap().1.by.push(n.clone()),
                            Some(x) if matches!(x.as_str(), "and" | "a" | "an") => {}
                            Some(_) => left.push(x.clone()),
                            None => {}
                        }
                    }
                    if left.len() > 1 {
                        let x = left[1].show();
                        return Err(dg(ln, format!("There's no interface called `{}`.", x), format!("make it first, like:  interface {} has name as text", x)).hl(&x).stop());
                    }
                    if let Some(p) = left.first().and_then(|x| x.id()) {
                        all.parent.insert(n.clone(), p.to_lowercase());
                    }
                    let mid = if left.is_empty() { Vec::new() } else { vec![Tok::Id("is".into()), Tok::Id("a".into()), left[0].clone()] };
                    let new = [&t[..2], &mid, &t[has..]].concat();
                    *t = new;
                }
                let Some(has) = t.iter().position(|x| x.id() == Some("has")) else { continue };
                let (more, said) = take(&t[has + 1..], ln)?;
                if !said.is_empty() {
                    let new = [&t[..has + 1], &more].concat();
                    *t = new;
                    all.parts.insert(n, Said { inputs: said, gives: None, line: ln });
                }
            }
            // cart as list of item = []
            Some(n) if w(t, 1) == Some("as") && t.iter().any(|x| x.is("=")) && !KEYWORDS.contains(&n) => {
                let (k, z) = read(t, 2, ln)?;
                if !t.get(z).map_or(false, |x| x.is("=")) {
                    continue;
                }
                all.vars.push((ln, n.to_lowercase(), k));
                let new = [&t[..1], &t[z..]].concat();
                *t = new;
            }
            _ => {}
        }
    }
    // 3. an interface is a thing that holds one of the things that can do it, and passes everything on
    for (name, f) in &all.faces {
        if f.by.is_empty() {
            continue;
        }
        let mut add = |s: String| -> R<()> { out.push((f.line, lex(&s, f.line)?)); Ok(()) };
        add(format!("thing {} has {}", name, f.by.iter().map(|b| format!("as_{}", b)).collect::<Vec<_>>().join(", ")))?;
        let mut pass = |what: &str, inputs: &[(String, Kind)], call: String, back: bool| -> R<()> {
            add(format!("function {}.{} {} =", name, what, inputs.iter().map(|i| i.0.clone()).collect::<Vec<_>>().join(", ")))?;
            for (k, b) in f.by.iter().enumerate() {
                let does = call.replace('@', &format!("me.as_{}", b));
                match (k + 1 == f.by.len(), back) {
                    (true, true) => add(format!("return {}", does))?,
                    (true, false) => add(does)?,
                    (false, true) => add(format!("if me.as_{} is not nothing, return {}", b, does))?,
                    (false, false) => {
                        add(format!("if me.as_{} is not nothing", b))?;
                        add(does)?;
                        add("return".into())?;
                        add("end if".into())?;
                    }
                }
            }
            add("end function".into())
        };
        for (p, _) in &f.parts {
            pass(p, &[], format!("@.{}", p), true)?;
        }
        for (c, i, g) in &f.can {
            pass(c, i, format!("@.{}({})", c, i.iter().map(|i| i.0.clone()).collect::<Vec<_>>().join(", ")), g.is_some())?;
        }
        if !f.parts.iter().any(|p| p.0 == "text") && !f.can.iter().any(|p| p.0 == "text") {
            pass("text", &[], "text(@)".into(), true)?;
        }
    }
    KINDS.with(|k| *k.borrow_mut() = all);
    Ok(out)
}

// a line without the kinds in it, for whoever only needs the names:  function tax price as number gives number =   ->   function tax price =
pub fn bare(l: &str) -> String {
    let w: Vec<&str> = l.split_inclusive(|c: char| c == ' ' || c == ',').collect();
    let clean = |x: &str| x.trim().trim_matches([',', '(', ')']).to_lowercase();
    let mut out = String::new();
    let mut k = 0;
    while k < w.len() {
        if k > 0 && matches!(clean(w[k]).as_str(), "as" | "gives") && k + 1 < w.len() && !w[k + 1].trim().starts_with('=') {
            k += 1;
            while matches!(clean(w[k]).as_str(), "list" | "dictionary") && w.get(k + 1).map_or(false, |x| clean(x) == "of") && k + 2 < w.len() {
                k += 2;
            }
            // what comes right after the kind stays:  number,   number)
            let last = w[k].trim_end();
            let after: String = last.chars().skip_while(|c| c.is_alphanumeric() || matches!(c, '_' | '/')).collect();
            out = out.trim_end().to_string() + &after + " ";
            k += 1;
            continue;
        }
        if !(w[k] == " " && out.ends_with(' ')) {
            out.push_str(w[k]);
        }
        k += 1;
    }
    out.trim_end().to_string()
}
#[test]
fn bare_lines() {
    assert_eq!(bare("function tax price as number, all as list of item or 2 gives list of number = 5"), "function tax price, all or 2 = 5");
    assert_eq!(bare("thing item has name as text, ok as yes/no or no"), "thing item has name, ok or no");
}
// did the program say what kind this input is?
pub fn says_kind(f: &str, input: &str) -> bool {
    TOLD.with(|x| { let x = x.borrow(); x.contains(&(f.to_string(), plain(input).to_string())) || x.contains(&(no_marks(f), plain(input).to_string())) })
}
