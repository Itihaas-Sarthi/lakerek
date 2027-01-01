// Counting loops the one way Lakerek writes them:  loop 10  with  count .
// Programs from other languages have a name for the number. Here it becomes `count`, or the first line of the loop says what it is.
use super::*;

struct Head {
    gap: String,
    name: String,
    times: String,
    value: String,
    rest: Option<String>, // what comes after the comma when it's all on one line
    note: String,
}
fn whole(t: &str) -> Option<i64> { t.trim().parse::<i64>().ok() }
fn simple(t: &str) -> bool { t.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.') }
fn wrap(t: &str) -> String { if simple(t) { t.to_string() } else { format!("({})", t) } }
// where a piece of text is, outside brackets and quotes
pub fn outside(t: &str, what: &str) -> Option<usize> {
    let (mut d, mut q) = (0, None);
    for (i, c) in t.char_indices() {
        if let Some(x) = q { if c == x { q = None; } continue; }
        if d == 0 && t[i..].starts_with(what) { return Some(i); }
        match c { '"' | '\'' => q = Some(c), '(' | '[' | '{' => d += 1, ')' | ']' | '}' => d -= 1, _ => {} }
    }
    None
}
// what  count  has to become when the loop starts at a
fn from(a: i64) -> String {
    match a { 0 => "count".to_string(), a if a < 0 => format!("count - {}", -a), a => format!("count + {}", a) }
}
fn head(l: &str) -> Option<Head> {
    let (code, note) = split_comment(l);
    let gap = code[..code.len() - code.trim_start().len()].to_string();
    let t = code.trim().strip_prefix("loop ")?;
    let (name, r) = t.split_once(" from ")?;
    let name = name.trim();
    if name.is_empty() || name.contains(|c: char| !c.is_alphanumeric() && c != '_') { return None; }
    let (r, rest) = match outside(r, ",") { Some(p) => (r[..p].trim(), Some(r[p + 1..].trim().to_string())), None => (r.trim(), None) };
    let (a, z, down) = match outside(r, " down to ") { Some(p) => (&r[..p], &r[p + 9..], true), None => { let p = outside(r, " to ")?; (&r[..p], &r[p + 4..], false) } };
    let (z, by) = match outside(z, " by ") { Some(p) => (&z[..p], z[p + 4..].trim()), None => (z, "1") };
    let (a, z) = (a.trim(), z.trim());
    let (first, last) = (whole(a), whole(z));
    let (times, value) = match (first, last, whole(by)?) {
        (_, _, by) if by < 1 => return None,
        (Some(a), Some(z), by) => {
            let n = (if down { a - z } else { z - a }).div_euclid(by) + 1;
            let value = match (down, by) {
                (false, 1) => from(a),
                (false, _) if a == 0 => format!("count * {}", by),
                (false, _) => format!("{} + count * {}", a, by),
                (true, 1) => format!("{} - count", a),
                (true, _) => format!("{} - count * {}", a, by),
            };
            (n.max(0).to_string(), value)
        }
        (Some(1), None, 1) if !down => (z.to_string(), from(1)),
        (Some(0), None, 1) if !down => (z.strip_suffix(" - 1").filter(|x| simple(x) || outside(x, " ").is_none()).map_or(format!("{} + 1", z), String::from), from(0)),
        (Some(a), None, 1) if !down => (if a < 0 { format!("{} + {}", z, 1 - a) } else { format!("{} - {}", z, a - 1) }, from(a)),
        (Some(a), None, by) if !down && outside(z, " ").is_none() => (format!("floor(({} - {}) / {}) + 1", z, a, by), if a == 0 { format!("count * {}", by) } else { format!("{} + count * {}", a, by) }),
        // from the end back to the start. The end is only safe to ask again when it's a plain name
        (None, Some(z), 1) if down && a.chars().all(|c| c.is_alphanumeric() || c == '_') => (if z == 1 { a.to_string() } else if z < 1 { format!("{} + {}", a, 1 - z) } else { format!("{} - {}", a, z - 1) }, format!("{} - count", a)),
        _ => return None,
    };
    let times = less(&times);
    Some(Head { gap, name: name.to_string(), times, value, rest, note: note.to_string() })
}
// n + 3 - 1 - 2  ->  n
fn less(t: &str) -> String {
    let w: Vec<&str> = t.split(' ').collect();
    let mut n = w.len();
    let mut sum = 0;
    while n > 2 && (w[n - 2] == "+" || w[n - 2] == "-") {
        let Some(v) = whole(w[n - 1]).filter(|v| *v >= 0) else { break };
        sum += if w[n - 2] == "+" { v } else { -v };
        n -= 2;
    }
    let first = w[..n].join(" ");
    if n == w.len() || first.matches('(').count() != first.matches(')').count() { return t.to_string(); }
    match sum { 0 => first, s if s > 0 => format!("{} + {}", first, s), s => format!("{} - {}", first, -s) }
}
fn said(h: &Head, tail: &str) -> String {
    format!("{}loop {}{}{}", h.gap, h.times, tail, if h.note.is_empty() { String::new() } else { format!("  {}", h.note) })
}
fn has_word(l: &str, w: &str) -> bool { fix::rename(l, w, "\u{1}") != l }
fn sets(l: &str, w: &str) -> bool {
    let t = l.trim();
    outside(t, "=").map_or(false, |p| has_word(&t[..p], w)) || t.starts_with("add ") && t.ends_with(&format!(" to {}", w)) || t.starts_with("swap ") && has_word(t, w)
}
fn can_rename(body: &[String], h: &Head) -> bool {
    !body.iter().any(|l| {
        let low = split_comment(l).0.trim().to_lowercase();
        low.starts_with("loop") && !low.starts_with("loopend") || low.starts_with("function ") || ["each(", "only(", "TODO"].iter().any(|w| l.contains(w)) || has_word(l, &h.name) && (has_word(l, "item") || sets(l, &h.name))
    })
}
fn put(l: &str, h: &Head) -> String {
    let v = wrap(&h.value);
    let new = fix::rename(l, &h.name, &v);
    if !v.starts_with('(') { return new; }
    // names[(count + 1) - 1]  is  names[count] , and  f((count + 1))  is  f(count + 1)
    let mut new = new.replace(&format!("({})", v), &v).replace(&format!("[{}]", v), &format!("[{}]", h.value));
    if let Some(k) = h.value.strip_prefix("count + ") { new = new.replace(&format!("[{} - {}]", v, k), "[count]"); }
    new
}

// every counting loop that `want` picks. Each line says which one it was before
pub fn plain(lines: &[String], want: &dyn Fn(usize) -> bool) -> Vec<(Option<usize>, String)> {
    let mut out: Vec<(Option<usize>, String)> = lines.iter().cloned().enumerate().map(|(i, l)| (Some(i), l)).collect();
    // from the last one up, so a loop inside another one is done first
    let mut k = out.len();
    while k > 0 {
        k -= 1;
        let Some(at) = out[k].0.filter(|i| want(*i)) else { continue };
        let Some(h) = head(&out[k].1) else { continue };
        if let Some(rest) = &h.rest {
            if can_rename(std::slice::from_ref(rest), &h) {
                out[k].1 = said(&h, &format!(", {}", put(rest, &h)));
            } else {
                let g = format!("{}  ", h.gap);
                let more = vec![(None, format!("{}{} = {}", g, h.name, h.value)), (None, format!("{}{}", g, rest)), (None, format!("{}end loop", h.gap))];
                out[k] = (Some(at), said(&h, ""));
                out.splice(k + 1..k + 1, more);
            }
            continue;
        }
        let end = format!("{}end loop", h.gap);
        let Some(z) = (k + 1..out.len()).find(|i| split_comment(&out[*i].1).0.trim_end() == end) else { continue };
        let body: Vec<String> = out[k + 1..z].iter().map(|x| x.1.clone()).collect();
        // the number can still be used after the loop
        let fresh = |l: &str| head(l).map_or(false, |x| x.name == h.name) || l.trim().strip_prefix(&format!("{} = ", h.name)).map_or(false, |r| !has_word(r, &h.name));
        let later = out[z + 1..].iter().take_while(|l| !l.1.trim_start().starts_with("end function")).find(|l| has_word(&l.1, &h.name)).map_or(false, |l| !fresh(&l.1));
        if !body.iter().any(|l| has_word(l, &h.name)) && !later {
            out[k].1 = said(&h, "");
        } else if !later && can_rename(&body, &h) && (h.value == "count" || body.iter().filter(|l| has_word(l, &h.name)).count() == 1) {
            for i in k + 1..z { out[i].1 = put(&out[i].1, &h); }
            out[k].1 = said(&h, "");
        } else {
            out[k].1 = said(&h, "");
            let in_gap = body.iter().find(|l| !l.trim().is_empty()).map(|l| l[..l.len() - l.trim_start().len()].to_string()).filter(|g| g.len() > h.gap.len()).unwrap_or(format!("{}  ", h.gap));
            out.insert(k + 1, (None, format!("{}{} = {}", in_gap, h.name, h.value)));
        }
    }
    out
}
// what to write in place of one line, and what to know about it
pub fn tip(l: &str) -> Option<(String, String)> {
    let h = head(l)?;
    let now = said(&h, &h.rest.as_ref().map_or(String::new(), |r| format!(", {}", put(r, &h))));
    Some((now, format!("`count` is the number of the round, so write `{}` where you had `{}`.", h.value, h.name)))
}
