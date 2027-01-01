// Words for programs at work (signing in, numbers about a server, changes to a database, stand-ins in tests),
// and which requests can run beside each other on every core.
use crate::*;
use std::collections::{HashMap, HashSet};

// name, what goes in (n number, t text or anything shown as text; a capital can be left out), what comes out
// (n number, t text, W list of text, - nothing), which part of the program needs it, and how to write it
type Word = (&'static str, &'static str, char, &'static str, &'static str);
pub const WORK: &[Word] = &[
    ("sign_in_with", "tt", '-', "sign", "sign_in_with \"https://login.example.com\", \"my-app\""),
    ("sign_in_key", "t", '-', "sign", "sign_in_key(setting(\"SIGN_KEY\"))"),
    ("make_token", "ttn", 't', "sign", "make_token(\"asha@example.com\", \"admin\", 60)"),
    ("signed_in", "T", 't', "sign", "signed_in()"),
    ("must_be", "t", '-', "sign", "must_be \"admin\""),
    ("pretend_sign_in", "tT", '-', "sign", "pretend_sign_in \"asha@example.com\", \"admin\""),
    ("health_pages", "T", '-', "api", "health_pages()"),
    ("log_visits", "", '-', "api", "log_visits()"),
    ("count_up", "tN", '-', "api", "count_up \"orders_paid\""),
    ("measure", "tn", '-', "api", "measure \"waiting\", 5"),
    ("request_id", "", 't', "net", "request_id()"),
    ("sent_text", "", 't', "api", "sent_text()"),
    ("log_as", "t", '-', "net", "log_as \"json\""),
    ("pretend", "tt", '-', "net", "pretend \"https://api.bank.com/rate\", \"83.2\""),
    ("pretend_problem", "tt", '-', "net", "pretend_problem \"https://api.bank.com\", 500"),
    ("pretend_time", "t", '-', "net", "pretend_time \"2027-01-31 09:00\""),
    ("asked", "t", 'W', "net", "asked(\"https://api.bank.com\")"),
    ("cloud_save", "tt", '-', "cloud", "cloud_save \"s3://my-bucket/july.csv\", csv(orders)"),
    ("cloud_load", "t", 't', "cloud", "cloud_load(\"s3://my-bucket/july.csv\")"),
    ("cloud_files", "t", 'W', "cloud", "cloud_files(\"s3://my-bucket/reports/\")"),
    ("cloud_delete", "t", '-', "cloud", "cloud_delete \"s3://my-bucket/july.csv\""),
    ("cloud_put", "tt", '-', "cloud", "cloud_put \"photo.jpg\", \"s3://my-bucket/photo.jpg\""),
    ("cloud_get", "tt", '-', "cloud", "cloud_get \"s3://my-bucket/photo.jpg\", \"photo.jpg\""),
    ("cloud_secret", "t", 't', "cloud", "cloud_secret(\"aws:shop/db-password\")"),
    ("queue_add", "tt", '-', "cloud", "queue_add orders, json(order)"),
    ("queue_next", "t", 't', "cloud", "queue_next(orders)"),
    ("queue_done", "", '-', "cloud", "queue_done()"),
    ("bedrock", "ttT", 't', "cloud", "bedrock(\"global.anthropic.claude-haiku-5-5\", \"Say hello in Hindi\")"),
    ("azure_ai", "ttT", 't', "cloud", "azure_ai(\"my-model\", \"Say hello in Hindi\")"),
    ("db_step", "tt", '-', "db", "db_step \"2027-01 phone numbers\", \"alter table customer add column phone text\""),
    ("keep_history", "", '-', "db", "keep_history()"),
];
pub fn word(n: &str) -> Option<&'static Word> { WORK.iter().find(|w| w.0 == n) }
pub fn list() -> &'static [(&'static str, i32, &'static str)] {
    static L: std::sync::OnceLock<Vec<(&str, i32, &str)>> = std::sync::OnceLock::new();
    L.get_or_init(|| WORK.iter().map(|g| (g.0, if g.1.chars().any(|c| c.is_uppercase()) { -1 } else { g.1.len() as i32 }, g.4)).collect())
}
// the words of one part
pub fn part(p: &str) -> Vec<&'static str> { WORK.iter().filter(|w| w.3 == p).map(|w| w.0).collect() }

// what a word like this becomes:  w_count_up(12, &(...), None)
pub fn code(c: &C, n: &str, a: Vec<(Ty, String)>) -> R<(Ty, String)> {
    let (_, sig, out, group, how) = *word(n).unwrap();
    let least = sig.chars().filter(|c| c.is_lowercase()).count();
    if a.len() < least || a.len() > sig.len() {
        let many = if least == sig.len() { least.to_string() } else { format!("{} to {}", least, sig.len()) };
        return c.e(format!("`{}` needs {} thing{} after it.", n, many, if sig.len() == 1 { "" } else { "s" }), format!("like: {}", how));
    }
    let mut args = vec![c.ln.to_string()];
    let mut it = a.into_iter();
    for k in sig.chars() {
        args.push(match (k, it.next()) {
            ('n', Some(v)) => c.num(v)?,
            ('N', Some(v)) => format!("Some({})", c.num(v)?),
            ('N', None) => "None".into(),
            (_, Some(v)) => format!("&({})", c.txt(v)?),
            (_, None) => "\"\"".into(),
        });
    }
    // while it waits for a cloud, the others get their turn
    if group == "cloud" {
        let lets: String = args.iter().enumerate().skip(1).map(|(i, a)| format!("let a{} = {}; ", i, a.strip_prefix("&(").and_then(|a| a.strip_suffix(')')).unwrap_or(a))).collect();
        let given: String = args.iter().enumerate().skip(1).map(|(i, a)| format!(", {}a{}", if a.starts_with('&') { "&" } else { "" }, i)).collect();
        let t = match out { 't' => Ty::Text, 'W' => Ty::List(E::Text), _ => Ty::Unit };
        return Ok((t, format!("{{ {}let away = Away::go(true); let r = w_{}({}{}); away.back(g); r }}", lets, n, args[0], given)));
    }
    let t = match out { 'n' => Ty::Num, 't' => Ty::Text, 'W' => Ty::List(E::Text), _ => Ty::Unit };
    Ok((t, format!("w_{}({})", n, args.join(", "))))
}

// ---- which `when` blocks can run beside the others ----
// Words that change nothing anyone else can see. Every word that isn't here makes a request wait for its turn
const ALONE: &[&str] = &[
    "print", "number", "text", "random", "round", "sqrt", "abs", "length", "wait", "list", "pick", "floor", "sin", "cos", "tan", "now", "split", "replace", "safe", "isnumber",
    "dictionary", "keys", "part", "sort", "reverse", "join", "read_things", "read_thing", "read_csv", "csv", "min", "max", "power", "ceiling", "lw_math", "lw_code", "lw_char", "lw_bytes",
    "lw_empty", "lw_unbytes", "upper", "lower", "trim", "find", "seconds", "sum", "average", "biggest", "smallest", "unique", "shuffle", "only", "each", "first_where", "place_where",
    "every", "some", "take", "insert", "copy", "grid", "code", "letter", "fail", "problem_kind", "lw_show", "lw_pull", "lw_put", "db_read", "db_number", "db_text", "fill", "clamp", "mix",
    "angle", "clock", "today", "timenow", "secret", "hash", "seal", "sealed", "lock", "unlocks", "stretch", "starts", "ends", "json", "dig", "dig_all", "fetch", "env", "setting", "write_log",
    "refuse", "header", "html", "cookie", "limit", "signed_in", "must_be", "make_token", "cloud_load", "cloud_files", "cloud_secret", "request_id", "count_up", "measure", "sent_text",
];
thread_local! { pub static WRITTEN: std::cell::RefCell<Vec<String>> = Default::default(); } // shared variables that functions change
pub struct Alone {
    why: HashMap<String, String>,                // functions that need a turn, and what for
    reads: HashMap<String, (HashSet<String>, bool)>, // the shared variables a function reads, and if it reads the database
    pub none: bool,
}
pub fn alone(lines: &[(usize, Vec<Tok>)], defs: &[Func], assigned: &HashSet<String>, fixed: &HashSet<String>, top: &[St]) -> Alone {
    let mut out = Alone { why: HashMap::new(), reads: HashMap::new(), none: false };
    // the server has to be the main program, or that one can change things at the same moment
    out.none = has_import(top) || defs.iter().any(|f| has_import(&f.body));
    let mut written: HashSet<String> = HashSet::new();
    for f in defs {
        let mut w = HashSet::new();
        collect_assigned(&f.body, &mut w, &f.params);
        written.extend(w.into_iter().filter(|n| assigned.contains(n)));
    }
    WRITTEN.with(|w| { let mut v: Vec<String> = written.iter().map(|n| plain(n).to_string()).collect(); v.sort(); *w.borrow_mut() = v; });
    let mut calls: HashMap<String, Vec<String>> = HashMap::new();
    for f in defs {
        let end = max_line(&f.body).max(f.line);
        let (mut why, mut reads, mut db, mut to) = (None, HashSet::new(), false, Vec::new());
        for (_, toks) in lines.iter().filter(|x| x.0 >= f.line && x.0 <= end) {
            for w in words_in(toks) {
                if f.params.contains(&w) || f.locals.contains(&w) || w == f.name {
                    continue;
                }
                if w == "serve" { out.none = true; }
                if assigned.contains(&w) || fixed.contains(&w) {
                    if written.contains(&w) { why.get_or_insert(format!("it uses `{}`, which changes while the program runs", w)); }
                    reads.insert(w.clone());
                } else if ["start", "pause", "ask", "input", "import", "problem", "live"].contains(&w.as_str()) || (builtin(&w).is_some() && !ALONE.contains(&w.as_str())) {
                    why.get_or_insert(format!("it uses `{}`", w));
                }
                db |= w.starts_with("db_");
                to.extend(defs.iter().filter(|d| d.name != f.name && (d.name == w || d.name.strip_suffix(w.as_str()).map_or(false, |x| x.ends_with('.')))).map(|d| d.name.clone()));
            }
        }
        if let Some(y) = why { out.why.insert(f.name.clone(), y); }
        out.reads.insert(f.name.clone(), (reads, db));
        calls.insert(f.name.clone(), to);
    }
    // a function that calls one of those is one of those
    loop {
        let mut grew = false;
        for (f, cs) in &calls {
            for c in cs {
                if let (Some(y), false) = (out.why.get(c).cloned(), out.why.contains_key(f)) {
                    out.why.insert(f.clone(), format!("it uses `{}`, and {}", c, y));
                    grew = true;
                }
                let (r, d) = out.reads[c].clone();
                let mine = out.reads.get_mut(f).unwrap();
                let was = (mine.0.len(), mine.1);
                mine.0.extend(r);
                mine.1 |= d;
                grew |= was != (mine.0.len(), mine.1);
            }
        }
        if !grew { return out; }
    }
}
// the words of a line, the ones inside "hi {name}" too
pub fn words_in(toks: &[Tok]) -> Vec<String> {
    let mut out = Vec::new();
    for t in toks {
        match t {
            Tok::Tpl(s) if s.contains('{') => {
                for p in s.split('{').skip(1) {
                    let p = p.split('}').next().unwrap_or("");
                    out.extend(p.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| !w.is_empty()).map(|w| w.to_lowercase()));
                }
            }
            _ => out.extend(t.id().map(|w| w.to_lowercase())),
        }
    }
    out
}
impl Alone {
    // 0: this one takes a turn.  1: it runs beside the others.  2: the same, and it reads the database
    pub fn kind(&self, f: &str, vars: &HashMap<String, Ty>) -> u8 {
        if self.none || self.why.contains_key(f) || !crate::native::USED.with(|u| u.borrow().is_empty()) { return 0; }
        match self.reads.get(f) {
            Some((r, db)) if r.iter().all(|n| matches!(vars.get(n), Some(Ty::Num | Ty::Text | Ty::Bool))) => 1 + *db as u8,
            _ => 0,
        }
    }
    // for `lakerek explain` and the notes: why a request waits for its turn
    pub fn why(&self, f: &str) -> Option<&String> { self.why.get(f) }
}
