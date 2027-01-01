// Your own names always win: a variable called  red  or  start, a function called  list  or  show,
// and a  total  made inside a function is its own, not the  total  of the main program
use super::*;

// words that begin a line, or that are a colour. They can be your names too
const FREE: &[&str] = &["red", "green", "blue", "yellow", "purple", "cyan", "ask", "check", "end", "expect", "pause", "print", "show", "start", "wait", "loopend"];
// the bones of the language: these are never names
pub fn bone(n: &str) -> bool { KEYWORDS.contains(&n) && !FREE.contains(&n) }
fn same(t: Option<&Tok>, n: &str) -> bool { t.and_then(|x| x.id()).map_or(false, |x| x.eq_ignore_ascii_case(n)) }
fn low(t: Option<&Tok>) -> Option<String> { t.and_then(|x| x.id()).map(|x| x.to_lowercase()) }
fn puts(t: Option<&Tok>) -> bool { t.map_or(false, |x| ["=", "+=", "-=", "*=", "/=", "%=", "++", "--"].iter().any(|s| x.is(s))) }

// the variables a line makes:  red = 5    first, last = ...    for end in ends    function f start end =
pub fn makes(t: &[Tok]) -> Vec<String> {
    let mut out = Vec::new();
    let first = t.first().and_then(|x| x.id()).unwrap_or("");
    if matches!(first, "function" | "def" | "func" | "fn") {
        let from = if t.get(2).map_or(false, |x| x.is(".")) { 4 } else { 2 };
        let mut after_as = false;
        for x in t.iter().skip(from) {
            if x.is("=") || x.is("{") || x.is(":") && first != "def" { break; }
            if let Some(n) = x.id() {
                if n == "gives" { break; }
                if !after_as && n != "as" { out.push(n.to_lowercase()); }
                after_as = n == "as";
            }
        }
        return out;
    }
    if matches!(first, "loop" | "for" | "foreach") {
        if let Some(e) = t.iter().position(|x| matches!(x.id(), Some("in" | "from" | "of"))) {
            t[1..e.max(1)].iter().filter_map(|x| x.id()).filter(|n| !matches!(*n, "each" | "every" | "let" | "const" | "var")).for_each(|n| out.push(n.to_lowercase()));
        }
        return out;
    }
    if matches!(first, "thing" | "class" | "test" | "import") && !t.get(1).map_or(false, |x| x.is("=")) { return out; }
    // before the first = that isn't inside brackets, there are only names and commas
    let Some(e) = t.iter().position(|x| x.is("=") || x.is("(") || x.is("[")).filter(|e| t[*e].is("=")) else { return out };
    let from = if e > 1 && matches!(first, "fixed" | "saved" | "live" | "own" | "shared" | "let" | "var" | "const" | "int" | "float" | "double" | "bool" | "boolean" | "string" | "auto" | "private" | "global") && !t[1].is(",") { 1 } else { 0 };
    if t[from..e].iter().enumerate().all(|(i, x)| if i % 2 == 1 { x.is(",") } else { x.id().is_some() }) {
        t[from..e].iter().step_by(2).filter_map(|x| x.id()).for_each(|n| out.push(n.to_lowercase()));
    }
    out
}

// before anything else reads the lines
pub fn first(lines: &mut [(usize, Vec<Tok>)]) -> R<()> {
    let mut vars: HashSet<String> = HashSet::new();
    let mut funcs: HashSet<String> = HashSet::new();
    let things: HashSet<String> = lines.iter().filter(|(_, t)| same(t.first(), "thing")).filter_map(|(_, t)| low(t.get(1))).collect();
    for (ln, t) in lines.iter() {
        // when get "/shifts/{end}" text start
        if same(t.first(), "when") {
            if let Some(Tok::Str(p) | Tok::Tpl(p)) = t.get(2) {
                p.split(['{', '}', '/', ' ', ':']).chain(t[3..].iter().filter_map(|x| x.id()).filter(|w| !matches!(*w, "as" | "new" | "return" | "free"))).map(|w| w.to_lowercase())
                    .filter(|w| !bone(w) && !things.contains(w) && !matches!(w.as_str(), "number" | "text" | "yesno" | "list") && !soft_word(w) && (FREE.contains(&w.as_str()) || one_builtin(w).is_some()) && (p.contains(&format!("{}}}", w)) || t[3..].iter().any(|x| same(Some(x), w))))
                    .for_each(|w| { vars.insert(w); });
            }
        }
        for n in makes(t) {
            if bone(&n) && t.get(1).map_or(false, |x| x.is("=")) {
                return Err(dg(*ln, format!("`{}` is one of the words Lakerek is built from, so it can't be a name.", n), format!("pick another name, like: my_{}", n)).hl(&n).swap(&format!("my_{}", n)));
            }
            if FREE.contains(&n.as_str()) { vars.insert(n); }
        }
        if t.first().and_then(|x| x.id()) == Some("function") && !t.get(2).map_or(false, |x| x.is(".")) {
            if let Some(n) = low(t.get(1)).filter(|n| !bone(n) && !matches!(n.as_str(), "print" | "ask" | "end") && (!soft_word(n) && (FREE.contains(&n.as_str()) || one_builtin(n).is_some()) || NET_WORDS.contains(&n.as_str()) || API_WORDS.contains(&n.as_str()))) { funcs.insert(n); }
        }
    }
    if vars.is_empty() && funcs.is_empty() { return Ok(()); }
    let var = |n: &str| format!("{}{}0b", n, MARK);
    let func = |n: &str| format!("{}{}3b", n, MARK);
    for (ln, t) in lines.iter_mut() {
        let head = t.first().and_then(|x| x.id()).unwrap_or("").to_string();
        let made = makes(t);
        let e = t.iter().position(|x| x.is("=")).unwrap_or(0);
        // a line of one function that calls itself, and nothing that could stop it
        if head == "function" && e + 1 < t.len() {
            if let Some(n) = low(t.get(1)).filter(|n| funcs.contains(n)) {
                if t[e..].windows(2).any(|w| same(Some(&w[0]), &n) && w[1].is("(")) && !t[e..].iter().any(|x| matches!(x.id(), Some("if" | "and" | "or" | "otherwise"))) {
                    return Err(dg(*ln, format!("This `{}` calls itself, and never stops.", n), format!("inside your own `{}`, that word is your function and not Lakerek's. Give yours another name, like: my_{}", n, n)).hl(&n).swap(&format!("my_{}", n)));
                }
            }
        }
        for i in 0..t.len() {
            // shift(start = 9):  a part of a thing keeps its name
            if t.get(i + 1).map_or(false, |x| x.is("=")) && i > e_of(t) {
                let (mut k, mut deep) = (i, 0);
                while k > 0 { k -= 1; if t[k].is(")") { deep += 1; } else if t[k].is("(") { if deep == 0 { break; } deep -= 1; } }
                if k > 0 && t[k].is("(") && low(t.get(k - 1)).map_or(false, |n| things.contains(&n)) { continue; }
            }
            // the names of a thing's parts stay as they are
            if head == "thing" && i > 0 && (t[i - 1].id() == Some("has") || t[i - 1].is(",")) { continue; }
            // a part of something, or the kind of an input:  n as number gives list
            let after = i > 0 && (t[i - 1].is(".") || head == "function" && i < e && matches!(t[i - 1].id(), Some("as" | "gives")) || t[i - 1].id() == Some("of") && i < e && head == "function");
            // where a line, or a part of a one-line if, begins
            let begins = i == 0 || matches!(t[i - 1].id(), Some("then" | "else" | "otherwise")) || t[i - 1].is(",") && matches!(head.as_str(), "if" | "else") && !t[..i].iter().any(|x| x.is("(") || x.is("["));
            let next = t.get(i + 1);
            let nid = next.and_then(|x| x.id());
            let given = matches!(next, Some(Tok::Num(_) | Tok::Str(_) | Tok::Tpl(_))) || nid.map_or(false, |w| !KEYWORDS.contains(&w) || matches!(w, "yes" | "no" | "true" | "false" | "not")) && !nid.map_or(false, |w| matches!(w, "to" | "from" | "in" | "by" | "then" | "between" | "starts" | "ends" | "contains" | "where" | "of" | "unless" | "until"));
            let open = next.map_or(false, |x| x.is("("));
            let new = match &t[i] {
                Tok::Id(n) if !after => {
                    let n = n.to_lowercase();
                    let is_head = i == 1 && head == "function";
                    if is_head { funcs.contains(&n).then(|| func(&n)) }
                    else if made.contains(&n) && vars.contains(&n) && (i <= e || matches!(head.as_str(), "loop" | "for" | "foreach" | "function" | "def")) && (i < e || e == 0 || head == "function") { Some(var(&n)) }
                    else if funcs.contains(&n) && (open || given || begins && !puts(next) || !vars.contains(&n)) && !(head == "end" && i == 0) { Some(func(&n)) }
                    else if vars.contains(&n) {
                        let colour = COLOURS.contains(&n.as_str());
                        let drawn = colour && i + 1 == t.len() && i > 0 && (head == "color" || head == "colour" || shape_arity(&head).is_some()) && !t[i - 1].is("=");
                        let built_in = if colour { drawn } else if begins { !(puts(next) || next.map_or(false, |x| x.is(".") || x.is("[") || x.is(",") && i == 0)) } else { open || given };
                        (!built_in).then(|| var(&n))
                    } else { None }
                }
                _ => None,
            };
            if let Some(x) = new { t[i] = Tok::Id(x); }
        }
        // the address of a route keeps the names people see
        let from = if head == "when" { 3.min(t.len()) } else { 0 };
        swap_tpl(&mut t[from..], &mut |n, open| if funcs.contains(n) && open { Some(func(n)) } else if vars.contains(n) && !open { Some(var(n)) } else { None });
    }
    Ok(())
}
// the first = outside brackets, or nothing
fn e_of(t: &[Tok]) -> usize { t.iter().position(|x| x.is("(")).unwrap_or(usize::MAX) }
// only the words inside "{ }"
fn swap_tpl(t: &mut [Tok], f: &mut dyn FnMut(&str, bool) -> Option<String>) {
    for x in t.iter_mut() {
        if let Tok::Tpl(_) = x { swap_words(std::slice::from_mut(x), f); }
    }
}

// ---- a function's own variables ----
fn says(t: &[Tok], n: &str) -> bool {
    let mut found = false;
    for (i, x) in t.iter().enumerate() {
        match x {
            Tok::Id(w) if (i == 0 || !t[i - 1].is(".")) && w.eq_ignore_ascii_case(n) => return true,
            Tok::Tpl(_) => { swap_words(&mut [x.clone()], &mut |w, _| { found |= w == n; None }); if found { return true; } }
            _ => {}
        }
    }
    false
}
// Each function that makes a variable of its own before it reads it, and gives it back, has its own.
// `own total = 0`  says it, and  `shared total = 0`  says the opposite
pub fn locals(lines: &mut Vec<(usize, Vec<Tok>)>) {
    let is = |t: &[Tok], k: usize, w: &str| t.get(k).and_then(|x| x.id()) == Some(w);
    // where each block begins and ends
    let mut blocks: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let t = &lines[i].1;
        let kind = ["function", "when", "test"].into_iter().find(|k| is(t, 0, k) && !t.get(1).map_or(true, |x| x.is("=") || x.is(".")));
        if let Some(k) = kind {
            let whole = k != "function" || t.last().map_or(false, |x| x.is("=")) || t.iter().any(|x| x.id() == Some("gives")) && t.last().map_or(false, |x| x.is("="));
            if whole {
                if let Some(z) = (i + 1..lines.len()).find(|j| is(&lines[*j].1, 0, "end") && is(&lines[*j].1, 1, k)) {
                    blocks.push((i, z));
                    i = z;
                }
            }
        }
        i += 1;
    }
    // own / shared  at the start of a line
    let mut said: HashMap<(usize, String), bool> = HashMap::new();
    for i in 0..lines.len() {
        let t = &mut lines[i].1;
        if matches!(t.first().and_then(|x| x.id()), Some("own" | "shared")) && t.len() > 3 && t[1].id().is_some() && t[2].is("=") {
            let own = is(t, 0, "own");
            t.remove(0);
            if let Some(b) = blocks.iter().find(|b| b.0 < i && i < b.1) { said.insert((b.0, low(lines[i].1.first()).unwrap_or_default()), own); }
        }
    }
    if blocks.is_empty() { return; }
    let inside = |i: usize| blocks.iter().any(|b| b.0 <= i && i <= b.1);
    let mut main: HashSet<String> = HashSet::new();
    let mut kept: HashSet<String> = HashSet::new();
    for (i, (_, t)) in lines.iter().enumerate() {
        if inside(i) { continue; }
        for n in makes(t) {
            if matches!(t[0].id(), Some("fixed" | "saved" | "live")) && t.len() > 2 && !t[1].is("=") { kept.insert(n); } else if !is(t, 0, "function") { main.insert(n); }
        }
    }
    // what each function calls, so a variable that others change for it stays shared
    let names: HashMap<String, (usize, usize)> = blocks.iter().filter(|b| is(&lines[b.0].1, 0, "function")).filter_map(|b| {
        let t = &lines[b.0].1;
        let k = if t.get(2).map_or(false, |x| x.is(".")) { 3 } else { 1 };
        low(t.get(k)).map(|n| (n, *b))
    }).collect();
    let calls = |b: (usize, usize)| -> HashSet<String> { lines[b.0 + 1..b.1].iter().flat_map(|l| l.1.iter()).filter_map(|x| x.id().map(|n| n.to_lowercase())).filter(|n| names.contains_key(n)).collect() };
    let mut jobs: Vec<((usize, usize), String)> = Vec::new();
    let mut odd: Vec<Diag> = Vec::new();
    for b in &blocks {
        let given: HashSet<String> = makes(&lines[b.0].1).into_iter().collect();
        let mut seen: HashSet<String> = HashSet::new();
        let mut depth = 0i32;
        for i in b.0 + 1..b.1 {
            let t = &lines[i].1;
            let ends = is(t, 0, "end");
            if ends { depth -= 1; }
            for n in makes(t) {
                if !main.contains(&n) || given.contains(&n) || !seen.insert(n.clone()) { continue; }
                match said.get(&(b.0, n.clone())) { Some(true) => { jobs.push((*b, n)); continue } Some(false) => continue, None => {} }
                if kept.contains(&n) || depth != 0 || !is(t, 0, &n) || !t.get(1).map_or(false, |x| x.is("=")) || says(&t[2..], &n) { continue; }
                if (b.0 + 1..i).any(|j| says(&lines[j].1, &n)) { continue; }
                let back = (i + 1..b.1).any(|j| { let t = &lines[j].1; t.iter().position(|x| x.id() == Some("return")).map_or(false, |k| says(&t[k..], &n)) });
                // does a function it calls work on the same one?
                let mut todo: Vec<String> = calls(*b).into_iter().collect();
                let mut been: HashSet<String> = todo.iter().cloned().collect();
                let mut others = false;
                while let Some(f) = todo.pop() {
                    let g = names[&f];
                    if g == *b { continue; }
                    others |= !makes(&lines[g.0].1).contains(&n) && (g.0 + 1..g.1).any(|j| says(&lines[j].1, &n));
                    for c in calls(g) { if been.insert(c.clone()) { todo.push(c); } }
                }
                if back && !others {
                    jobs.push((*b, n));
                } else if !others && !page_on() && is(&lines[b.0].1, 0, "function") && (i + 1..b.1).any(|j| { let t = &lines[j].1; makes(t).contains(&n) && says(&t[2..], &n) }) && (0..lines.len()).filter(|j| !inside(*j)).any(|j| { let t = &lines[j].1; makes(t).contains(&n) && says(&t[2..], &n) }) {
                    // both count with it: that's nearly always two things with one name
                    odd.push(dg(lines[i].0, format!("This `{}` is the same `{}` as in the main program, so this changes it there too.", plain(&n), plain(&n)), format!("if this function needs one of its own, write:  own {} = ...    If they should be the same:  shared {} = ...", plain(&n), plain(&n))).hl(plain(&n)));
                }
            }
            if !ends && (matches!(t.first().and_then(|x| x.id()), Some("loop" | "try" | "check" | "all")) && !t.get(1).map_or(false, |x| x.is("=")) || is(t, 0, "if") && !t.iter().any(|x| x.is(",") || x.id() == Some("then")) || matches!(t.first().and_then(|x| x.id()), Some("while" | "for" | "repeat"))) { depth += 1; }
        }
    }
    for ((a, z), n) in jobs {
        let new = format!("{}{}4b", n, MARK);
        for (_, t) in lines[a + 1..z].iter_mut() { swap_words(t, &mut |w, _| (w == n).then(|| new.clone())); }
    }
    look::two_names(odd);
}
