// lakerek fix file.lak: puts right every mistake that Lakerek knows the correct line for
use crate::*;

#[derive(Clone)]
pub struct Row {
    pub from: Option<usize>, // its line in the file as it was. None: a line that was added
    pub text: String,
    pub times: u8,
    pub why: String, // the mistake that made it change
    pub guess: bool,
    pub cut: bool,
}
impl Row {
    pub fn new(from: Option<usize>, text: String) -> Row {
        Row { from, text, times: 0, why: String::new(), guess: false, cut: false }
    }
    pub fn note(&mut self, why: &str, guess: bool) {
        if self.why.is_empty() {
            self.why = why.to_string();
        }
        self.guess |= guess;
    }
}
pub struct Done {
    pub line: usize,
    pub was: String, // nothing: it was added after that line
    pub now: String, // nothing: it was taken out
    pub why: String,
    pub guess: bool,
}
pub struct Fixed {
    pub text: String,
    pub done: Vec<Done>,
    pub left: Vec<Diag>,
    pub asked: Vec<mend::Ask>,
}

thread_local! {
    // an imported file that's being put right: what it says now, in place of what's on the disk
    pub static SWAP: std::cell::RefCell<Option<(PathBuf, String)>> = const { std::cell::RefCell::new(None) };
    // ...and the program that imports it, which is what gets checked
    static MAIN: std::cell::RefCell<Option<(PathBuf, String)>> = const { std::cell::RefCell::new(None) };
}
pub fn main_file() -> Option<(PathBuf, String)> {
    MAIN.with(|m| m.borrow().clone())
}
pub fn set_main(m: Option<(PathBuf, String)>) {
    MAIN.with(|x| *x.borrow_mut() = m);
}
// the whole program with this version of the file in it, and which of its files that is
pub fn joined(path: &Path, src: &str) -> Result<(Joined, usize), Diag> {
    let Some((main, text)) = MAIN.with(|m| m.borrow().clone()) else { return join_files(path, src).map(|j| (j, 0)) };
    SWAP.with(|s| *s.borrow_mut() = Some((path.to_path_buf(), src.to_string())));
    let j = join_files(&main, &text);
    SWAP.with(|s| *s.borrow_mut() = None);
    j.map(|j| { let k = j.paths.iter().position(|p| p == path).unwrap_or(0); (j, k) })
}
// the mistakes in one version of the file, each with the line it's on in this file, then the ones in the whole program
thread_local! {
    pub static NOTES: std::cell::RefCell<Vec<Diag>> = std::cell::RefCell::new(Vec::new()); // worth a look, from the last time there were no mistakes
}
pub fn mistakes(path: &Path, src: &str) -> (Vec<(usize, Diag)>, Vec<Diag>) {
    match joined(path, src) {
        Err(d) => (vec![(d.line, d.clone())], vec![d]),
        Ok((j, k)) => {
            let (ds, _) = check_all(&j.src);
            let all = remap(ds.clone(), &j);
            NOTES.with(|n| *n.borrow_mut() = if ds.is_empty() { look::here(&j, k) } else { vec![] });
            let mine = ds.iter().zip(&all).filter_map(|(d, r)| j.from.get(d.line.wrapping_sub(1)).filter(|f| f.0 == k).map(|f| (f.1, Diag { msg: if k == 0 { r.msg.clone() } else { d.msg.clone() }, fix: r.fix.clone(), ..d.clone() }))).collect();
            (mine, all)
        }
    }
}

// the first block above a line that has no `end`, going by how far to the right its lines are. Gives its line and its word
pub fn unclosed(lines: &[String], to: usize) -> Option<(usize, String)> {
    let deep = |l: &str| l.len() - l.trim_start().len();
    for i in 0..to.min(lines.len()) {
        let t = split_comment(&lines[i]).0.trim().to_lowercase();
        let w = t.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("");
        if !matches!(w, "if" | "loop" | "try" | "check" | "unless" | "function") || t.starts_with("if it fails") || (w == "function" && !t.ends_with('=')) || (w != "function" && (top_comma(&t) || (t.contains(" then ") && !t.ends_with(" then")))) {
            continue;
        }
        let next = lines[i + 1..].iter().find(|l| !l.trim().is_empty() && deep(l) <= deep(&lines[i]) && !matches!(l.trim().to_lowercase().split(' ').next().unwrap_or(""), "else" | "is" | "otherwise") && !(w == "try" && l.trim().eq_ignore_ascii_case("if it fails")));
        if next.map_or(true, |n| deep(n) < deep(&lines[i]) || !n.trim().to_lowercase().starts_with("end")) {
            return Some((i + 1, w.to_string()));
        }
    }
    None
}

// puts `now` everywhere a name stands on its own: not inside "text" (but yes inside its { }), and not where it's called
pub fn rename(l: &str, was: &str, now: &str) -> String {
    rename_in(l, was, now, false)
}
// `calls` also changes  was(...)
pub fn rename_in(l: &str, was: &str, now: &str, calls: bool) -> String {
    let (mut out, mut quote, mut hole, mut i) = (String::new(), None::<char>, false, 0);
    let word = |c: char| c.is_alphanumeric() || c == '_';
    while i < l.len() {
        let c = l[i..].chars().next().unwrap();
        let free = quote.is_none() || hole;
        if free && l[i..].starts_with(was) && !out.ends_with(|c| word(c) || c == '.') && !l[i + was.len()..].starts_with(|c| word(c) || c == '(' && !calls) {
            out.push_str(now);
            i += was.len();
            continue;
        }
        match quote {
            Some(q) if c == q => (quote, hole) = (None, false),
            Some(_) if c == '{' => hole = true,
            Some(_) if c == '}' => hole = false,
            None if c == '"' || c == '\'' || c == '`' => quote = Some(c),
            None if c == '#' => {
                out.push_str(&l[i..]);
                break;
            }
            _ => {}
        }
        out.push(c);
        i += c.len_utf8();
    }
    out
}

// class Dog:  with its functions inside, from Python or JavaScript   ->   thing Dog has name   function Dog.bark = ...
// Gives back nothing when it holds something that has no sure match here
fn class(rows: &[Row], at: usize) -> Option<(usize, Vec<Row>, Vec<(String, usize, String)>)> {
    let mut calls = Vec::new(); // Dog("Rex", yes)  has to become  Dog("Rex", loud = yes)
    let deep = |l: &str| l.len() - l.trim_start().len();
    let name_of = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_') && !s.starts_with(|c: char| c.is_ascii_digit());
    let head = split_comment(&rows[at].text).0.trim();
    let js = head.ends_with('{');
    let head = head.strip_prefix("class ")?.trim_end_matches(['{', ':']).trim();
    let (name, base) = match head.split_once(" extends ").or_else(|| head.split_once('(').map(|(a, b)| (a, b.trim_end_matches(')')))) {
        Some((n, b)) => (n.trim(), b.trim()),
        None => (head, ""),
    };
    let base = if base == "object" { "" } else { base };
    if !name_of(name) || !(base.is_empty() || name_of(base)) {
        return None;
    }
    let left = deep(&rows[at].text);
    let mut end = at + 1;
    while end < rows.len() && (rows[end].text.trim().is_empty() || deep(&rows[end].text) > left) {
        end += 1;
    }
    if js && rows.get(end).map(|r| r.text.trim()) != Some("}") {
        return None;
    }
    while !js && end > at + 1 && rows[end - 1].text.trim().is_empty() {
        end -= 1;
    }
    let own = if js { "this." } else { "self." };
    let gap = &rows[at].text[..left];
    let mut parts: Vec<String> = Vec::new();
    let mut made: Vec<Row> = Vec::new();
    let mut k = at + 1;
    while k < end {
        let raw = &rows[k].text;
        let t = split_comment(raw).0.trim();
        if t.is_empty() || t == "pass" || (t.starts_with("\"\"\"") && t.len() > 5 && t.ends_with("\"\"\"")) {
            k += 1;
            continue;
        }
        let inner = deep(raw);
        // def bark(self, times):        bark(times) {
        let f = if js { t.strip_suffix('{')? } else { t.strip_prefix("def ")?.strip_suffix(':')? };
        let f = f.split(" -> ").next()?.trim();
        let (n, a) = f.strip_suffix(')')?.split_once('(')?;
        let mut z = k + 1;
        while z < end && (rows[z].text.trim().is_empty() || deep(&rows[z].text) > inner) {
            z += 1;
        }
        if js && rows.get(z).filter(|_| z < end).map(|r| r.text.trim()) != Some("}") {
            return None;
        }
        let given = foreign::inputs(a);
        let body = &rows[k + 1..z];
        if n.trim() == "__init__" || n.trim() == "constructor" {
            let ins: Vec<&str> = given.split(", ").filter(|x| !x.is_empty()).collect();
            let mut from_base: Vec<String> = Vec::new();
            let mut set: Vec<(String, String)> = Vec::new();
            for r in body {
                let l = split_comment(&r.text).0.trim().trim_end_matches(';');
                if l.is_empty() || l == "pass" {
                    continue;
                }
                if let Some(s) = l.strip_prefix("super().__init__(").or_else(|| l.strip_prefix("super(")) {
                    from_base = s.strip_suffix(')')?.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
                    continue;
                }
                let (p, v) = l.strip_prefix(own)?.split_once('=')?;
                let (p, v) = (p.split(':').next()?.trim(), v.trim());
                if !name_of(p) || v.starts_with('=') {
                    return None;
                }
                set.push((p.to_string(), v.to_string()));
            }
            // the parts come in the order that  Dog("Rex", 3)  gives them
            for (i, x) in ins.iter().enumerate() {
                let bare = x.split(" or ").next()?;
                if from_base.get(i).map_or(false, |b| b == bare) {
                    continue;
                }
                let k = set.iter().position(|s| s.1 == bare)?;
                let p = set.remove(k).0;
                calls.push((name.to_string(), i, p.clone()));
                parts.push(x.replacen(bare, &p, 1));
            }
            // the thing it's built on can have more parts than this one gives it
            let same = rows[..at].iter().find_map(|r| r.text.trim().strip_prefix(&format!("thing {} has ", base))).map_or(false, |p| foreign::parts(p).len() == from_base.len());
            if base.is_empty() || same {
                calls.clear();
            }
            for (p, v) in set {
                let v = match v.as_str() {
                    "None" | "null" => "\"\"".to_string(),
                    "{}" => "dictionary()".to_string(),
                    "True" => "true".to_string(),
                    "False" => "false".to_string(),
                    _ => v,
                };
                let sure = v == "[]" || v == "dictionary()" || v == "true" || v == "false" || v.parse::<f64>().is_ok() || (v.len() > 1 && v.starts_with(['"', '\'']) && v.ends_with(&v[..1]) && !v[1..v.len() - 1].contains(&v[..1]));
                if !sure {
                    return None;
                }
                parts.push(format!("{} or {}", p, v));
            }
        } else {
            if !name_of(n.trim()) || n.starts_with("__") || (!js && !a.trim_start().starts_with("self")) {
                return None;
            }
            made.push(Row::new(rows[k].from, format!("{}function {}.{}{}{} =", gap, name, n.trim(), if given.is_empty() { "" } else { " " }, given)));
            let mut last = made.len();
            for r in body {
                let l = if r.text.trim().is_empty() { String::new() } else { format!("{}{}", gap, &r.text[(inner - left).min(deep(&r.text))..][left.min(deep(&r.text))..]) };
                let l = l.replace(own, "me.");
                made.push(Row::new(r.from, l.clone()));
                if !l.trim().is_empty() {
                    last = made.len();
                }
            }
            made.insert(last, Row::new(rows.get(z).filter(|_| js).and_then(|r| r.from), format!("{}end function", gap)));
        }
        k = z + js as usize;
    }
    if parts.is_empty() && base.is_empty() {
        return None; // a thing needs at least one part
    }
    let line = format!("{}thing {}{}{}{}", gap, name, if base.is_empty() { String::new() } else { format!(" is a {}", base) }, if parts.is_empty() { "" } else { " has " }, parts.join(", "));
    made.insert(0, Row::new(rows[at].from, line));
    Some((end + js as usize, made, calls))
}

// these have more than one answer, so every way is tried first
fn unsure(d: &Diag, l: &str) -> bool {
    l.matches('"').count() % 2 == 1 && !l.contains('\'') || ["missing its closing", "is never closed"].iter().any(|m| d.msg.contains(m)) || d.instead.is_none() && ["never given a value", "I don't know the word", "I don't know a word", "has no part called", "has no function called"].iter().any(|m| d.msg.contains(m)) || d.msg.contains("starts with a quote mark")
}

pub fn text(path: &Path, src: &str, ask: &mut dyn FnMut(&mend::Ask) -> Option<usize>) -> Fixed {
    let old: Vec<String> = src.lines().map(String::from).collect();
    let mut rows: Vec<Row> = old.iter().enumerate().map(|(i, l)| Row::new(Some(i), l.clone())).collect();
    // a few mistakes: each one on its own, always checking the whole program again
    let found = mistakes(path, src).1;
    let few = found.len();
    // lines from Python or JavaScript have one sure answer each, so those go together
    let other = found.iter().filter(|d| d.instead.is_some() && (d.msg.contains("Lakerek") || d.msg.contains("sign"))).count();
    let start = rows.clone();
    if few > 0 {
        for r in rows.iter_mut().filter(|r| r.text.contains("(") || r.text.contains("<<") || r.text.contains("env")) {
            if let Some(t) = foreign::at_work(&r.text) {
                r.text = t;
                r.note("The way another language says it.", false);
            }
        }
    }
    let mut best = None;
    if few <= 12 && other < 3 {
        let (mut r, left, asked) = mend::mend(path, rows.clone(), ask);
        if left.is_empty() && asked.is_empty() {
            // odne = done + 1    isn't a mistake, so only somebody who's there can say
            let live: Vec<usize> = (0..r.len()).filter(|i| !r[*i].cut).collect();
            let now = live.iter().map(|i| r[*i].text.as_str()).collect::<Vec<_>>().join("\n");
            for (l, n, o) in mend::worth_a_look(&now) {
                let l = live[l - 1] + 1;
                let new = rename(&r[l - 1].text, &n, &o);
                let q = mend::Ask { line: l, msg: format!("`{}` gets a value here and nothing uses it. Did you mean `{}`?", n, o), text: r[l - 1].text.trim().to_string(), ways: vec![new.trim().to_string()] };
                if ask(&q) == Some(0) {
                    r[l - 1].text = new;
                    r[l - 1].note(&format!("`{}` gets a value here and nothing uses it.", n), false);
                }
            }
        }
        if left.is_empty() || !asked.is_empty() && left.len() <= asked.len() {
            return finish(&old, src, counted(path, &old, r, left.len()), left, asked);
        }
        best = Some((r, left, asked));
    }
    // a program full of them, most likely from another language: every line with a sure answer at once
    // do {  ...  } while (n < 4);     it runs once before it looks
    let mut opens: Vec<usize> = Vec::new();
    let mut k = 0;
    while k < rows.len() {
        let t = split_comment(&rows[k].text).0.trim().to_string();
        let gap: String = rows[k].text.chars().take_while(|c| c.is_whitespace()).collect();
        if t == "do {" {
            opens.push(k);
        } else if let Some(c) = t.strip_prefix("} while").and_then(|c| c.trim().trim_end_matches(';').trim().strip_prefix('(')?.strip_suffix(')')) {
            if let Some(from) = opens.iter().rposition(|o| rows[*o].text.starts_with(&gap) && rows[*o].text.trim_start().len() + gap.len() == rows[*o].text.len()).map(|p| opens.remove(p)) {
                rows[from].text = format!("{}loop", gap);
                rows[k].text = format!("{}  loopend if not ({})", gap, foreign::check(c));
                rows.insert(k + 1, Row::new(None, format!("{}end loop", gap)));
            }
        }
        k += 1;
    }
    // `class` is never the start of a line in Lakerek, unless it's a name:  class = "3B"
    let mut at = 0;
    while at < rows.len() {
        if rows[at].text.trim_start().starts_with("class ") {
            if let Some((end, new, calls)) = class(&rows, at) {
                rows.splice(at..end, new);
                for r in rows.iter_mut() {
                    let Some(name) = calls.first().map(|c| format!("{}(", c.0)) else { break };
                    let Some(p) = r.text.find(&name).filter(|p| !r.text[..*p].ends_with(|c: char| c.is_alphanumeric() || c == '_')) else { continue };
                    let from = p + name.len();
                    let mut d = 1;
                    let Some(z) = r.text[from..].char_indices().find(|(_, c)| { d += (*c == '(') as i32 - (*c == ')') as i32; d == 0 }).map(|x| from + x.0) else { continue };
                    let args: Vec<String> = foreign::parts(&r.text[from..z]).into_iter().enumerate().map(|(i, a)| match calls.iter().find(|c| c.1 == i) {
                        Some(c) if !a.contains('=') => format!("{} = {}", c.2, a),
                        _ => a,
                    }).collect();
                    r.text = format!("{}{}{}", &r.text[..from], args.join(", "), &r.text[z..]);
                }
            }
        }
        at += 1;
    }
    let whole = |rows: &[Row]| rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join("\n");
    for _ in 0..80 {
        let (mine, _) = mistakes(path, &whole(&rows));
        let mut changed = false;
        let loose = mine.iter().any(|m| m.1.close.is_some());
        let mut add: Vec<(usize, String)> = Vec::new();
        // dog = Dog("Rex"): the name is taken, so it changes everywhere
        if let Some((was, now)) = mine.iter().find(|m| m.1.msg.contains("so it can't be a variable") || m.1.msg.contains("so it can't be a name")).and_then(|m| Some((m.1.hl.clone()?, m.1.swap.clone()?))) {
            let n = rows.iter_mut().filter_map(|r| { let new = rename(&r.text, &was, &now); if new != r.text { r.text = new; Some(()) } else { None } }).count();
            if n > 0 {
                continue;
            }
        }
        // a function with a taken name: whoever calls it means theirs
        if let Some((was, now)) = mine.iter().find(|m| m.1.msg.contains("so it can't be a function name")).and_then(|m| Some((m.1.hl.clone()?, m.1.swap.clone()?))) {
            let mut n = 0;
            for r in rows.iter_mut() {
                let new = rename_in(&r.text, &was, &now, true);
                if new != r.text {
                    r.text = new;
                    r.note(&format!("`{}` is a word of Lakerek's own.", was), false);
                    n += 1;
                }
            }
            if n > 0 {
                continue;
            }
        }
        for (line, d) in mine {
            let Some(r) = rows.get_mut(line.wrapping_sub(1)) else { continue };
            let gap: String = r.text.chars().take_while(|c| c.is_whitespace()).collect();
            if let Some((down, what)) = &d.close {
                add.push((line + down, format!("{}end {}", gap, what)));
            } else if loose && d.msg.starts_with("`end ") {
                continue; // that end is right: it's the block inside it that has none
            } else if let Some(now) = instead(&r.text, &d).filter(|_| r.times < 3 && !unsure(&d, &r.text)) {
                r.text = format!("{}{}", gap, now);
                r.times += 1;
                r.note(&d.msg, false);
                changed = true;
            }
        }
        // one at a time, because an `end` in the wrong place moves everything under it
        if let Some((at, l)) = add.into_iter().next() {
            if at <= rows.len() && rows.iter().filter(|r| r.from.is_none()).count() < 200 {
                rows.insert(at, Row::new(None, l));
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let (mut rows, mut left, mut asked) = mend::mend(path, rows, ask);
    if let Some(b) = best.filter(|b| b.1.len() <= left.len()) {
        (rows, left, asked) = b;
    }
    // changes that didn't help in the end are taken back
    if left.len() > few {
        (rows, left) = (start, mistakes(path, src).1);
    }
    let rows = counted(path, &old, rows, left.len());
    finish(&old, src, rows, left, asked)
}
// loops that a fix made are written the one way:  loop 10  with  count . Yours stay as they are
fn counted(path: &Path, old: &[String], rows: Vec<Row>, left: usize) -> Vec<Row> {
    let lines: Vec<String> = rows.iter().map(|r| r.text.clone()).collect();
    let new = counts::plain(&lines, &|i| rows[i].from.map_or(true, |o| old[o] != rows[i].text));
    let text = new.iter().map(|l| l.1.as_str()).collect::<Vec<_>>();
    if text == lines || mistakes(path, &text.join("\n")).0.len() > left {
        return rows;
    }
    let mut rows: Vec<Option<Row>> = rows.into_iter().map(Some).collect();
    new.into_iter().map(|(i, t)| {
        let mut r = i.and_then(|i| rows[i].take()).unwrap_or_else(|| Row::new(None, t.clone()));
        if r.text != t { r.text = t; }
        if i.is_none() || r.why.is_empty() { r.note("In a loop, `count` is the number of the round.", false); }
        r
    }).collect()
}
fn finish(old: &[String], src: &str, rows: Vec<Row>, left: Vec<Diag>, asked: Vec<mend::Ask>) -> Fixed {
    let mut done = Vec::new();
    let mut at = 0;
    for r in &rows {
        match r.from {
            Some(i) => {
                at = i + 1;
                if old[i] != r.text {
                    done.push(Done { line: at, was: old[i].trim().to_string(), now: r.text.trim().to_string(), why: r.why.clone(), guess: r.guess });
                }
            }
            None => done.push(Done { line: at, was: String::new(), now: r.text.trim().to_string(), why: r.why.clone(), guess: r.guess }),
        }
    }
    // lines that went into another one:  self.name = name
    for (i, l) in old.iter().enumerate() {
        if !l.trim().is_empty() && !rows.iter().any(|r| r.from == Some(i)) {
            done.push(Done { line: i + 1, was: l.trim().to_string(), now: String::new(), why: String::new(), guess: false });
        }
    }
    done.sort_by_key(|d| d.line);
    let nl = if src.contains("\r\n") { "\r\n" } else { "\n" };
    let mut text = rows.iter().filter(|r| !r.cut).map(|r| r.text.as_str()).collect::<Vec<_>>().join(nl);
    if src.ends_with('\n') {
        text.push_str(nl);
    }
    Fixed { text, done, left, asked }
}

// asks which one, when two ways are just as good
pub fn which(q: &mend::Ask) -> Option<usize> {
    if let [one] = &q.ways[..] {
        println!("\nLine {}: {}\n    {}\n    {}", q.line, q.msg, q.text, one);
        return yes("  Change it? (y/n)  ").then_some(0);
    }
    println!("\nLine {}: {}\n    {}\n  It could be:", q.line, q.msg, q.text);
    for (i, w) in q.ways.iter().enumerate() {
        println!("    {}  {}", i + 1, w);
    }
    print!("  Which one? Type its number, or press Enter to leave it: ");
    let _ = std::io::Write::flush(&mut std::io::stdout());
    let mut a = String::new();
    std::io::stdin().read_line(&mut a).ok()?;
    a.trim().parse::<usize>().ok().filter(|n| *n > 0 && *n <= q.ways.len()).map(|n| n - 1)
}
// is there somebody to ask?  Not in a script, and not when LAKEREK_NO_ASK is set
pub fn someone() -> bool {
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal() && std::env::var("LAKEREK_NO_ASK").is_err() && std::env::var("CI").is_err()
}
fn kept(path: &Path) -> PathBuf {
    path.with_extension("before-fix.txt")
}
// lakerek undo game.lak: puts back the program from before the last fix. Do it again to change your mind
pub fn undo(file: &str) -> Result<i32, String> {
    let (path, now) = read_src(file)?;
    let keep = kept(&path);
    let was = std::fs::read(&keep).map_err(|_| format!("There's no fix to undo for {}.", path.display()))?;
    let raw = std::fs::read(&path).unwrap_or(now.into_bytes());
    std::fs::write(&path, was).and_then(|_| std::fs::write(&keep, raw)).map_err(|e| format!("I couldn't change {}: {}", path.display(), e))?;
    println!("{} is back to how it was before the fix. To have the fix again:  lakerek undo {}", path.display(), path.display());
    Ok(0)
}
pub fn run(file: &str) -> Result<i32, String> {
    // lakerek fix ask       lakerek fix always
    if (file == "ask" || file == "always") && !Path::new(file).exists() && !Path::new(file).with_extension("lak").exists() {
        let f = always().ok_or("I couldn't find your home folder.")?;
        if file == "always" {
            std::fs::write(&f, "lakerek fixes mistakes without asking first. Delete this file to be asked again.\n").map_err(|e| e.to_string())?;
            println!("From now on, mistakes are fixed without asking first. To be asked again:  lakerek fix ask");
        } else {
            let _ = std::fs::remove_file(&f);
            println!("From now on, you're asked before anything is fixed.");
        }
        return Ok(0);
    }
    let (path, src) = read_src(file)?;
    if file == "-" {
        // an editor is waiting for this
        if std::env::var("LAKEREK_FIX_SECONDS").is_err() {
            std::env::set_var("LAKEREK_FIX_SECONDS", "5");
        }
        print!("{}", text(&path, &src, &mut |_| None).text);
        return Ok(0);
    }
    if mistakes(&path, &src).1.is_empty() {
        println!("No mistakes found in {}", path.display());
        return Ok(0);
    }
    Ok(if put_right(&path, &src)?.0 { 0 } else { 1 })
}
pub fn yes(q: &str) -> bool {
    print!("{}", q);
    let _ = std::io::Write::flush(&mut std::io::stdout());
    let mut a = String::new();
    let _ = std::io::stdin().read_line(&mut a);
    a.trim().to_lowercase().starts_with('y')
}
// somebody who answered `a` isn't asked again
fn always() -> Option<PathBuf> {
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).ok().filter(|h| !h.is_empty())?;
    Some(PathBuf::from(home).join(".lakerek-always-fix"))
}
pub fn wants(q: &str) -> bool {
    if always().map_or(false, |f| f.is_file()) {
        println!("\nFixing it for you, because you said always. To be asked again:  lakerek fix ask");
        return true;
    }
    print!("{} (y/n, or a for always) ", q);
    let _ = std::io::Write::flush(&mut std::io::stdout());
    let mut a = String::new();
    let _ = std::io::stdin().read_line(&mut a);
    let a = a.trim().to_lowercase();
    if a == "a" || a == "always" {
        if let Some(f) = always() {
            let _ = std::fs::write(f, "lakerek fixes mistakes without asking first. Delete this file to be asked again.\n");
        }
        return true;
    }
    a.starts_with('y')
}
// the program has mistakes, and they've been shown: offers to put them right, and then goes on with what was asked
pub fn offer(path: &Path, src: &str, args: &[String]) -> Result<i32, String> {
    if args.iter().any(|a| a == "-") || !path.is_file() {
        return Ok(1);
    }
    let name = path.display();
    if !someone() {
        eprintln!("To have these fixed for you:  lakerek fix {}", name);
        return Ok(1);
    }
    if !wants(&format!("\nDo you want me to fix {} for you? It all happens on this computer.", if mistakes(path, src).1.len() == 1 { "this" } else { "these" })) {
        println!("Left as it is. Any time later:  lakerek fix {}", name);
        return Ok(1);
    }
    let (clean, guess) = put_right(path, src)?;
    if !clean {
        return Ok(1);
    }
    let cmd = args.first().map_or("", |s| s.as_str());
    if cmd == "check" {
        return Ok(0);
    }
    if guess {
        println!("One of the changes is a guess, so read it before you go on:  lakerek {}", args.join(" "));
        return Ok(1);
    }
    println!();
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let st = Command::new(me).args(args).status().map_err(|e| e.to_string())?;
    Ok(st.code().unwrap_or(1))
}
// fixes the program, the files it imports too, and says what changed. Gives: is every mistake gone, and is one of the changes a guess?
pub fn put_right(path: &Path, src: &str) -> Result<(bool, bool), String> {
    let mut guess = false;
    // the imported files of this project with mistakes in them (never the packages that come from elsewhere)
    for _ in 0..6 {
        let Ok(j) = join_files(path, src) else { break };
        let (ds, _) = check_all(&j.src);
        let Some(k) = ds.iter().filter_map(|d| j.from.get(d.line.wrapping_sub(1))).map(|f| f.0).find(|k| *k > 0 && !j.paths[*k].components().any(|c| c.as_os_str() == "packages")) else { break };
        let (p, was) = (j.paths[k].clone(), read_code(&j.paths[k]).unwrap_or_default());
        MAIN.with(|m| *m.borrow_mut() = Some((path.to_path_buf(), src.to_string())));
        let r = one(&p, &was, false);
        MAIN.with(|m| *m.borrow_mut() = None);
        let (changed, _, g) = r?;
        guess |= g;
        if !changed {
            break;
        }
    }
    let (_, clean, g) = one(path, src, true)?;
    Ok((clean, guess | g))
}
// one file. Gives: did it change, is every mistake gone, is one of the changes a guess?
fn one(path: &Path, src: &str, last: bool) -> Result<(bool, bool, bool), String> {
    let f = if someone() { text(path, src, &mut which) } else { text(path, src, &mut |_| None) };
    let name = path.display().to_string().trim_start_matches(r"\\?\").to_string();
    if !f.done.is_empty() {
        let keep = kept(path);
        std::fs::copy(path, &keep).map_err(|e| format!("I couldn't keep a copy of {} first, so I left it alone: {}", name, e))?;
        std::fs::write(path, &f.text).map_err(|e| format!("I couldn't save {}: {}", name, e))?;
        // lines that only moved to the side aren't worth reading about
        let done: Vec<_> = f.done.iter().filter(|d| f.done.len() < 6 || d.was.trim() != d.now.trim()).collect();
        println!("\nChanged {} line{} in {}\n", done.len(), if done.len() == 1 { "" } else { "s" }, name);
        let guesses = done.iter().filter(|d| d.guess).count();
        for (i, d) in done.iter().enumerate() {
            // many lines added for the same reason are told once
            let same = |x: &&Done, y: &Done| x.was.is_empty() && y.was.is_empty() && x.line == y.line && x.now.trim() == y.now.trim() && x.why == y.why;
            if i > 0 && same(&done[i - 1], d) {
                continue;
            }
            let times = done[i..].iter().take_while(|x| same(x, d)).count();
            let more = if times > 1 { format!("  ({} of them)", times) } else { String::new() };
            let why = if d.why.is_empty() { String::new() } else { format!("  {}", d.why) };
            let guess = if d.guess && guesses > 3 { "    A guess.\n" } else if d.guess { "    This one is a guess: check that it's what you meant.\n" } else { "" };
            if d.now.is_empty() {
                println!("  Line {}{}\n    was:  {}\n    now:  taken out, it isn't needed\n{}", d.line, why, d.was, guess);
            } else if d.was.is_empty() {
                println!("  Added after line {}{}\n    now:  {}{}\n{}", d.line, why, d.now, more, guess);
            } else {
                println!("  Line {}{}\n    was:  {}\n    now:  {}\n{}", d.line, why, d.was, d.now, guess);
            }
        }
        if guesses > 3 {
            println!("{} of these are guesses: read them, to check that they're what you meant.", guesses);
        }
        println!("Your program as it was is in {}. To put it back:  lakerek undo {}", keep.file_name().unwrap_or_default().to_string_lossy(), name);
    }
    // names[0] is the first one in Python and JavaScript, and names[1] is the first one here
    if f.done.iter().any(|d| d.was.ends_with([':', '{', ';'])) && mend::from_zero(src) {
        // names[i]  is right when  i  counts from 1, or comes out of a list or dictionary
        let loops = |n: &str, how: &str| f.text.lines().any(|l| l.trim().to_lowercase().starts_with(&format!("loop {} {}", n, how)));
        let right = |t: Option<&Tok>, z: Option<&Tok>| z == Some(&Tok::Sym("]")) && t.and_then(|x| x.id()).map_or(false, |n| (loops(n, "from 1 ") || loops(n, "in ")) && !loops(n, "from 0"));
        let at: Vec<String> = f.text.lines().enumerate().filter(|(i, l)| {
            lex(split_comment(l).0, i + 1).map_or(false, |t| t.iter().enumerate().any(|(k, x)| *x == Tok::Sym("[i") && !right(t.get(k + 1), t.get(k + 2)) && !matches!(t.get(k + 1), Some(Tok::Str(_) | Tok::Tpl(_)))) || t.iter().any(|x| x.id() == Some("part")))
        }).map(|(i, _)| (i + 1).to_string()).collect();
        if !at.is_empty() {
            println!("Check line{} {} yourself: Lakerek counts places from 1, and other languages count from 0.", if at.len() == 1 { "" } else { "s" }, at.join(", "));
        }
    }
    for q in f.asked.iter().filter(|_| !someone()) {
        println!("\nLine {} has two answers that are just as good, so I left it for you:", q.line);
        q.ways.iter().for_each(|w| println!("    {}", w));
    }
    let guess = f.done.iter().any(|d| d.guess);
    if f.left.is_empty() {
        if last {
            println!("No mistakes are left.");
            for (l, n, o) in mend::worth_a_look(&f.text) {
                println!("Worth a look, line {}: `{}` gets a value and nothing uses it. If you meant `{}`, change it.", l, n, o);
            }
        }
        return Ok((!f.done.is_empty(), true, guess));
    }
    if !last {
        return Ok((!f.done.is_empty(), false, guess));
    }
    println!();
    show(&f.text, &f.left, &name);
    println!("{}", if f.done.is_empty() { "None of these has a sure fix, so they're yours to put right." } else { "The ones above are yours to put right." });
    Ok((!f.done.is_empty(), false, guess))
}
