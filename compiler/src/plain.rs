// Plain English: programs without ( ) and [ ].
//   { }  works wherever ( ) does, and these mean the same:
//   "name" of order                            dig(order, "name")
//   item 0 of names                            names[0]
//   part of words from 0 up to 5               part(words, 0, 5)
//   words with "-" replaced by " "             replace(words, "-", " ")
//   price rounded to 2                         round(price, 2)
//   bigger of a and b                          max(a, b)
//   empty list                                 []
// `lakerek plain file.lak all` writes a program this way, and only keeps a line when it means exactly the same.
use crate::*;

thread_local! {
    // the tree of the program, when that's all that's asked for
    static WANT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static TREE: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}
const ONLY_TREE: &str = "only the tree";
pub fn tree(top: &[St], defs: &[Func]) -> R<()> {
    if !WANT.with(|w| w.get()) { return Ok(()) }
    let mut s = format!("{:?}", top);
    for d in defs { s.push_str(&format!("\nline: {}, {} {:?} {:?} {:?}", d.line, d.name, d.params, d.one, d.body)) }
    TREE.with(|t| *t.borrow_mut() = s);
    Err(dg(1, ONLY_TREE, ""))
}
// what the program says, or the line it goes wrong on
fn meaning(src: &str) -> Result<String, usize> {
    WANT.with(|w| w.set(true));
    let r = compile_to(src, true);
    let r = match r { Err(d) if d.msg != ONLY_TREE => { WANT.with(|w| w.set(false)); return Err(d.line) } r => r };
    WANT.with(|w| w.set(false));
    let _ = r;
    Ok(TREE.with(|t| std::mem::take(&mut *t.borrow_mut())))
}
// the first line that says something else now
fn differs(a: &str, b: &str) -> Option<usize> {
    if a == b { return None }
    let same = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
    let mut same = same.min(a.len());
    while !a.is_char_boundary(same) { same -= 1 }
    let at = a[..same].rfind("line: ")? + 6;
    a[at..].split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

// ---- reading it ----
fn step(x: &Tok) -> i32 { (x.is("(") || x.is("[") || x.is("[i")) as i32 - (x.is(")") || x.is("]")) as i32 }
fn end_of(t: &[Tok], from: usize) -> Option<usize> {
    if t.get(from).map_or(false, |x| x.is("-")) && matches!(t.get(from + 1), Some(Tok::Num(_))) { return Some(from + 2) }
    easy::value_end(t, from)
}
pub fn said(t: &mut Vec<Tok>) {
    let sym = |s: &'static str| Tok::Sym(s);
    let id = |s: &str| Tok::Id(s.to_string());
    let call = |f: &str, parts: &[&[Tok]]| {
        let mut o = vec![Tok::Id(f.to_string()), Tok::Sym("(")];
        for (i, p) in parts.iter().enumerate() { if i > 0 { o.push(Tok::Sym(",")) } o.extend_from_slice(p) }
        o.push(Tok::Sym(")"));
        o
    };
    let mut i = t.len();
    while i > 0 {
        i -= 1;
        let w = |k: usize| t.get(k).and_then(|x| x.id()).unwrap_or("");
        if w(i) == "empty" && matches!(w(i + 1), "list" | "dictionary") && (i == 0 || !matches!(w(i - 1), "is" | "not" | "isnt")) && !t.get(i + 2).map_or(false, |x| x.is("(")) {
            let new = if w(i + 1) == "list" { vec![sym("["), sym("]")] } else { vec![id("dictionary"), sym("("), sym(")")] };
            t.splice(i..i + 2, new);
            continue;
        }
        if w(i) == "random" && w(i + 1) == "number" && w(i + 2) == "from" {
            if let Some(a) = end_of(t, i + 3).filter(|a| w(*a) == "to") {
                if let Some(b) = end_of(t, a + 1) {
                    let new = call("random", &[&t[i + 3..a], &t[a + 1..b]]);
                    t.splice(i..b, new);
                    continue;
                }
            }
        }
        if w(i) != "of" || i == 0 { continue }
        let Some(z) = end_of(t, i + 1) else { continue };
        // "name" of order      all "name" of orders
        if matches!(t[i - 1], Tok::Str(_) | Tok::Tpl(_)) && !(i > 1 && w(i - 2) == "item") {
            let all = i > 1 && w(i - 2) == "all";
            let new = call(if all { "dig_all" } else { "dig" }, &[&t[i + 1..z], &t[i - 1..i]]);
            t.splice(i - 1 - all as usize..z, new);
            i = t.len(); // from the end again: what moved can have more of these in it
            continue;
        }
        // part of words from 0 up to 5
        if w(i - 1) == "part" && w(z) == "from" {
            if let Some(a) = end_of(t, z + 1).filter(|a| w(*a) == "up" && w(*a + 1) == "to") {
                if let Some(b) = end_of(t, a + 2) {
                    let new = call("part", &[&t[i + 1..z], &t[z + 1..a], &t[a + 2..b]]);
                    t.splice(i - 1..b, new);
                    i = t.len(); // from the end again: what moved can have more of these in it
                    continue;
                }
            }
        }
        // bigger of a and b
        if matches!(w(i - 1), "bigger" | "smaller") && w(z) == "and" {
            if let Some(b) = end_of(t, z + 1) {
                let new = call(if w(i - 1) == "bigger" { "max" } else { "min" }, &[&t[i + 1..z], &t[z + 1..b]]);
                t.splice(i - 1..b, new);
                i = t.len(); // from the end again: what moved can have more of these in it
                continue;
            }
        }
        // item 0 of names      item {i + 1} of names
        let Some(a) = (i.saturating_sub(12)..i).rev().find(|k| w(*k) == "item" && end_of(t, *k + 1) == Some(i)).or_else(|| {
            let mut d = 0;
            (0..i).rev().take_while(|k| { d -= step(&t[*k]); d >= 0 }).find(|k| w(*k) == "item" && end_of(t, *k + 1) == Some(i))
        }) else { continue };
        if a > 0 && t[a - 1].is(".") { continue }
        let new = [&t[i + 1..z], &[sym("[i")][..], &t[a + 1..i], &[sym("]")][..]].concat();
        t.splice(a..z, new);
        i = t.len();
    }
    // words with "-" replaced by " "      price rounded to 2
    let mut i = 1;
    while i < t.len() {
        let w = |k: usize| t.get(k).and_then(|x| x.id()).unwrap_or("");
        let start = |t: &[Tok], i: usize| {
            let mut best = None;
            let mut d = 0;
            for k in (0..i).rev() {
                d -= step(&t[k]);
                if d < 0 { break }
                if d == 0 && end_of(t, k) == Some(i) { best = Some(k) } else if d == 0 && best.is_some() && !t[k].is(".") { break }
            }
            best
        };
        if w(i) == "with" {
            if let Some(a) = end_of(t, i + 1).filter(|a| w(*a) == "replaced" && w(*a + 1) == "by") {
                if let (Some(s), Some(z)) = (start(t, i), end_of(t, a + 2)) {
                    let new = call("replace", &[&t[s..i], &t[i + 1..a], &t[a + 2..z]]);
                    let n = new.len();
                    t.splice(s..z, new);
                    i = s + n;
                    continue;
                }
            }
        }
        if w(i) == "rounded" && w(i + 1) == "to" {
            if let (Some(s), Some(z)) = (start(t, i), end_of(t, i + 2)) {
                let new = call("round", &[&t[s..i], &t[i + 2..z]]);
                let n = new.len();
                t.splice(s..z, new);
                i = s + n;
                continue;
            }
        }
        i += 1;
    }
}
// where the { } that opens a piece of text ends:  "{names}"   "{length of {a + b}}"
pub fn hole(s: &str) -> Option<usize> {
    let first = s.find('}')?;
    if !s[1..first].contains('{') { return Some(first) }
    let mut d = 0;
    let z = s.char_indices().find(|(_, c)| { d += (*c == '{') as i32 - (*c == '}') as i32; d == 0 }).map(|x| x.0);
    Some(z.filter(|z| lex_raw(&s[1..*z], 0).map_or(false, |t| !t.is_empty())).unwrap_or(first))
}

// ---- writing it ----
const NOUNS: &[&str] = &["length", "sum", "average", "biggest", "smallest", "keys", "weekday"];
// the code of a line, in pieces that are code (true) or text. What's inside { } in text is code too
fn pieces(l: &str) -> Vec<(bool, usize, usize)> {
    let code = split_comment(l).0;
    let b: Vec<(usize, char)> = code.char_indices().collect();
    let c: Vec<char> = b.iter().map(|x| x.1).collect();
    let at = |i: usize| b.get(i).map_or(code.len(), |x| x.0);
    let (mut out, mut i, mut from) = (vec![], 0, 0);
    while i < c.len() {
        let q = c[i];
        if (q == '"' || q == '\'') && !(q == '\'' && i > 0 && c[i - 1].is_alphanumeric()) {
            let z = (text_end(&c, i + 1, &[q]) + 1).min(c.len());
            out.push((true, at(from), at(i)));
            if q == '"' {
                // the holes
                let (s, e) = (at(i), at(z));
                let mut p = s;
                while let Some(h) = code[p..e].find('{') {
                    let h = p + h;
                    let Some(len) = hole(&code[h..e]) else { break };
                    out.push((false, p, h + 1));
                    out.push((true, h + 1, h + len));
                    p = h + len;
                }
                out.push((false, p, e));
            } else {
                out.push((false, at(i), at(z)));
            }
            i = z;
            from = z;
            continue;
        }
        i += 1;
    }
    out.push((true, at(from), code.len()));
    out.retain(|x| x.1 < x.2);
    out
}
pub fn commas(s: &str) -> Vec<String> {
    let mask = mask(s);
    let (mut d, mut out, mut from) = (0, vec![], 0);
    for (i, c) in mask.char_indices() {
        match c { '(' | '[' | '{' => d += 1, ')' | ']' | '}' => d -= 1, ',' if d == 0 => { out.push(s[from..i].trim().to_string()); from = i + 1 } _ => {} }
    }
    out.push(s[from..].trim().to_string());
    if out.len() == 1 && out[0].is_empty() { out.clear() }
    out
}
// the same line with its text and notes as  ~ , so only the signs of the code are left
fn mask(l: &str) -> String {
    let mut m: Vec<u8> = vec![b'~'; l.len()];
    for (code, a, z) in pieces(l) { if code { m[a..z].copy_from_slice(&l.as_bytes()[a..z]) } }
    String::from_utf8(m.iter().enumerate().map(|(_, b)| if b.is_ascii() { *b } else { b'~' }).collect()).unwrap()
}
fn small(a: &str) -> bool {
    let m = mask(a);
    let b = m.as_bytes();
    if b.is_empty() { return false }
    if b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(*c, b'_' | b'.' | b'~')) && !a.contains([' ', '"', '\'']) { return true }
    if (a.starts_with('"') || a.starts_with('\'')) && pieces(a).iter().filter(|p| p.0).all(|p| p.1 > 0 && p.2 < a.len()) && text_end(&a.chars().collect::<Vec<_>>(), 1, &[a.chars().next().unwrap()]) + 1 == a.chars().count() { return true }
    if a.starts_with('-') && a[1..].chars().all(|c| c.is_ascii_digit() || c == '.') { return true }
    // {a + b}   floor {a + b}
    let word = m.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(m.len());
    let m = m[word..].trim_start();
    if m.starts_with('{') && !matches!(&a[..word], "list" | "not" | "if") {
        let mut d = 0;
        return m.char_indices().find(|(_, c)| { d += matches!(c, '{' | '(' | '[') as i32 - matches!(c, '}' | ')' | ']') as i32; d == 0 }).map_or(false, |x| x.0 + 1 == m.len());
    }
    false
}
fn atom(a: &str) -> String { if small(a) { a.to_string() } else { format!("{{{}}}", a) } }
// if a = b,     loop names,       with nothing else before it
fn one_line(before: &str) -> bool {
    let d = |s: &str| s.chars().map(|c| matches!(c, '(' | '[' | '{') as i32 - matches!(c, ')' | ']' | '}') as i32).sum::<i32>();
    let Some(head) = before.strip_suffix(',') else { return false };
    let mut deep = 0;
    d(head) == 0 && matches!(head.split(' ').next(), Some("if" | "loop" | "unless" | "else")) && !head.chars().any(|c| { deep += d(&c.to_string()); c == ',' && deep == 0 })
}
// "name" of order      item 0 of names      upper name        are easy to read without { } around them
fn clear(a: &str) -> bool {
    let w: Vec<&str> = a.strip_prefix("all ").unwrap_or(a).split(' ').collect();
    match w[..] {
        [x, "of", y] => small(x) && small(y),
        ["item", x, "of", y] => small(x) && small(y),
        [f, x] => small(f) && !f.starts_with(['"', '\'', '-', '{']) && !matches!(f, "not" | "list" | "if") && small(x),
        _ => false,
    }
}
// other ways to write this line, one bracket less each, the nicest first
fn ways(l: &str) -> Vec<String> {
    let m = mask(l);
    let b = m.as_bytes();
    let mut out = vec![];
    let mut open: Vec<usize> = vec![];
    for (z, c) in m.char_indices() {
        if matches!(c, '(' | '[' | '{') { open.push(z); continue }
        if !matches!(c, ')' | ']' | '}') { continue }
        let Some(a) = open.pop() else { return out };
        if b[a] == b'{' { continue }
        // only ones with none inside them
        if m[a + 1..z].contains(['(', '[']) { continue }
        let inner = l[a + 1..z].trim();
        let after = &l[z + 1..];
        let glued = after.starts_with(['[', '.', '(']);
        let mut s = a;
        if b[a] == b'(' { while s > 0 && (b[s - 1].is_ascii_alphanumeric() || b[s - 1] == b'_' || b[s - 1] == b'.') && l.as_bytes()[s - 1] != b'"' { s -= 1 } }
        let name = &l[s..a];
        // a name right after a text's quote isn't one
        let masked = pieces(l).iter().any(|p| !p.0 && p.1 < a && p.2 > s);
        let (name, s) = if masked { ("", a) } else { (name, s) };
        let put = |o: &mut Vec<String>, from: usize, new: String| {
            if !glued { o.push(format!("{}{}{}", &l[..from], new, after)) }
            o.push(format!("{}{{{}}}{}", &l[..from], new, after));
        };
        if b[a] == b'[' {
            let index = a > 0 && (b[a - 1].is_ascii_alphanumeric() || matches!(b[a - 1], b'_' | b')' | b']' | b'}'));
            if !index {
                let before = m[..a].trim();
                let free = before.ends_with('=') && (!before.contains(',') || one_line(before.trim_end_matches(|c: char| c != ','))) || before == "return";
                if inner.is_empty() { put(&mut out, a, "empty list".into()) } else if free { put(&mut out, a, format!("list {}", inner)) } else { out.push(format!("{}{{list {}}}{}", &l[..a], inner, after)) }
                if !inner.is_empty() { put(&mut out, a, format!("list {{{}}}", inner)) }
                continue;
            }
            // what it's a place in
            let mut s = a;
            if b[a - 1] == b'}' {
                let mut d = 0;
                s = (0..a).rev().find(|k| { d += (b[*k] == b'}') as i32 - (b[*k] == b'{') as i32; d == 0 }).unwrap_or(0);
            } else {
                while s > 0 && (b[s - 1].is_ascii_alphanumeric() || matches!(b[s - 1], b'_' | b'.')) { s -= 1 }
                // a["x"] of a list in a list:  item 1 of item 0 of names
            }
            let of = &l[s..a];
            put(&mut out, s, format!("item {} of {}", atom(inner), of));
            // names[0][1]  became  item 0 of names[1]
            continue;
        }
        let args = commas(inner);
        // many things after a word are clear when it's the only word on the line
        let before = m[..s].trim();
        // {…} in a text: all of it is one value, and its own texts have the other quote marks
        let hole = pieces(l).iter().any(|p| p.0 && p.1 <= s && p.2 > s && p.1 > 0 && l.as_bytes()[p.1 - 1] == b'{' && b[p.1 - 1] == b'~');
        let free_in = hole && before.ends_with('~') && m[z + 1..].starts_with('~');
        let first = out.len();
        let free = before.is_empty() || before.ends_with('=') && !before.contains(',') || matches!(before, "return" | "add") || before.ends_with(" then") || one_line(before) || free_in;
        if name.is_empty() || matches!(name, "if" | "and" | "or" | "not" | "in" | "return" | "then" | "else" | "to" | "from" | "is" | "by" | "of" | "over" | "has" | "add" | "expect") {
            if !glued { out.push(format!("{}{}{}", &l[..a], inner, after)) }
            out.push(format!("{}{{{}}}{}", &l[..a], inner, after));
            continue;
        }
        let x = |i: usize| args[i].as_str();
        match (name, args.len()) {
            (_, 0) => put(&mut out, s, name.to_string()),
            ("dig" | "dig_all", 2) if x(1).starts_with(['"', '\'']) => {
                let all = if name == "dig" { "" } else { "all " };
                for v in [x(0).to_string(), atom(x(0))] { put(&mut out, s, format!("{}{} of {}", all, x(1), v)) }
            }
            ("replace", 3) => for v in [x(0).to_string(), atom(x(0))] { put(&mut out, s, format!("{} with {} replaced by {}", v, atom(x(1)), atom(x(2)))) },
            ("part", 3) => put(&mut out, s, format!("part of {} from {} up to {}", atom(x(0)), atom(x(1)), atom(x(2)))),
            ("split", 2) => for v in [x(0).to_string(), atom(x(0))] { put(&mut out, s, format!("{} split by {}", v, atom(x(1)))) },
            ("join", 2) => for v in [x(0).to_string(), atom(x(0))] { put(&mut out, s, format!("{} joined with {}", v, atom(x(1)))) },
            ("starts", 2) => put(&mut out, s, format!("{} starts with {}", atom(x(0)), atom(x(1)))),
            ("ends", 2) => put(&mut out, s, format!("{} ends with {}", atom(x(0)), atom(x(1)))),
            ("isnumber", 1) => put(&mut out, s, format!("{} is a number", atom(x(0)))),
            ("round", 2) => put(&mut out, s, format!("{} rounded to {}", atom(x(0)), atom(x(1)))),
            ("max" | "min", 2) => put(&mut out, s, format!("{} of {} and {}", if name == "max" { "bigger" } else { "smaller" }, atom(x(0)), atom(x(1)))),
            ("random", 2) => put(&mut out, s, format!("random number from {} to {}", atom(x(0)), atom(x(1)))),
            ("dictionary", n) if n % 2 == 0 && !(n == 2 && x(0) == "\"\"") => {
                let all: Vec<String> = args.chunks(2).map(|p| format!("{}: {}", p[0], p[1])).collect();
                out.push(format!("{}{{{}}}{}", &l[..s], all.join(", "), after));
            }
            (n, 1) if NOUNS.contains(&n) => for v in [x(0).to_string(), atom(x(0))] { put(&mut out, s, format!("{} of {}", n, v)) },
            _ => {}
        }
        match args.len() {
            0 => {}
            1 => { put(&mut out, s, format!("{} {}", name, x(0))); put(&mut out, s, format!("{} {}", name, atom(x(0)))) }
            _ => {
                let each: Vec<String> = args.iter().map(|a| atom(a)).collect();
                if free { put(&mut out, s, format!("{} {}", name, inner)) }
                let soft = args.iter().map(|a| if clear(a) { a.clone() } else { atom(a) }).collect::<Vec<_>>().join(", ");
                if free { put(&mut out, s, format!("{} {}", name, soft)) } else { out.push(format!("{}{{{} {}}}{}", &l[..s], name, soft, after)) }
                let all = each.join(", ");
                if free { put(&mut out, s, format!("{} {}", name, all)) } else { out.push(format!("{}{{{} {}}}{}", &l[..s], name, inner, after)); out.push(format!("{}{{{} {}}}{}", &l[..s], name, all, after)) }
            }
        }
        // always right, just not as nice
        out.push(format!("{}{} {{{}}}{}", &l[..s], name, inner, after));
        if hole {
            let other: Vec<String> = out[first..].iter().filter(|w| !w[s..w.len() - after.len()].split('"').skip(1).step_by(2).any(|t| t.contains('\''))).map(|w| format!("{}{}{}", &w[..s], w[s..w.len() - after.len()].replace('"', "'"), after)).collect();
            out.splice(first..first, other);
        }
    }
    out
}

// the same line without one of its empty brackets:  seconds()  is  seconds
fn empties(l: &str) -> Vec<String> {
    let m = mask(l);
    m.match_indices("()").filter(|(i, _)| *i > 0 && m[..*i].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_')).map(|(i, _)| format!("{}{}", &l[..i], &l[i + 2..])).collect()
}
// `lakerek plain file.lak` takes out the empty ones. `lakerek plain file.lak all` takes out every bracket
pub fn run(file: &str, all_of_them: bool) -> Result<i32, String> {
    let (path, src) = read_src(file)?;
    let j = join_files(&path, &src).map_err(|d| format!("line {}: {}", d.line, d.msg))?;
    let (bare, css) = looks::lift(&j.src).map_err(|d| format!("line {}: {}", d.line, d.msg))?;
    if !css.is_empty() && !bare.lines().any(|l| !l.trim().is_empty()) { return Err("That file only has looks in it.".into()) }
    let was = meaning(&bare).map_err(|n| format!("Put the mistakes right first:  lakerek check {} (line {})", file, n))?;
    let mut rows: Vec<String> = bare.lines().map(String::from).collect();
    let skip = long_rows(&rows);
    let mut tried: Vec<HashSet<String>> = vec![HashSet::new(); rows.len()];
    let verbose = std::env::var("LAKEREK_PLAIN_SHOW").is_ok();
    let mut asked = 0;
    // a list over many lines
    for a in 0..rows.len() {
        if !all_of_them || skip[a] || !mask(&rows[a]).trim_end().ends_with("= [") { continue }
        let Some(z) = (a + 1..rows.len()).find(|z| mask(&rows[*z]).trim_start().starts_with(']')) else { continue };
        let was_rows = (rows[a].clone(), rows[z].clone());
        rows[a] = format!("{}list {{", &rows[a][..rows[a].rfind('[').unwrap()]);
        rows[z] = rows[z].replacen(']', "}", 1);
        asked += 1;
        if meaning(&rows.join("\n")).map_or(true, |t| differs(&was, &t).is_some()) { (rows[a], rows[z]) = was_rows }
    }
    loop {
        // one step for every line that still has a bracket
        let mut step: HashMap<usize, String> = HashMap::new();
        for (n, r) in rows.iter().enumerate() {
            if skip[n] || !(if all_of_them { mask(r).contains(['(', '[']) } else { mask(r).contains("()") }) { continue }
            if let Some(w) = (if all_of_them { ways(r) } else { empties(r) }).into_iter().find(|w| !tried[n].contains(w)) { step.insert(n, w); }
        }
        if step.is_empty() { break }
        loop {
            let now: Vec<&str> = rows.iter().enumerate().map(|(n, r)| step.get(&n).map_or(r.as_str(), |s| s.as_str())).collect();
            asked += 1;
            let bad = match meaning(&now.join("\n")) { Ok(t) => differs(&was, &t), Err(n) => Some(n) };
            let Some(line) = bad else { break };
            // the line itself, or the nearest one above it that changed
            let Some(k) = (0..line.min(rows.len())).rev().find(|k| step.contains_key(k)).or_else(|| step.keys().copied().min()) else { break };
            if verbose { eprintln!("no  {}", step[&k].trim()) }
            let w = step.remove(&k).unwrap();
            tried[k].insert(w);
        }
        for (n, w) in step { rows[n] = w }
    }
    // back to their own files
    let mut left = 0;
    let mut files: HashMap<usize, Vec<(usize, String)>> = HashMap::new();
    for (n, r) in rows.iter().enumerate() {
        if !skip[n] && (if all_of_them { mask(r).contains(['(', '[']) } else { mask(r).contains("()") }) { left += 1; if verbose { eprintln!("left  {}", r.trim()) } }
        if bare.lines().nth(n) != Some(r.as_str()) { files.entry(j.from[n].0).or_default().push((j.from[n].1, r.clone())) }
    }
    let mut all = 0;
    for (k, changes) in files {
        let p = if k == 0 { path.clone() } else { j.paths[k].clone() };
        if p.components().any(|c| c.as_os_str() == "packages") { continue }
        let text = std::fs::read_to_string(&p).map_err(|e| e.to_string())?;
        let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let mut ls: Vec<String> = text.split(nl).map(String::from).collect();
        all += changes.len();
        for (n, r) in changes { if let Some(l) = ls.get_mut(n - 1) { *l = r } }
        std::fs::write(&p, ls.join(nl)).map_err(|e| e.to_string())?;
    }
    println!("{} line{} changed, and the program means exactly the same.{}", all, if all == 1 { "" } else { "s" }, if left > 0 { format!(" {} kept theirs, because they need them.", left) } else { String::new() });
    if verbose { eprintln!("checked {} times", asked) }
    Ok(0)
}
// lines inside a long text
fn long_rows(rows: &[String]) -> Vec<bool> {
    let mut on = false;
    rows.iter().map(|r| { let marks = r.matches("\"\"\"").count(); let was = on; on ^= marks % 2 == 1; was || marks > 0 }).collect()
}
