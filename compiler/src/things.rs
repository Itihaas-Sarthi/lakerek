// Looking inside a thing without copying what's in it. This runs on the finished Rust code, after the other files that make it quick.
//   size(t.left)          the part is looked at where it is, when nothing that runs meanwhile can change a thing or a list
//   t.left is nothing     doesn't need a copy of t.left to know that
use super::*;
use std::collections::HashSet;

// these only look. Everything else may change something
const LOOKS: &[&str] = &["get", "lget", "lget_at", "lget_whole", "lget_whole_seen", "llen_whole", "seen", "len", "to_whole", "tget", "Th", "mkth", "is_some", "is_none", "into"];

// functions that change nothing that was there before them
fn still(all: &[Fun]) -> HashSet<String> {
    let mut ok: HashSet<String> = all.iter().filter(|f| f.name.starts_with('f') && !f.body.contains("&mut g.") && !f.body.contains("&mut *")).map(|f| f.name.clone()).collect();
    for f in all {
        // a shared variable that gets another value, or a call of something in a variable
        let b = &f.body;
        if words(b).iter().any(|(a, z)| b[*a..*z].starts_with("g.v_") && (b[*z..].starts_with(" = ") || b[*z..].starts_with('.') && !b[*z..].starts_with(".clone()") && !b[*z..].starts_with(".get(") || b[*z..].starts_with(" +="))) || b.contains(")(g") { ok.remove(&f.name); }
    }
    loop {
        let no: Vec<String> = all.iter().filter(|f| ok.contains(&f.name) && !fine(&f.body, &ok)).map(|f| f.name.clone()).collect();
        if no.is_empty() { return ok; }
        for n in no { ok.remove(&n); }
    }
}
fn fine(b: &str, ok: &HashSet<String>) -> bool { calls_in(b).iter().all(|(_, c)| FINE.contains(&c.as_str()) || LOOKS.contains(&c.as_str()) || ok.contains(c)) }

// name.get(4).f_left.get(4).f_right   only names, and parts of parts
fn path(e: &str) -> bool {
    let mut parts = e.split('.');
    if !parts.next().map_or(false, |n| (n.starts_with("l_") || n.starts_with("w_") || n.starts_with("it")) && n.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')) { return false; }
    let rest: Vec<&str> = parts.collect();
    !rest.is_empty() && rest.len() % 2 == 0 && rest.chunks(2).all(|p| p[0].strip_prefix("get(").and_then(|x| x.strip_suffix(')')).map_or(false, |x| x.bytes().all(|c| c.is_ascii_digit())) && p[1].starts_with("f_") && p[1].bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'))
}

pub fn quicker(main: &str, fns: &str) -> (String, String) {
    if !main.contains("{ let v = ") && !fns.contains("{ let v = ") { return (main.to_string(), fns.to_string()); }
    let ok = still(&funs(main, fns));
    (walk(&one(main, &ok), &ok), walk(&places(&one(fns, &ok), &ok), &ok))
}
// these change what's in a thing, and no list
const MORE: &[&str] = &["get_mut", "sqrt", "floor", "rem_by_whole"];
// b = all[j]  in a function that was given `all`, and that changes no list: b is only looked at, without noting that one more
// place has it. The function keeps the list while it runs, and the list keeps the thing
fn places(code: &str, ok: &HashSet<String>) -> String {
    let mut out = String::with_capacity(code.len());
    let mut from = 0;
    while let Some(p) = code[from..].find("fn f_").map(|p| p + from) {
        let Some(open) = code[p..].find(" {\n").map(|x| x + p + 1) else { break };
        let end = closes(code.as_bytes(), open + 1).min(code.len());
        let (head, body) = (&code[p..open], &code[open + 1..end]);
        out.push_str(&code[from..p]);
        from = end;
        let fine = calls_in(body).iter().all(|(_, c)| FINE.contains(&c.as_str()) || LOOKS.contains(&c.as_str()) || MORE.contains(&c.as_str()) || c == "lget_whole_into" || ok.contains(c)) && !body.contains(")(g");
        let mut new = body.to_string();
        let mut keeps: Vec<String> = vec![];
        if fine {
            let all = words(body);
            let mut at = 0;
            while let Some(d) = body[at..].find("let mut l_").map(|d| d + at) {
                at = d + 8;
                let name: String = body[at..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
                let Some(kind) = body[at + name.len()..].strip_prefix(": Th<").and_then(|x| x.split_once("> = Th(None);")).map(|x| x.0).filter(|k| k.bytes().all(|c| c.is_ascii_alphanumeric())) else { continue };
                let mut lists: Vec<String> = vec![];
                let good = all.iter().filter(|(a, z)| body[*a..*z] == name && *a != at).all(|(a, z)| {
                    if body[*z..].starts_with(".get(") || body[*z..].starts_with(".get_mut(") { return true; }
                    let line = &body[body[..*a].rfind('\n').map_or(0, |x| x + 1)..*a];
                    let Some(list) = line.strip_prefix("lget_whole_into(&").and_then(|x| x.split_once(", ")).map(|x| x.0.to_string()) else { return false };
                    let good = line.ends_with(", &mut ") && body[*z..].starts_with(");\n") && head.contains(&format!(" {list}: &Lst<Th<{kind}>>")) && !body.contains(&format!("{list} = "));
                    lists.push(list);
                    good
                });
                if !good || lists.is_empty() { continue; }
                new = new.replace(&format!("let mut {name}: Th<{kind}> = Th(None);"), &format!("let mut {name} = std::mem::ManuallyDrop::new(Th::<{kind}>(None));"));
                for l in lists {
                    let mut i = 0;
                    while let Some(q) = new[i..].find(&format!("lget_whole_into(&{l}, ")).map(|q| q + i) {
                        let e = new[q..].find(";\n").map_or(new.len(), |e| e + q);
                        if new[q..e].ends_with(&format!(", &mut {name})")) { new.replace_range(q..q + 15, "lget_whole_seen"); }
                        i = q + 15;
                    }
                    if !keeps.contains(&l) { keeps.push(l); }
                }
            }
        }
        out.push_str(&code[p..=open]);
        for l in keeps { out.push_str(&format!("\nlet _keep_{l} = {l}.clone();")); }
        out.push_str(&new);
    }
    out.push_str(&code[from..]);
    out
}
// loop b in balls:  each thing is looked at, without noting that one more place has it. The list keeps it, when nothing in the
// round can change a list. Changing what's in the thing is fine
fn walk(code: &str, ok: &HashSet<String>) -> String {
    let mut out = String::with_capacity(code.len());
    let mut from = 0;
    while let Some(p) = code[from..].find("loop { let it").map(|p| p + from) {
        let k: String = code[p + 13..].chars().take_while(|c| c.is_ascii_digit()).collect();
        let head = format!("loop {{ let it{k} = match l{k}.seen().get(i{k}) {{ Some(x) => x.clone(), None => break }};");
        let body_at = p + head.len();
        if k.is_empty() || !code[p..].starts_with(&head) { out.push_str(&code[from..p + 13]); from = p + 13; continue; }
        let body = &code[body_at..closes(code.as_bytes(), p + 6)];
        let it = format!("it{k}");
        let uses: Vec<(usize, usize)> = words(body).into_iter().filter(|(a, z)| body[*a..*z] == it).collect();
        let fine = calls_in(body).iter().all(|(_, c)| FINE.contains(&c.as_str()) || LOOKS.contains(&c.as_str()) || MORE.contains(&c.as_str()) || ok.contains(c)) && !uses.is_empty()
            && uses.iter().all(|(_, z)| body[*z..].starts_with(".get(") || body[*z..].starts_with(".get_mut(")) && !body.contains("return") && !body.contains(")(g") && !body.contains(&format!("l{k} = "));
        out.push_str(&code[from..p]);
        out.push_str(&if fine { format!("loop {{ let it{k} = match l{k}.seen().get(i{k}) {{ Some(x) => std::mem::ManuallyDrop::new(unsafe {{ std::ptr::read(x) }}), None => break }};") } else { head });
        from = body_at;
    }
    out.push_str(&code[from..]);
    out
}
fn one(code: &str, ok: &HashSet<String>) -> String {
    const HEAD: &str = "{ let v = ";
    const TAIL: &str = ".clone();\nv }";
    let mut out = String::with_capacity(code.len());
    let mut from = 0;
    while let Some(p) = code[from..].find(HEAD).map(|p| p + from) {
        let a = p + HEAD.len();
        let Some(z) = code[a..].find(TAIL).map(|z| z + a).filter(|z| path(&code[a..*z])) else { out.push_str(&code[from..a]); from = a; continue };
        let what = &code[a..z];
        let end = z + TAIL.len();
        let rest = &code[end..];
        // is it nothing?
        if let Some((no, n)) = [(" == Th::<", false), (" != Th::<", true)].iter().find(|x| rest.starts_with(x.0)).and_then(|x| { let e = rest.find(">(None)")?; if rest[9..e].bytes().all(|c| c.is_ascii_alphanumeric()) { Some((x.1, e + 7)) } else { None } }) {
            out.push_str(&code[from..p]);
            out.push_str(&format!("{}.0.{}()", what, if no { "is_some" } else { "is_none" }));
            from = end + n;
            continue;
        }
        // { let a0 = {...}; f_size(g, &a0) }
        let name = code[..p].strip_suffix(" = ").and_then(|h| { let q = h.rfind("let ")?; let n = &h[q + 4..]; if n.len() > 1 && n.starts_with('a') && n[1..].bytes().all(|c| c.is_ascii_digit()) { Some(n) } else { None } });
        if let (Some(n), true) = (name, rest.starts_with(";\n")) {
            let stop = closes(code.as_bytes(), end);
            let body = &code[end..stop];
            let uses: Vec<(usize, usize)> = words(body).into_iter().filter(|(x, y)| &body[*x..*y] == n).collect();
            if uses.len() == 1 && body[..uses[0].0].ends_with('&') && body[uses[0].1..].starts_with([',', ')']) && !body.contains("let v = ") && fine(body, ok) {
                out.push_str(&code[from..p]);
                out.push_str(&format!("&{}", what));
                from = end;
                continue;
            }
        }
        out.push_str(&code[from..a]);
        from = a;
    }
    out.push_str(&code[from..]);
    out
}
