// What a company wants to know before it trusts a program: what it's allowed to touch, how much of it is tested,
// where its parts come from, and rules that don't let small slips through.
//   strict rules                  every "worth a look" counts as a mistake, and functions say what they take and give
//   allow internet, database      the only outside things this program and its packages can use   (allow nothing: none at all)
//   needs lakerek 4               an older Lakerek says so, instead of a strange mistake
use super::*;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub static COVER: AtomicBool = AtomicBool::new(false);
thread_local! {
    static COUNTED: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

const CAN: &[(&str, &str, &[&str])] = &[
    ("internet", "the internet", &["fetch", "send", "request", "try_request", "send_email", "sign_in_with", "bedrock", "azure_ai"]),
    ("cloud", "cloud services", &["cloud_save", "cloud_load", "cloud_files", "cloud_delete", "cloud_put", "cloud_get", "cloud_secret", "queue_add", "queue_next", "queue_done"]),
    ("visitors", "visitors from other computers", &["serve", "listen"]),
    ("files", "files on this computer", &["save", "load", "append", "readlines", "read_bytes", "save_bytes", "make_folder", "is_folder", "move_file", "delete_file", "delete_folder", "file_age", "files", "exists", "share", "reply_file", "log_to", "read_csv", "log_as"]),
    ("database", "a database", &["open_database", "close_database", "db_add", "db_change", "db_remove", "db_read", "db_run", "db_number", "db_text", "db_begin", "db_step", "keep_history"]),
    ("programs", "other programs on this computer", &["command", "try_command", "call_library"]),
    ("settings", "settings and passwords", &["env", "setting", "secret", "human"]),
    ("other languages", "code in other languages", &[]),
];
fn can_of(w: &str) -> Option<&'static (&'static str, &'static str, &'static [&'static str])> {
    CAN.iter().find(|c| c.2.contains(&w))
}

#[derive(Default, Clone)]
pub struct Head {
    pub strict: Option<usize>,
    pub allow: Option<(usize, Vec<String>)>,
}
fn needs_line(t: &str) -> Option<&str> { t.strip_prefix("needs lakerek ").map(|v| v.trim()).filter(|v| v.starts_with(|c: char| c.is_ascii_digit())) }
fn allow_line(t: &str) -> Option<Vec<String>> {
    let r = t.strip_prefix("allow ")?.trim();
    if r == "nothing" { return Some(vec![]); }
    let r = r.replace(" and ", ", ");
    let l: Vec<String> = r.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
    // `allow` can be one of your own functions too:  allow "Sam"
    if l.is_empty() || r.contains(['"', '(', '=', '\'', '.']) { None } else { Some(l) }
}
// takes these lines out of the program, and reads them
pub fn head(src: &str) -> R<(String, Head)> {
    let quick = |l: &str| l.starts_with("strict rules") || l.starts_with("allow ") || l.starts_with("needs lakerek ");
    if !src.lines().any(quick) { return Ok((src.to_string(), Head::default())); }
    let mut h = Head::default();
    let own_allow = src.lines().any(|l| l.trim_start().starts_with("function allow ") || l.trim_start().starts_with("function allow="));
    let mut out: Vec<String> = Vec::new();
    for (i, l) in src.lines().enumerate() {
        let t = split_comment(l).0.trim_end().to_lowercase();
        let ln = i + 1;
        if t == "strict rules" {
            h.strict = h.strict.or(Some(ln));
            out.push(String::new());
            continue;
        }
        if let Some(v) = needs_line(&t) {
            let n = |v: &str| { let mut p = v.split('.').map(|x| x.trim().parse::<u32>().unwrap_or(0)); (p.next().unwrap_or(0), p.next().unwrap_or(0), p.next().unwrap_or(0)) };
            if n(v) < n("4") {
                return Err(dg(ln, format!("This program was written for Lakerek {}, where the first thing in a list was number 1. Lakerek 4 counts from 0.", v), "check every `count`, every place like names[1], and words like `part` and `find`. Then write:  needs lakerek 4"));
            }
            if n(v) > n(env!("CARGO_PKG_VERSION")) {
                return Err(dg(ln, format!("This program needs Lakerek {}, and this is Lakerek {}.", v, env!("CARGO_PKG_VERSION")), "get the newest Lakerek, or take this line out and see if it still works.").hl(v).stop());
            }
            out.push(String::new());
            continue;
        }
        if let Some(l) = allow_line(&t).filter(|_| !own_allow) {
            for x in &l {
                if !CAN.iter().any(|c| c.0 == x) {
                    let all: Vec<&str> = CAN.iter().map(|c| c.0).collect();
                    let d = dg(ln, format!("`{}` isn't something a program can be allowed.", x), format!("use: {}  or  nothing", all.join(", "))).hl(x);
                    return Err(match suggest(x, all.iter().copied()) { Some(s) => d.swap(&s), None => d }.stop());
                }
            }
            // a package can only make it smaller, never bigger
            h.allow = Some(match h.allow { None => (ln, l), Some((a, was)) => (a, was.into_iter().filter(|x| l.contains(x)).collect()) });
            out.push(String::new());
            continue;
        }
        out.push(l.to_string());
    }
    Ok((out.join("\n"), h))
}
// every outside thing the program uses: what, the word, the line
pub fn uses(lines: &[(usize, Vec<Tok>)]) -> Vec<(&'static str, String, usize)> {
    let mut out: Vec<(&'static str, String, usize)> = Vec::new();
    fn add(out: &mut Vec<(&'static str, String, usize)>, w: &str, ln: usize) {
        if let Some(c) = can_of(w).filter(|_| builtin(w).is_some()) { out.push((c.0, w.to_string(), ln)); }
    }
    for (ln, t) in lines {
        for (i, x) in t.iter().enumerate() {
            match x {
                Tok::Tpl(s) => {
                    // "{load("a.txt")}"   "{load {name}}"   "{load name}"   "{"x" of load name}"
                    let mut at = 0;
                    while let Some(h) = s[at..].find('{').map(|h| at + h) {
                        let Some(len) = plain::hole(&s[h..]) else { break };
                        if let Ok(t) = lex(&s[h + 1..h + len], *ln) {
                            for (i, x) in t.iter().enumerate() {
                                let given = match t.get(i + 1) { Some(Tok::Num(_) | Tok::Str(_) | Tok::Tpl(_)) => true, Some(Tok::Id(w)) => !KEYWORDS.contains(&w.as_str()) && w != "then", Some(x) => x.is("("), None => can_of(x.id().unwrap_or("")).is_some() && builtin(x.id().unwrap_or("")) == Some(0) };
                                if let Some(w) = x.id().filter(|_| given && !(i > 0 && t[i - 1].is("."))) { add(&mut out, w, *ln); }
                            }
                        }
                        at = h + 1;
                    }
                }
                Tok::Id(w) if !(i > 0 && t[i - 1].is(".")) && !t.get(i + 1).map_or(false, |x| x.is("=")) && !(i == 1 && t[0].id() == Some("function")) => {
                    // share "pages" is files. share price  can be your own word
                    if w == "share" && !matches!(t.get(i + 1), Some(Tok::Str(_) | Tok::Tpl(_)) | Some(Tok::Sym("("))) { continue; }
                    add(&mut out, w, *ln);
                    if w == "saved" && i == 0 { out.push(("files", "saved".into(), *ln)); }
                }
                _ => {}
            }
        }
    }
    out
}
pub fn allowed(lines: &[(usize, Vec<Tok>)], h: &Head) -> R<()> {
    let Some((at, ok)) = &h.allow else { return Ok(()) };
    let foreign = native::USED.with(|u| u.borrow().iter().next().is_some());
    let bad = uses(lines).into_iter().find(|u| !ok.iter().any(|x| x == u.0) && !(ok.iter().any(|x| x == "cloud") && u.0 == "internet" && matches!(u.1.as_str(), "bedrock" | "azure_ai")));
    let more = |what: &str| if ok.is_empty() { format!("take it out, or change line {} to:  allow {}", at, what) } else { format!("take it out, or add it on line {}:  allow {}, {}", at, ok.join(", "), what) };
    let only = if ok.is_empty() { "This program says it uses nothing outside itself".to_string() } else { format!("This program says it only uses {}", list_of(&ok.iter().filter_map(|x| CAN.iter().find(|c| c.0 == x)).map(|c| c.1.to_string()).collect::<Vec<_>>())) };
    if let Some((what, w, ln)) = bad {
        let name = CAN.iter().find(|c| c.0 == what).unwrap().1;
        return Err(dg(ln, format!("{}, but `{}` uses {}.", only, w, name), more(what)).hl(&w));
    }
    if foreign && !ok.iter().any(|x| x == "other languages") {
        return Err(dg(*at, format!("{}, but it imports code in another language.", only), more("other languages")));
    }
    Ok(())
}
fn list_of(l: &[String]) -> String {
    match l { [] => "nothing".into(), [a] => a.clone(), [a @ .., z] => format!("{} and {}", a.join(", "), z) }
}

// strict rules: what's worth a look is a mistake, and functions say their kinds
pub fn strict(main_src: &str, notes: Vec<Diag>) -> Vec<Diag> {
    let on = main_src.lines().any(|l| split_comment(l).0.trim_end().eq_ignore_ascii_case("strict rules"));
    if !on { return vec![]; }
    let mut out: Vec<Diag> = notes.into_iter().map(|mut d| { d.msg = format!("{} (strict rules)", d.msg); d }).collect();
    let all: Vec<&str> = main_src.lines().collect();
    for (i, l) in all.iter().enumerate() {
        let t = split_comment(l).0.trim().to_string();
        let t = t.strip_prefix("private ").unwrap_or(&t);
        let Some(r) = t.strip_prefix("remember ").unwrap_or(t).strip_prefix("function ") else { continue };
        let Some((h, body)) = r.split_once('=') else { continue };
        let Ok(k) = lex(h, i + 1) else { continue };
        let mut from = 1;
        if k.get(1).map_or(false, |x| x.is(".")) { from = 3; }
        let gives = k.iter().position(|x| x.id() == Some("gives"));
        let part = &k[from.min(k.len())..gives.unwrap_or(k.len()).max(from.min(k.len()))];
        for p in part.split(|x| x.is(",")) {
            let Some(n) = p.iter().find_map(|x| x.id()) else { continue };
            if !p.iter().any(|x| x.id() == Some("as")) {
                out.push(dg(i + 1, format!("The function doesn't say what kind `{}` is. (strict rules)", n), format!("like: {} as number", n)).hl(n));
            }
        }
        let back = !body.trim().is_empty() || all[i + 1..].iter().take_while(|l| !split_comment(l).0.trim().starts_with("end function") && !l.trim_start().starts_with("function ")).any(|l| { let t = split_comment(l).0.trim(); t.starts_with("return ") || t.contains(", return ") });
        if back && gives.is_none() {
            let n = k.iter().take(from).filter_map(|x| x.id()).collect::<Vec<_>>().join(".");
            out.push(dg(i + 1, format!("The function `{}` doesn't say what it gives back. (strict rules)", n), "like: function tax price as number gives number =").hl(&n));
        }
    }
    out.sort_by_key(|d| d.line);
    out
}

// ---- which lines the tests ran ----
pub fn begin() { COUNTED.with(|c| c.borrow_mut().clear()); }
pub fn mark(line: usize) -> String {
    COUNTED.with(|c| {
        let mut c = c.borrow_mut();
        let k = c.iter().position(|x| *x == line).unwrap_or_else(|| { c.push(line); c.len() - 1 });
        format!("COVERED[{}].fetch_add(1, std::sync::atomic::Ordering::Relaxed);\n", k)
    })
}
pub fn table(code: &str) -> String {
    let c = COUNTED.with(|c| c.borrow().clone());
    let (Some(a), Some(z)) = (code.find("/*COVER*/"), code.find("/*COVER END*/")) else { return code.to_string() };
    format!("{}static COVER_LINES: &[u32] = &{:?};\nstatic COVERED: [std::sync::atomic::AtomicU32; {}] = [const {{ std::sync::atomic::AtomicU32::new(0) }}; {}];{}", &code[..a], c, c.len(), c.len(), &code[z + 13..])
}
// after a test run: the lines of the joined program, back to the files they're in
pub fn keep(got: &str, list: &str, j: &Joined, path: &Path) {
    let mut l = got.lines();
    let all: Vec<usize> = l.next().unwrap_or("").split_whitespace().filter_map(|x| x.parse().ok()).collect();
    let ran: HashMap<usize, u64> = l.filter_map(|x| x.split_once(' ')).filter_map(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))).collect();
    let mut out = String::new();
    for ln in all {
        let Some(&(fi, line, _)) = j.from.get(ln.wrapping_sub(1)) else { continue };
        let file = if fi == 0 { path.display().to_string() } else { j.paths.get(fi).map(|p| p.display().to_string()).unwrap_or_default() };
        if file.replace('\\', "/").contains("/packages/") { continue; }
        out.push_str(&format!("{}\t{}\t{}\n", file.trim_start_matches(r"\\?\"), line, ran.get(&ln).copied().unwrap_or(0)));
    }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(list) { let _ = f.write_all(out.as_bytes()); }
}
// lakerek test shop --cover [--need 80] [--lcov lines.info]
pub fn cover(args: &[String]) -> Result<i32, String> {
    let (mut rest, mut need, mut lcov, mut k) = (Vec::new(), None, None, 0);
    while k < args.len() {
        match args[k].as_str() {
            "--cover" => {}
            "--need" => { k += 1; need = Some(args.get(k).and_then(|x| x.trim_end_matches('%').parse::<f64>().ok()).ok_or("Say how much of the program has to be tested, like:  lakerek test shop.lak --cover --need 80")?); }
            "--lcov" => { k += 1; lcov = Some(args.get(k).cloned().ok_or("Say where the list goes, like:  lakerek test shop.lak --cover --lcov lines.info")?); }
            _ => rest.push(args[k].clone()),
        }
        k += 1;
    }
    let list = std::env::temp_dir().join(format!("lakerek-cover-{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&list);
    std::env::set_var("LAKEREK_COVER_LIST", &list);
    let code = run_cmd(&rest)?;
    let got = std::fs::read_to_string(&list).unwrap_or_default();
    let _ = std::fs::remove_file(&list);
    let mut files: Vec<(String, std::collections::BTreeMap<usize, u64>)> = Vec::new();
    for l in got.lines() {
        let p: Vec<&str> = l.split('\t').collect();
        if p.len() != 3 { continue; }
        let at = files.iter().position(|f| f.0 == p[0]).unwrap_or_else(|| { files.push((p[0].to_string(), Default::default())); files.len() - 1 });
        *files[at].1.entry(p[1].parse().unwrap_or(0)).or_insert(0) += p[2].parse::<u64>().unwrap_or(0);
    }
    if files.is_empty() { return Ok(code); }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let (all, ran) = files.iter().fold((0, 0), |s, f| (s.0 + f.1.len(), s.1 + f.1.values().filter(|n| **n > 0).count()));
    let part = 100.0 * ran as f64 / all.max(1) as f64;
    println!("\nThe tests ran {} of {} lines ({:.0}%)", ran, all, part.floor());
    let wide = files.iter().map(|f| short(&f.0).chars().count()).max().unwrap_or(0);
    for (f, l) in &files {
        let hit = l.values().filter(|n| **n > 0).count();
        let mut gaps: Vec<(usize, usize)> = Vec::new();
        let mut last_missed = false;
        for (ln, n) in l {
            if *n == 0 { if last_missed { gaps.last_mut().unwrap().1 = *ln } else { gaps.push((*ln, *ln)) } }
            last_missed = *n == 0;
        }
        let says: Vec<String> = gaps.iter().take(12).map(|(a, b)| if a == b { a.to_string() } else { format!("{}-{}", a, b) }).collect();
        println!("  {:<wide$}  {:>3.0}%{}", short(f), (100.0 * hit as f64 / l.len() as f64).floor(), if says.is_empty() { String::new() } else { format!("   not tested: line {}{}", says.join(", "), if gaps.len() > 12 { ", ..." } else { "" }) });
    }
    if let Some(o) = lcov {
        let text: String = files.iter().map(|(f, l)| format!("TN:\nSF:{}\n{}LF:{}\nLH:{}\nend_of_record\n", f.replace('\\', "/"), l.iter().map(|(a, n)| format!("DA:{},{}\n", a, n)).collect::<String>(), l.len(), l.values().filter(|n| **n > 0).count())).collect();
        std::fs::write(&o, text).map_err(|e| format!("Couldn't write {}: {}", o, e))?;
        println!("The list for other tools is in {}", o);
    }
    if let Some(n) = need {
        if part < n {
            println!("That's less than the {}% you asked for.", numtxt(n));
            return Ok(if code == 0 { 1 } else { code });
        }
    }
    Ok(code)
}
fn numtxt(x: f64) -> String { format!("{}", x) }
fn short(p: &str) -> String {
    let here = std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default();
    p.trim_start_matches(&here).trim_start_matches(['\\', '/']).trim_start_matches(".\\").trim_start_matches("./").to_string()
}

// ---- lakerek check shop --sarif found.sarif : mistakes for GitHub, Azure DevOps and other code checkers ----
pub fn sarif(args: &[String]) -> Result<i32, String> {
    let k = args.iter().position(|a| a == "--sarif").unwrap();
    let Some(out) = args.get(k + 1).cloned() else { return Err("Say where the list goes, like:  lakerek check shop --sarif found.sarif".into()) };
    let Some(what) = args.iter().enumerate().skip(1).find(|(i, _)| *i != k && *i != k + 1).map(|x| x.1.clone()) else { return Err("Say what to check, like:  lakerek check shop --sarif found.sarif".into()) };
    let mut all = Vec::new();
    if Path::new(&what).is_dir() { folder::files(Path::new(&what), &mut all) } else { all.push(PathBuf::from(&what)) }
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    let mut bad = 0;
    for p in &all {
        let o = Command::new(&me).args(["check", "--json", "--outline"]).arg(p).env("LAKEREK_NO_ASK", "1").output().map_err(|e| e.to_string())?;
        let t = String::from_utf8_lossy(&o.stdout).to_string();
        for (key, level) in [("\"mistakes\":[", "error"), ("\"notes\":[", "warning")] {
            let Some(a) = t.find(key).map(|a| a + key.len()) else { continue };
            for d in objects(&t[a..]) {
                if level == "error" { bad += 1; }
                let (line, start, end) = (number_in(&d, "line").max(1), number_in(&d, "start"), number_in(&d, "end"));
                let msg = text_in(&d, "message");
                let fix = text_in(&d, "fix");
                rows.push(format!("{{\"ruleId\":\"{}\",\"level\":\"{}\",\"message\":{{\"text\":{}}},\"locations\":[{{\"physicalLocation\":{{\"artifactLocation\":{{\"uri\":{}}},\"region\":{{\"startLine\":{},\"startColumn\":{},\"endColumn\":{}}}}}}}]}}", if level == "error" { "mistake" } else { "worth-a-look" }, level, json_str(&if fix.is_empty() { msg } else { format!("{} What to do: {}", msg, fix) }), json_str(&p.display().to_string().replace('\\', "/")), line, start + 1, end.max(start + 1) + 1));
            }
        }
    }
    let text = format!("{{\"$schema\":\"https://json.schemastore.org/sarif-2.1.0.json\",\"version\":\"2.1.0\",\"runs\":[{{\"tool\":{{\"driver\":{{\"name\":\"Lakerek\",\"version\":\"{}\",\"rules\":[{{\"id\":\"mistake\",\"shortDescription\":{{\"text\":\"A mistake in the program\"}}}},{{\"id\":\"worth-a-look\",\"shortDescription\":{{\"text\":\"Worth a look\"}}}}]}}}},\"results\":[{}]}}]}}\n", env!("CARGO_PKG_VERSION"), rows.join(","));
    std::fs::write(&out, text).map_err(|e| format!("Couldn't write {}: {}", out, e))?;
    println!("Looked at {} program{}: {} mistake{}, {} worth a look. The list is in {}", all.len(), if all.len() == 1 { "" } else { "s" }, bad, if bad == 1 { "" } else { "s" }, rows.len() - bad, out);
    Ok(if bad > 0 { 1 } else { 0 })
}
fn objects(t: &str) -> Vec<String> {
    let b: Vec<char> = t.chars().collect();
    let (mut out, mut deep, mut from, mut i, mut text) = (Vec::new(), 0, 0, 0, false);
    while i < b.len() {
        match b[i] {
            '\\' if text => i += 1,
            '"' => text = !text,
            '{' if !text => { if deep == 0 { from = i; } deep += 1; }
            '}' if !text => { deep -= 1; if deep == 0 { out.push(b[from..=i].iter().collect()); } }
            ']' if !text && deep == 0 => break,
            _ => {}
        }
        i += 1;
    }
    out
}
fn number_in(d: &str, k: &str) -> usize { d.split(&format!("\"{}\":", k)).nth(1).map(|x| x.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0)).unwrap_or(0) }
fn text_in(d: &str, k: &str) -> String {
    let Some(r) = d.split(&format!("\"{}\":\"", k)).nth(1) else { return String::new() };
    let mut out = String::new();
    let mut c = r.chars();
    while let Some(x) = c.next() {
        match x {
            '"' => break,
            '\\' => match c.next() { Some('n') => out.push('\n'), Some('t') => out.push('\t'), Some('u') => { let h: String = c.by_ref().take(4).collect(); if let Some(x) = u32::from_str_radix(&h, 16).ok().and_then(char::from_u32) { out.push(x) } } Some(x) => out.push(x), None => break },
            x => out.push(x),
        }
    }
    out
}

// ---- lakerek audit shop.lak [--sbom parts.json] : what a program touches, where its parts come from, and what isn't safe ----
pub fn audit(args: &[String]) -> Result<i32, String> {
    let sbom = match args.iter().position(|a| a == "--sbom") {
        Some(k) => Some((k, args.get(k + 1).cloned().ok_or("Say where the list goes, like:  lakerek audit shop.lak --sbom parts.json")?)),
        None => None,
    };
    let Some(file) = args.iter().enumerate().skip(1).find(|(i, _)| sbom.as_ref().map_or(true, |s| *i != s.0 && *i != s.0 + 1)).map(|x| x.1.clone()) else { return Err("Say which program, like:  lakerek audit shop.lak".into()) };
    let (path, main_src) = read_src(&file)?;
    let j = match join_files(&path, &main_src) { Ok(j) => j, Err(d) => { show(&main_src, &[d], &path.display().to_string()); return Ok(1); } };
    let (diags, _) = check_all(&j.src);
    if !diags.is_empty() {
        show(&main_src, &remap(diags, &j), &path.display().to_string());
        println!("A program can only be looked through when it has no mistakes.");
        return Ok(1);
    }
    let place = |ln: usize| j.from.get(ln.wrapping_sub(1)).map_or(String::new(), |&(f, l, _)| if f == 0 { format!("line {}", l) } else { format!("line {} of {}", l, j.files[f]) });
    let (clean, h) = head(&j.src).map_err(|d| d.msg)?;
    let lines: Vec<(usize, Vec<Tok>)> = clean.lines().enumerate().filter_map(|(i, l)| lex(l, i + 1).ok().map(|t| (i + 1, t))).collect();
    let own: HashSet<String> = lines.iter().filter(|(_, t)| t.first().and_then(|x| x.id()) == Some("function")).filter_map(|(_, t)| t.get(1).and_then(|x| x.id()).map(|x| x.to_lowercase())).collect();
    let mut used: Vec<(&str, String, usize)> = uses(&lines).into_iter().filter(|u| !own.contains(&u.1)).collect();
    // Lakerek's own words can use files or the internet too:  remember, save_list
    for (ln, t) in &lines {
        for w in t.iter().filter_map(|x| x.id()) {
            if own.contains(w) { continue; }
            if let Some(c) = lib_uses(w) { used.push((c, w.to_string(), *ln)); }
        }
    }
    let foreign: Vec<String> = clean.lines().filter_map(lak_import).filter(|n| native::lang_of(n).is_some()).collect();
    if let Some(ln) = clean.lines().position(|l| lak_import(l).map_or(false, |n| native::lang_of(&n).is_some())) { used.push(("other languages", foreign.join(", "), ln + 1)); }
    println!("{}\n", path.display());
    println!("What it can touch outside itself:");
    let mut names: Vec<&str> = Vec::new();
    for c in CAN {
        let l: Vec<&(&str, String, usize)> = used.iter().filter(|u| u.0 == c.0).collect();
        if l.is_empty() { continue; }
        names.push(c.0);
        let mut said: Vec<String> = Vec::new();
        for u in l { let s = format!("{} ({})", u.1, place(u.2)); if !said.contains(&s) { said.push(s); } }
        let n = said.len();
        said.truncate(5);
        println!("  {:<16} {}{}", c.0, said.join(", "), if n > 5 { format!(" and {} more", n - 5) } else { String::new() });
    }
    if names.is_empty() { println!("  nothing"); }
    match &h.allow {
        Some(_) => println!("  Its `allow` line keeps it that way."),
        None => println!("  To keep it that way, put this at the top:  allow {}", if names.is_empty() { "nothing".to_string() } else { names.join(", ") }),
    }
    // the parts it's made of
    let locks: Vec<packs::Lock> = path.parent().map(|d| packs::read(&d.join("packages"))).unwrap_or_default();
    let mut parts: Vec<(String, String, String, String)> = Vec::new(); // name, version, from, fingerprint
    for (n, p) in j.files.iter().zip(&j.paths).skip(1) {
        let name = Path::new(n).file_stem().map_or(n.clone(), |s| s.to_string_lossy().to_string());
        let full = p.display().to_string().replace('\\', "/");
        let print = std::fs::read(p).map(|b| packs::sha256(&b).iter().map(|x| format!("{:02x}", x)).collect::<String>()).unwrap_or_default();
        let lock = locks.iter().find(|l| full.contains(&format!("/packages/{}", l.name)));
        let (v, from) = match lock { Some(l) => (l.version.clone(), l.from.clone()), None if full.contains("/packages/") => (env!("CARGO_PKG_VERSION").to_string(), "comes with Lakerek, or was copied in by hand".into()), None => (String::new(), "your own file".into()) };
        parts.push((name, v, from, print));
    }
    for f in &foreign {
        let print = std::fs::read(path.parent().unwrap_or(Path::new(".")).join(f)).map(|b| packs::sha256(&b).iter().map(|x| format!("{:02x}", x)).collect::<String>()).unwrap_or_default();
        parts.push((f.clone(), String::new(), "your own file, in another language".into(), print));
    }
    println!("\nWhat it's made of:\n  Lakerek {}", env!("CARGO_PKG_VERSION"));
    for (n, v, from, print) in &parts { println!("  {}{}   {}   {}", n, if v.is_empty() { String::new() } else { format!(" {}", v) }, from, &print[..print.len().min(12)]); }
    // settings it needs
    let mut needs: Vec<String> = Vec::new();
    for (_, t) in &lines { for w in t.windows(3) { if matches!(w[0].id(), Some("setting" | "env" | "cloud_secret")) && !own.contains("setting") { if let Some(s) = w[1..].iter().find_map(|x| if let Tok::Str(s) = x { Some(s.clone()) } else { None }) { if !needs.contains(&s) { needs.push(s); } } } } }
    if !needs.is_empty() { println!("\nSettings it needs:\n  {}", needs.join(", ")); }
    // what isn't safe
    let mut bad: Vec<(bool, usize, String, &str)> = Vec::new();
    for (i, l) in clean.lines().enumerate() {
        let ln = i + 1;
        let code = split_comment(l).0;
        let low = code.to_lowercase();
        let texts: Vec<String> = lines.iter().find(|x| x.0 == ln).map(|x| x.1.iter().filter_map(|t| match t { Tok::Str(s) | Tok::Tpl(s) => Some(s.clone()), _ => None }).collect()).unwrap_or_default();
        for s in &texts {
            let key = ["sk-", "sk_live_", "ghp_", "github_pat_", "AKIA", "AIza", "xoxb-", "nvapi-", "-----BEGIN", "glpat-"].iter().any(|k| s.starts_with(k) && s.len() > 15);
            let word = ["password", "passwd", "secret", "api_key", "apikey", "token"].iter().any(|k| low.split('=').next().map_or(false, |n| n.contains(k) && low.contains('=') && !low.contains("==")));
            if key || word && s.len() >= 8 && !s.contains([' ', '{']) && !low.contains("setting") && !low.contains("env(") && !low.contains("function ") && code.trim_start().starts_with(|c: char| c.is_alphabetic()) && code.split('=').nth(1).map_or(false, |r| r.trim().starts_with(['"', '\''])) {
                bad.push((true, ln, "This looks like a password or key written in the program. Everybody who can read the program can use it.".into(), "keep it outside, and read it with  setting(\"NAME\")"));
            }
            if s.starts_with("http://") && !["http://localhost", "http://127.0.0.1", "http://[::1]", "http://0.0.0.0"].iter().any(|h| s.starts_with(h)) && !low.contains("xmlns") {
                bad.push((false, ln, format!("`{}` isn't locked, so others on the way can read and change what's sent.", s.chars().take(40).collect::<String>()), "use https://"));
            }
        }
        let toks = lines.iter().find(|x| x.0 == ln).map(|x| x.1.as_slice()).unwrap_or(&[]);
        let has = |w: &str| toks.iter().any(|t| t.id() == Some(w)) && !own.contains(w);
        if (has("command") || has("try_command")) && toks.iter().any(|t| matches!(t, Tok::Tpl(s) if s.contains('{'))) {
            bad.push((false, ln, "A value is put into a command for the computer. If it comes from a visitor, they could run anything.".into(), "only use values you made yourself, or check them first"));
        }
    }
    let serves = lines.iter().any(|(_, t)| t.first().and_then(|x| x.id()) == Some("serve") && t.iter().any(|x| x.id() == Some("everyone")));
    if serves && !lines.iter().any(|(_, t)| t.iter().any(|x| matches!(x.id(), Some("signed_in" | "must_be" | "refuse" | "cookie")))) {
        bad.push((false, lines.iter().find(|(_, t)| t.first().and_then(|x| x.id()) == Some("serve")).map_or(0, |x| x.0), "Everyone can use this server, and nothing asks who they are.".into(), "if it isn't for everyone, use  must_be  or  signed_in()"));
    }
    for (_, _, from, _) in parts.iter().filter(|p| p.2.starts_with("comes with Lakerek, or")) { let _ = from; }
    println!();
    if bad.is_empty() { println!("Nothing in it looks unsafe."); } else {
        println!("Worth fixing:");
        for (big, ln, msg, fix) in &bad { println!("  {}{}: {}\n      What to do: {}", if *big { "! " } else { "" }, place(*ln), msg, fix); }
    }
    println!("\nThis looks for well-known slips. It can't promise that a program is safe.");
    if let Some((_, out)) = sbom {
        let name = path.file_stem().map_or("program".to_string(), |s| s.to_string_lossy().to_string());
        let comp: Vec<String> = std::iter::once(format!("{{\"type\":\"framework\",\"name\":\"lakerek\",\"version\":\"{}\"}}", env!("CARGO_PKG_VERSION"))).chain(parts.iter().map(|(n, v, from, print)| {
            format!("{{\"type\":\"library\",\"name\":{},\"version\":{},\"description\":{}{}{}}}", json_str(n), json_str(if v.is_empty() { "0" } else { v }), json_str(from), if print.is_empty() { String::new() } else { format!(",\"hashes\":[{{\"alg\":\"SHA-256\",\"content\":\"{}\"}}]", print) }, if from.starts_with("http") { format!(",\"externalReferences\":[{{\"type\":\"vcs\",\"url\":{}}}]", json_str(from)) } else { String::new() })
        })).collect();
        std::fs::write(&out, format!("{{\"bomFormat\":\"CycloneDX\",\"specVersion\":\"1.5\",\"version\":1,\"metadata\":{{\"component\":{{\"type\":\"application\",\"name\":{}}},\"tools\":[{{\"name\":\"lakerek\",\"version\":\"{}\"}}]}},\"components\":[{}]}}\n", json_str(&name), env!("CARGO_PKG_VERSION"), comp.join(","))).map_err(|e| format!("Couldn't write {}: {}", out, e))?;
        println!("The list of its parts is in {} (CycloneDX)", out);
    }
    Ok(if bad.iter().any(|b| b.0) { 1 } else { 0 })
}
fn lib_uses(w: &str) -> Option<&'static str> {
    if ["save_list", "load_list", "add_line", "file_lines", "first_line", "last_line", "file_has", "copy_file", "replace_in_file", "remember", "recall", "recall_number", "high_score", "count_visit"].contains(&w) && lib_like(w).is_some() { Some("files") } else { None }
}
