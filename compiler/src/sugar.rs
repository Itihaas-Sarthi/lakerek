// Shorter ways to write things. They're turned into plainer Lakerek before the program is read,
// so everything after this (checking, exe, browser, cloud) works the same for all of them.
//
//   function greet person, times or 2 =     an input with a ready-made value (greet("Sam"), greet("Sam", times = 5))
//   thing boss is a monster has rage        a thing built on another thing
//   choices mood has happy, sad             a fixed set of words: mood.happy, mood.all
//   remember function slow n =              keeps its answers, so the same question is instant
//   give x                                  collects a list to give back
//   at the end, print("bye")                runs when the function (or the program) finishes
//   a, b = b, a      return low, high       more than one value at once
//   x = number(t) or else 0                 what to use if it fails
//   try 3 times                             tries again before giving up
//   must money > 0, "no money"              stops with your message if it isn't true
//   unless tired, run()       n++  n--      loop name, price in prices
use crate::*;
use std::cell::RefCell;

pub type Line = (usize, Vec<Tok>);
pub type Sig = Vec<(String, Option<Vec<Tok>>)>;

thread_local! {
    pub static SIGS: RefCell<HashMap<String, Sig>> = RefCell::new(HashMap::new());
    pub static CHOICES: RefCell<HashMap<String, Vec<String>>> = RefCell::new(HashMap::new());
}

fn w(t: &[Tok], k: usize) -> Option<&str> {
    t.get(k).and_then(|x| x.id())
}
fn step(t: &Tok) -> i32 {
    (t.is("(") || t.is("[") || t.is("[i")) as i32 - (t.is(")") || t.is("]")) as i32
}
// the first place outside brackets where something is true
fn top(t: &[Tok], from: usize, f: impl Fn(usize) -> bool) -> Option<usize> {
    let mut d = 0;
    for k in 0..t.len() {
        d += step(&t[k]);
        if d == 0 && k >= from && f(k) {
            return Some(k);
        }
    }
    None
}
fn comma(t: &[Tok], from: usize) -> Option<usize> {
    top(t, from, |k| t[k].is(","))
}
fn pieces(t: &[Tok]) -> Vec<Vec<Tok>> {
    let (mut out, mut d) = (vec![Vec::new()], 0);
    for x in t {
        d += step(x);
        if d == 0 && x.is(",") {
            out.push(Vec::new());
        } else {
            out.last_mut().unwrap().push(x.clone());
        }
    }
    out
}
fn cat(parts: &[&[Tok]]) -> Vec<Tok> {
    parts.concat()
}
fn is_end(t: &[Tok], what: &str) -> bool {
    t.len() == 2 && w(t, 0) == Some("end") && w(t, 1) == Some(what)
}
// a line that starts with one of these can have an action after its comma
fn one_liner(t: &[Tok]) -> bool {
    matches!(w(t, 0), Some("if" | "loop" | "is" | "otherwise" | "else" | "every"))
}

pub fn sugar(lines: Vec<Line>, raw: &[String]) -> R<Vec<Line>> {
    SIGS.with(|s| s.borrow_mut().clear());
    CHOICES.with(|s| s.borrow_mut().clear());
    // a program that uses one of the new words as its own name keeps it
    let mut own: HashSet<String> = HashSet::new();
    for (_, t) in &lines {
        match w(t, 0) {
            Some("function") => own.extend(t[1..].iter().take_while(|x| !x.is("=")).filter_map(|x| x.id()).map(String::from)),
            Some(n) if t.get(1).map_or(false, |x| x.is("=")) => {
                own.insert(n.to_string());
            }
            _ => {}
        }
    }
    let lines = choices(lines)?;
    let lines = built_on(lines)?;
    let lines = kept(lines)?;
    let lines = short_lines(lines, raw, &own)?;
    let lines = whole_functions(lines, &own)?;
    ready_values(lines)
}

// thing cake has name, price or 5   ->  the 5, for  price
pub enum Ready { Num(f64), Text(String), Bool(bool), List }
pub fn ready(thing: &str, part: &str) -> Option<Ready> {
    SIGS.with(|s| {
        let s = s.borrow();
        let v = s.get(thing)?.iter().find(|p| p.0.eq_ignore_ascii_case(part))?.1.clone()?;
        Some(match v.as_slice() {
            [Tok::Num(n)] => Ready::Num(*n),
            [Tok::Sym("-"), Tok::Num(n)] => Ready::Num(-n),
            [Tok::Str(t)] => Ready::Text(t.clone()),
            [Tok::Tpl(_)] => Ready::Text(String::new()),
            [Tok::Id(w)] if w == "true" || w == "yes" => Ready::Bool(true),
            [Tok::Id(w)] if w == "false" || w == "no" => Ready::Bool(false),
            [Tok::Sym("["), Tok::Sym("]")] => Ready::List,
            _ => return None,
        })
    })
}

// ---- choices mood has happy, sad, angry ----
fn choices(lines: Vec<Line>) -> R<Vec<Line>> {
    let mut out = Vec::with_capacity(lines.len());
    for (ln, t) in lines {
        if w(&t, 0) == Some("choices") && w(&t, 1).is_some() && matches!(w(&t, 2), Some("has" | "are")) {
            let name = w(&t, 1).unwrap().to_string();
            let mut all: Vec<String> = Vec::new();
            for p in pieces(&t[3..]) {
                match p.as_slice() {
                    [Tok::Id(x)] | [Tok::Str(x)] if x != "all" => {
                        let x = x.to_lowercase();
                        if all.contains(&x) {
                            return Err(dg(ln, format!("`{}` is written twice.", x), "write each choice once.").hl(&x).stop());
                        }
                        all.push(x)
                    }
                    _ => return Err(dg(ln, "Write the choices with commas between them.", format!("like: choices {} has red, green, blue", name)).hl(&name).stop()),
                }
            }
            CHOICES.with(|c| c.borrow_mut().insert(name, all));
            continue;
        }
        out.push((ln, t));
    }
    Ok(out)
}
pub fn choice_list(n: &str) -> Option<Vec<String>> {
    CHOICES.with(|c| c.borrow().get(n).cloned())
}

// where a function's lines stop. Needs `end function`, because a bare `end` could belong to anything.
fn function_end(lines: &[Line], at: usize, why: &str) -> R<usize> {
    if !lines[at].1.last().map_or(false, |x| x.is("=")) {
        return Ok(at); // one line
    }
    for (k, (ln, t)) in lines.iter().enumerate().skip(at + 1) {
        if is_end(t, "function") {
            return Ok(k);
        }
        if matches!(w(t, 0), Some("function" | "thing")) {
            return Err(dg(*ln, format!("{} needs the function above this to finish with `end function`.", why), "write  end function  on its last line.").stop());
        }
    }
    Err(dg(lines[at].0, format!("{} needs this function to finish with `end function`.", why), "write  end function  on its last line.").hl("function").stop())
}

// ---- thing boss is a monster has rage ----
fn built_on(mut lines: Vec<Line>) -> R<Vec<Line>> {
    let kids: Vec<(usize, String, String)> = lines
        .iter()
        .enumerate()
        .filter(|(_, (_, t))| w(t, 0) == Some("thing") && w(t, 2) == Some("is"))
        .map(|(k, (_, t))| {
            let p = if matches!(w(t, 3), Some("a" | "an")) { 4 } else { 3 };
            (k, w(t, 1).unwrap_or("").to_string(), w(t, p).unwrap_or("").to_string())
        })
        .collect();
    if kids.is_empty() {
        return Ok(lines);
    }
    let mut left = kids;
    while !left.is_empty() {
        let waiting: Vec<String> = left.iter().map(|x| x.1.clone()).collect();
        let Some(at) = left.iter().position(|x| !waiting.contains(&x.2)) else {
            let (k, n, _) = &left[0];
            return Err(dg(lines[*k].0, format!("`{}` ends up being built on itself.", n), "build it on a thing that stands on its own.").hl(n).stop());
        };
        let (k, name, parent) = left.remove(at);
        let ln = lines[k].0;
        let Some(ph) = lines.iter().find(|(_, t)| w(t, 0) == Some("thing") && w(t, 1) == Some(&parent)).map(|x| x.1.clone()) else {
            return Err(dg(ln, format!("There's no thing called `{}` to build on.", parent), format!("make it first, like:  thing {} has name, health", if parent.is_empty() { "monster" } else { &parent })).hl(if parent.is_empty() { "is" } else { &parent }).stop());
        };
        let t = lines[k].1.clone();
        let mut new = cat(&[&t[..2], &ph[2..]]);
        if let Some(h) = t.iter().position(|x| x.id() == Some("has")) {
            new.push(Tok::Sym(","));
            new.extend(t[h + 1..].iter().cloned());
        }
        lines[k].1 = new;
        // its functions come along too. One that's written again keeps the old one as  me.monster_hit
        let mine: HashSet<String> = lines.iter().filter(|(_, t)| w(t, 0) == Some("function") && w(t, 1) == Some(&name) && t.get(2).map_or(false, |x| x.is("."))).filter_map(|(_, t)| w(t, 3)).map(|x| x.to_lowercase()).collect();
        let theirs: Vec<usize> = (0..lines.len()).filter(|k| w(&lines[*k].1, 0) == Some("function") && w(&lines[*k].1, 1) == Some(&parent) && lines[*k].1.get(2).map_or(false, |x| x.is("."))).collect();
        for f in theirs {
            let e = function_end(&lines, f, "Building a thing on another one")?;
            let mut copy: Vec<Line> = lines[f..=e].to_vec();
            copy[0].1[1] = Tok::Id(name.clone());
            let m = w(&copy[0].1, 3).unwrap_or("").to_lowercase();
            if mine.contains(&m) {
                copy[0].1[3] = Tok::Id(format!("{}_{}", parent, m));
            }
            lines.extend(copy);
        }
    }
    Ok(lines)
}

// ---- remember function fib n = ----
fn kept(lines: Vec<Line>) -> R<Vec<Line>> {
    let mut first: Vec<Line> = Vec::new();
    let mut out: Vec<Line> = Vec::with_capacity(lines.len());
    for (ln, t) in lines {
        if !(w(&t, 0) == Some("remember") && w(&t, 1) == Some("function")) {
            out.push((ln, t));
            continue;
        }
        let Some(name) = w(&t, 2).map(String::from) else { return Err(dg(ln, "A function needs a name.", "like: remember function slow n =").hl("function").stop()) };
        let Some(eq) = top(&t, 3, |k| t[k].is("=")) else { return Err(dg(ln, "Put `=` after the function's name and inputs.", format!("like: remember function {} n =", name)).hl("remember").stop()) };
        let names: Vec<String> = pieces(&t[3..eq]).iter().flat_map(|p| p.iter().take_while(|x| x.id() != Some("or")).filter_map(|x| x.id()).map(String::from).collect::<Vec<_>>()).collect();
        let key = if names.is_empty() { "\"\"".to_string() } else { names.iter().map(|n| format!("text({})", n)).collect::<Vec<_>>().join(" + \"|\" + ") };
        let (box_, work) = (format!("kept_{}", name), format!("{}_fresh", name));
        first.push((ln, lex(&format!("{} = dictionary()", box_), ln)?));
        out.push((ln, t[1..=eq].to_vec()));
        for l in [
            format!("kept_key = {}", key),
            format!("if {} has kept_key, return {}[kept_key]", box_, box_),
            format!("kept_new = {}({})", work, names.join(", ")),
            format!("{}[kept_key] = kept_new", box_),
            "return kept_new".to_string(),
            "end function".to_string(),
        ] {
            out.push((ln, lex(&l, ln)?));
        }
        let mut head = lex(&format!("function {} {} =", work, names.join(", ")), ln)?;
        head.extend(t[eq + 1..].iter().cloned());
        out.push((ln, head));
    }
    first.extend(out);
    Ok(first)
}

// ---- lines that turn into a few plainer lines ----
fn short_lines(lines: Vec<Line>, raw: &[String], own: &HashSet<String>) -> R<Vec<Line>> {
    let mut out: Vec<Line> = Vec::with_capacity(lines.len());
    let mut unless: Vec<bool> = Vec::new(); // the ifs we're inside: true for an unless
    let mut tries: Vec<(bool, usize)> = Vec::new(); // the trys we're inside: (tries again, which line)
    for (ln, t) in lines {
        match (w(&t, 0), w(&t, 1)) {
            (Some("unless"), _) if !own.contains("unless") && t.len() > 1 => {
                let c = comma(&t, 1).filter(|c| c + 1 < t.len());
                let open = lex("if not (", ln)?;
                let cond = &t[1..c.unwrap_or(t.len())];
                let head = cat(&[&open, cond, &[Tok::Sym(")")]]);
                match c {
                    Some(c) => {
                        // the action can be one of the short ways too
                        out.push((ln, head));
                        out.extend(expand(t[c + 1..].to_vec(), ln, raw, own)?.into_iter().map(|l| (ln, l)));
                        out.push((ln, lex("end if", ln)?));
                    }
                    None => {
                        unless.push(true);
                        out.push((ln, head));
                    }
                }
                continue;
            }
            (Some("end"), Some("unless")) if unless.pop().is_some() => {
                out.push((ln, lex("end if", ln)?));
                continue;
            }
            (Some("try"), _) if t.len() > 1 && w(&t, t.len() - 1) == Some("times") => {
                tries.push((true, ln));
                if t.len() == 2 {
                    return Err(dg(ln, "Write how many times to try.", "like: try 3 times").hl("times").stop());
                }
                out.push((ln, cat(&[&lex("loop", ln)?, &t[1..t.len() - 1]])));
                out.push((ln, lex(&format!("try_ok_{} = yes", ln), ln)?));
                out.push((ln, lex("try", ln)?));
                continue;
            }
            (Some("try"), None) if t.len() == 1 => tries.push((false, ln)),
            (Some("if"), Some("it")) if t.len() == 3 && w(&t, 2) == Some("fails") => {
                if let Some((true, from)) = tries.last() {
                    let from = *from;
                    // only the last go gets to the part after `if it fails`
                    let times = out.iter().rev().find(|(l, x)| *l == from && w(x, 0) == Some("loop")).map(|(_, x)| x[1..].to_vec()).unwrap_or_default();
                    out.push((ln, t));
                    out.push((ln, lex(&format!("try_ok_{} = no", from), ln)?));
                    out.push((ln, cat(&[&lex("if count =", ln)?, &times])));
                    continue;
                }
            }
            (Some("end"), Some("try")) => {
                if let Some((true, from)) = tries.pop() {
                    for l in ["end if".to_string(), "end try".to_string(), format!("loopend if try_ok_{}", from), "end loop".to_string()] {
                        out.push((ln, lex(&l, ln)?));
                    }
                    continue;
                }
            }
            _ => {}
        }
        // a short way after a comma:  if x > 3, a, b = b, a     loop 3, n++
        if one_liner(&t) {
            if let Some(c) = comma(&t, 1) {
                let tail = t[c + 1..].to_vec();
                if !tail.is_empty() && !(w(&t, 0) == Some("loop") && w(&t, 4) == Some("in") && t[2].is(",")) {
                    let more = expand(tail.clone(), ln, raw, own)?;
                    if more.len() == 1 {
                        out.push((ln, cat(&[&t[..=c], &more[0]])));
                        continue;
                    }
                    let kind = w(&t, 0).unwrap().to_string();
                    out.push((ln, t[..c].to_vec()));
                    out.extend(more.into_iter().map(|l| (ln, l)));
                    if matches!(kind.as_str(), "if" | "loop" | "every") {
                        out.push((ln, lex(&format!("end {}", kind), ln)?));
                    }
                    continue;
                }
            }
        }
        out.extend(expand(t, ln, raw, own)?.into_iter().map(|l| (ln, l)));
    }
    Ok(out)
}
fn expand(t: Vec<Tok>, ln: usize, raw: &[String], own: &HashSet<String>) -> R<Vec<Vec<Tok>>> {
    let n = t.len();
    let first = w(&t, 0);
    if n == 0 {
        return Ok(vec![t]);
    }
    // n++   lives--   player.score++
    let minus = |x: &Tok| x.is("-") || matches!(x, Tok::Sym("-n"));
    if n > 2 && first.is_some() && ((t[n - 1].is("+") && t[n - 2].is("+")) || (minus(&t[n - 1]) && minus(&t[n - 2]))) {
        let mut x = t[..n - 1].to_vec();
        if minus(&x[n - 2]) {
            x[n - 2] = Tok::Sym("-");
        }
        x.push(Tok::Sym("="));
        x.push(Tok::Num(1.0));
        return Ok(vec![x]);
    }
    // must money > 0, "you need money"
    if first == Some("must") && !own.contains("must") && n > 1 && !t[1].is("=") && !t[1].is("(") {
        let last = top(&t, 1, |k| t[k].is(",") && k + 2 == n && matches!(t[k + 1], Tok::Str(_) | Tok::Tpl(_)));
        let said = match last {
            Some(k) => t[k + 1].clone(),
            None => {
                let l = raw.get(ln - 1).map_or("", |s| s.trim());
                Tok::Str(format!("This has to be true: {}", l.split_once("must ").map_or(l, |x| x.1)))
            }
        };
        let cond = &t[1..last.unwrap_or(n)];
        return Ok(vec![cat(&[&lex("if not (", ln)?, cond, &[Tok::Sym(")"), Tok::Sym(","), Tok::Id("fail".into()), Tok::Sym("("), said, Tok::Sym(")")]])]);
    }
    // loop name, price in prices
    if first == Some("loop") && w(&t, 1).is_some() && t.get(2).map_or(false, |x| x.is(",")) && w(&t, 3).is_some() && w(&t, 4) == Some("in") && n > 5 {
        let (k, v) = (t[1].clone(), t[3].clone());
        let c = comma(&t, 5);
        let over = &t[5..c.unwrap_or(n)];
        let mut out = Vec::new();
        let from = if over.len() == 1 && over[0].id().is_some() {
            over[0].clone()
        } else {
            let name = Tok::Id(format!("pairs_{}", ln));
            out.push(cat(&[&[name.clone(), Tok::Sym("=")], over]));
            name
        };
        out.push(cat(&[&[Tok::Id("loop".into()), k.clone(), Tok::Id("in".into()), Tok::Id("keys".into()), Tok::Sym("("), from.clone(), Tok::Sym(")")]]));
        out.push(vec![v, Tok::Sym("="), from, Tok::Sym("[i"), k, Tok::Sym("]")]);
        if let Some(c) = c {
            out.extend(expand(t[c + 1..].to_vec(), ln, raw, own)?);
            out.push(lex("end loop", ln)?);
        }
        return Ok(out);
    }
    let eq = top(&t, 1, |k| t[k].is("="));
    let plain_start = first.is_some() && !matches!(first, Some("if" | "loop" | "is" | "otherwise" | "else" | "every" | "function" | "thing" | "fixed" | "check" | "end" | "when" | "import" | "expect" | "test"));
    // x = number(t) or else 0          return load(f) or else "nothing"
    let alt = top(&t, 1, |k| t[k].id() == Some("or") && w(&t, k + 1) == Some("else"));
    if let (Some(a), true) = (alt, plain_start) {
        let ret = first == Some("return");
        let from = if ret { Some(0) } else { eq.filter(|e| *e < a) };
        if let Some(e) = from {
            if a + 2 >= n {
                return Err(dg(ln, "Write what to use instead after `or else`.", "like: age = number(answer) or else 0").hl("else"));
            }
            let head = if ret { lex(&format!("else_{} =", ln), ln)? } else { t[..=e].to_vec() };
            let mut out = vec![lex("try", ln)?, cat(&[&head, &t[e + 1..a]]), lex("if it fails", ln)?];
            out.extend(expand(cat(&[&head, &t[a + 2..]]), ln, raw, own)?);
            out.push(lex("end try", ln)?);
            if ret {
                out.push(lex(&format!("return else_{}", ln), ln)?);
            }
            return Ok(out);
        }
    }
    // return low, high
    if first == Some("return") && comma(&t, 1).is_some() && !t[1].is(",") {
        return Ok(vec![cat(&[&[t[0].clone(), Tok::Sym("[")], &t[1..], &[Tok::Sym("]")]])]);
    }
    // a, b = b, a       first, last = split(name, " ")
    if let Some(e) = eq {
        let names = pieces(&t[..e]);
        let simple = |p: &Vec<Tok>| p.first().map_or(false, |x| x.id().is_some()) && !p.is_empty() && !p.iter().any(|x| matches!(x, Tok::Str(_) | Tok::Tpl(_)) && p.len() == 1);
        if names.len() > 1 && plain_start && names.iter().all(simple) && names.iter().all(|p| p.len() == 1 || p[1].is(".") || p[1].is("[i")) {
            let vals = pieces(&t[e + 1..]);
            let mut out = Vec::new();
            let put = |p: &[Tok], v: Vec<Tok>| cat(&[p, &[Tok::Sym("=")], &v]);
            if vals.len() == names.len() {
                for (i, v) in vals.into_iter().enumerate() {
                    out.push(put(&lex(&format!("apart_{}_{}", ln, i + 1), ln)?, v));
                }
                for (i, p) in names.iter().enumerate() {
                    out.push(put(p, lex(&format!("apart_{}_{}", ln, i + 1), ln)?));
                }
            } else if vals.len() == 1 {
                let all = format!("apart_{}", ln);
                out.push(put(&lex(&all, ln)?, vals.into_iter().next().unwrap()));
                for (i, p) in names.iter().enumerate() {
                    out.push(put(p, lex(&format!("{}[{}]", all, i + 1), ln)?));
                }
            } else {
                return Err(dg(ln, format!("There are {} names but {} values.", names.len(), vals.len()), "write one value for each name, like: a, b = 1, 2").hl("="));
            }
            return Ok(out);
        }
    }
    Ok(vec![t])
}

// ---- give, and at the end: these change the whole function ----
fn whole_functions(mut lines: Vec<Line>, own: &HashSet<String>) -> R<Vec<Line>> {
    let is_give = |t: &[Tok], k: usize| t[k].id() == Some("give") && k + 1 < t.len() && !["=", "(", ".", "[i", "+", "-", ","].iter().any(|s| t[k + 1].is(s));
    let later = |t: &[Tok]| t.len() > 4 && w(t, 0) == Some("at") && w(t, 1) == Some("the") && w(t, 2) == Some("end") && t[3].is(",");
    let spot = |t: &[Tok]| -> Option<usize> {
        // where an action starts on this line
        if t.is_empty() { None } else if one_liner(t) { comma(t, 1).map(|c| c + 1).filter(|c| *c < t.len()) } else { Some(0) }
    };
    let mut k = 0;
    while k < lines.len() {
        if w(&lines[k].1, 0) != Some("function") {
            k += 1;
            continue;
        }
        let one = !lines[k].1.last().map_or(false, |x| x.is("="));
        let e = if one { k } else { lines.iter().enumerate().skip(k + 1).find(|(_, (_, t))| is_end(t, "function") || matches!(w(t, 0), Some("function" | "thing"))).map_or(lines.len(), |x| x.0) };
        let gives = !own.contains("give") && !one && lines[k + 1..e.min(lines.len())].iter().any(|(_, t)| spot(t).map_or(false, |s| is_give(t, s)));
        let lates = !one && lines[k + 1..e.min(lines.len())].iter().any(|(_, t)| later(t));
        if !gives && !lates {
            k = if one { k + 1 } else { e.max(k + 1) };
            continue;
        }
        let e = function_end(&lines, k, if gives { "`give`" } else { "`at the end`" })?;
        let head = lines[k].0;
        let mut body: Vec<Line> = Vec::new();
        let mut lateness: Vec<(usize, Vec<Tok>)> = Vec::new();
        let bag = format!("given_{}", head);
        for (ln, t) in lines[k + 1..e].iter().cloned() {
            if later(&t) {
                body.push((ln, lex(&format!("late_{} = yes", ln), ln)?));
                lateness.push((ln, t[4..].to_vec()));
                continue;
            }
            match spot(&t) {
                Some(s) if gives && is_give(&t, s) => {
                    let end = lex(&format!("to {}", bag), ln)?;
                    body.push((ln, cat(&[&t[..s], &[Tok::Id("add".into())], &t[s + 1..], &end])));
                }
                Some(s) if gives && t[s].id() == Some("return") => {
                    if s + 1 < t.len() {
                        return Err(dg(ln, "A function that uses `give` hands back everything it gave, as a list.", "write `return` on its own to stop early.").hl("return"));
                    }
                    body.push((ln, cat(&[&t, &lex(&bag, ln)?])));
                }
                _ => body.push((ln, t)),
            }
        }
        let end_ln = lines[e].0;
        if gives {
            body.insert(0, (head, lex(&format!("{} = []", bag), head)?));
            body.push((end_ln, lex(&format!("return {}", bag), end_ln)?));
        }
        if !lateness.is_empty() {
            let run = |ln: usize| -> R<Vec<Line>> {
                let mut v = Vec::new();
                for (l, what) in lateness.iter().rev() {
                    v.push((*l, cat(&[&lex(&format!("if late_{},", l), ln)?, what])));
                }
                Ok(v)
            };
            let mut new: Vec<Line> = Vec::new();
            for (l, _) in &lateness {
                new.push((*l, lex(&format!("late_{} = no", l), *l)?));
            }
            let mut ended = false;
            for (ln, t) in body {
                ended = false;
                match spot(&t) {
                    Some(s) if t[s].id() == Some("return") => {
                        if s > 0 {
                            new.push((ln, t[..s - 1].to_vec()));
                        }
                        let val = &t[s + 1..];
                        if !val.is_empty() {
                            new.push((ln, cat(&[&lex(&format!("last_{} =", ln), ln)?, val])));
                        }
                        new.extend(run(ln)?);
                        new.push((ln, if val.is_empty() { lex("return", ln)? } else { lex(&format!("return last_{}", ln), ln)? }));
                        if s > 0 && matches!(w(&t, 0), Some("if" | "loop" | "every")) {
                            new.push((ln, lex(&format!("end {}", w(&t, 0).unwrap()), ln)?));
                        }
                        ended = s == 0;
                    }
                    _ => new.push((ln, t)),
                }
            }
            if !ended {
                new.extend(run(end_ln)?);
            }
            body = new;
        }
        let n = body.len();
        lines.splice(k + 1..e, body);
        k += n + 2;
    }
    // the main program's own `at the end` lines run after its last line
    let (mut inside, mut late) = (false, Vec::new());
    for (ln, t) in lines.iter_mut() {
        if w(t, 0) == Some("function") && t.last().map_or(false, |x| x.is("=")) {
            inside = true;
        } else if is_end(t, "function") {
            inside = false;
        } else if !inside && later(t) {
            late.push((*ln, t[4..].to_vec()));
            *t = lex(&format!("late_{} = yes", ln), *ln)?;
        }
    }
    let mut first = Vec::new();
    for (l, _) in &late {
        first.push((*l, lex(&format!("late_{} = no", l), *l)?));
    }
    first.extend(lines);
    for (l, what) in late.into_iter().rev() {
        first.push((l, cat(&[&lex(&format!("if late_{},", l), l)?, &what])));
    }
    Ok(first)
}

// ---- inputs and parts with a ready-made value: times or 2 ----
fn ready_values(mut lines: Vec<Line>) -> R<Vec<Line>> {
    for (ln, t) in lines.iter_mut() {
        let ln = *ln;
        let (name, from, to) = match w(t, 0) {
            Some("function") => {
                let m = t.get(2).map_or(false, |x| x.is("."));
                let Some(a) = w(t, 1) else { continue };
                let name = if m { format!("{}.{}", a, w(t, 3).unwrap_or("").to_lowercase()) } else { a.to_string() };
                let Some(eq) = top(t, 2, |k| t[k].is("=")) else { continue };
                (name, if m { 4 } else { 2 }, eq)
            }
            Some("thing") if w(t, 2) == Some("has") => (w(t, 1).unwrap_or("").to_string(), 3, t.len()),
            _ => continue,
        };
        if from > to {
            continue;
        }
        let mut sig: Sig = Vec::new();
        let mut keep: Vec<Tok> = Vec::new();
        for p in pieces(&t[from..to]) {
            let or = p.iter().position(|x| x.id() == Some("or"));
            let before = &p[..or.unwrap_or(p.len())];
            for (i, x) in before.iter().enumerate() {
                if let Tok::Id(n) = x {
                    let val = or.filter(|_| i + 1 == before.len()).map(|o| p[o + 1..].to_vec());
                    if val.as_ref().map_or(false, |v| v.is_empty()) {
                        return Err(dg(ln, format!("Write the ready-made value for `{}` after `or`.", n), format!("like: {} or 2", n)).hl("or").stop());
                    }
                    if val.is_none() && sig.iter().any(|s| s.1.is_some()) && w(t, 0) == Some("function") {
                        return Err(dg(ln, format!("`{}` has no ready-made value, so it has to come before the inputs that do.", n), "put the inputs with `or` last.").hl(n).stop());
                    }
                    sig.push((n.clone(), val));
                }
            }
            if !keep.is_empty() {
                keep.push(Tok::Sym(","));
            }
            keep.extend(before.iter().cloned());
        }
        let new = cat(&[&t[..from], &keep, &t[to..]]);
        *t = new;
        SIGS.with(|s| s.borrow_mut().insert(name, sig));
    }
    Ok(lines)
}

// the inputs a function or thing takes. A thing's function is only known by its own name here (hero.hit),
// so things that share that name have to agree.
pub fn sig_of(n: &str, dot: bool) -> Option<Sig> {
    SIGS.with(|s| {
        let s = s.borrow();
        if !dot {
            return s.get(n).cloned();
        }
        let end = format!(".{}", n.to_lowercase());
        let mut all = s.iter().filter(|(k, _)| k.ends_with(&end)).map(|x| x.1);
        let one = all.next()?;
        if all.all(|o| format!("{:?}", o) == format!("{:?}", one)) { Some(one.clone()) } else { None }
    })
}

// ---- loop 10 down: count goes 10, 9, 8 ... ----
pub fn swap_count(body: &mut [St], with: &Expr) {
    for st in body {
        in_line(&mut st.s, with);
    }
}
fn in_line(s: &mut S, with: &Expr) {
    match s {
        S::Assign(_, e) | S::Do(e) | S::Add(e, _) | S::Remove(e, _) | S::SetField(_, _, e) | S::Start(e) | S::Expect(e) | S::Needs(e) | S::Promise(e) | S::Always(e) | S::Prove(e) | S::Shrinks(e) => in_expr(e, with),
        S::SetItem(_, a, c) => {
            in_expr(a, with);
            in_expr(c, with);
        }
        S::Break(Some(e)) | S::Skip(Some(e)) | S::Return(Some(e)) => in_expr(e, with),
        S::If(arms, els) => {
            for a in arms {
                in_expr(&mut a.1, with);
                swap_count(&mut a.2, with);
            }
            if let Some(e) = els {
                swap_count(e, with);
            }
        }
        S::Loop(Some(e), _) => in_expr(e, with), // the loop inside has its own count
        S::Try(a, c) => {
            swap_count(a, with);
            swap_count(c, with);
        }
        S::Ui(u, b) => {
            for e in &mut u.args {
                in_expr(e, with);
            }
            swap_count(b, with);
        }
        _ => {}
    }
}
fn in_expr(e: &mut Expr, with: &Expr) {
    match e {
        Expr::Var(n) if n == "count" => *e = with.clone(),
        Expr::Bin(_, a, c) | Expr::Index(a, c) | Expr::Quant(_, a, c) => {
            in_expr(a, with);
            in_expr(c, with);
        }
        Expr::Not(a) | Expr::Neg(a) => in_expr(a, with),
        Expr::Call(_, v) => v.iter_mut().for_each(|x| in_expr(x, with)),
        Expr::Dot(a, _, v) => {
            in_expr(a, with);
            v.iter_mut().flatten().for_each(|x| in_expr(x, with));
        }
        _ => {}
    }
}
