// Takes the waste out of the Rust code Lakerek makes. Nothing a program does changes: it's only faster.
// If the quicker code were ever refused by the Rust compiler, the plain code is used instead (see native_as).
use super::*;
#[path = "texts.rs"]
mod texts;
#[path = "things.rs"]
mod things;
#[path = "lists.rs"]
pub mod lists;

// a name in the made code:  l_total  g.v_names  it1  v1
fn name_at(s: &[u8], i: usize) -> Option<usize> {
    if i > 0 && (s[i - 1].is_ascii_alphanumeric() || s[i - 1] == b'_' || s[i - 1] == b'.') { return None; }
    let word = |mut j: usize| { let from = j; while j < s.len() && (s[j].is_ascii_alphanumeric() || s[j] == b'_') { j += 1; } if j > from { Some(j) } else { None } };
    let end = word(i)?;
    let w = &s[i..end];
    if w == b"g" && s[end..].starts_with(b".v_") { return word(end + 1); }
    if w.starts_with(b"l_") || w.len() > 2 && w.starts_with(b"it") && w[2..].iter().all(|c| c.is_ascii_digit()) { return Some(end); }
    None
}
// past a piece of text in quotes
fn past_text(s: &[u8], mut i: usize) -> usize {
    i += 1;
    while i < s.len() && s[i] != b'"' { i += if s[i] == b'\\' { 2 } else { 1 }; }
    (i + 1).min(s.len())
}
// from inside a bracket to the ) that closes it
pub fn closes(s: &[u8], mut i: usize) -> usize {
    let mut deep = 0;
    while i < s.len() {
        match s[i] {
            b'"' => { i = past_text(s, i); continue; }
            b'\'' if i + 2 < s.len() && (s[i + 2] == b'\'' || s[i + 1] == b'\\') => { i += if s[i + 1] == b'\\' { 4 } else { 3 }; continue; }
            b'(' | b'[' | b'{' => deep += 1,
            b')' | b']' | b'}' => { if deep == 0 { return i; } deep -= 1; }
            _ => {}
        }
        i += 1;
    }
    s.len()
}
// does the rest of this call use all the shared variables at once? Then a shared one can't be lent out
fn busy(s: &[u8], name: &[u8], from: usize) -> bool {
    let rest = &s[from..closes(s, from)];
    let has = |w: &[u8]| rest.windows(w.len()).any(|x| x == w);
    has(b"move ") || name.starts_with(b"g.") && (has(b"(g,") || has(b"(g)") || has(b"(g ") || has(b"&mut G"))
}
// words that take plain text, so a fixed text needs no copy of its own
const TEXT_IN: &[&str] = &["cat", "dget", "dhas", "dget_or", "dremove", "tsplit", "push_str", "times_text", "treplace"];
const ON_TEXT: &[&str] = &["starts_with(", "ends_with(", "contains(", "trim()", "to_uppercase()", "to_lowercase()", "chars()", "is_empty()", "len()"];

fn lend(code: &str) -> String {
    let s = code.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(s.len());
    let mut calls: Vec<Vec<u8>> = Vec::new();
    let mut i = 0;
    let at = |i: usize, w: &str| s[i.min(s.len())..].starts_with(w.as_bytes());
    while i < s.len() {
        // text and letters stay as they are
        if s[i] == b'"' {
            let e = past_text(s, i);
            out.extend_from_slice(&s[i..e]);
            i = e;
            continue;
        }
        if s[i] == b'\'' && i + 2 < s.len() && (s[i + 2] == b'\'' || s[i + 1] == b'\\') {
            let e = i + if s[i + 1] == b'\\' { 4 } else { 3 };
            out.extend_from_slice(&s[i..e.min(s.len())]);
            i = e;
            continue;
        }
        if at(i, "// ") || at(i, "//\n") {
            let e = s[i..].iter().position(|c| *c == b'\n').map_or(s.len(), |p| i + p);
            out.extend_from_slice(&s[i..e]);
            i = e;
            continue;
        }
        let callee = calls.last().map(|c| std::str::from_utf8(c).unwrap_or("").to_string()).unwrap_or_default();
        if s[i] == b'&' {
            // &names.clone()  ->  &names        &(names.clone())  ->  &names
            let open = at(i + 1, "(") as usize;
            if let Some(e) = name_at(s, i + 1 + open).filter(|e| at(*e, ".clone()")) {
                let mut z = e + 8;
                let ok = if open == 1 { let o = at(z, ")"); z += 1; o } else { true };
                if ok && z < s.len() && matches!(s[z], b',' | b')') && !busy(s, &s[i + 1 + open..e], z) {
                    out.push(b'&');
                    out.extend_from_slice(&s[i + 1 + open..e]);
                    i = z;
                    continue;
                }
            }
            // &String::from("x")  ->  "x"
            if at(i + 1, "String::from(\"") && TEXT_IN.contains(&callee.as_str()) {
                let e = past_text(s, i + 14);
                if at(e, ")") && e + 1 < s.len() && matches!(s[e + 1], b',' | b')') {
                    out.extend_from_slice(&s[i + 14..e]);
                    i = e + 1;
                    continue;
                }
            }
            // &*(String::from("x"))  ->  "x"
            if at(i + 1, "*(String::from(\"") {
                let e = past_text(s, i + 16);
                if at(e, "))") {
                    out.extend_from_slice(&s[i + 16..e]);
                    i = e + 2;
                    continue;
                }
            }
            if at(i + 1, "*(") {
                if let Some(e) = name_at(s, i + 3).filter(|e| at(*e, ".clone())")) {
                    if !busy(s, &s[i + 3..e], e + 9) {
                        out.extend_from_slice(b"&*");
                        out.extend_from_slice(&s[i + 3..e]);
                        i = e + 9;
                        continue;
                    }
                }
            }
        }
        // { let o = hero.clone(); let v = o.get(  ->  { let v = hero.get(
        if at(i, "{ let o = ") {
            if let Some(e) = name_at(s, i + 10).filter(|e| at(*e, ".clone(); let v = o.get(")) {
                out.extend_from_slice(b"{ let v = ");
                out.extend_from_slice(&s[i + 10..e]);
                out.extend_from_slice(b".get(");
                calls.push(b"get".to_vec());
                calls.push(b"get".to_vec());
                i = e + 24;
                continue;
            }
        }
        if s[i] == b'(' {
            // (name.clone()).starts_with(  ->  name.starts_with(
            if let Some(e) = name_at(s, i + 1).filter(|e| at(*e, ".clone()).")) {
                if ON_TEXT.iter().any(|w| at(e + 10, w)) && !busy(s, &s[i + 1..e], e + 10) {
                    out.extend_from_slice(&s[i + 1..e]);
                    out.push(b'.');
                    i = e + 10;
                    continue;
                }
            }
            // (name.clone() == x)  ->  (name == x)
            if let Some(e) = name_at(s, i + 1).filter(|e| at(*e, ".clone() == ") || at(*e, ".clone() != ")) {
                if !busy(s, &s[i + 1..e], e + 12) {
                    out.push(b'(');
                    out.extend_from_slice(&s[i + 1..e]);
                    calls.push(Vec::new());
                    i = e + 8;
                    continue;
                }
            }
        }
        if at(i, " == ") || at(i, " != ") {
            // x == name.clone())  ->  x == name)      x == String::from("a"))  ->  x == "a")
            if let Some(e) = name_at(s, i + 4).filter(|e| at(*e, ".clone())")) {
                out.extend_from_slice(&s[i..e]);
                i = e + 8;
                continue;
            }
            if at(i + 4, "String::from(\"") {
                let e = past_text(s, i + 17);
                if at(e, "))") {
                    out.extend_from_slice(&s[i..i + 4]);
                    out.extend_from_slice(&s[i + 17..e]);
                    i = e + 1;
                    continue;
                }
            }
        }
        if let Some(e) = name_at(s, i) {
            // hero.clone().get_mut(  ->  hero.get_mut(
            if at(e, ".clone().get_mut(") {
                out.extend_from_slice(&s[i..e]);
                i = e + 8;
                continue;
            }
            // word = lget(&words, 3, 9);  ->  the same, but it keeps using the room it already has
            if out.last() == Some(&b'\n') && at(e, " = lget(&") {
                let z = closes(s, e + 8);
                let from = name_at(s, e + 9);
                if at(z, ");\n") && from.map_or(false, |f| s[e + 9..f] != s[i..e] && at(f, ".clone(),")) {
                    let whole = [b"lget_into(&", &s[e + 9..z], b", &mut ", &s[i..e], b")"].concat();
                    if !busy(s, b"g.", e + 9) {
                        out.extend_from_slice(lend(std::str::from_utf8(&whole).unwrap()).as_bytes());
                        i = z + 1;
                        continue;
                    }
                }
            }
            // dset(d, word.clone(), x)  ->  no copy when the word is there already
            if callee == "dset" && at(e, ".clone(), ") && !busy(s, &s[i..e], e + 9) && !out.ends_with(b"&") {
                out.extend_from_slice(b"&*");
                out.extend_from_slice(&s[i..e]);
                i = e + 8;
                continue;
            }
            out.extend_from_slice(&s[i..e]);
            i = e;
            continue;
        }
        match s[i] {
            b'(' | b'{' | b'[' => {
                let mut k = out.len();
                while k > 0 && (out[k - 1].is_ascii_alphanumeric() || out[k - 1] == b'_') { k -= 1; }
                calls.push(if s[i] == b'(' { out[k..].to_vec() } else { Vec::new() });
            }
            b')' | b'}' | b']' => { calls.pop(); }
            _ => {}
        }
        // a whole word at a time, so names inside longer names are left alone
        let mut e = i + 1;
        if s[i].is_ascii_alphanumeric() || s[i] == b'_' {
            while e < s.len() && (s[e].is_ascii_alphanumeric() || s[e] == b'_') { e += 1; }
        }
        out.extend_from_slice(&s[i..e]);
        i = e;
    }
    String::from_utf8(out).unwrap_or_else(|_| code.to_string())
}

// div(x, 400.0_f64, 4)  ->  (x / 400.0_f64)      rem(x, 8.0_f64, 6)  ->  rem_by(x, 8.0_f64)
fn fixed_parts(code: &str) -> String {
    let mut out = String::with_capacity(code.len());
    let s = code.as_bytes();
    let mut i = 0;
    let mut from = 0;
    while i < s.len() {
        if s[i] == b'"' { i = past_text(s, i); continue; }
        let word = if s[i..].starts_with(b"div(") { 1 } else if s[i..].starts_with(b"rem(") { 2 } else { 0 };
        if word > 0 && (i == 0 || !(s[i - 1].is_ascii_alphanumeric() || s[i - 1] == b'_' || s[i - 1] == b'.')) {
            let z = closes(s, i + 4);
            let inside = &code[i + 4..z];
            let b = inside.as_bytes();
            let mut cuts = Vec::new();
            let mut k = 0;
            while k < b.len() {
                match b[k] {
                    b'"' => { k = past_text(b, k); continue; }
                    b'(' | b'[' | b'{' => { k = closes(b, k + 1) + 1; continue; }
                    b',' => cuts.push(k),
                    _ => {}
                }
                k += 1;
            }
            if cuts.len() == 2 {
                let by = inside[cuts[0] + 1..cuts[1]].trim();
                if let Some(n) = by.strip_suffix("_f64").and_then(|n| n.parse::<f64>().ok()).filter(|n| *n != 0.0 && (word == 1 || n.fract() == 0.0 && n.abs() < 1e9)) {
                    let _ = n;
                    out.push_str(&code[from..i]);
                    let a = fixed_parts(&inside[..cuts[0]]);
                    out.push_str(&if word == 1 { format!("({} / {})", a, by) } else { format!("rem_by({}, {})", a, by) });
                    i = z + 1;
                    from = i;
                    continue;
                }
            }
        }
        i += 1;
    }
    out.push_str(&code[from..]);
    out
}

// functions that can't go wrong don't need to be written down when they're called. Ones that call themselves only need a look at
// how much room is left
const SAFE: &[&str] = &["if", "for", "while", "match", "sqrt", "abs", "floor", "ceil", "round", "sin", "cos", "tan", "min", "max", "clamp3", "mix3", "rem_by", "trunc", "powi", "powf", "exp", "ln", "atan2", "to_radians", "to_degrees", "clone", "is_empty", "newlst", "new", "upto"];
fn calm(code: &str, outside: &str) -> String {
    let mut bodies: Vec<(String, Vec<String>)> = Vec::new();
    for part in code.split("\nfn f_").skip(1) {
        let Some(name) = part.split('(').next() else { continue };
        let Some(open) = part.find("{\n") else { continue };
        let end = closes(part.as_bytes(), open + 1);
        let b = &part.as_bytes()[open..end.max(open)];
        let mut calls = Vec::new();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'"' { i = past_text(b, i); continue; }
            if b[i] == b'(' {
                let mut k = i;
                while k > 0 && (b[k - 1].is_ascii_alphanumeric() || b[k - 1] == b'_') { k -= 1; }
                if k < i { calls.push(String::from_utf8_lossy(&b[k..i]).into_owned()); }
            } else if b[i] == b'!' && b.get(i + 1) == Some(&b'(') {
                calls.push("!".into());
            }
            i += 1;
        }
        calls.retain(|c| !SAFE.contains(&c.as_str()));
        bodies.push((format!("f_{}", name), calls));
    }
    let mut ok: HashSet<String> = HashSet::new();
    loop {
        let more: Vec<String> = bodies.iter().filter(|(n, c)| !ok.contains(n) && c.iter().all(|x| x == "at" || ok.contains(x))).map(|x| x.0.clone()).collect();
        if more.is_empty() { break; }
        ok.extend(more);
    }
    // and the ones that only call themselves, each other, or those
    let mut round: HashSet<String> = bodies.iter().map(|b| b.0.clone()).collect();
    loop {
        let bad: Vec<String> = bodies.iter().filter(|(n, c)| round.contains(n) && !c.iter().all(|x| x == "at" || round.contains(x))).map(|x| x.0.clone()).collect();
        if bad.is_empty() { break; }
        for b in bad { round.remove(&b); }
    }
    // a function that calls nothing that has to be written down, and that's only used in the plain way, leaves a note of who used it last
    let mut lines: Vec<u32> = Vec::new();
    let mut leaf: HashSet<String> = HashSet::new();
    if !library::on() {
        let mut used: HashMap<&str, usize> = HashMap::new();
        for (p, to) in words(code) { if code[p..to].starts_with("f_") { *used.entry(&code[p..to]).or_default() += 1; } }
        let mut plain: HashMap<&str, usize> = HashMap::new();
        for (p, _) in code.match_indices("let _c = Cs::at(g, ") { if let Some(q) = code[p..].find("); ") { *plain.entry(code[p + q + 3..].split('(').next().unwrap_or("")).or_default() += 1; } }
        for part in code.split("\nfn f_").skip(1) {
            let (Some(name), Some(open)) = (part.split('(').next(), part.find("{\n")) else { continue };
            let name = format!("f_{}", name);
            if ok.contains(&name) || round.contains(&name) { continue; }
            let b = &part[open..closes(part.as_bytes(), open + 1)];
            let inner = words(b).iter().any(|(p, to)| b[*p..*to].starts_with("f_") && !ok.contains(&b[*p..*to]));
            if inner || b.contains("call_line(") || outside.contains(&name) || used.get(&name[..]).copied() != plain.get(&name[..]).map(|n| n + 1) { continue; }
            // its lines: the numbers at the end of the calls in it
            let mine: Vec<u32> = b.match_indices(')').filter_map(|(z, _)| { let t = &b[..z]; let d = t.trim_end_matches(|c: char| c.is_ascii_digit()); if d.ends_with(", ") { t[d.len()..].parse().ok() } else { None } }).collect();
            lines.extend(mine);
            leaf.insert(name);
        }
    }
    let mut out = String::with_capacity(code.len());
    if !leaf.is_empty() { lines.sort(); lines.dedup(); out.push_str(&format!("let _ = LEAF_LINES.set(&{:?});\n", lines)); }
    let mut rest = code;
    while let Some(p) = rest.find("let _c = Cs::at(g, ") {
        out.push_str(&rest[..p]);
        let after = &rest[p..];
        let Some(q) = after.find("); ") else { break };
        let call = &after[q + 3..];
        let name = call.split('(').next().unwrap_or("");
        let line = &after["let _c = Cs::at(g, ".len()..q];
        if ok.contains(name) {} else if round.contains(name) { out.push_str(&format!("deep_enough(g, {}); ", line)); }
        else if leaf.contains(name) && !lines.contains(&line.parse().unwrap_or(0)) { out.push_str(&format!("used_at(g, {}); ", line)); } else { out.push_str(&after[..q + 3]); }
        rest = call;
    }
    out.push_str(rest);
    out
}

thread_local! { static WAS: std::cell::RefCell<Vec<Vec<(String, String)>>> = std::cell::RefCell::new(Vec::new()); }
// A function that only works something out from a few numbers, and calls itself more than once, often works the same thing out again
// and again. It remembers its last answers, and stops doing that when it doesn't help.
fn remember(fns: &str) -> Option<String> {
    if std::env::var("LAKEREK_FORGET").is_ok() || library::on() { return None; }
    let text = format!("\n{}", fns);
    let (mut made, mut at) = (String::new(), 0);
    for f in funs("", fns).iter().skip(1) {
        let fits = |k: &str| matches!(k, "f64" | "i64" | "bool");
        if f.params.is_empty() || f.params.len() > 4 || !f.params.iter().all(|p| fits(&p.1)) || !fits(&f.gives) || f.body.contains("g.") || f.body.contains('"') { continue; }
        let calls = calls_in(&f.body);
        if calls.iter().filter(|c| c.1 == f.name).count() < 2 || !calls.iter().all(|c| c.1 == f.name || SAFE.contains(&&c.1[..]) || matches!(&c.1[..], "deep_enough" | "rem" | "rem_whole" | "rem_by_whole" | "div" | "at" | "to_whole")) { continue; }
        let Some(p) = text[at..].find(&format!("\nfn {}(", f.name)).map(|p| p + at) else { continue };
        let Some(b) = text[p..].find("{\n").map(|b| p + b) else { continue };
        let n = f.params.len();
        let list = |w: &str| f.params.iter().map(|q| format!("{}{}", q.0, w)).collect::<Vec<_>>().join(", ");
        made.push_str(&text[at..p]);
        made.push_str(&text[p..b].replace("mut l_", "l_"));
        made.push_str(&format!("{{\nthread_local! {{ static KNOWN: Known<{n}> = const {{ Known::new() }}; }}\nlet k_ = [{keys}];\nlet r_ = KNOWN.with(|k| k.look(&k_));\nif let Some(v) = r_ {{ return Bits::back(v); }}\nlet v = {name}_work(g, {all});\nKNOWN.with(|k| k.put(&k_, v.bits()));\nv\n}}\n", keys = list(".bits()"), name = f.name, all = list("")));
        made.push_str(&text[p..b].replacen(&format!("fn {}(", f.name), &format!("fn {}_work(", f.name), 1));
        at = b;
    }
    if at == 0 { return None; }
    made.push_str(&text[at..]);
    Some(made[1..].to_string())
}
// numbers that are always whole become real whole numbers
fn with_whole(main: &str, fns: &str, fields: &str, mine: bool, outside: &str) -> Option<(String, String)> {
    if std::env::var("LAKEREK_DECIMALS").is_ok() || library::on() { return None; }
    let all: Vec<numbers::Part> = funs(main, fns).into_iter().map(|f| numbers::Part { name: f.name, params: f.params, gives: f.gives, body: f.body }).collect();
    let (new, extra) = numbers::whole(&all, fields, mine, outside)?;
    let text = format!("\n{}", fns);
    let (mut at, mut made) = (0, String::with_capacity(text.len() + 1000));
    for (f, n) in all.iter().zip(&new).skip(1) {
        let Some((params, gives, body)) = n else { continue };
        let Some(p) = text[at..].find(&format!("\nfn {}(", f.name)).map(|p| p + at) else { return None };
        let b = text[p..].find("{\n").map(|b| p + b)?;
        let end = closes(text.as_bytes(), b + 1);
        if end >= text.len() { return None; }
        let mut head = text[p..b].to_string();
        for (q, w) in params.iter().zip(&f.params) { if q.1 != w.1 { head = head.replacen(&format!("{}: {}", w.0, w.1), &format!("{}: {}", q.0, q.1), 1); } }
        if *gives != f.gives { let k = head.rfind("->")?; head.truncate(k); head.push_str(&format!("-> {} ", gives)); }
        made.push_str(&text[at..p]);
        made.push_str(&head);
        made.push_str("{\n");
        made.push_str(body.trim_end());
        made.push('\n');
        at = end;
    }
    made.push_str(&text[at..]);
    made.push_str(&extra);
    Some((new[0].as_ref()?.2.clone(), made[1..].to_string()))
}
// the main program and its functions
pub fn both(main: &str, fns: &str, fields: &str, mine: bool, outside: &str) -> (String, String) {
    let (a, b) = first_ones(main, fns, fields, mine, outside);
    if WAS.with(|w| w.borrow().is_empty()) { return (a, b); }
    let (c, d) = (lists::quicker(&a, fields), lists::quicker(&b, fields));
    if c != a || d != b { WAS.with(|w| w.borrow_mut().push(vec![(c.clone(), a), (d.clone(), b)])); }
    let (e, f) = things::quicker(&c, &d);
    if e != c || f != d { WAS.with(|w| w.borrow_mut().push(vec![(e.clone(), c), (f.clone(), d)])); }
    (e, f)
}
fn first_ones(main: &str, fns: &str, fields: &str, mine: bool, outside: &str) -> (String, String) {
    WAS.with(|w| w.borrow_mut().clear());
    if std::env::var("LAKEREK_PLAIN").is_ok() || DEBUG_MODE.load(std::sync::atomic::Ordering::Relaxed) { return (main.to_string(), fns.to_string()); }
    const CUT: &str = "\n/*FUNCTIONS*/\n";
    let all = calm(&fixed_parts(&lend(&format!("{}{}{}", main, CUT, fns))), outside);
    let Some((a, b)) = all.split_once(CUT) else { return (main.to_string(), fns.to_string()) };
    let (a, b) = faster(a, b, fields);
    let mut was = vec![vec![(a.clone(), main.to_string()), (b.clone(), fns.to_string())]];
    let (mut c, mut d) = (a, b);
    if let Some((e, f)) = with_whole(&c, &d, fields, mine, outside) {
        was.push(vec![(e.clone(), c), (f.clone(), d)]);
        (c, d) = (e, f);
    }
    if let Some(f) = remember(&d) {
        was.push(vec![(f.clone(), d)]);
        d = f;
    }
    let (e, f) = texts::quicker(&c, &d, fields, outside);
    if e != c || f != d {
        was.push(vec![(e.clone(), c), (f.clone(), d)]);
        (c, d) = (e, f);
    }
    let (e, f) = tables::quick(&c, &d, fields);
    if e != c || f != d { was.push(vec![(e.clone(), c), (f.clone(), d)]); }
    WAS.with(|w| *w.borrow_mut() = was);
    (e, f)
}
// the same program without any of this
pub fn plain(code: &str) -> Option<String> {
    let was = WAS.with(|w| w.borrow_mut().pop()).unwrap_or_default();
    let mut out = code.to_string();
    for (quick, plain) in was {
        // /*PROOF*/ at the end has something else in its place by now
        let own = |t: &str| t.trim_end().trim_end_matches("/*PROOF*/").trim_end().to_string();
        if !quick.trim().is_empty() { out = out.replacen(&own(&quick), &own(&plain), 1); }
    }
    if out != code { Some(out) } else { None }
}

// ---- loops that use every core ----
// A loop can be shared out when no round needs anything from another round: it only counts, adds up whole numbers, keeps the
// best one, or adds to a list. The answers are put together in order, so the result is exactly the same as going one by one.
type Names = HashSet<String>;

fn words(code: &str) -> Vec<(usize, usize)> {
    let s = code.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        if s[i] == b'"' { i = past_text(s, i); continue; }
        if s[i].is_ascii_alphanumeric() || s[i] == b'_' {
            let from = i;
            while i < s.len() && (s[i].is_ascii_alphanumeric() || s[i] == b'_') { i += 1; }
            if &s[from..i] == b"g" && s[i..].starts_with(b".v_") {
                i += 1;
                while i < s.len() && (s[i].is_ascii_alphanumeric() || s[i] == b'_') { i += 1; }
            }
            out.push((from, i));
            continue;
        }
        i += 1;
    }
    out
}
// is this sum always a whole number?   (a + b), (a * 3.0_f64), llen(&x), rem(a, b, 4), (x).floor()
fn whole(e: &str, known: &dyn Fn(&str) -> bool) -> bool {
    let e = e.trim();
    let s = e.as_bytes();
    if s.is_empty() { return false; }
    if let Some(n) = e.strip_suffix("_f64") {
        if let Ok(x) = n.trim_start_matches('-').parse::<f64>() { return x.fract() == 0.0; }
    }
    if s[0] == b'(' {
        let z = closes(s, 1);
        let inside = &e[1..z.min(e.len())];
        let after = &e[(z + 1).min(e.len())..];
        if matches!(after, ".floor()" | ".ceil()" | ".round()" | ".trunc()") { return true; }
        if after == ".abs()" { return whole(inside, known); }
        if !after.is_empty() { return false; }
        // a op b
        let b = inside.as_bytes();
        let mut k = 0;
        while k < b.len() {
            match b[k] {
                b'(' | b'[' | b'{' => { k = closes(b, k + 1) + 1; continue; }
                b'"' => return false,
                b' ' if k + 2 < b.len() && b[k + 2] == b' ' => {
                    return match b[k + 1] {
                        b'+' | b'-' | b'*' => whole(&inside[..k], known) && whole(&inside[k + 3..], known),
                        _ => false,
                    };
                }
                b' ' => return false,
                _ => k += 1,
            }
        }
        return whole(inside, known);
    }
    if s[0] == b'-' { return whole(&e[1..], known); }
    // { let a0 = x; f_steps(g, a0) }
    if s[0] == b'{' {
        if closes(s, 1) + 1 != s.len() { return false; }
        let inside = &e[1..e.len() - 1];
        let b = inside.as_bytes();
        let (mut k, mut last) = (0, 0);
        while k < b.len() { match b[k] { b'"' => { k = past_text(b, k); continue; } b'(' | b'[' | b'{' => { k = closes(b, k + 1) + 1; continue; } b';' => last = k + 1, _ => {} } k += 1; }
        let end = inside[last..].trim();
        return end.starts_with("f_") && whole(end, known);
    }
    if let Some(p) = e.find('(') {
        let z = closes(s, p + 1);
        if z + 1 != s.len() { return false; }
        return match &e[..p] {
            "llen" | "tlen" => true,
            "rem" | "rem_by" | "rem_whole" => { let a = cut(&e[p + 1..z]); whole(a[0], known) && whole(a[1], known) }
            "span_at" => { let a = cut(&e[p + 1..z]); whole(a[0], known) && whole(a[2], known) }
            f if f.starts_with("f_") => known(f),
            _ => false,
        };
    }
    if e.starts_with('i') && e.ends_with(" as f64") { return true; }
    known(e)
}
// the parts between the commas
pub fn cut(inside: &str) -> Vec<&str> {
    let b = inside.as_bytes();
    let (mut k, mut from, mut out) = (0, 0, Vec::new());
    while k < b.len() {
        match b[k] {
            b'"' => { k = past_text(b, k); continue; }
            b'(' | b'[' | b'{' => { k = closes(b, k + 1) + 1; continue; }
            b',' => { out.push(inside[from..k].trim()); from = k + 1; }
            _ => {}
        }
        k += 1;
    }
    out.push(inside[from..].trim());
    out
}

struct Fun { name: String, params: Vec<(String, String)>, gives: String, body: String }
fn funs(main: &str, fns: &str) -> Vec<Fun> {
    let mut out = vec![Fun { name: "run".into(), params: vec![], gives: String::new(), body: main.to_string() }];
    let text = format!("\n{}", fns);
    let mut rest = &text[..];
    while let Some(p) = rest.find("\nfn ") {
        let t = &rest[p + 4..];
        let (Some(o), Some(b)) = (t.find('('), t.find("{\n")) else { break };
        // the } that closes it. Blocks inside it can have a } at the start of a line too
        let end = closes(t.as_bytes(), b + 1).saturating_sub(1).max(b + 1).min(t.len());
        let head = &t[o + 1..b];
        let z = closes(head.as_bytes(), 0);
        let params = cut(&head[..z.min(head.len())]).iter().skip(1).filter_map(|x| x.trim_start_matches("mut ").split_once(": ")).map(|(a, b)| (a.to_string(), b.to_string())).collect();
        out.push(Fun { name: t[..o].to_string(), params, gives: head[(z + 1).min(head.len())..].trim().trim_start_matches("->").trim().to_string(), body: if end > b + 2 { t[b + 2..end].to_string() } else { String::new() } });
        rest = &t[end.min(t.len())..];
    }
    out
}

// which names only ever hold whole numbers. Starts by believing all of them, and drops each one that gets something else
fn whole_names(all: &[Fun], open: bool) -> (Names, Vec<Names>) {
    // what every name is set to
    let mut sets: Vec<Vec<(String, String)>> = Vec::new();
    let mut bad: Vec<Names> = Vec::new();
    let mut gives: HashMap<String, Vec<(usize, String)>> = HashMap::new();
    let mut given: HashMap<String, Vec<(usize, Vec<String>)>> = HashMap::new();
    for (at, f) in all.iter().enumerate() {
        let (mut mine, mut no) = (Vec::new(), Names::new());
        let b = &f.body;
        let s = b.as_bytes();
        let ws = words(b);
        for (k, &(from, to)) in ws.iter().enumerate() {
            let w = &b[from..to];
            let after = &b[to..];
            if from >= 5 && b[..from].ends_with("&mut ") { no.insert(w.to_string()); }
            let eq = if after.starts_with(" = ") { Some(to + 3) } else if after.starts_with(": f64 = ") { Some(to + 8) } else { None };
            if let Some(q) = eq {
                let mut z = q;
                while z < s.len() && s[z] != b';' { match s[z] { b'"' => z = past_text(s, z), b'(' | b'{' | b'[' => z = closes(s, z + 1) + 1, _ => z += 1 } }
                mine.push((w.to_string(), b[q..z.min(b.len())].to_string()));
            } else if ["+=", "-=", "*=", "/=", "%="].iter().any(|o| after.starts_with(&format!(" {}", o))) {
                no.insert(w.to_string());
            }
            if w == "return" {
                let mut z = to;
                while z < s.len() && s[z] != b';' { match s[z] { b'"' => z = past_text(s, z), b'(' | b'{' | b'[' => z = closes(s, z + 1) + 1, _ => z += 1 } }
                gives.entry(f.name.clone()).or_default().push((at, b[to..z.min(b.len())].trim().to_string()));
            }
            if w.starts_with("f_") && after.starts_with("(g") {
                let z = closes(s, to + 1);
                let args: Vec<String> = cut(&b[to + 1..z.min(b.len())]).iter().skip(1).map(|x| x.to_string()).collect();
                // { let a0 = E; let a1 = F; let _c = Cs::at(..); f_x(g, a0, a1) }
                let mut start = from;
                let mut deep = 0;
                while start > 0 { start -= 1; match s[start] { b'}' | b')' | b']' => deep += 1, b'{' | b'(' | b'[' => { if deep == 0 { break; } deep -= 1; } _ => {} } }
                let before = &b[start..from];
                let real: Vec<String> = args.iter().map(|a| before.find(&format!("let {} = ", a)).map_or(a.clone(), |p| { let t = &before[p + a.len() + 7..]; let tb = t.as_bytes(); let mut z = 0; while z < tb.len() && tb[z] != b';' { match tb[z] { b'"' => z = past_text(tb, z), b'(' | b'{' | b'[' => z = closes(tb, z + 1) + 1, _ => z += 1 } } t[..z.min(t.len())].to_string() })).collect();
                given.entry(w.to_string()).or_default().push((at, real));
            }
            let _ = k;
        }
        // one line functions, and the last line of the others
        if f.gives == "f64" {
            let last = b.trim_end().rsplit('\n').next().unwrap_or("").trim();
            if !last.ends_with(';') { gives.entry(f.name.clone()).or_default().push((at, last.to_string())); }
        }
        for (i, (p, t)) in f.params.iter().enumerate() {
            let _ = i;
            if t != "f64" || open || !f.name.starts_with("f_") || f.name.starts_with("f_when_") { no.insert(p.clone()); }
        }
        sets.push(mine);
        bad.push(no);
    }
    let shared_bad: Names = bad.iter().flatten().filter(|n| n.starts_with("g.")).cloned().collect();
    let mut no_fun: Names = all.iter().filter(|f| f.gives != "f64").map(|f| f.name.clone()).collect();
    let mut no_shared = shared_bad;
    loop {
        let mut changed = false;
        for at in 0..all.len() {
            let mut drop: Vec<String> = Vec::new();
            {
                let known = |n: &str| if n.starts_with("g.") { !no_shared.contains(n) } else if n.starts_with("f_") { !no_fun.contains(n) } else { n.starts_with(|c: char| c.is_ascii_lowercase()) && !bad[at].contains(n) };
                for (n, e) in &sets[at] {
                    if (if n.starts_with("g.") { !no_shared.contains(n) } else { !bad[at].contains(n) }) && !whole(e, &known) { drop.push(n.clone()); }
                }
            }
            for n in drop { changed |= if n.starts_with("g.") { no_shared.insert(n) } else { bad[at].insert(n) }; }
        }
        for (f, all_e) in &gives {
            if !no_fun.contains(f) && !all_e.iter().all(|(at, e)| whole(e, &|n: &str| if n.starts_with("g.") { !no_shared.contains(n) } else if n.starts_with("f_") { !no_fun.contains(n) } else { !bad[*at].contains(n) })) { no_fun.insert(f.clone()); changed = true; }
        }
        for (i, f) in all.iter().enumerate() {
            let Some(calls) = given.get(&f.name) else { continue };
            for (k, (p, _)) in f.params.iter().enumerate() {
                if bad[i].contains(p) { continue; }
                if !calls.iter().all(|(at, a)| a.get(k).map_or(false, |e| whole(e, &|n: &str| if n.starts_with("g.") { !no_shared.contains(n) } else if n.starts_with("f_") { !no_fun.contains(n) } else { !bad[*at].contains(n) }))) { bad[i].insert(p.clone()); changed = true; }
            }
        }
        if !changed { break; }
    }
    // only names that are set somewhere count
    let shared: Names = sets.iter().flatten().map(|x| x.0.clone()).filter(|n| n.starts_with("g.") && !no_shared.contains(n)).collect();
    let own = all.iter().enumerate().map(|(i, f)| {
        let mut n: Names = sets[i].iter().map(|x| x.0.clone()).chain(f.params.iter().map(|p| p.0.clone())).filter(|n| !n.starts_with("g.") && !bad[i].contains(n)).collect();
        n.extend(all.iter().filter(|f| f.name.starts_with("f_") && !no_fun.contains(&f.name)).map(|f| f.name.clone()));
        n
    }).collect();
    (shared, own)
}

// rem(a, b, 4) with two whole numbers  ->  rem_whole(a, b, 4),   lget(&x, i, 4) with a whole i  ->  lget_at
fn use_whole(b: &str, known: &dyn Fn(&str) -> bool) -> String {
    let s = b.as_bytes();
    let mut out = String::with_capacity(b.len());
    let mut from = 0;
    for (p, to) in words(b) {
        let w = &b[p..to];
        if !matches!(w, "rem" | "rem_by" | "lget" | "lset" | "lget_into") || !b[to..].starts_with('(') || p > 0 && s[p - 1] == b'.' { continue; }
        let z = closes(s, to + 1);
        let a = cut(&b[to + 1..z.min(b.len())]);
        let ok = if w.starts_with("rem") { a.len() >= 2 && whole(a[0], known) && whole(a[1], known) } else { a.len() >= 3 && whole(a[1], known) };
        if ok {
            out.push_str(&b[from..p]);
            out.push_str(match w { "rem" => "rem_whole", "rem_by" => "rem_by_whole", "lget" => "lget_at", "lset" => "lset_at", _ => "lget_at_into" });
            from = to;
        }
    }
    out.push_str(&b[from..]);
    out
}

// ---- sharing a loop out ----
const FINE: &[&str] = &[
    "if", "for", "while", "loop", "match", "Some", "sqrt", "abs", "floor", "ceil", "round", "sin", "cos", "tan", "min", "max", "clamp3", "mix3", "rem", "rem_by", "rem_whole", "rem_by_whole", "div", "trunc", "powi", "powf", "exp", "ln", "atan2",
    "to_radians", "to_degrees", "is_empty", "upto", "span", "span_at", "llen", "tlen", "from", "cat", "numtxt", "new", "clone", "starts_with", "ends_with", "contains", "round_to", "at", "used_at", "deep_enough",
];
const FINE_INSIDE: &[&str] = &["newlst", "lpush", "lset", "lset_at", "lget", "lget_at", "lget_into", "lget_at_into", "push_str", "push", "get", "get_mut", "Th", "newdct", "dset", "dget", "dhas", "dget_or", "borrow", "len", "tsplit", "lfill", "mkth", "to_string", "chars", "to_uppercase", "to_lowercase", "trim", "vec"];
const PLAIN_KIND: &[&str] = &["f64", "bool", "String"];

fn calls_in(b: &str) -> Vec<(usize, String)> {
    words(b).into_iter().filter(|(p, e)| (b[*e..].starts_with('(') || b[*e..].starts_with("!(") || b[*e..].starts_with("![")) && !b[..*p].ends_with("let ")).map(|(p, e)| (p, b[p..e].to_string())).collect()
}
// values, lists and things, without functions or anything from outside in them. What a round makes itself is only its own
fn own_kind(k: &str) -> bool { words(k).iter().all(|(a, z)| { let w = &k[*a..*z]; matches!(w, "f64" | "i64" | "bool" | "String" | "Lst" | "Dct" | "Th") || w.starts_with('T') && w.len() > 1 && w[1..].bytes().all(|c| c.is_ascii_digit()) }) }
// functions that only use what they're given: they can run beside each other
fn alone_funs(all: &[Fun]) -> Names {
    let mut ok: Names = all.iter().filter(|f| f.name.starts_with("f_") && f.params.iter().all(|p| own_kind(&p.1)) && own_kind(&f.gives) && !words(&f.body).iter().any(|(a, z)| f.body[*a..*z].starts_with("g.v_"))).map(|f| f.name.clone()).collect();
    loop {
        let no: Vec<String> = all.iter().filter(|f| ok.contains(&f.name) && !calls_in(&f.body).iter().all(|(_, c)| FINE.contains(&c.as_str()) || FINE_INSIDE.contains(&c.as_str()) || ok.contains(c))).map(|f| f.name.clone()).collect();
        if no.is_empty() { return ok; }
        for n in no { ok.remove(&n); }
    }
}
// where a statement starts: after ; { } or a new line, at this depth
fn depth_at(b: &str, p: usize) -> usize {
    let s = b.as_bytes();
    let (mut i, mut d) = (0, 0usize);
    while i < p {
        match s[i] { b'"' => { i = past_text(s, i); continue; } b'{' | b'(' | b'[' => d += 1, b'}' | b')' | b']' => d = d.saturating_sub(1), _ => {} }
        i += 1;
    }
    d
}
enum Role { Own, Sum(bool), Best(String, Vec<String>, usize), Follows, Inside(usize) }
struct Plan { roles: Vec<(String, Role)>, lists: Vec<String> }

fn plan(b: &str, kind: &dyn Fn(&str) -> Option<String>, known: &dyn Fn(&str) -> bool, alone: &Names, after: &str) -> Option<Plan> {
    if b.contains("return") || b.contains("COVERED[") || b.contains("dbg_") { return None; }
    let ws = words(b);
    // a break that would end this very loop
    for (p, e) in &ws {
        if matches!(&b[*p..*e], "break" | "continue") {
            // inside a loop of its own?
            let s = b.as_bytes();
            let (mut i, mut deep, mut inner) = (*p, 0, false);
            while i > 0 {
                i -= 1;
                match s[i] {
                    b'}' => deep += 1,
                    b'{' => { if deep > 0 { deep -= 1; continue; } let head = b[..i].trim_end(); let line = head.rsplit(['\n', ';', '{', '}']).next().unwrap_or("").trim(); if line == "loop" || line.starts_with("for ") || line.starts_with("while ") { inner = true; break; } }
                    _ => {}
                }
            }
            if !inner { return None; }
        }
    }
    let mut lists: Vec<String> = Vec::new();
    for (p, c) in calls_in(b) {
        if FINE.contains(&c.as_str()) || alone.contains(&c) { continue; }
        let args = cut(&b[p + c.len() + 1..closes(b.as_bytes(), p + c.len() + 1)]);
        let list = args.first().map(|a| a.trim_start_matches('&').to_string()).unwrap_or_default();
        match c.as_str() {
            // looking things up in a list of plain values that nobody changes
            "lget" | "lget_at" | "lget_into" | "lget_at_into" => { let k = kind(&list)?; if !k.strip_prefix("Lst<").and_then(|x| x.strip_suffix('>')).map_or(false, |x| PLAIN_KIND.contains(&x)) { return None; } }
            "lpush" => { let k = kind(&list)?; if !k.strip_prefix("Lst<").and_then(|x| x.strip_suffix('>')).map_or(false, |x| PLAIN_KIND.contains(&x)) || depth_at(b, p) != depth_at(b, p) { return None; } if !lists.contains(&list) { lists.push(list); } }
            "push_str" | "push" => {}
            _ => return None,
        }
    }
    // a list that's added to isn't looked at
    for l in &lists {
        if ws.iter().filter(|(p, e)| &b[*p..*e] == l).any(|(p, _)| !b[..*p].ends_with("lpush(&")) { return None; }
    }
    // everything that's changed
    let mut set: Vec<String> = Vec::new();
    for (p, e) in &ws {
        let w = &b[*p..*e];
        if !(w.starts_with("l_") || w.starts_with("g.v_") ) { continue; }
        let a = &b[*e..];
        if (a.starts_with(" = ") || b[..*p].ends_with("&mut ") || a.starts_with(".push") || ["+=", "-=", "*=", "/="].iter().any(|o| a.starts_with(&format!(" {}", o)))) && !set.contains(&w.to_string()) { set.push(w.to_string()); }
    }
    // nothing with parts inside is shared: copying one isn't safe beside others
    for (p, e) in &ws {
        let w = &b[*p..*e];
        if (w.starts_with("l_") || w.starts_with("g.v_")) && !set.iter().any(|x| x == w) {
            let k = kind(w)?;
            if !PLAIN_KIND.contains(&k.as_str()) && !(k.starts_with("Lst<") && b[..*p].ends_with('&')) { return None; }
        }
    }
    let mut roles: Vec<(String, Role)> = Vec::new();
    let mut follow: Vec<String> = Vec::new();
    for n in &set {
        let k = kind(n)?;
        if !PLAIN_KIND.contains(&k.as_str()) { return None; }
        let uses: Vec<(usize, usize)> = ws.iter().filter(|(p, e)| &b[*p..*e] == n).cloned().collect();
        let first = uses[0];
        let stmt = |p: usize| p == 0 || b[..p].ends_with('\n') ;
        let end_of = |p: usize| { let s = b.as_bytes(); let mut z = p; while z < s.len() && s[z] != b';' { match s[z] { b'"' => z = past_text(s, z), b'(' | b'{' | b'[' => z = closes(s, z + 1) + 1, _ => z += 1 } } z };
        // set anew in every round, before it's used
        if depth_at(b, first.0) == 0 && stmt(first.0) && b[first.1..].starts_with(" = ") && !uses.iter().skip(1).any(|u| u.0 < end_of(first.0)) { roles.push((n.clone(), Role::Own)); continue; }
        if b[..first.0].ends_with("&mut ") && { let q = b[..first.0].rfind('\n').map_or(0, |x| x + 1); depth_at(b, q) == 0 && b[q..].starts_with("lget") } { roles.push((n.clone(), Role::Own)); continue; }
        // only used in one block inside, and set anew there before it's used
        let s = b.as_bytes();
        if stmt(first.0) && b[first.1..].starts_with(" = ") || b[..first.0].ends_with("&mut ") && b[b[..first.0].rfind('\n').map_or(0, |x| x + 1)..].starts_with("lget") {
            let at = b[..first.0].rfind('\n').map_or(0, |x| x + 1);
            let mut open = at;
            let mut deep = 0;
            while open > 0 { open -= 1; match s[open] { b'}' | b')' | b']' => deep += 1, b'{' | b'(' | b'[' => { if deep == 0 { break; } deep -= 1; } _ => {} } }
            let z = closes(s, open + 1);
            if s[open] == b'{' && uses.iter().all(|u| u.0 > open && u.0 < z) && !uses.iter().skip(1).any(|u| u.0 < end_of(first.0)) { roles.push((n.clone(), Role::Inside(at))); continue; }
        }
        // found = (found + x);
        if k == "f64" && known(n) && uses.len() % 2 == 0 && uses.chunks(2).all(|u| {
            let head = format!(" = ({} + ", n);
            b[u[0].1..].starts_with(&head) && u[1].0 == u[0].1 + 4 && stmt(u[0].0) && { let z = end_of(u[0].0); whole(&b[u[0].1 + 3..z], known) }
        }) {
            let safe = uses.chunks(2).all(|u| { let z = end_of(u[0].0); never_below(&b[u[1].1 + 3..z - 1]) });
            roles.push((n.clone(), Role::Sum(safe)));
            continue;
        }
        // if (x > best) { best = x; who = i; }
        if k == "f64" && uses.len() == 2 && depth_at(b, uses[1].0) == 1 && stmt(uses[1].0) && b[uses[1].1..].starts_with(" = ") {
            let open = b[..uses[1].0].rfind("{\n")?;
            let line = b[..open].rfind('\n').map_or(0, |x| x + 1);
            let cond = b[line..open].trim().strip_prefix("if ")?.trim();
            let mut c = cond;
            while c.starts_with('(') && closes(c.as_bytes(), 1) == c.len() - 1 { c = &c[1..c.len() - 1]; }
            let new = &b[uses[1].1 + 3..end_of(uses[1].0)];
            let op = [" > ", " >= ", " < ", " <= "].iter().find(|o| c == format!("{}{}{}", new, o, n))?;
            let z = closes(b.as_bytes(), open + 1);
            if b[z..].starts_with("} else") { return None; }
            // the others that go with it
            let block = &b[open + 1..z];
            let with: Vec<String> = set.iter().filter(|x| *x != n && ws.iter().filter(|(p, e)| &b[*p..*e] == x.as_str()).all(|(p, e)| *p > open && *p < z && stmt(*p) && b[*e..].starts_with(" = "))).cloned().collect();
            if depth_at(b, open) != 0 || block.contains("if ") || block.contains("loop") || block.contains("for ") { return None; }
            follow.extend(with.iter().cloned());
            roles.push((n.clone(), Role::Best(op.trim().to_string(), with, open + 1)));
            continue;
        }
        roles.push((n.clone(), Role::Follows));
    }
    for (n, r) in roles.iter_mut() { if follow.contains(n) { *r = Role::Follows; } }
    if roles.iter().any(|(n, r)| matches!(r, Role::Follows) && !follow.contains(n)) { return None; }
    // what the last round leaves behind is only kept when it's used later
    let _ = after;
    // a round that only sets things leaves nothing behind but the last one
    if roles.iter().all(|r| matches!(r.1, Role::Own | Role::Inside(_))) && lists.is_empty() { return None; }
    // a list of short new texts is mostly asking for memory, and one core that uses its own again is quicker at that (see prelude_room.rs)
    if lists.iter().any(|l| kind(l).as_deref() == Some("Lst<String>")) && !heavy(b) { return None; }
    Some(Plan { roles, lists })
}
// is this number surely 0 or more? Only the plain cases: fixed numbers, count, and sums, times, remainders and abs of those
fn never_below(e: &str) -> bool {
    let e = e.trim();
    let s = e.as_bytes();
    if s.first() == Some(&b'(') && closes(s, 1) == s.len() - 1 { return never_below(&e[1..s.len() - 1]); }
    for o in [" + ", " * "] {
        let (mut i, mut from, mut all) = (0, 0, true);
        while i < s.len() {
            match s[i] { b'"' => { i = past_text(s, i); continue; } b'(' | b'[' | b'{' => { i = closes(s, i + 1) + 1; continue; } _ => {} }
            if e[i..].starts_with(" - ") || e[i..].starts_with(" / ") { return false; }
            if s[i..].starts_with(o.as_bytes()) { all &= never_below(&e[from..i]); i += 3; from = i; } else { i += 1; }
        }
        if from > 0 { return all && never_below(&e[from..]); }
    }
    if let Some(x) = ["rem(", "rem_by(", "rem_whole(", "rem_by_whole("].iter().find_map(|w| e.strip_prefix(w)) { return closes(x.as_bytes(), 0) == x.len() - 1 && never_below(cut(&x[..x.len() - 1])[0]); }
    if let Some(x) = e.strip_suffix(".abs()") { return x.starts_with('(') && closes(x.as_bytes(), 1) == x.len() - 1; }
    e.strip_suffix("_f64").and_then(|x| x.parse::<f64>().ok()).map_or(false, |x| x >= 0.0) || e.strip_prefix('c').map_or(false, |x| !x.is_empty() && x.bytes().all(|c| c.is_ascii_digit()))
}
fn heavy(body: &str) -> bool { body.contains("loop {") || body.contains("for i") || body.contains("(g") }
fn local(n: &str) -> String { format!("p_{}", n.trim_start_matches("g.")) }
fn renamed(b: &str, names: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(b.len());
    let mut from = 0;
    for (p, e) in words(b) {
        if let Some(n) = names.get(&b[p..e]) { out.push_str(&b[from..p]); out.push_str(n); from = e; }
    }
    out.push_str(&b[from..]);
    out
}
fn share(b: &str, kind: &dyn Fn(&str) -> Option<String>, known: &dyn Fn(&str) -> bool, alone: &Names) -> String {
    let mut out = String::with_capacity(b.len());
    let mut from = 0;
    loop {
        let (f, l) = (b[from..].find("for i"), b[from..].find("\nloop {\nif ("));
        let Some(p) = f.into_iter().chain(l).min().map(|p| p + from) else { break };
        out.push_str(&b[from..p]);
        from = p;
        if b[p..].starts_with("\nloop {") {
            match counted(b, p + 1, kind, known, alone) {
                Some((new, z)) => { out.push('\n'); out.push_str(&new); from = z; }
                None => { out.push_str("\nloop {"); from = p + 7; }
            }
            continue;
        }
        let head_end = b[p..].find(" {").map_or(p, |x| p + x);
        let head = &b[p..head_end];
        let parsed = (|| {
            let (v, r) = head.strip_prefix("for ")?.split_once(" in 0..")?;
            let open = head_end + 2;
            let z = closes(b.as_bytes(), open);
            if z >= b.len() { return None; }
            let inside = &b[open..z];
            let (start, body) = inside.split_once('\n')?;
            let how = plan(body, kind, known, alone, &b[z..])?;
            Some((v.to_string(), r.to_string(), start.to_string(), body.to_string(), how, z))
        })();
        let Some((v, range, start, body, how, z)) = parsed else { out.push_str("for i"); from = p + 5; continue };
        out.push_str(&shared_loop(&v, &range, &start, &body, &how, kind));
        from = z + 1;
    }
    out.push_str(&b[from..]);
    out
}
// loop / loopend if n >= 100 / ... / n = n + 1 / end loop:  a loop that counts by itself
fn counted(b: &str, p: usize, kind: &dyn Fn(&str) -> Option<String>, known: &dyn Fn(&str) -> bool, alone: &Names) -> Option<(String, usize)> {
    let s = b.as_bytes();
    let z = closes(s, p + 6);
    let inside = b.get(p + 7..z)?;
    let (first, rest) = inside.split_once('\n')?;
    let mut c = first.strip_prefix("if ")?.strip_suffix(" { break; }")?.trim();
    let mut not = false;
    loop {
        if c.starts_with('(') && closes(c.as_bytes(), 1) == c.len() - 1 { c = &c[1..c.len() - 1]; }
        else if let Some(x) = c.strip_prefix('!') { not = !not; c = x; }
        else { break; }
    }
    let (n, op, top) = [" >= ", " <= ", " > ", " < "].iter().find_map(|o| c.split_once(o).map(|(a, z)| (a, *o, z)))?;
    if !(n.starts_with("l_") || n.starts_with("g.v_")) || n.contains(' ') || !known(n) { return None; }
    // goes on until n >= top, or until n > top
    let past = match (op, not) { (" >= ", false) | (" < ", true) => false, (" > ", false) | (" <= ", true) => true, _ => return None };
    let body = rest.trim_end();
    let last = body.rfind('\n').map_or(0, |x| x + 1);
    let step = body[last..].strip_prefix(&format!("{} = ({} + ", n, n))?.strip_suffix(");")?;
    let by: f64 = step.strip_suffix("_f64")?.parse().ok()?;
    if !(by >= 1.0 && by.fract() == 0.0 && by < 1e6) || depth_at(body, last) != 0 { return None; }
    let body = &body[..last];
    let set = |w: &str| words(body).iter().any(|(a, e)| &body[*a..*e] == w && (body[*e..].starts_with(" = ") || body[..*a].ends_with("&mut ")));
    if set(n) || !words(top).iter().all(|(a, e)| { let w = &top[*a..*e]; w.ends_with("f64") || w.chars().all(|c| c.is_ascii_digit()) || (w.starts_with("l_") || w.starts_with("g.v_")) && !set(w) && kind(w).as_deref() == Some("f64") }) || top.contains('"') || calls_in(top).len() > 0 { return None; }
    let body = format!("{n} = a0_ + i0_ as f64 * {step};\n{body}");
    let how = plan(&body, kind, known, alone, &b[z..])?;
    let made = shared_loop("i0_", "t0_", "", &body, &how, kind);
    Some((format!("{{ let a0_ = {n}; let t0_ = rounds({n}, {top}, {step}, {past});\n{made}\n{n} = a0_ + t0_ as f64 * {step}; }}"), z + 1))
}
fn shared_loop(v: &str, range: &str, start: &str, body: &str, how: &Plan, kind: &dyn Fn(&str) -> Option<String>) -> String {
    let mut names: HashMap<String, String> = how.roles.iter().map(|(n, _)| (n.clone(), local(n))).collect();
    for l in &how.lists { names.insert(l.clone(), local(l)); }
    let as_written = format!("for {v} in 0..n_ {{ {start}\n{body}}}");
    // a value that's only set in some rounds has to say that it was
    let mut body = body.to_string();
    let mut marks: Vec<(usize, String)> = how.roles.iter().filter_map(|(n, r)| if let Role::Inside(at) | Role::Best(_, _, at) = r { Some((*at, local(n))) } else { None }).collect();
    marks.sort_by(|a, b| b.0.cmp(&a.0));
    for (at, p) in &marks { body.insert_str(*at, &format!("s_{p} = true; ")); }
    // a total that goes up and down remembers how far from 0 it got on the way: past 2^53 it isn't exact any more, even when it comes back
    let far: Vec<(usize, String)> = how.roles.iter().enumerate().filter_map(|(i, (n, r))| if matches!(r, Role::Sum(false)) { Some((i, local(n))) } else { None }).collect();
    for (i, p) in &far {
        let n = &how.roles[*i].0;
        let set = format!("{} = ({} + ", n, n);
        let mut at = 0;
        while let Some(x) = body[at..].find(&set).map(|x| x + at) {
            at = closes(body.as_bytes(), x + n.len() + 4) + 1; // past the ) that closes it, to the ;
            if x > 0 && !matches!(body.as_bytes()[x - 1], b'\n' | b' ' | b'{') || body.as_bytes().get(at) != Some(&b';') { continue; }
            body.insert_str(at + 1, &format!("\nh_{p} = h_{p}.max({n}.abs());"));
        }
    }
    let body = renamed(&body, &names);
    let start = renamed(start, &names);
    let empty = |k: &str| match k { "f64" => "0.0_f64", "bool" => "false", _ => "String::new()" };
    let (mut lets, mut gives, mut kinds, mut join, mut firsts) = (String::new(), Vec::new(), Vec::new(), String::new(), String::new());
    for (i, (n, r)) in how.roles.iter().enumerate() {
        let k = kind(n).unwrap();
        let p = local(n);
        match r {
            Role::Sum(_) => { lets.push_str(&format!("let mut {p}: f64 = 0.0; ")); join.push_str(&format!("{n} = {n} + r.{i}; ")); }
            Role::Own => { lets.push_str(&format!("let mut {p}: {k} = {}; ", empty(&k))); join.push_str(&format!("{n} = r.{i}; ")); }
            // a part where nothing was better says so. Otherwise it'd look like a draw with  >=  and take the others away
            Role::Best(op, with, _) => {
                firsts.push_str(&format!("let b_{p} = {n}; "));
                lets.push_str(&format!("let mut {p}: f64 = b_{p}; let mut s_{p} = false; "));
                let others: String = with.iter().map(|w| format!("{w} = r.{}; ", how.roles.iter().position(|x| &x.0 == w).unwrap())).collect();
                join.push_str(&format!("if r.{i}.1 && r.{i}.0 {op} {n} {{ {n} = r.{i}.0; {others}}} "));
                gives.push(format!("({p}, s_{p})"));
                kinds.push("(f64, bool)".into());
                continue;
            }
            Role::Inside(_) => { lets.push_str(&format!("let mut {p}: {k} = {}; let mut s_{p} = false; ", empty(&k))); join.push_str(&format!("if r.{i}.1 {{ {n} = r.{i}.0; }} ")); gives.push(format!("({p}, s_{p})")); kinds.push(format!("({k}, bool)")); continue; }
            Role::Follows => { lets.push_str(&format!("let mut {p}: {k} = {}; ", empty(&k))); }
        }
        gives.push(p);
        kinds.push(k);
    }
    let mut rooms = String::new();
    for (i, l) in how.lists.iter().enumerate() {
        rooms.push_str(&format!("{l}.borrow_mut().reserve(t.iter().map(|r| r.{}.len()).sum::<usize>()); ", how.roles.len() + i));
        let k = kind(l).unwrap();
        let p = local(l);
        lets.push_str(&format!("let {p}: {k} = newlst(Vec::new()); "));
        gives.push(format!("{{ let v = std::mem::take(&mut *{p}.borrow_mut()); v }}"));
        kinds.push(format!("Vec<{}>", &k[4..k.len() - 1]));
        join.push_str(&format!("{l}.borrow_mut().extend(r.{}); ", how.roles.len() + i));
    }
    for (_, p) in &far { lets.push_str(&format!("let mut h_{p}: f64 = 0.0; ")); gives.push(format!("h_{p}")); kinds.push("f64".into()); }
    // sums stay exact below 2^53. Past that, going one by one could round in another way, so then it does
    let sums: Vec<(usize, String)> = how.roles.iter().enumerate().filter(|(_, x)| matches!(x.1, Role::Sum(_))).map(|(i, x)| (i, x.0.clone())).collect();
    let most = |i: usize| far.iter().position(|x| x.0 == i).map(|k| k + how.roles.len() + how.lists.len());
    let big = if sums.is_empty() { "false".to_string() } else { sums.iter().map(|(i, n)| format!("t.iter().map(|r| r.{i}.abs()).sum::<f64>() + {n}.abs(){} > 4e15", most(*i).map_or(String::new(), |m| format!(" + t.iter().map(|r| r.{m}).fold(0.0, f64::max)")))).collect::<Vec<_>>().join(" || ") };
    let again = if sums.is_empty() { join.clone() } else {
        let big = sums.iter().map(|(i, n)| format!("r.{i}.abs() + {n}.abs(){} > 4e15", most(*i).map_or(String::new(), |m| format!(" + r.{m}")))).collect::<Vec<_>>().join(" || ");
        format!("if ({big}) {{ {as_written} }} else {{ {join}}} ")
    };
    let heavy = heavy(&body);
    let tail = if gives.len() == 1 { "," } else { "" };
    format!(
        "{{ {firsts}let n_ = {range}; let gp_ = SendBox(&*g as *const G);\nlet part_ = |from_: i64, to_: i64| -> ({kinds}{tail}) {{ let mut g_ = g_beside(*gp_.it()); let g = &mut *g_; {lets}\nfor {v} in from_..to_ {{ {start}\n{body}}}\n({gives}{tail}) }};\nlet mut one_ = true;\nif n_ > {least} && !BESIDE.with(|b| b.get()) {{ if let Some(t) = every_core(n_, &SendBox(&part_)) {{ if !({big}) {{ one_ = false; {rooms}for r in t {{ {join}}} }} }} }}\nif one_ {{ let r = part_(0, n_);\n{again}}} }}",
        kinds = kinds.join(", "), gives = gives.join(", "), least = if heavy { 32 } else { 4096 }
    )
}

// may loops use every core?
pub fn share_out(main: &str, fns: &str) -> bool { !(main.contains("tasks_begin()") || main.contains("api_serve") || fns.contains("api_serve")) && std::env::var("LAKEREK_ONE").is_err() }
pub fn faster(main: &str, fns: &str, fields: &str) -> (String, String) {
    let mut all = funs(main, fns);
    let (shared, own) = whole_names(&all, library::on());
    let share_out = share_out(main, fns);
    for i in 0..all.len() {
        let known = |n: &str| shared.contains(n) || own[i].contains(n);
        all[i].body = use_whole(&all[i].body, &known);
    }
    if share_out {
        let alone = alone_funs(&all);
        for i in 0..all.len() {
            let known = |n: &str| shared.contains(n) || own[i].contains(n);
            let f = &all[i];
            let kind = |n: &str| -> Option<String> {
                if let Some(n) = n.strip_prefix("g.") { return fields.lines().find_map(|l| l.trim().strip_prefix(n)?.strip_prefix(": ").map(|t| t.trim_end_matches(',').to_string())); }
                if let Some(p) = f.params.iter().find(|p| p.0 == n) { return Some(p.1.clone()); }
                let key = format!("let mut {}: ", n);
                let p = f.body.find(&key)? + key.len();
                f.body[p..].split(" = ").next().map(|t| t.to_string())
            };
            let new = share(&f.body, &kind, &known, &alone);
            all[i].body = new;
        }
    }
    // back into the text they came from
    let mut out = format!("\n{}", fns);
    let text = out.clone();
    let mut at = 0;
    let mut made = String::with_capacity(text.len());
    for f in all.iter().skip(1) {
        let Some(p) = text[at..].find(&format!("\nfn {}(", f.name)).map(|p| p + at) else { continue };
        let Some(b) = text[p..].find("{\n").map(|b| p + b + 2) else { continue };
        let end = closes(text.as_bytes(), b);
        if end >= text.len() { continue; }
        made.push_str(&text[at..b]);
        made.push_str(f.body.trim_end());
        made.push('\n');
        at = end;
    }
    made.push_str(&text[at..]);
    out = made[1..].to_string();
    (all[0].body.clone(), out)
}
