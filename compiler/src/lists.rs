// Going through lists and filling them, with less work in every round. Runs on the made Rust code after the other passes in quick.rs.
//   loop word in words       the text of each round goes in the same piece of memory, and not in a new one every time
//   loop name in ages        the names were copied for the loop, so each can be moved out of that copy
//   loop 1000, add x to a    the list gets room for all of them at once
//   seen[5]                  the number is written in a small place that needs no memory of its own
//   sums[part(day, 0, 7)] = (sums[part(day, 0, 7)] or 0) + 1      the key is worked out once
use super::*;

const NEXT: &str = ") { Some(x) => x.clone(), None => break };";
// inside the quotes of a text nothing is changed
fn in_quotes(code: &str) -> Vec<(usize, usize)> {
    let (s, mut i, mut all) = (code.as_bytes(), 0, Vec::new());
    while i < s.len() {
        if s[i] == b'"' { let e = past_text(s, i); all.push((i, e)); i = e; }
        else if s[i] == b'\'' && i + 2 < s.len() && (s[i + 2] == b'\'' || s[i + 1] == b'\\') { i += if s[i + 1] == b'\\' { 4 } else { 3 }; }
        else { i += 1; }
    }
    all
}
fn uses(b: &str, n: &str) -> Vec<(usize, usize)> { all_words(b).into_iter().filter(|(a, z)| &b[*a..*z] == n).collect() }
fn all_words(b: &str) -> Vec<(usize, usize)> {
    let (s, mut i, mut all) = (b.as_bytes(), 0, Vec::new());
    while i < s.len() {
        if s[i] == b'"' { i = past_text(s, i); continue; }
        if s[i].is_ascii_alphabetic() || s[i] == b'_' {
            let from = i;
            while i < s.len() && (s[i].is_ascii_alphanumeric() || s[i] == b'_') { i += 1; }
            all.push((from, i));
        } else if s[i].is_ascii_digit() { while i < s.len() && (s[i].is_ascii_alphanumeric() || s[i] == b'_') { i += 1; } } else { i += 1; }
    }
    all
}
// the last place before this one where  head  stands in a block that's still open here. In  { let l1 = { let l1 = a; ... }; loop ...
// the second one is over before the loop starts
fn still_open(code: &str, before: usize, head: &str) -> Option<usize> {
    let start = code[..before].rfind("\nfn ").map_or(0, |p| p + 1);
    let mine = &code[start..before];
    let mut at = mine.len();
    while let Some(p) = mine[..at].rfind(head) {
        if closes(mine.as_bytes(), p) == mine.len() && !in_quotes(mine).iter().any(|q| q.0 < p && p < q.1) { return Some(start + p); }
        at = p;
    }
    None
}
// what  let l2 = ...;  before this place gives it
fn given<'a>(code: &'a str, before: usize, n: &str) -> Option<&'a str> {
    let head = format!("let {} = ", n);
    let p = still_open(code, before, &head)? + head.len();
    let s = code.as_bytes();
    let mut z = p;
    while z < before && s[z] != b';' { z = match s[z] { b'"' => past_text(s, z), b'(' | b'{' | b'[' => closes(s, z + 1) + 1, _ => z + 1 } }
    code.get(p..z)
}
// the kind of a list, and if it was made for this loop only
fn kind_of(code: &str, at: usize, e: &str, kind: &dyn Fn(&str) -> Option<String>) -> Option<(String, bool)> {
    if let Some(w) = ["dkeys(", "tsplit(", "freadlines("].iter().find(|w| e.starts_with(**w)) {
        return if closes(e.as_bytes(), w.len()) == e.len() - 1 { Some(("Lst<String>".into(), true)) } else { None };
    }
    let n = e.strip_suffix(".clone()")?;
    if let Some(k) = n.strip_prefix("it").filter(|k| !k.is_empty() && k.bytes().all(|c| c.is_ascii_digit())) {
        let over = format!("l{}", k);
        let p = still_open(code, at, &format!("let {} = ", over))?;
        let (k, _) = kind_of(code, p, given(code, at, &over)?, kind)?;
        return Some((k.strip_prefix("Lst<")?.strip_suffix('>')?.to_string(), false));
    }
    kind(n).map(|k| (k, false))
}
// is this only looked at, and never given away?
fn only_lent(b: &str, n: &str) -> bool {
    !b.contains("move ") && uses(b, n).iter().all(|(p, e)| {
        let (was, next) = (&b[..*p], &b[*e..]);
        was.ends_with('&') && !was.ends_with("&&") || next.starts_with(".clone()") || next.starts_with(".chars()") || next.starts_with(".len()") || next.starts_with(".starts_with(") || next.starts_with(".ends_with(") || next.starts_with(".contains(")
            || next.starts_with(" == ") || next.starts_with(" != ") || (was.ends_with(" == ") || was.ends_with(" != ")) && next.starts_with(')')
    })
}
fn walks(code: &str, kind: &dyn Fn(usize, &str) -> Option<String>) -> String {
    let quotes = in_quotes(code);
    let mut out = String::with_capacity(code.len() + 200);
    let mut from = 0;
    let mut at = 0;
    while let Some(p) = code[at..].find("loop { let it").map(|p| p + at) {
        at = p + 13;
        if quotes.iter().any(|q| q.0 < p && p < q.1) { continue; }
        let k: String = code[at..].chars().take_while(|c| c.is_ascii_digit()).collect();
        let head = format!("loop {{ let it{k} = match l{k}.borrow().get(i{k}{NEXT}");
        if k.is_empty() || !code[p..].starts_with(&head) { continue; }
        let (it, list) = (format!("it{}", k), format!("l{}", k));
        let body_at = p + head.len();
        let end = closes(code.as_bytes(), p + 6);
        let body = &code[body_at..end];
        let text = given(code, p, &list).and_then(|e| kind_of(code, p, e, &|n| kind(p, n))).filter(|k| k.0 == "Lst<String>");
        out.push_str(&code[from..p]);
        from = body_at;
        match text {
            Some((_, true)) if uses(body, &list).is_empty() => out.push_str(&format!("loop {{ let {it} = match unsafe {{ &mut *{list}.as_ptr() }}.get_mut(i{k}) {{ Some(x) => std::mem::take(x), None => break }};")),
            Some(_) if only_lent(body, &it) => out.push_str(&format!("let mut {it} = String::new();\nloop {{ match {list}.seen().get(i{k}) {{ Some(x) => {it}.clone_from(x), None => break }};")),
            _ => out.push_str(&format!("loop {{ let {it} = match {list}.seen().get(i{k}{NEXT}")),
        }
        // each(names, ...) gives as many as there are
        if body.trim_end().ends_with(&format!("o{k}.push(x);")) {
            let make = format!("let mut o{k} = Vec::new();");
            if let Some(q) = still_open(&out, out.len(), &make).filter(|q| !out[*q..].contains("for i") && !out[*q + make.len()..].contains("let mut o")) {
                out.replace_range(q..q + make.len(), &format!("let mut o{k} = Vec::with_capacity({list}.seen().len());"));
            }
        }
    }
    out.push_str(&code[from..]);
    out
}
// how often a counting loop goes round, when that's easy to see:  3000000_i64   upto(w_n)   to_ - from_
fn rounds_of(range: &str) -> Option<String> {
    if range == "from_..to_" { return Some("to_ - from_".into()); }
    // a text has as many letters as bytes, or fewer
    if let Some(t) = range.strip_prefix("letters(&").and_then(|r| r.strip_suffix(')')) { return if is_name(t) { Some(format!("{}.len() as i64", t)) } else { None }; }
    let r = range.strip_prefix("0..")?.trim();
    let inner = r.strip_prefix("upto(").and_then(|x| x.strip_suffix(')')).unwrap_or(r);
    let inner = inner.trim_start_matches('(').trim_end_matches(')');
    let plain = !inner.is_empty() && inner.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'.');
    if plain { Some(r.to_string()) } else { None }
}
fn fills(code: &str) -> String {
    let quotes = in_quotes(code);
    let s = code.as_bytes();
    let mut out = String::with_capacity(code.len() + 200);
    let mut from = 0;
    let mut at = 0;
    while let Some(p) = code[at..].find("for i").map(|p| p + at) {
        at = p + 5;
        if quotes.iter().any(|q| q.0 < p && p < q.1) || p > 0 && !matches!(s[p - 1], b'\n' | b' ') { continue; }
        let Some(h) = code[p..].find(" {").map(|h| p + h) else { continue };
        let Some(range) = code[p..h].split_once(" in ").and_then(|r| rounds_of(r.1)) else { continue };
        let end = closes(s, h + 2);
        let body = &code[h + 2..end.min(code.len())];
        if body.contains("break") || body.contains("return") || body.contains("continue") { continue; }
        // add x to names,  in every round
        let mut names: Vec<&str> = Vec::new();
        for (i, _) in body.match_indices("\nlpush(&") {
            let n = body[i + 8..].split(',').next().unwrap_or("");
            let ok = !n.is_empty() && n.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'.') && depth_at(body, i + 1) == 0;
            if ok && !names.contains(&n) && !body.contains(&format!("{} = ", n)) { names.push(n); }
        }
        // each(1000, ...)
        let k: String = code[at..].chars().take_while(|c| c.is_ascii_digit()).collect();
        let make = format!("let mut o{k} = Vec::new();");
        let each = !k.is_empty() && code[from..p].trim_end().ends_with(&make) && [format!("o{k}.push(x);"), format!("o{k}.push((x as f64));")].iter().any(|w| body.trim_end().ends_with(w.as_str()));
        if names.is_empty() && !each { continue; }
        out.push_str(&code[from..p]);
        if each { let q = out.rfind(&make).unwrap(); out.replace_range(q..q + make.len(), &format!("let mut o{k} = Vec::with_capacity(room_for({range}));")); }
        for n in names { out.push_str(&format!("more_room(&{n}, {range});\n")); }
        from = p;
    }
    out.push_str(&code[from..]);
    out
}
// where each function starts, so a name's kind is looked up in its own function
fn kind_at(code: &str, fields: &str, p: usize, n: &str) -> Option<String> {
    let field = |n: &str| fields.lines().find_map(|l| l.trim().strip_prefix(n)?.strip_prefix(": ").map(|t| t.trim_end_matches(',').to_string()));
    if let Some(n) = n.strip_prefix("g.") { return field(n); }
    let start = if code.starts_with("fn ") && !code[..p].contains("\nfn ") { 0 } else { code[..p].rfind("\nfn ").map_or(0, |x| x + 1) };
    let mine = &code[start..p];
    for head in [format!("let mut {}: ", n), format!("let {}: ", n), format!("mut {}: ", n)] {
        if let Some(q) = mine.find(&head).map(|q| q + head.len()) {
            let t = &mine[q..];
            let (mut deep, mut z) = (0, 0);
            for c in t.bytes() { match c { b'<' | b'(' => deep += 1, b'>' => deep -= 1, b')' if deep > 0 => deep -= 1, b',' | b')' | b' ' | b';' if deep == 0 => break, _ => {} } z += 1; }
            return Some(t[..z].to_string());
        }
    }
    // the program's own names:  let mut w_names = g.v_names.clone();
    let head = format!("let mut {} = g.", n);
    let q = mine.find(&head)? + head.len();
    field(mine[q..].split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).next()?)
}
// dget(&w_d, &whole_text(x), 8)  ->  dget(&w_d, &whole_key(x), 8)
fn number_keys(code: &str) -> String {
    let quotes = in_quotes(code);
    let s = code.as_bytes();
    let mut out = String::with_capacity(code.len());
    let mut from = 0;
    for (p, e) in all_words(code) {
        if !matches!(&code[p..e], "dget" | "dget_or" | "dset" | "dhas" | "dremove") || !code[e..].starts_with("(&") || quotes.iter().any(|q| q.0 < p && p < q.1) { continue; }
        // past the dictionary
        let end = closes(s, e + 1);
        let mut k = e + 1;
        while k < end && s[k] != b',' { k = match s[k] { b'"' => past_text(s, k), b'(' | b'{' | b'[' => closes(s, k + 1) + 1, _ => k + 1 } }
        let Some(rest) = code.get(k..end).and_then(|r| r.strip_prefix(", ")) else { continue };
        let at = k + 2 + rest.starts_with('&') as usize;
        let Some((w, new)) = [("whole_text(", "whole_key("), ("numtxt(", "num_key(")].into_iter().find(|w| code[at..].starts_with(w.0)) else { continue };
        if at < from || !matches!(s.get(closes(s, at + w.len()) + 1), Some(b',' | b')')) { continue; }
        out.push_str(&code[from..at]);
        out.push_str(new);
        from = at + w.len();
    }
    out.push_str(&code[from..]);
    out
}
// words that only work something out, so doing that once is the same as doing it twice
const CALM: &[&str] = &["cat", "part_in", "whole_text", "numtxt", "whole_key", "num_key", "booltxt", "tpart", "tget", "get", "clone", "from", "rem_by", "rem_whole", "rem_by_whole", "lget", "lget_at", "lget_whole", "to_uppercase", "to_lowercase", "to_string", "trim", "treplace", "abs", "floor", "ceil", "round", "trunc", "times_text", "dget", "dget_or", "max2", "min2"];
fn calm_one(e: &str) -> bool { !e.contains("&mut ") && !e.contains('|') && calls_in(e).iter().all(|c| CALM.contains(&c.1.as_str())) }
// dset(&w_d, KEY, (dget_or(&w_d, &KEY, 0) + 1));  ->  { let key_ = KEY; dset(&w_d, &*key_, (dget_or(&w_d, &key_, 0) + 1)); }
fn keys_once(code: &str) -> String {
    let quotes = in_quotes(code);
    let s = code.as_bytes();
    let mut out = String::with_capacity(code.len());
    let mut from = 0;
    for (p, _) in code.match_indices("dset(&") {
        if p < from || p > 0 && !matches!(s[p - 1], b'\n' | b' ') || quotes.iter().any(|q| q.0 < p && p < q.1) { continue; }
        let end = closes(s, p + 5);
        if !code.get(end..).map_or(false, |c| c.starts_with(");")) { continue; }
        let all = cut(&code[p + 5..end]);
        if all.len() != 3 || all[1].starts_with('&') || all[1].len() < 8 { continue; }
        // the key as it's looked up:  tpart(a, 0, 7)  is  part_in(a, 0, 7)  there, and a copy of a part is just that part
        let plain = |t: &str| t.strip_prefix("{ let v = ").and_then(|t| t.strip_suffix(".clone();\nv }")).or_else(|| t.strip_suffix(".clone()")).filter(|t| t.contains(".get(") && calm_one(t) && !t.contains([';', ' '])).map(|t| format!("&{}", t));
        let lent = if all[1].starts_with("tpart(") && closes(all[1].as_bytes(), 6) == all[1].len() - 1 { Some(format!("part_in({}", &all[1][6..])) } else { plain(all[1]) };
        let whole = |k: &str| all[2].match_indices(k).all(|(i, _)| !all[2][i + k.len()..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == '.'));
        if let Some(k) = lent.filter(|k| calm_one(k) && calm_one(all[2]) && calm_one(all[0]) && !all[2].contains("key_") && whole(k)) {
            out.push_str(&code[from..p]);
            out.push_str(&format!("{{ let key_ = {}; dset({}, key_, {}); }}", k, all[0], all[2].replace(&k, "key_")));
            from = end + 2;
            continue;
        }
        let (key, again) = (all[1], format!("&{}", all[1]));
        if !all[2].contains(&again) || !calm_one(key) || !calm_one(all[2]) || !calm_one(all[0]) || all[2].contains("key_") { continue; }
        out.push_str(&code[from..p]);
        out.push_str(&format!("{{ let key_ = {}; dset({}, &*key_, {}); }}", key, all[0], all[2].replace(&again, "&key_")));
        from = end + 2;
    }
    out.push_str(&code[from..]);
    out
}
fn is_name(n: &str) -> bool { !n.is_empty() && n.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'.') }
// loop x in a, and in it  loop y in b:  x = y  are two single letters most of the time, and then it's one byte each
fn letters_alike(code: &str) -> String {
    let quotes = in_quotes(code);
    let letter = |p: usize, n: &str| n.starts_with("it") && code[..p].rfind(&format!("for {} in ", n)).map_or(false, |q| {
        let over = &code[q + n.len() + 8..p];
        over.starts_with("letters(") && code[q..p].find(" {").map_or(false, |h| closes(&code.as_bytes()[..p], q + h + 2) == p) && !over.contains("\nfn ") && ![" = ", ": ", " in "].iter().any(|w| over.contains(&format!("{}{}", n, w)))
    });
    let mut out = String::with_capacity(code.len());
    let mut from = 0;
    for (p, _) in code.match_indices("(it") {
        if p < from || quotes.iter().any(|q| q.0 < p && p < q.1) { continue; }
        let end = closes(code.as_bytes(), p + 1);
        let Some((a, same, b)) = code.get(p + 1..end).and_then(|e| e.split_once(" == ").map(|x| (x.0, "", x.1)).or_else(|| e.split_once(" != ").map(|x| (x.0, "!", x.1)))) else { continue };
        if !is_name(a) || !is_name(b) || !letter(p, a) || !letter(p, b) { continue; }
        out.push_str(&code[from..p]);
        out.push_str(&format!("({}same_letter({}, {}))", same, a, b));
        from = end + 1;
    }
    out.push_str(&code[from..]);
    out
}
// a list of numbers that gets one more in every round, worked out from the one before:
//   add min(above[count + 1] + 1, row[count] + 1) to row
// the last one is kept at hand, so it doesn't go through the list, and the processor has nothing to guess
const IN_ROWS: &[&str] = &["lpush", "lget_whole", "min2", "max2", "abs", "same_letter", "to_whole", "rem_whole"];
fn rows(code: &str, kind: &dyn Fn(usize, &str) -> Option<String>) -> String {
    let quotes = in_quotes(code);
    let s = code.as_bytes();
    let mut out = String::with_capacity(code.len());
    let mut from = 0;
    for (p, _) in code.match_indices("for i") {
        if p < from || p == 0 || s[p - 1] != b'\n' || quotes.iter().any(|q| q.0 < p && p < q.1) || code[..p].trim_end().ends_with(':') { continue; }
        let Some(h) = code[p..].find(" {").map(|h| p + h + 2) else { continue };
        let end = closes(s, h);
        let Some(body) = code.get(h..end) else { continue };
        if body.contains("for ") || body.contains("loop ") || body.contains("while ") || body.contains('|') || body.contains('"') || body.matches("lpush(&").count() != 1 { continue; }
        let Some(a) = body.find("\nlpush(&").map(|a| a + 1) else { continue };
        let z = closes(body.as_bytes(), a + 6);
        let Some((list, x)) = body.get(a + 7..z).and_then(|t| t.split_once(", ")) else { continue };
        let seen = format!("lget_whole(&{}, ", list);
        if !is_name(list) || !body[z..].starts_with(");") || depth_at(body, a) != 0 || !body.contains(&seen) || body.matches(list).count() != body.matches(&seen).count() + 1 { continue; }
        if calls_in(body).iter().any(|c| !IN_ROWS.contains(&c.1.as_str())) || kind(p, list).as_deref() != Some("Lst<f64>") { continue; }
        let k = code[p + 5..].bytes().position(|c| c == b' ').map_or("", |e| &code[p + 5..p + 5 + e]);
        let was = format!("was_{}", k);
        let mut new = format!("{}{{ let x_ = {}; {} = ({}.seen().len() as i64, x_); lpush(&{}, x_); }}{}", &body[..a], x, was, list, list, &body[z + 2..]);
        new = new.replace(&seen, &format!("lget_last(&{}, &{}, ", was, list)).replace("min2(", "min_quick(").replace("max2(", "max_quick(");
        // cost = if x = y then 0 else 1
        for (yes, no, not) in [("0_i64", "1_i64", "!"), ("1_i64", "0_i64", "")] {
            let tail = format!(" {{ {{ {} }} }} else {{ {{ {} }} }})", yes, no);
            while let Some(t) = new.find(&tail) {
                let Some(q) = new[..t].rfind(" = (if ").filter(|q| closes(new.as_bytes(), q + 4) == t + tail.len() - 1) else { break };
                let n = new[..q].rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.')).next().unwrap_or("").to_string();
                let test = new[q + 7..t].to_string();
                new.replace_range(q + 3..t + tail.len(), &format!("one_if({}{})", not, test));
                if !n.is_empty() { new = new.replace(&format!("({} as f64)", n), &format!("as_part({})", n)); }
            }
        }
        out.push_str(&code[from..p]);
        out.push_str(&format!("let mut {} = (i64::MIN, 0.0_f64);\n{}{}", was, &code[p..h], new));
        from = end;
    }
    out.push_str(&code[from..]);
    out
}
pub fn quicker(code: &str, fields: &str) -> String {
    let code = walks(code, &|p, n| kind_at(code, fields, p, n));
    let code = letters_alike(&keys_once(&number_keys(&fills(&code))));
    rows(&code, &|p, n| kind_at(&code, fields, p, n))
}

// reading a thing straight from JSON text, without making a tree first (see prelude_json.rs). Anything that isn't in order
// gives None, and then the careful way reads it again
pub fn quick_take(i: usize, parts: &[String]) -> String {
    if std::env::var("LAKEREK_PLAIN").is_ok() { return String::new(); }
    let all = |f: &dyn Fn(usize, &String) -> String| parts.iter().enumerate().map(|(k, p)| f(k, p)).collect::<String>();
    format!(
        " fn quick(r: &mut JRead) -> Option<Self> {{ r.open(b'{{')?; {}if !r.shut(b'}}') {{ loop {{ match r.name_here()? {{ {}other => r.other(other, &[{}])? }} if !r.more(b'}}')? {{ break }} }} }} Some(T{i} {{ {} }}) }}",
        all(&|k, _| format!("let mut p{k} = None; ")),
        all(&|k, p| format!("{p:?} if p{k}.is_none() => p{k} = Some(Take::quick(r)?), ")),
        all(&|_, p| format!("{p:?}, ")),
        all(&|k, p| format!("f_{}: p{k}?, ", crate::rid(p))),
    )
}
