// Takes the small copies out of work with text: joining, printing, looking at a piece or a letter, and loops over the pieces of a text.
// It works on the Rust code after the other passes (see quick.rs). What a program does stays the same.
use super::*;

// inputs that are only read as text, so a look at the text is enough (which word, and which of its inputs)
const READS: &[(&str, &[usize])] = &[
    ("tlen", &[0]), ("tlen_whole", &[0]), ("tget", &[0]), ("letter_in", &[0]), ("tpart", &[0]), ("part_in", &[0]), ("trim_in", &[0]), ("ttrim", &[0]), ("thas", &[0, 1]), ("tsplit", &[0, 1]), ("treplace", &[0, 1, 2]),
    ("tupper", &[0]), ("tlower", &[0]), ("treverse", &[0]), ("tonum", &[0]), ("isnum", &[0]), ("tfind", &[0, 1]), ("dget", &[1]), ("dhas", &[1]), ("dget_or", &[1]), ("dremove", &[1]), ("cat", &[1]),
    ("ljoin", &[1]), ("times_text", &[0]), ("code_of", &[0]), ("code_whole", &[0]), ("lw_code", &[0]), ("lw_bytes", &[0]), ("fsave", &[0, 1]), ("fload", &[0]), ("fappend", &[0, 1]), ("freadlines", &[0]), ("read_words", &[0]), ("tsafe", &[0]), ("sha256", &[0]),
    ("txt", &[0]), ("set_text", &[1]), ("put_text", &[1]), ("set_lower", &[1]), ("set_upper", &[1]), ("lhas_text", &[1]), ("lfind_text", &[1]), ("letters", &[0]), ("cuts", &[0]), ("cuts_by", &[0]), ("pieces", &[0, 1]),
];
// words that change nothing but what they're given to put something in
const QUIET: &[&str] = &[
    "if", "for", "while", "loop", "match", "Some", "sqrt", "abs", "floor", "ceil", "round", "sin", "cos", "tan", "min", "max", "min2", "max2", "clamp3", "mix3", "rem", "rem_by", "rem_whole", "rem_by_whole", "div", "trunc", "powi", "powf", "power", "exp", "ln", "atan2",
    "to_radians", "to_degrees", "is_empty", "upto", "span", "span_at", "llen", "llen_whole", "tlen", "tlen_whole", "from", "cat", "numtxt", "whole_text", "booltxt", "new", "with_capacity", "clone", "starts_with", "ends_with", "contains", "round_to", "to_whole",
    "tget", "letter_in", "tpart", "part_in", "trim_in", "ttrim", "thas", "treplace", "tupper", "tlower", "treverse", "tonum", "isnum", "tfind", "dget", "dhas", "dget_or", "dlen", "times_text", "code_of", "code_whole", "lw_code", "tsplit", "letters", "cuts", "cuts_by", "pieces", "full_lines",
    "txt", "set_text", "set_lower", "set_upper", "push_str", "push", "put_text", "fill", "see", "see_whole", "size", "put_num", "put_whole", "say", "to_string", "lget", "lget_at", "lget_whole", "lsee", "lsee_at", "lsee_whole", "lhas", "lhas_text", "lfind", "lfind_text", "get", "borrow", "is_whole", "ceiling", "len", "letter", "letter_whole", "part", "return",
];

fn is_word(c: u8) -> bool { c.is_ascii_alphanumeric() || c == b'_' }
// past a piece of text, or a letter in quotes
fn past_quotes(s: &[u8], i: usize) -> Option<usize> {
    if s[i] == b'"' { return Some(past_text(s, i)); }
    if s[i] == b'\'' && i + 2 < s.len() && (s[i + 2] == b'\'' || s[i + 1] == b'\\') { return Some((i + if s[i + 1] == b'\\' { 4 } else { 3 }).min(s.len())); }
    None
}
fn bare(e: &str) -> &str {
    let mut e = e.trim();
    while e.starts_with('(') && closes(e.as_bytes(), 1) == e.len() - 1 { e = e[1..e.len() - 1].trim(); }
    e
}
// a plain name:  w_out  l_word  g.v_log  it1
fn name(e: &str) -> bool {
    let n = e.strip_prefix("g.v_").unwrap_or(e);
    !n.is_empty() && n.bytes().all(is_word) && !n.as_bytes()[0].is_ascii_digit() && !matches!(n, "true" | "false" | "g") || e.starts_with("g.v_") && !n.is_empty() && n.bytes().all(is_word)
}
// what's between the quotes, when it's only a text in quotes
fn fixed(e: &str) -> Option<&str> { if e.len() > 1 && e.starts_with('"') && past_text(e.as_bytes(), 0) == e.len() { Some(&e[1..e.len() - 1]) } else { None } }
// word(inputs)
fn call(e: &str) -> Option<(&str, Vec<&str>)> {
    let o = e.find('(')?;
    if o == 0 || !e[..o].bytes().all(|c| is_word(c) || c == b':') || closes(e.as_bytes(), o + 1) != e.len() - 1 { return None; }
    let inside = &e[o + 1..e.len() - 1];
    Some((&e[..o], if inside.trim().is_empty() { vec![] } else { cut(inside) }))
}
fn uses(e: &str, n: &str) -> bool { words(e).iter().any(|(a, z)| &e[*a..*z] == n) }
fn quiet(e: &str) -> bool { calls_in(e).iter().all(|c| QUIET.contains(&c.1.as_str())) && !uses(e, "g") && !e.contains("&mut g") && !e.contains('|') }

// A way to read this text without making a copy. `here` = it has to be good for longer than one line, so it can't look at something
// that's only there for that line
fn see(e: &str, here: bool) -> Option<String> {
    let e = bare(e);
    if fixed(e).is_some() { return Some(e.into()); }
    if let Some(n) = e.strip_suffix(".clone()") { if name(n) { return Some(format!("&{}", n)); } }
    if name(e) { return Some(format!("&{}", e)); }
    // { let v = p.get(4).f_name.clone(); v }
    if let Some(x) = e.strip_prefix("{ let v = ") {
        let z = x.find(".clone();")?;
        let (at, rest) = (&x[..z], &x[z + 9..]);
        if rest.trim() != "v }" { return None; }
        let (who, part) = at.rsplit_once(").f_")?;
        let (who, line) = who.split_once(".get(")?;
        if name(who) && line.bytes().all(|c| c.is_ascii_digit()) && part.bytes().all(is_word) { return Some(format!("&{}", at)); }
        return None;
    }
    let (w, a) = call(e)?;
    // what it looks at
    let place = |x: &str| fixed(x).is_some() || x.strip_prefix('&').map_or(false, name);
    let new = match w {
        "String::from" if a.len() == 1 && fixed(a[0]).is_some() => return Some(a[0].into()),
        "String::new" => return Some("\"\"".into()),
        "tget" | "letter_in" => "letter_in",
        "tpart" | "part_in" => "part_in",
        "ttrim" | "trim_in" => "trim_in",
        "lget" | "lsee" => "lsee",
        "lget_at" | "lsee_at" => "lsee_at",
        "lget_whole" | "lsee_whole" => "lsee_whole",
        _ => return None,
    };
    if here && !place(a[0]) || !place(a[0]) && !new.ends_with("_in") { return None; }
    Some(format!("{}({})", new, a.join(", ")))
}

// ---- joining ----
enum Piece { Fixed(String), Num(String), Whole(String), Yes(String), Letter(String), Look(String), Own(String) }
fn take_apart(e: &str, here: bool, out: &mut Vec<Piece>) {
    let e = bare(e);
    if let Some(("cat", a)) = call(e) {
        if a.len() == 2 {
            take_apart(a[0], here, out);
            return take_apart(a[1].strip_prefix('&').unwrap_or(a[1]), here, out);
        }
    }
    let e = &tidy(e);
    if let Some((w, a)) = call(e) {
        match w {
            "numtxt" if a.len() == 1 => return out.push(Piece::Num(a[0].into())),
            "whole_text" if a.len() == 1 => return out.push(Piece::Whole(a[0].into())),
            "booltxt" if a.len() == 1 => return out.push(Piece::Yes(a[0].into())),
            "letter_of" if a.len() == 2 => return out.push(Piece::Letter(format!("letter_numbered({}, {})", a[0], a[1]))),
            "letter_of_whole" if a.len() == 2 => return out.push(Piece::Letter(format!("letter_numbered_whole({}, {})", a[0], a[1]))),
            _ => {}
        }
    }
    match see(e, here) {
        Some(x) => match fixed(&x) {
            Some(t) => match out.last_mut() { Some(Piece::Fixed(was)) => was.push_str(t), _ => if !t.is_empty() { out.push(Piece::Fixed(t.into())) } },
            None => out.push(Piece::Look(x)),
        },
        None => out.push(Piece::Own(e.into())),
    }
}
fn room(all: &[Piece]) -> usize { all.iter().map(|p| match p { Piece::Fixed(t) => t.len(), Piece::Yes(_) => 5, _ => 7 }).sum::<usize>() + 1 }
fn put(to: &str, p: &Piece) -> String {
    match p {
        Piece::Fixed(t) => format!("{}.push_str(\"{}\");", to, t),
        Piece::Num(e) => format!("put_num(&mut {}, {});", to, e),
        Piece::Whole(e) => format!("put_whole(&mut {}, {});", to, e),
        Piece::Yes(e) => format!("{}.push_str(if {} {{ \"true\" }} else {{ \"false\" }});", to, e),
        Piece::Letter(e) => format!("{}.push({});", to, e),
        Piece::Look(e) => format!("put_text(&mut {}, {});", to, e),
        Piece::Own(e) => format!("{}.push_str(&{});", to, e),
    }
}
fn joined(e: &str) -> String {
    let mut all = Vec::new();
    take_apart(e, false, &mut all);
    // the first one can be a new text already: the others go on the end of it
    let mut out = match all.first() {
        Some(Piece::Own(x)) => { let t = format!("{{ let mut j_: String = {}; ", x); all.remove(0); t }
        _ => format!("{{ let mut j_ = String::with_capacity({}); ", room(&all)),
    };
    for p in &all { out.push_str(&put("j_", p)); out.push(' '); }
    out + "j_ }"
}

// the lines inside a block, cut at every ; that's not inside something else. The last one is what comes after the last ;
fn steps(s: &str) -> Vec<&str> {
    let b = s.as_bytes();
    let (mut i, mut from, mut out) = (0, 0, Vec::new());
    while i < b.len() {
        if let Some(e) = past_quotes(b, i) { i = e; continue; }
        match b[i] {
            b'(' | b'[' | b'{' => { i = closes(b, i + 1) + 1; continue; }
            b';' => { out.push(s[from..i].trim()); from = i + 1; }
            _ => {}
        }
        i += 1;
    }
    out.push(s[from.min(s.len())..].trim());
    out
}
// { let mut s = String::new(); s.push_str(&a); s.push(' '); say(s); }
fn printed(inside: &str) -> Option<String> {
    let all = steps(inside);
    let n = all.len();
    if n < 3 || all[0] != "let mut s = String::new()" || all[n - 2] != "say(s)" || !all[n - 1].is_empty() { return None; }
    let mut ps = Vec::new();
    for x in &all[1..n - 2] {
        if *x == "s.push(' ')" { take_apart("\" \"", false, &mut ps); continue; }
        let a = x.strip_prefix("s.push_str(")?.strip_suffix(')')?;
        if uses(a, "s") { return None; }
        take_apart(a.strip_prefix('&').unwrap_or(a), false, &mut ps);
    }
    let mut out = format!("{{ let mut s = String::with_capacity({}); ", room(&ps));
    for p in &ps { out.push_str(&put("s", p)); out.push('\n'); }
    Some(out + "say(s);\n }")
}
// { let t0 = a; let t1 = b; x.push_str(&t0); x.push_str(&t1); }   Everything is worked out before the first one goes in
fn added(inside: &str) -> Option<String> {
    let all = steps(inside);
    let n = all.len() / 2;
    if n == 0 || all.len() != n * 2 + 1 || !all[n * 2].is_empty() { return None; }
    let to = all[n].strip_suffix(".push_str(&t0)").filter(|t| name(t))?;
    let (mut lets, mut puts) = (String::new(), String::new());
    let mut ps = Vec::new();
    for k in 0..n {
        let e = all[k].strip_prefix(&format!("let t{} = ", k))?;
        if all[n + k] != format!("{}.push_str(&t{})", to, k) { return None; }
        take_apart(e, true, &mut ps);
    }
    for (k, p) in ps.into_iter().enumerate() {
        let t = format!("t{}", k);
        let p = match p {
            Piece::Fixed(t) => Piece::Fixed(t),
            Piece::Num(e) => { lets.push_str(&format!("let {} = {};\n", t, e)); Piece::Num(t) }
            Piece::Whole(e) => { lets.push_str(&format!("let {} = {};\n", t, e)); Piece::Whole(t) }
            Piece::Yes(e) => { lets.push_str(&format!("let {} = {};\n", t, e)); Piece::Yes(t) }
            Piece::Letter(e) => { lets.push_str(&format!("let {} = {};\n", t, e)); Piece::Letter(t) }
            Piece::Look(e) if !uses(&e, to) => { lets.push_str(&format!("let {} = {};\n", t, e)); Piece::Look(t) }
            Piece::Look(e) => { lets.push_str(&format!("let {} = txt({}).to_string();\n", t, e)); Piece::Own(t) }
            Piece::Own(e) => { lets.push_str(&format!("let {} = {};\n", t, e)); Piece::Own(t) }
        };
        puts.push_str(&put(to, &p));
        puts.push('\n');
    }
    Some(format!("{{ {}{} }}", lets, puts))
}

// ---- reading in place ----
// a check between two values:  where its sign is
fn check(e: &str) -> Option<(usize, usize)> {
    let b = e.as_bytes();
    let mut i = 0;
    let mut found = None;
    while i < b.len() {
        if let Some(z) = past_quotes(b, i) { i = z; continue; }
        match b[i] {
            b'(' | b'[' | b'{' => { i = closes(b, i + 1) + 1; continue; }
            b',' | b';' => return None,
            b' ' => for w in [" == ", " != ", " <= ", " >= ", " < ", " > ", " && ", " || ", " as "] {
                if e[i..].starts_with(w) { if found.is_some() || w.starts_with(" &") || w.starts_with(" |") || w == " as " { return None; } found = Some((i, i + w.len())); i += w.len() - 2; break; }
            },
            _ => {}
        }
        i += 1;
    }
    found
}
// text for sure
fn is_text(e: &str) -> bool {
    let e = bare(e);
    fixed(e).is_some() || call(e).map_or(false, |c| matches!(c.0, "String::from" | "String::new" | "tget" | "tpart" | "ttrim" | "tupper" | "tlower" | "cat" | "treplace" | "numtxt" | "booltxt" | "whole_text" | "letter_in" | "part_in" | "trim_in" | "txt"))
}
fn looked(e: &str) -> String { let e = bare(e); format!("txt({})", see(e, false).unwrap_or_else(|| format!("&{}", e))) }
fn one_call(w: &str, a: Vec<String>, method: bool) -> String {
    let quietly = |k: usize| a.iter().enumerate().all(|(i, x)| i == k || quiet(x));
    let plain = |a: &[String]| format!("{}({})", w, a.join(", "));
    if method {
        // .starts_with(&*(x))
        if matches!(w, "starts_with" | "ends_with" | "contains") && a.len() == 1 {
            if let Some(x) = a[0].strip_prefix("&*(").and_then(|x| x.strip_suffix(')')).and_then(|x| see(x, false)) { return format!("{}({})", w, if fixed(&x).is_some() { x } else { format!("txt({})", x) }); }
        }
        return plain(&a);
    }
    // names has "Sam":  the same search, without a copy of the word
    if matches!(w, "lhas" | "lfind") && a.len() == 2 && quietly(1) {
        if let Some(x) = a[1].strip_prefix('&').filter(|x| is_text(x)).and_then(|x| see(x, false)) { return format!("{}_text({}, {})", w, a[0], x); }
    }
    let Some((_, at)) = READS.iter().find(|r| r.0 == w) else { return plain(&a) };
    let new: Vec<String> = a.iter().enumerate().map(|(k, x)| {
        if !at.contains(&k) || !quietly(k) { return x.clone(); }
        x.strip_prefix('&').and_then(|x| see(x, false)).unwrap_or_else(|| x.clone())
    }).collect();
    plain(&new)
}
fn tidy(code: &str) -> String {
    let s = code.as_bytes();
    let mut out = String::with_capacity(code.len() + code.len() / 8);
    let (mut i, mut from) = (0, 0);
    while i < s.len() {
        if let Some(e) = past_quotes(s, i) { i = e; continue; }
        if is_word(s[i]) {
            let a = i;
            while i < s.len() && is_word(s[i]) { i += 1; }
            let w = &code[a..i];
            if i < s.len() && s[i] == b'(' && !matches!(w, "if" | "while" | "match" | "return" | "in") {
                let z = closes(s, i + 1);
                if z >= s.len() { break; }
                let inside = &code[i + 1..z];
                out.push_str(&code[from..a]);
                let method = a > 0 && matches!(s[a - 1], b'.' | b':');
                let new = if w == "cat" && !method { joined(&code[a..z + 1]) } else if inside.trim().is_empty() { format!("{}({})", w, inside) } else {
                    let all: Vec<String> = cut(inside).into_iter().map(tidy).collect();
                    one_call(w, all, method)
                };
                out.push_str(&new);
                i = z + 1;
                from = i;
            }
            continue;
        }
        if s[i] == b'(' {
            // a check of two texts
            let z = closes(s, i + 1);
            if z >= s.len() { break; }
            if let Some((a, b)) = check(&code[i + 1..z]) {
                let (l, r) = (&code[i + 1..i + 1 + a], &code[i + 1 + b..z]);
                if (is_text(l) || is_text(r)) && quiet(l) && quiet(r) {
                    out.push_str(&code[from..i]);
                    out.push_str(&format!("({}{}{})", looked(&tidy(l)), &code[i + 1 + a..i + 1 + b], looked(&tidy(r))));
                    i = z + 1;
                    from = i;
                    continue;
                }
            }
        }
        if s[i] == b'{' && (code[i..].starts_with("{ let mut s = String::new();") || code[i..].starts_with("{ let t0 = ")) {
            let z = closes(s, i + 1);
            if z >= s.len() { break; }
            let inside = &code[i + 1..z];
            if let Some(new) = printed(inside).or_else(|| added(inside)) {
                out.push_str(&code[from..i]);
                out.push_str(&new);
                i = z + 1;
                from = i;
                continue;
            }
        }
        i += 1;
    }
    out.push_str(&code[from..]);
    out
}

// ---- names that hold text: they keep the room they have when they get new words ----
fn refilled(code: &str, kind: &dyn Fn(&str) -> Option<String>) -> String {
    let s = code.as_bytes();
    let mut out = String::with_capacity(code.len());
    let mut from = 0;
    for (a, z) in words(code) {
        if a < from || !code[z..].starts_with(" = ") || !matches!(code[..a].trim_end().bytes().last(), None | Some(b';' | b'{' | b'}')) { continue; }
        let n = &code[a..z];
        if !name(n) || kind(n).as_deref() != Some("String") { continue; }
        let mut e = z + 3;
        while e < s.len() && s[e] != b';' {
            if let Some(x) = past_quotes(s, e) { e = x; continue; }
            if matches!(s[e], b'(' | b'[' | b'{') { e = closes(s, e + 1); }
            e += 1;
        }
        let v = &code[z + 3..e.min(s.len())];
        if e >= s.len() || uses(v, n) || !quiet(v) { continue; }
        let new = match call(v) {
            Some(("tlower", a)) if a.len() == 1 => format!("set_lower(&mut {}, {})", n, a[0]),
            Some(("tupper", a)) if a.len() == 1 => format!("set_upper(&mut {}, {})", n, a[0]),
            _ => match see(v, false) { Some(x) => format!("set_text(&mut {}, {})", n, x), None => continue },
        };
        out.push_str(&code[from..a]);
        out.push_str(&new);
        from = e;
    }
    out.push_str(&code[from..]);
    out
}

// ---- the pieces of a line, when they're only looked at ----
fn parts_kept(body: &str) -> String {
    let mut body = body.to_string();
    let mut all: Vec<String> = Vec::new();
    for (p, _) in body.match_indices(" = tsplit(") {
        let n = body[..p].rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).next().unwrap_or("").to_string();
        if (n.starts_with("w_") || n.starts_with("l_")) && !all.contains(&n) { all.push(n); }
    }
    'names: for n in all {
        let mine = [format!("let mut {n} = g.{};", n.replacen("w_", "v_", 1) + ".clone()"), format!("let mut {n}: Lst<String> = newlst(Vec::new());")];
        let Some(first) = mine.iter().find(|m| body.contains(m.as_str())) else { continue };
        // (where, up to where, what goes there)
        let mut new: Vec<(usize, usize, String)> = Vec::new();
        for (a, z) in words(&body) {
            if body[a..z] != *n || new.last().map_or(false, |l| a < l.1) { continue; }
            if body[..a].ends_with("let mut ") { new.push((a - 8, a - 8 + first.len(), format!("let mut {n} = Parts::new();"))); continue; }
            if body[z..].starts_with(" = tsplit(") {
                let e = closes(body.as_bytes(), z + 10);
                let inside = &body[z + 10..e.min(body.len())];
                if !body[e.min(body.len())..].starts_with(");") || uses(inside, &n) || !quiet(inside) { continue 'names; }
                new.push((a, e + 1, format!("{n}.fill({inside})")));
                continue;
            }
            // lget(&parts, 1, 4)
            let Some(o) = body[..a].strip_suffix("(&").map(|x| x.len()) else { continue 'names };
            let k = body[..o].rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).map_or(0, |x| x + 1);
            let e = closes(body.as_bytes(), o + 1);
            let mut args = cut(&body[o + 1..e.min(body.len())]).iter().skip(1).map(|x| x.to_string()).collect::<Vec<_>>();
            // name, town = split(line, ",")
            let into = if body[k..o].ends_with("_into") && args.len() == 3 { args.pop() } else { None };
            let args = args.join(", ");
            if uses(&args, &n) { continue 'names; }
            let see = match &body[k..o] {
                "lget" | "lget_at" => format!("{n}.see({args}).to_string()"),
                "lsee" | "lsee_at" => format!("{n}.see({args})"),
                "lget_whole" => format!("{n}.see_whole({args}).to_string()"),
                "lsee_whole" => format!("{n}.see_whole({args})"),
                "lget_into" | "lget_at_into" if into.is_some() => format!("set_text({}, {n}.see({args}))", into.unwrap()),
                "lget_whole_into" if into.is_some() => format!("set_text({}, {n}.see_whole({args}))", into.unwrap()),
                "llen" => format!("({n}.size() as f64)"),
                "llen_whole" => format!("{n}.size()"),
                _ => continue 'names,
            };
            new.push((k, e + 1, see));
        }
        for (a, z, t) in new.into_iter().rev() { body.replace_range(a..z, &t); }
    }
    body
}

// ---- loops over the pieces of a text ----
// what each word is an input of: the word before its bracket, which input, and if something else touches it
fn inputs(code: &str) -> HashMap<usize, (String, usize)> {
    let s = code.as_bytes();
    let mut out = HashMap::new();
    let mut open: Vec<(String, usize)> = Vec::new();
    let mut i = 0;
    while i < s.len() {
        if let Some(e) = past_quotes(s, i) { i = e; continue; }
        if is_word(s[i]) {
            let a = i;
            while i < s.len() && is_word(s[i]) { i += 1; }
            if let Some(o) = open.last() { out.insert(a, o.clone()); }
            continue;
        }
        match s[i] {
            b'(' | b'[' | b'{' => {
                let mut k = i;
                while k > 0 && is_word(s[k - 1]) { k -= 1; }
                open.push((if s[i] == b'(' { format!("{}{}", if k > 0 && s[k - 1] == b'.' { "." } else { "" }, &code[k..i]) } else { String::new() }, 0));
            }
            b')' | b']' | b'}' => { open.pop(); }
            b',' => if let Some(o) = open.last_mut() { o.1 += 1 },
            _ => {}
        }
        i += 1;
    }
    out
}
fn reads(w: &str, k: usize) -> bool { w == ".push_str" || w == ".fill" || READS.iter().any(|r| r.0 == w && r.1.contains(&k)) }
// The lines of a loop, when its piece is only looked at and not a text of its own. None when it's used in a way that needs one
fn only_looks(body: &str, n: &str) -> Option<String> {
    let at = inputs(body);
    let mut out = String::with_capacity(body.len());
    let mut from = 0;
    for (a, z) in words(body) {
        if &body[a..z] != n { continue; }
        let (before, after) = (&body[..a], &body[z..]);
        if before.ends_with("let ") || before.ends_with("mut ") || before.ends_with('.') { return None; }
        if after.starts_with(".clone()") {
            out.push_str(&body[from..z]);
            out.push_str(".to_string()");
            from = z + 8;
            continue;
        }
        if before.ends_with("&*") || after.starts_with('.') && ON_TEXT.iter().any(|w| after[1..].starts_with(w)) { continue; }
        if before.ends_with(" = &") && after.starts_with(';') { continue; }
        if before.ends_with('&') {
            if !(after.starts_with(',') || after.starts_with(')')) { return None; }
            let Some((w, k)) = at.get(&a) else { return None };
            if reads(w, *k) { continue; }
            out.push_str(&body[from..z]);
            out.push_str(".to_string()");
            from = z;
            continue;
        }
        if before.ends_with(" == ") || before.ends_with(" != ") || after.starts_with(" == ") || after.starts_with(" != ") { continue; }
        return None;
    }
    out.push_str(&body[from..]);
    Some(out)
}
// can these lines change what this name holds?
fn changes(body: &str, n: &str) -> bool {
    n.starts_with("g.") && uses(body, "g") || words(body).iter().any(|&(a, z)| {
        &body[a..z] == n && (body[z..].starts_with(" = ") || body[z..].starts_with(" += ") || [".push", ".clear", ".get_mut", ".insert", ".take"].iter().any(|w| body[z..].starts_with(w)) || body[..a].ends_with("&mut ") || body[..a].ends_with("let ") || body[..a].ends_with("mut ") || body[..a].ends_with("for "))
    })
}
fn sign_of(t: &str) -> Option<String> {
    match t {
        "\\n" | "\\t" | "\\r" => Some(format!("b'{}'", t)),
        "\\\\" | "\\\"" | "'" => Some(t.as_bytes()[t.len() - 1].to_string()),
        _ if t.len() == 1 && t.is_ascii() => Some(format!("b'{}'", t)),
        _ => None,
    }
}
fn piece_loops(code: &str, kind: &dyn Fn(&str) -> Option<String>) -> String {
    let mut code = code.to_string();
    let mut from = 0;
    while let Some(p) = code[from..].find("loop { let it").map(|p| p + from) {
        from = p + 6;
        if let Some((a, z, new, inside)) = piece_loop(&code, p, kind) {
            code.replace_range(a..z, &new);
            from = a + inside;
        }
    }
    code
}
// where it starts and ends, the new lines, and where the inside of the loop starts in them
fn piece_loop(code: &str, p: usize, kind: &dyn Fn(&str) -> Option<String>) -> Option<(usize, usize, String, usize)> {
    let k: String = code[p + 13..].chars().take_while(|c| c.is_ascii_digit()).collect();
    let head = format!("loop {{ let it{k} = match l{k}.borrow().get(i{k}) {{ Some(x) => x.clone(), None => break }};");
    if !code[p..].starts_with(&head) { return None; }
    let end = closes(code.as_bytes(), p + 6);
    if end >= code.len() { return None; }
    let body = &code[p + head.len()..end];
    let start = code[..p].rfind(&format!("{{ let l{k} = "))?;
    let first = steps(&code[start + 2..p]);
    if first.last() != Some(&"") || first.len() < 3 || !first[1..first.len() - 1].iter().all(|x| x.starts_with("let mut ")) || !first.contains(&format!("let mut i{k} = 0usize").as_str()) { return None; }
    if uses(body, &format!("l{k}")) { return None; }
    let from = first[0].strip_prefix(&format!("let l{k} = "))?;
    let it = format!("it{k}");
    let others: String = first[1..first.len() - 1].iter().map(|x| format!("{};\n", x)).collect();
    let src = format!("sr{k}");
    // what the loop reads: the text itself when it stays as it is, or else a copy of all of it
    let whole = |a: &str| -> Option<(String, String)> {
        if fixed(a).is_some() { return Some((String::new(), a.to_string())); }
        if let Some(n) = a.strip_prefix('&').filter(|n| name(n)) {
            return Some(if changes(body, n) { (format!("let {src} = txt(&{n}).to_string();\n"), format!("&{src}")) } else { (String::new(), a.to_string()) });
        }
        if let Some(x) = a.strip_prefix('&').filter(|x| call(x).is_some() || x.starts_with('{') && closes(x.as_bytes(), 1) == x.len() - 1) { return Some((format!("let {src} = {x};\n"), format!("&{src}"))); }
        call(a)?;
        Some((format!("let {src} = txt({a}).to_string();\n"), format!("&{src}")))
    };
    let (lets, go) = if let Some((w, a)) = call(from) {
        match (w, a.len()) {
            ("tsplit", 2) => {
                let (lets, t) = whole(a[0])?;
                match fixed(a[1]) {
                    Some("") => (lets, format!("letters({t})")),
                    Some(x) => match sign_of(x) { Some(c) => (lets, format!("cuts({t}, {c})")), None => (lets, format!("cuts_by({t}, {})", a[1])) },
                    None => {
                        let n = a[1].strip_prefix('&').filter(|n| name(n) && !changes(body, n))?;
                        (lets, format!("pieces({t}, &{n})"))
                    }
                }
            }
            ("freadlines", 1) => (format!("let {src} = read_words({});\n", a[0]), format!("full_lines(&{src})")),
            // a list nothing else has
            ("dkeys", 1) => (format!("let {src} = {from};\n"), format!("{src}.seen().iter().map(|x| x.as_str())")),
            _ => return None,
        }
    } else {
        // a list of texts that stays as it is
        let n = from.strip_suffix(".clone()").filter(|n| name(n))?;
        if kind(n).as_deref() != Some("Lst<String>") || !quiet(body) { return None; }
        (format!("let {src} = {from};\n"), format!("{src}.seen().iter().map(|x| x.as_str())"))
    };
    let body = only_looks(body, &it)?;
    let top = format!("{{ {lets}{others}for {it} in {go} {{");
    Some((start, end + 1, format!("{top}{body}}}"), top.len()))
}

// ---- looking at letters by their place, in a loop that doesn't change the text ----
fn spots(code: &str, next: &mut usize) -> String {
    let s = code.as_bytes();
    let mut out = String::with_capacity(code.len() + 200);
    let (mut i, mut from) = (0, 0);
    while i < s.len() {
        if let Some(e) = past_quotes(s, i) { i = e; continue; }
        if !is_word(s[i]) { i += 1; continue; }
        let a = i;
        while i < s.len() && is_word(s[i]) { i += 1; }
        let w = &code[a..i];
        if w != "loop" && w != "for" || a > 0 && matches!(s[a - 1], b'.' | b'&') { continue; }
        // to the { that starts its lines
        let mut o = i;
        while o < s.len() && s[o] != b'{' && s[o] != b';' { o = if s[o] == b'(' { closes(s, o + 1) + 1 } else { o + 1 }; }
        if o >= s.len() || s[o] != b'{' { continue; }
        let z = closes(s, o + 1);
        if z >= s.len() { continue; }
        let inside = &code[o + 1..z];
        // only its own core reads what's known about a text
        let apart = inside.contains("every_core(") || inside.contains("SendBox(") || inside.contains("move ") || inside.contains("par_map(") || inside.contains("spawn_job(");
        let mut new = inside.to_string();
        let mut lets = String::new();
        if !apart {
            let mut seen: Vec<String> = Vec::new();
            for w in ["tget(&", "letter_in(&", "tpart(&", "part_in(&", "tlen(&", "tlen_whole(&", "spot_of(&"] {
                for (p, _) in inside.match_indices(w) {
                    if p > 0 && is_word(s[o + p]) { continue; }
                    let n: String = inside[p + w.len()..].chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.')).collect();
                    if name(&n) && inside[p + w.len() + n.len()..].starts_with([',', ')']) && !seen.contains(&n) { seen.push(n); }
                }
            }
            for n in seen {
                if changes(inside, &n) || uses(&code[a..o], &n) && w == "for" && code[a + 4..].starts_with(&n) { continue; }
                let id = format!("sp{}_", *next);
                *next += 1;
                lets.push_str(&format!("let {id} = Spots::new();\n"));
                new = with_spots(&new, &n, &id);
            }
        }
        out.push_str(&code[from..a]);
        out.push_str(&lets);
        out.push_str(&code[a..o + 1]);
        out.push_str(&spots(&new, next));
        from = z;
        i = z;
    }
    out.push_str(&code[from..]);
    out
}
fn with_spots(code: &str, n: &str, id: &str) -> String {
    let s = code.as_bytes();
    let mut out = String::with_capacity(code.len() + 100);
    let (mut i, mut from) = (0, 0);
    while i < s.len() {
        if let Some(e) = past_quotes(s, i) { i = e; continue; }
        if !is_word(s[i]) { i += 1; continue; }
        let a = i;
        while i < s.len() && is_word(s[i]) { i += 1; }
        let w = &code[a..i];
        if !matches!(w, "tget" | "letter_in" | "tpart" | "part_in" | "tlen" | "tlen_whole" | "spot_of") || a > 0 && s[a - 1] == b'.' || !code[i..].starts_with(&format!("(&{}", n)) || !matches!(s.get(i + 2 + n.len()), Some(b',' | b')')) { continue; }
        let z = closes(s, i + 1);
        let inside = with_spots(&code[i + 1..z], n, id);
        let all = cut(&inside);
        let own = if matches!(w, "tget" | "tpart") { ".to_string()" } else { "" };
        out.push_str(&code[from..a]);
        out.push_str(&match (w, all.len()) {
            ("spot_of", 1) => format!("&{id}"),
            ("tlen", 1) => format!("{id}.len({})", all[0]),
            ("tlen_whole", 1) => format!("({id}.size({}) as i64)", all[0]),
            ("tget" | "letter_in", 3) => match all[1].strip_suffix(" as f64)").and_then(|x| x.strip_prefix('(')).filter(|x| name(x) || x.starts_with('(') && closes(x.as_bytes(), 1) == x.len() - 1) {
                Some(x) => format!("{id}.letter_whole({}, {x} as i64, {}){own}", all[0], all[2]),
                None => format!("{id}.letter({}, {}, {}){own}", all[0], all[1], all[2]),
            },
            ("tpart" | "part_in", 3) => format!("{id}.part({}, {}, {}){own}", all[0], all[1], all[2]),
            _ => format!("{w}({inside})"),
        });
        i = z + 1;
        from = i;
    }
    out.push_str(&code[from..]);
    out
}

// ---- texts given to functions, and given back by them ----
// return word.clone()  ->  return word      It's the function's own, and nobody needs it after that
fn given_back(body: String, params: &[(String, String)]) -> String {
    let own = |n: &str| n.starts_with("l_") && (params.iter().any(|p| p.0 == n && p.1 == "String") || body.contains(&format!("let mut {}: String = ", n)));
    let all: Vec<(usize, usize)> = words(&body).into_iter().filter(|&(a, z)| body[..a].ends_with("return ") && body[z..].starts_with(".clone();") && own(&body[a..z])).collect();
    let mut body = body;
    for (_, z) in all.into_iter().rev() { body.replace_range(z..z + 8, ""); }
    body
}
// where the block around this place starts
fn block_at(b: &str, p: usize) -> usize {
    let s = b.as_bytes();
    let (mut i, mut open) = (0, Vec::new());
    while i < p {
        if let Some(e) = past_quotes(s, i) { i = e; continue; }
        match s[i] { b'{' | b'(' | b'[' => open.push(i), b'}' | b')' | b']' => { open.pop(); } _ => {} }
        i += 1;
    }
    open.last().map_or(0, |o| o + 1)
}
// A function that only looks at a text it's given doesn't need a copy of its own. `bodies` are the lines of the program and of each function
// Gives back which inputs those are, and for which of them it also gets what's known about the text (see Spots)
fn lent_inputs(all: &[Fun], bodies: &mut [String], outside: &str) -> (HashMap<String, Vec<usize>>, HashMap<String, Vec<usize>>) {
    let mut lent: HashMap<String, Vec<usize>> = HashMap::new();
    let mut known: HashMap<String, Vec<usize>> = HashMap::new();
    if library::on() || bodies.iter().any(|b| b.contains("spawn_job(")) { return (lent, known); }
    for f in all.iter().skip(1).filter(|f| f.name.starts_with("f_") && !uses(outside, &f.name)) {
        // every place that uses it has to give it everything in the usual way
        let usual = bodies.iter().all(|b| !b.contains(&f.name) || words(b).iter().all(|&(a, z)| {
            if b[a..z] != *f.name { return true; }
            let e = closes(b.as_bytes(), z + 1);
            b[z..].starts_with("(g") && e < b.len() && { let c = cut(&b[z + 1..e]); c[0] == "g" && c.len() == f.params.len() + 1 }
        }));
        if usual { lent.insert(f.name.clone(), (0..f.params.len()).filter(|k| f.params[*k].1 == "String").collect()); }
    }
    for (i, f) in all.iter().enumerate().skip(1) {
        let Some(which) = lent.get_mut(&f.name) else { continue };
        which.retain(|k| match only_looks(&bodies[i], &f.params[*k].0) { Some(b) => { bodies[i] = b; true } None => false });
    }
    lent.retain(|_, w| !w.is_empty());
    // functions that look at a letter by its place, and the ones that hand their text on to those
    for (i, f) in all.iter().enumerate().skip(1) {
        let Some(which) = lent.get(&f.name) else { continue };
        let by_place: Vec<usize> = which.iter().copied().filter(|k| ["tget(&", "letter_in(&", "tpart(&", "part_in(&"].iter().any(|w| bodies[i].contains(&format!("{}{},", w, f.params[*k].0)))).collect();
        if !by_place.is_empty() { known.insert(f.name.clone(), by_place); }
    }
    loop {
        let mut more = false;
        for (i, f) in all.iter().enumerate().skip(1) {
            let Some(which) = lent.get(&f.name) else { continue };
            for (a, z) in words(&bodies[i]) {
                let Some(theirs) = known.get(&bodies[i][a..z]).cloned() else { continue };
                let b = &bodies[i];
                let given = cut(&b[z + 1..closes(b.as_bytes(), z + 1)]);
                let block = steps(&b[block_at(b, a)..a]);
                for t in theirs {
                    let from = block.iter().find_map(|st| st.strip_prefix(&format!("let {} = ", given[t + 1]))).unwrap_or("");
                    let from = from.strip_suffix(".to_string()").unwrap_or(from);
                    for k in which {
                        let mine = known.entry(f.name.clone()).or_default();
                        if from == f.params[*k].0 && !mine.contains(k) { mine.push(*k); more = true; }
                    }
                }
            }
        }
        if !more { break; }
    }
    known.retain(|_, w| !w.is_empty());
    for b in bodies.iter_mut() {
        if !lent.keys().any(|f| b.contains(f.as_str())) { continue; }
        // (from, up to, what goes there)
        let mut new: Vec<(usize, usize, String)> = Vec::new();
        for (a, z) in words(b) {
            let Some(which) = lent.get(&b[a..z]) else { continue };
            let theirs = known.get(&b[a..z]);
            let e = closes(b.as_bytes(), z + 1);
            let given = cut(&b[z + 1..e]);
            let block = steps(&b[block_at(b, a)..a]);
            let place = |t: &str| t.as_ptr() as usize - b.as_ptr() as usize;
            let mut extra = vec!["&Spots::new()".to_string(); theirs.map_or(0, |w| w.len())];
            for k in which {
                let x = given[k + 1];
                new.push((place(x), place(x), "&".into()));
                if !name(x) { continue; }
                // let a0 = word.clone();  ->  let a0 = &word;
                for st in &block {
                    let Some(v) = st.strip_prefix(&format!("let {} = ", x)) else { continue };
                    let v = v.strip_suffix(".to_string()").filter(|n| name(n)).unwrap_or(v);
                    // only what the function can't get at
                    let Some(look) = see(v, true).filter(|l| !l.contains("g.v_") && !uses(l, "g") && !l.starts_with("lsee") && !l.contains(").f_")) else { continue };
                    new.push((place(st), place(st) + st.len(), format!("let {} = {}", x, look)));
                    if let (Some(n), Some(q)) = (look.strip_prefix('&').filter(|n| name(n)), theirs.and_then(|w| w.iter().position(|w| w == k))) { extra[q] = format!("spot_of(&{})", n); }
                }
            }
            if !extra.is_empty() { new.push((e, e, format!(", {}", extra.join(", ")))); }
        }
        new.sort_by(|x, y| y.0.cmp(&x.0));
        for (from, to, t) in new { b.replace_range(from..to, &t); }
    }
    for (i, f) in all.iter().enumerate().skip(1) {
        for k in known.get(&f.name).into_iter().flatten() { bodies[i] = with_spots(&bodies[i], &f.params[*k].0, &format!("sq_{}", f.params[*k].0)); }
    }
    (lent, known)
}

// the main program and its functions
pub fn quicker(main: &str, fns: &str, fields: &str, outside: &str) -> (String, String) {
    let all = funs(main, fns);
    let mut bodies: Vec<String> = all.iter().map(|f| {
        let body = &f.body[..];
        let kind = |n: &str| -> Option<String> {
            let field = |n: &str| fields.lines().find_map(|l| l.trim().strip_prefix(n)?.strip_prefix(": ").map(|t| t.trim_end_matches(',').to_string()));
            if let Some(n) = n.strip_prefix("g.") { return field(n); }
            if let Some(n) = n.strip_prefix("w_") { if body.contains(&format!("let mut w_{n} = g.v_{n}.clone();")) { return field(&format!("v_{n}")); } }
            if let Some(p) = f.params.iter().find(|p| p.0 == n) { return Some(p.1.clone()); }
            let t = body.find(&format!("let mut {n}: ")).map(|p| &body[p + n.len() + 10..])?;
            Some(t[..t.find(" = ")?].to_string())
        };
        piece_loops(&parts_kept(&refilled(&tidy(body), &kind)), &kind)
    }).collect();
    let (lent, known) = lent_inputs(&all, &mut bodies, outside);
    let mut next = 0;
    for (b, f) in bodies.iter_mut().zip(&all) {
        *b = given_back(spots(b, &mut next), &f.params);
        // texts nothing is known about yet
        while let Some(p) = b.find("spot_of(&") { let e = closes(b.as_bytes(), p + 9); b.replace_range(p..e + 1, "&Spots::new()"); }
    }
    let text = format!("\n{}", fns);
    let (mut at, mut made) = (0, String::with_capacity(text.len()));
    for (f, body) in all.iter().zip(&bodies).skip(1) {
        let Some(p) = text[at..].find(&format!("\nfn {}(", f.name)).map(|p| p + at) else { continue };
        let Some(b) = text[p..].find("{\n").map(|b| p + b + 2) else { continue };
        let end = closes(text.as_bytes(), b);
        if end >= text.len() { continue; }
        let mut head = text[at..b].to_string();
        for k in lent.get(&f.name).into_iter().flatten() {
            let n = &f.params[*k].0;
            let from = head.rfind(&format!("\nfn {}(", f.name)).unwrap_or(0);
            let new = head[from..].replacen(&format!("mut {n}: String"), &format!("{n}: &str"), 1);
            head.truncate(from);
            head.push_str(&new);
        }
        for k in known.get(&f.name).into_iter().flatten() {
            let o = head.rfind(&format!("\nfn {}(", f.name)).map_or(0, |x| x + f.name.len() + 5);
            head.insert_str(closes(head.as_bytes(), o), &format!(", sq_{}: &Spots", f.params[*k].0));
        }
        made.push_str(&head);
        made.push_str(body.trim_end());
        made.push('\n');
        at = end;
    }
    made.push_str(&text[at..]);
    (bodies.swap_remove(0), made[1..].to_string())
}
