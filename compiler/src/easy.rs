// Two small steps between reading the words and working out what they mean:
// lists and inputs written over many lines, and `if` lines written the way people say them.
use crate::*;

fn step(t: &[Tok]) -> i32 {
    t.iter().map(|x| (x.is("(") || x.is("[") || x.is("[i")) as i32 - (x.is(")") || x.is("]")) as i32).sum()
}

// Lines that carry on from the one above, because a bracket is still open:
//   scores = [
//     4, 8,
//     15
//   ]
// Gives back the first and the last line of each one (counted from 0).
fn carried(lines: &[(usize, Vec<Tok>)]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let mut open = step(&lines[i].1);
        let mut j = i;
        // function price_of order as order,
        //     rate as number gives number =
        if open == 0 && matches!(lines[i].1.first().and_then(|x| x.id()), Some("function" | "thing" | "interface" | "when")) {
            while lines[j].1.last().map_or(false, |x| x.is(",")) && lines.get(j + 1).map_or(false, |l| step(&l.1) == 0 && l.1.first().and_then(|x| x.id()).map_or(false, |w| !matches!(w, "end" | "function" | "thing" | "return" | "if" | "loop"))) {
                j += 1;
            }
        }
        while open > 0 && j + 1 < lines.len() {
            let t = &lines[j + 1].1;
            let first = t.first().and_then(|x| x.id()).unwrap_or("");
            // a new instruction here means the bracket was simply forgotten
            let new = matches!(first, "end" | "else" | "loop" | "function" | "thing" | "return" | "when" | "check" | "import" | "test" | "page" | "try" | "loopend" | "skip" | "print")
                || (first == "if" && !t.iter().any(|x| x.id() == Some("then")))
                || t.get(1).map_or(false, |x| x.is("=")) && !lines[i].1.iter().chain(t).any(|x| x.is("(") || x.is(")"));
            if new {
                break;
            }
            open += step(t);
            j += 1;
        }
        if j > i && open == 0 {
            out.push((i, j));
            i = j;
        }
        i += 1;
    }
    out
}
thread_local! { static OWN_CONTAINS: std::cell::Cell<bool> = std::cell::Cell::new(false); }
// does the program have its own function called contains?
pub fn own_words(src: &str) {
    OWN_CONTAINS.with(|o| o.set(src.lines().any(|l| l.trim_start().strip_prefix("function ").map_or(false, |r| matches!(r.split(' ').next(), Some("contains" | "includes"))))));
}
pub fn join(lines: &mut [(usize, Vec<Tok>)]) {
    for (a, z) in carried(lines) {
        for k in a + 1..=z {
            let more = std::mem::take(&mut lines[k].1);
            lines[a].1.extend(more);
        }
    }
}
// where the value that starts at `from` ends:  prices   s.marks   grid[2]   split(line, ",")   (a + b)
pub fn value_end(t: &[Tok], from: usize) -> Option<usize> {
    let shut = |k: usize| {
        let mut d = 0;
        (k..t.len()).find(|i| {
            d += step(&t[*i..*i + 1]);
            d == 0
        })
    };
    let mut k = match t.get(from)? {
        Tok::Id(_) | Tok::Num(_) | Tok::Str(_) | Tok::Tpl(_) => from + 1,
        x if x.is("(") || x.is("[") => shut(from)? + 1,
        _ => return None,
    };
    loop {
        match t.get(k) {
            Some(x) if x.is(".") && matches!(t.get(k + 1), Some(Tok::Id(_))) => k += 2,
            Some(x) if x.is("(") && matches!(t[k - 1], Tok::Id(_)) || x.is("[i") => k = shut(k)? + 1,
            _ => return Some(k),
        }
    }
}
// first 3 letters of name     line split by ","     names joined with " and "     sort counts by value down
fn phrases_of(t: &mut Vec<Tok>) {
    let id = |s: &str| Tok::Id(s.to_string());
    // contains(email, "@")  is  (email contains "@")
    let mut k = 0;
    while k + 3 < t.len() && !OWN_CONTAINS.with(|o| o.get()) {
        if matches!(t[k].id(), Some("contains" | "includes")) && t[k + 1].is("(") && (k == 0 || matches!(t[k - 1], Tok::Sym(_)) && !t[k - 1].is(".") && !t[k - 1].is(")") && !t[k - 1].is("]") || matches!(t[k - 1].id(), Some("if" | "not" | "and" | "or" | "return" | "while" | "until" | "unless" | "expect"))) {
            let mut d = 0;
            let inside = (k + 1..t.len()).find(|i| { d += step(&t[*i..*i + 1]); d == 0 });
            let mut d = 0;
            let comma = (k + 1..t.len()).find(|i| { d += step(&t[*i..*i + 1]); d == 1 && t[*i].is(",") || d == 0 }).filter(|i| t[*i].is(","));
            if let (Some(z), Some(c)) = (inside, comma) {
                let (a, b) = (t[k + 2..c].to_vec(), t[c + 1..z].to_vec());
                t.splice(k..z + 1, [&[Tok::Sym("("), Tok::Sym("(")][..], &a, &[Tok::Sym(")"), id("contains"), Tok::Sym("(")], &b, &[Tok::Sym(")"), Tok::Sym(")")]].concat());
            }
        }
        k += 1;
    }
    let mut i = 1;
    while i < t.len() {
        let w = |k: usize| t.get(k).and_then(|x| x.id());
        // first 3 letters of name  is  first 3 of name
        if i > 1 && w(i + 1) == Some("of") && matches!(w(i - 2), Some("first" | "last")) && matches!(t[i - 1], Tok::Num(_) | Tok::Id(_)) {
            if let Some(what) = w(i).filter(|x| matches!(*x, "letters" | "characters" | "chars" | "words" | "lines" | "things" | "items" | "ones" | "numbers")) {
                let (what, from) = (what.to_string(), i + 2);
                if matches!(what.as_str(), "words" | "lines") {
                    if let Some(z) = value_end(t, from) {
                        let all = t[from..z].to_vec();
                        let cut = if what == "words" { [&[id("split"), Tok::Sym("("), id("trim"), Tok::Sym("(")][..], &all, &[Tok::Sym(")"), Tok::Sym(","), Tok::Str(" ".into()), Tok::Sym(")")]].concat() } else { [&[id("split"), Tok::Sym("(")][..], &all, &[Tok::Sym(","), Tok::Str("\n".into()), Tok::Sym(")")]].concat() };
                        t.splice(from..z, cut);
                    }
                }
                t.remove(i);
                continue;
            }
        }
        // line split by ","     names joined with ", "
        let how = match (w(i), w(i + 1)) {
            (Some("split"), Some("by" | "at" | "on")) => Some("split"),
            (Some("joined"), Some("with" | "by")) => Some("join"),
            _ => None,
        };
        if let Some(f) = how {
            let start = (0..i).rev().find(|k| *k == 0 || value_end(t, *k) == Some(i) && !t[*k - 1].is(".") && !(t[*k].is("(") && matches!(t[*k - 1], Tok::Id(_)))).filter(|k| value_end(t, *k) == Some(i));
            if let (Some(a), Some(z)) = (start, value_end(t, i + 2)) {
                let new = [&[id(f), Tok::Sym("(")][..], &t[a..i], &[Tok::Sym(",")], &t[i + 2..z], &[Tok::Sym(")")]].concat();
                t.splice(a..z, new);
                i = a + 1;
                continue;
            }
        }
        i += 1;
    }
    // sort counts by value down
    let Some(s) = t.iter().position(|x| x.id() == Some("sort")) else { return };
    let Some(z) = value_end(t, s + 1) else { return };
    let w = |k: usize| t.get(k).and_then(|x| x.id());
    // print(sort orders by total down)    the parts of things, where a value goes
    if s > 0 && !t[s - 1].is(".") && w(z) == Some("by") && w(z + 1).map_or(false, |p| !matches!(p, "value" | "key" | "values" | "keys" | "item")) && matches!(t[s - 1], Tok::Sym(_)) {
        let down = matches!(w(z + 2), Some("down" | "descending" | "backwards"));
        let end = z + 2 + (down || matches!(w(z + 2), Some("up" | "ascending"))) as usize;
        if t.get(end).map_or(true, |x| x.is(",") || x.is(")")) {
            let (all, part) = (t[s + 1..z].to_vec(), t[z + 1].clone());
            let mut new = [&[id("sort"), Tok::Sym("(")][..], &all, &[Tok::Sym(","), id("item"), Tok::Sym("."), part, Tok::Sym(")")]].concat();
            if down {
                new = [&[id("flipped"), Tok::Sym("(")][..], &new, &[Tok::Sym(")")]].concat();
            }
            t.splice(s..end, new);
        }
        return;
    }
    if t[s + 1].is("(") || w(z) != Some("by") || !matches!(w(z + 1), Some("value" | "key" | "values" | "keys")) {
        return;
    }
    let down = matches!(w(z + 2), Some("down" | "descending" | "backwards"));
    let end = z + 2 + (down || matches!(w(z + 2), Some("up" | "ascending"))) as usize;
    if t.get(end).map_or(false, |x| !x.is(",") && !x.is(")")) {
        return;
    }
    let all = t[s + 1..z].to_vec();
    let mut new = [&[id(if w(z + 1).unwrap().starts_with('v') { "sort_by_value" } else { "sort_by_key" }), Tok::Sym("(")][..], &all, &[Tok::Sym(","), id(if down { "yes" } else { "no" }), Tok::Sym(")")]].concat();
    if s == 0 {
        new = [&all[..], &[Tok::Sym("=")], &new].concat();
    }
    t.splice(s..end, new);
}
// sum of prices     first 3 of words     18% of total
fn said_of(t: &mut Vec<Tok>) {
    let mut i = t.len();
    while i > 1 {
        i -= 1;
        if t[i].id() != Some("of") || t.get(i + 1).map_or(true, |x| x.is("=") || x.is(".") || x.is("(") && false) {
            continue;
        }
        let from = i + 1 + (t.get(i + 1).and_then(|x| x.id()) == Some("the") && matches!(t.get(i + 2), Some(Tok::Id(_)))) as usize;
        let Some(z) = value_end(t, from) else { continue };
        let what = t[from..z].to_vec();
        let call = |f: &str, more: &[Tok]| [&[Tok::Id(f.into()), Tok::Sym("(")][..], &what, more, &[Tok::Sym(")")]].concat();
        let word = |k: usize| t.get(k).and_then(|x| x.id());
        // 18% of total   rate% of total
        if t[i - 1].is("%") && i > 1 && (matches!(t[i - 2], Tok::Num(_) | Tok::Id(_))) {
            let new = [&[Tok::Sym("("), t[i - 2].clone(), Tok::Sym("/"), Tok::Num(100.0), Tok::Sym("*")][..], &what, &[Tok::Sym(")")]].concat();
            t.splice(i - 2..z, new);
            i -= 1;
            continue;
        }
        // first letter of word     day name of date
        if let (Some(a), Some(b), true) = (word(i.wrapping_sub(2)), word(i - 1), i > 1) {
            let both = format!("{}_{}", a, b);
            if lib_words().iter().any(|w| w.name == both && !w.like.is_empty() && w.code[0].split(" =").next().unwrap_or("").split(' ').count() == 3) {
                let new = call(&both, &[]);
                t.splice(i - 2..z, new);
                i -= 1;
                continue;
            }
        }
        // first 3 of words
        if i > 1 && matches!(t[i - 1], Tok::Num(_) | Tok::Id(_)) && matches!(word(i - 2), Some("first" | "last")) {
            let f = if word(i - 2) == Some("first") { "first_few" } else { "last_few" };
            let new = call(f, &[Tok::Sym(","), t[i - 1].clone()]);
            t.splice(i - 2..z, new);
            i -= 1;
            continue;
        }
        let after_dot = i > 1 && t[i - 2].is(".");
        let Some(f) = word(i - 1).filter(|_| !after_dot) else { continue };
        let f = match f {
            "max" | "maximum" | "highest" | "largest" => "biggest",
            "min" | "minimum" | "lowest" => "smallest",
            "total" => "sum",
            "mean" => "average",
            "size" | "count" => "length",
            "text" | "of" | "item" => continue,
            f if builtin(f) == Some(1) || lib_words().iter().any(|w| w.name == f && !w.like.is_empty() && w.code[0].split(" =").next().unwrap_or("").split(' ').count() == 3) => f,
            _ => continue,
        };
        // sum of total in orders
        if let ("sum" | "average" | "biggest" | "smallest", true, Some(part), Some("in")) = (f, z == from + 1, t[from].id().map(String::from), t.get(z).and_then(|x| x.id())) {
            if let Some(end) = value_end(t, z + 1) {
                let list = t[z + 1..end].to_vec();
                let new = [&[Tok::Id(f.into()), Tok::Sym("("), Tok::Id("each".into()), Tok::Sym("(")][..], &list, &[Tok::Sym(","), Tok::Id("item".into()), Tok::Sym("."), Tok::Id(part), Tok::Sym(")"), Tok::Sym(")")]].concat();
                t.splice(i - 1..end, new);
                continue;
            }
        }
        let new = call(f, &[]);
        t.splice(i - 1..z, new);
    }
}
// an `item` that isn't inside an  only(...)  or  each(...)  of its own
fn loose_item(t: &[Tok]) -> bool {
    let mut i = 0;
    while i < t.len() {
        if matches!(t[i].id(), Some("only" | "each" | "any" | "all")) && t.get(i + 1).map_or(false, |x| x.is("(")) {
            i = (i + 1..t.len()).find(|k| step(&t[i + 1..*k + 1]) == 0).unwrap_or(t.len());
        } else if t[i].id() == Some("item") {
            return true;
        }
        i += 1;
    }
    false
}
// sum(orders, item.price)      biggest(students, item.mark)  is the student with the best mark
fn by_part(t: &mut Vec<Tok>) {
    let mut i = 0;
    while i + 4 < t.len() {
        let f = t[i].id().unwrap_or("").to_string();
        if matches!(f.as_str(), "sum" | "average" | "biggest" | "smallest") && t[i + 1].is("(") && (i == 0 || !t[i - 1].is(".")) {
            let z = (i + 1..t.len()).find(|k| step(&t[i + 1..*k + 1]) == 0);
            let c = z.and_then(|z| (i + 2..z).find(|k| t[*k].is(",") && step(&t[i + 2..*k]) == 0));
            if let (Some(z), Some(c)) = (z, c) {
                if t[c + 1..z].iter().any(|x| x.id() == Some("item")) && !loose_item(&t[i + 2..c]) {
                    let word = |s: &str| Tok::Id(s.to_string());
                    let all = t[i + 2..c].to_vec();
                    let made = [&[word("each"), Tok::Sym("(")][..], &t[i + 2..z], &[Tok::Sym(")")]].concat();
                    let new = if f == "sum" || f == "average" {
                        [&[word(&f), Tok::Sym("(")][..], &made, &[Tok::Sym(")")]].concat()
                    } else {
                        [&all[..], &[Tok::Sym("[i"), word(&format!("{}_place", f)), Tok::Sym("(")], &made, &[Tok::Sym(")"), Tok::Sym("]")]].concat()
                    };
                    t.splice(i..z + 1, new);
                }
            }
        }
        i += 1;
    }
}
// "the best is {biggest(people, item.age).name}":  the same short ways inside { }, when they turn into another easy word
pub fn in_text(s: &mut String, ln: usize) {
    if ![" of ", "item", " joined with ", " split by ", "sort ", " replaced by ", " rounded to ", "empty ", "random number"].iter().any(|w| s.contains(w)) {
        return;
    }
    let mut out = String::new();
    let mut rest = s.as_str();
    while let Some((a, len)) = rest.find('{').and_then(|a| plain::hole(&rest[a..]).map(|z| (a, z))) {
        out.push_str(&rest[..=a]);
        let inner = &rest[a + 1..a + len];
        out.push_str(&told(inner, ln).unwrap_or_else(|| inner.to_string()));
        out.push('}');
        rest = &rest[a + len + 1..];
    }
    out.push_str(rest);
    *s = out;
}
fn told(inner: &str, ln: usize) -> Option<String> {
    let (value, look) = match inner.rsplit_once(':') { Some((v, f)) if text_look(f) => (v, &inner[v.len()..]), _ => (inner, "") };
    let raw = lex_raw(value, ln).ok()?;
    let was = raw.clone();
    let mut raw = raw;
    plain::said(&mut raw);
    // it's a value here, never a line of its own:  {sort prices by value}
    let mut t = [&[Tok::Sym("(")][..], &raw, &[Tok::Sym(")")]].concat();
    phrases_of(&mut t);
    t.remove(0);
    t.pop();
    said_of(&mut t);
    by_part(&mut t);
    if t == was {
        return None;
    }
    let mut out = String::new();
    for x in &t {
        match x {
            Tok::Id(n) => out.push_str(&format!(" {}", n)),
            Tok::Num(n) => out.push_str(&format!(" {}", n)),
            Tok::Str(s) if !s.contains(['"', '\\', '\n', '{', '}']) => out.push_str(&format!(" \"{}\"", s)),
            Tok::Sym("[i") => out.push('['),
            Tok::Sym("-n") => out.push_str(" -"),
            Tok::Sym(s @ ("." | "(" | ")")) => out.push_str(s),
            Tok::Sym(s) => out.push_str(&format!(" {}", s)),
            _ => return None,
        }
    }
    Some(format!("{}{}", out.trim().replace(". ", "."), look))
}
// nums = 1 to 5     loop n in 1 to 5     [1 to 5]
fn lists_of_numbers(t: &mut Vec<Tok>) {
    let word = |t: &[Tok], k: usize| t.get(k).and_then(|x| x.id()).map(String::from);
    let to = |t: &[Tok], from: usize, z: usize| {
        let mut d = 0;
        (from + 1..z).find(|i| {
            d += step(&t[*i..*i + 1]);
            d == 0 && t[*i].id() == Some("to") && *i + 1 < z
        })
    };
    let made = |t: &[Tok], a: usize, k: usize, z: usize| [&[Tok::Id("numbers_between".into()), Tok::Sym("(")][..], &t[a..k], &[Tok::Sym(",")], &t[k + 1..z], &[Tok::Sym(")")]].concat();
    // a list with only that in it. names[1 to 3] is something else
    let mut i = 0;
    while i < t.len() {
        if t[i].is("[") && !matches!(t[i], Tok::Sym("[i")) && t.get(i + 1).map_or(false, |x| matches!(x, Tok::Num(_) | Tok::Id(_)) && x.id() != Some("to")) && (i == 0 || !matches!(t[i - 1], Tok::Id(_)) || t[i - 1].id() == Some("in")) {
            let z = (i..t.len()).find(|k| step(&t[i..*k + 1]) == 0);
            if let Some(z) = z {
                if let Some(k) = to(t, i + 1, z).filter(|k| !t[i + 1..z].iter().any(|x| x.is(",")) && *k > i + 1) {
                    let new = made(t, i + 1, k, z);
                    t.splice(i..z + 1, new);
                }
            }
        }
        i += 1;
    }
    let z = t.len();
    if t.get(1).map_or(false, |x| x.is("=")) && z > 4 && word(t, 0).map_or(false, |w| w != "to") && !t[2..].iter().any(|x| matches!(x.id(), Some("from" | "in" | "if" | "then" | "add" | "remove"))) {
        if let Some(k) = to(t, 2, z) {
            let new = made(t, 2, k, z);
            t.splice(2..z, new);
        }
    } else if word(t, 0).as_deref() == Some("loop") && word(t, 2).as_deref() == Some("in") && z > 5 {
        let z = (3..z).find(|k| t[*k].is(",") && step(&t[3..*k]) == 0).unwrap_or(z);
        if to(t, 3, z).is_some() {
            t[2] = Tok::Id("from".into());
        }
    }
}
// if age is at least 18      if score is more than best      if x isn't 5      wait 2 seconds
pub fn phrases(t: &mut Vec<Tok>) {
    let w = |t: &[Tok], k: usize| t.get(k).and_then(|x| x.id()).unwrap_or("").to_string();
    let mut i = 0;
    while i < t.len() {
        let is = w(t, i) == "is";
        if !is && (i < 2 || !matches!(w(t, i).as_str(), "greater" | "bigger" | "more" | "higher" | "larger" | "older" | "longer" | "less" | "smaller" | "fewer" | "lower" | "younger" | "shorter" | "at" | "equals" | "isnt")) {
            i += 1;
            continue;
        }
        let mut k = i + is as usize;
        let not = is && w(t, k) == "not";
        k += not as usize;
        let (a, b, c) = (w(t, k), w(t, k + 1), w(t, k + 2));
        let checks = matches!(w(t, 0).as_str(), "if" | "else" | "loop" | "loopend" | "skip" | "expect");
        let (op, n) = match (a.as_str(), b.as_str()) {
            ("greater" | "bigger" | "more" | "higher" | "larger" | "older" | "longer", "than") => (if not { "<=" } else { ">" }, 2),
            ("less" | "smaller" | "fewer" | "lower" | "younger" | "shorter", "than") => (if not { ">=" } else { "<" }, 2),
            ("at", "least") => (if not { "<" } else { ">=" }, 2),
            ("at", "most") => (if not { ">" } else { "<=" }, 2),
            ("equal", "to") if is => (if not { "!=" } else { "==" }, 2),
            ("the", "same") if is && c == "as" => (if not { "!=" } else { "==" }, 3),
            ("equals", _) if !is && checks => ("==", 1),
            ("isnt", _) if !is && checks => ("!=", 1),
            _ => ("", 0),
        };
        // a value has to follow, and `more` can be a name of the program's own
        if n == 0 || matches!(t.get(k + n), None | Some(Tok::Sym("=" | "==" | "," | ")"))) || !is && !matches!(t[i - 1], Tok::Id(_) | Tok::Num(_) | Tok::Str(_) | Tok::Tpl(_) | Tok::Sym(")" | "]")) {
            i += 1;
            continue;
        }
        // is at least 90       inside a `check` keeps its `is`
        t.splice(i + (i == 0) as usize..k + n, [Tok::Sym(op)]);
        i += 1;
    }
    // stop loop    if n > 5, leave the loop
    if t.last().and_then(|x| x.id()) == Some("loop") && t.len() > 1 {
        let from = t.len() - if w(t, t.len() - 2) == "the" { 3 } else { 2 };
        if matches!(w(t, from).as_str(), "stop" | "exit" | "leave" | "break" | "quit") && (from == 0 || t[from - 1].is(",") || w(t, from - 1) == "then") {
            t.truncate(from);
            t.push(Tok::Id("loopend".into()));
        }
    }
    // loop p in people where p.age > 5
    if w(t, 0) == "loop" && w(t, 2) == "in" {
        if let Some(k) = (4..t.len()).find(|k| t[*k].id() == Some("where") && step(&t[..*k]) == 0) {
            if !t[k..].iter().any(|x| x.id() == Some("item")) {
                let name = t[1].clone();
                let z = (k..t.len()).find(|i| t[*i].is(",") && step(&t[..*i]) == 0).unwrap_or(t.len());
                for i in k + 1..z {
                    if t[i] == name && !t[i - 1].is(".") {
                        t[i] = Tok::Id("item".into());
                    }
                }
            }
        }
    }
    // clear names     clear(names)
    if w(t, 0) == "clear" && t.len() > 1 && (t.len() == 2 && t[1].id().is_some() || t[1].is("(") && t.len() > 3 && t[t.len() - 1].is(")") || t[1].id().is_some() && t[2].is(".")) {
        t[0] = Tok::Id(format!("lw_empty{}b", MARK));
        if !t[1].is("(") {
            t.insert(1, Tok::Sym("("));
            t.push(Tok::Sym(")"));
        }
    }
    phrases_of(t);
    said_of(t);
    by_part(t);
    lists_of_numbers(t);
    if t.len() > 2 && w(t, 0) == "wait" && matches!(t[t.len() - 2], Tok::Num(_) | Tok::Id(_) | Tok::Sym(")")) {
        match w(t, t.len() - 1).as_str() {
            "second" | "seconds" => {
                t.pop();
                t.insert(1, Tok::Sym("("));
                t.push(Tok::Sym(")"));
            }
            "minute" | "minutes" => {
                t.pop();
                t.splice(1..1, [Tok::Sym("("), Tok::Num(60.0), Tok::Sym("*"), Tok::Sym("(")]);
                t.extend([Tok::Sym(")"), Tok::Sym(")")]);
            }
            _ => {}
        }
    }
}
// which lines of a program belong together. Lines that can't be read yet count as empty
pub fn groups(src: &[String]) -> Vec<(usize, usize)> {
    if !src.iter().any(|l| l.trim_end().ends_with(['(', '[', ','])) {
        return Vec::new();
    }
    carried(&src.iter().enumerate().map(|(i, l)| (i + 1, lex(l, i + 1).unwrap_or_default())).collect::<Vec<_>>())
}

// if age > 12 then print("teen")              if age > 12, print("teen") else print("kid")
pub fn ifs(lines: Vec<(usize, Vec<Tok>)>) -> Vec<(usize, Vec<Tok>)> {
    let word = |t: &[Tok], k: usize| t.get(k).and_then(|x| x.id()).map(String::from);
    if lines.iter().any(|(_, t)| word(t, 0).as_deref() == Some("then") && t.get(1).map_or(false, |x| x.is("="))) {
        return lines; // `then` is a name in this program
    }
    let it = lines.iter().any(|(_, t)| word(t, 0).as_deref() == Some("it") && t.get(1).map_or(false, |x| x.is("=")));
    // if mark > 80, grade = "A"
    // else if mark > 60, grade = "B"
    // else grade = "C"            one line each, and no  end if.   Under a longer `if`, `else print("no")` works too
    let act = |t: &[Tok], from: usize| (from..t.len()).find(|k| step(&t[from..*k + 1]) == 0 && (t[*k].is(",") || t[*k].id() == Some("then"))).filter(|k| k + 1 < t.len());
    let mut one: Option<usize> = None; // the line with the one-line `if` just above
    let mut all: Vec<(usize, Vec<Tok>)> = Vec::with_capacity(lines.len());
    for (ln, t) in lines {
        if t.is_empty() {
            all.push((ln, t));
            continue;
        }
        let (w0, w1) = (word(&t, 0), word(&t, 1));
        let more = w0.as_deref() == Some("else") && t.len() > 1 && !t[1].is("=") && !t[1].is(".") && !t[1].is("[i");
        let cond = more && w1.as_deref() == Some("if");
        if more && (!cond || act(&t, 2).is_some()) {
            match one {
                Some(i) => {
                    all[i].1.extend(t);
                    all.push((ln, Vec::new()));
                    if !cond {
                        one = None;
                    }
                }
                None if cond => {
                    let k = act(&t, 2).unwrap();
                    all.push((ln, t[..k].to_vec()));
                    all.push((ln, t[k + 1..].to_vec()));
                }
                None => {
                    all.push((ln, t[..1].to_vec()));
                    all.push((ln, t[1..].to_vec()));
                }
            }
            continue;
        }
        one = (w0.as_deref() == Some("if") && act(&t, 1).is_some() && !t.iter().any(|x| x.id() == Some("else"))).then_some(all.len());
        all.push((ln, t));
    }
    let lines = all;
    let mut out = Vec::with_capacity(lines.len());
    for (ln, mut t) in lines {
        let first = word(&t, 0);
        // if it fails, print("no")     if it fails then print("no")
        if !it && t.len() > 4 && first.as_deref() == Some("if") && word(&t, 1).as_deref() == Some("it") && word(&t, 2).as_deref() == Some("fails") && (t[3].is(",") || word(&t, 3).as_deref() == Some("then")) {
            let rest = t.split_off(4);
            t.pop();
            out.push((ln, t));
            out.push((ln, rest));
            continue;
        }
        // loop item in names  is just  loop names
        if first.as_deref() == Some("loop") && word(&t, 1).as_deref() == Some("item") && word(&t, 2).as_deref() == Some("in") && t.len() > 3 {
            t.drain(1..3);
        }
        let other = first.as_deref() == Some("else") && word(&t, 1).as_deref() == Some("if");
        if first.as_deref() != Some("if") && !other || t.len() < 3 {
            out.push((ln, t));
            continue;
        }
        // the first `then` or comma that belongs to this `if`, and not to one inside the line:  if (if a then b else c) > 2
        let (mut d, mut inner, mut at) = (0, 0, None);
        for k in 1 + other as usize..t.len() {
            d += step(&t[k..k + 1]);
            match t[k].id() {
                Some("if") => inner += 1,
                Some("then") if inner > 0 => {}
                Some("else") if inner > 0 => inner -= 1,
                Some("then") if d == 0 => {
                    at = Some(k);
                    break;
                }
                _ if d == 0 && inner == 0 && t[k].is(",") => {
                    at = Some(k);
                    break;
                }
                _ => {}
            }
        }
        let Some(k) = at else {
            out.push((ln, t));
            continue;
        };
        // if x > 3 then print("big") else if x > 1 then print("some") else print("small")
        if !other {
            let mut rest = &t[k + 1..];
            let mut made: Vec<Vec<Tok>> = vec![t[..k].to_vec()];
            let id = |s: &str| Tok::Id(s.to_string());
            // the first `else` in it that isn't about an `if` inside a value
            let cut = |t: &[Tok]| {
                let (mut d, mut inner) = (0, 0);
                (0..t.len()).find(|i| {
                    d += step(&t[*i..*i + 1]);
                    match t[*i].id() {
                        Some("if") if d == 0 => inner += 1,
                        Some("else") if d == 0 && inner > 0 => inner -= 1,
                        Some("else") if d == 0 => return *i > 0,
                        _ => {}
                    }
                    false
                })
            };
            let own_if = |t: &[Tok]| {
                let mut d = 0;
                (0..t.len()).find(|i| {
                    d += step(&t[*i..*i + 1]);
                    d == 0 && (t[*i].is(",") || t[*i].id() == Some("then"))
                })
            };
            while let Some(e) = cut(rest) {
                made.push(rest[..e].to_vec());
                rest = &rest[e + 1..];
                if rest.first().and_then(|x| x.id()) == Some("if") {
                    let Some(m) = own_if(rest) else { break };
                    made.push([&[id("else")], &rest[..m]].concat());
                    rest = &rest[m + 1..];
                    if cut(rest).is_none() {
                        made.push(rest.to_vec());
                        rest = &[];
                    }
                } else {
                    made.push(vec![id("else")]);
                    made.push(rest.to_vec());
                    rest = &[];
                }
            }
            if made.len() > 1 && rest.is_empty() && made.iter().all(|x| !x.is_empty()) {
                made.push(vec![id("end"), id("if")]);
                for l in made {
                    out.push((ln, l));
                }
                continue;
            }
        }
        let was_then = t[k].id() == Some("then");
        if was_then {
            if t.get(k + 1).map_or(true, |x| x.is(",")) {
                t.remove(k); // if a then     if a then, b
            } else {
                t[k] = Tok::Sym(",");
            }
        }
        if other || k + 1 >= t.len() {
            out.push((ln, t));
            continue;
        }
        // ... else print("kid")
        let (mut d, mut inner, mut split) = (0, 0, None);
        for j in k + 1..t.len() {
            d += step(&t[j..j + 1]);
            match t[j].id() {
                Some("if") => inner += 1,
                Some("else") if inner > 0 => inner -= 1,
                // `x or else 0` isn't the other half of this if
                Some("else") if d == 0 && t[j - 1].id() != Some("or") => {
                    split = Some(j);
                    break;
                }
                _ => {}
            }
        }
        match split {
            Some(j) if j > k + 1 && j + 1 < t.len() && t[j + 1].id() != Some("if") => {
                let yes_end = if t[j - 1].is(",") { j - 1 } else { j };
                out.push((ln, t[..k].to_vec()));
                out.push((ln, t[k + 1..yes_end].to_vec()));
                out.push((ln, vec![Tok::Id("else".into())]));
                out.push((ln, t[j + 1..].to_vec()));
                out.push((ln, vec![Tok::Id("end".into()), Tok::Id("if".into())]));
            }
            _ => out.push((ln, t)),
        }
    }
    out
}
