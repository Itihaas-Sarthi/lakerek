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
pub fn join(lines: &mut [(usize, Vec<Tok>)]) {
    for (a, z) in carried(lines) {
        for k in a + 1..=z {
            let more = std::mem::take(&mut lines[k].1);
            lines[a].1.extend(more);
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
    let mut out = Vec::with_capacity(lines.len());
    for (ln, mut t) in lines {
        let first = word(&t, 0);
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
