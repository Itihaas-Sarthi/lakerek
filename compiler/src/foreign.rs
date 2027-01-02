// People who know another language write its words out of habit: elif, while, def, &&, let x = 5;
// This spots them on a line that has a mistake, and gives back the same line in Lakerek.
// It only looks at lines that are already wrong, so it can never change a program that works.
use crate::*;

// ---- words with another name here ----
// what people write, what Lakerek calls it
const NAMES: &[(&str, &str)] = &[
    ("str", "text"), ("string", "text"), ("tostring", "text"), ("to_string", "text"), ("to_s", "text"),
    ("float", "number"), ("double", "number"), ("parsefloat", "number"), ("parseint", "number"), ("to_i", "number"), ("tonumber", "number"),
    ("len", "length"), ("size", "length"), ("strlen", "length"), ("println", "print"), ("printf", "print"), ("echo", "print"), ("puts", "print"), ("display", "print"),
    ("ceil", "ceiling"), ("pow", "power"), ("fabs", "abs"), ("randint", "random"), ("randrange", "random"), ("rand", "random"), ("choice", "pick"),
    ("sleep", "wait"), ("delay", "wait"), ("toupper", "upper"), ("touppercase", "upper"), ("upcase", "upper"), ("tolower", "lower"), ("tolowercase", "lower"), ("downcase", "lower"),
    ("title", "titlecase"), ("capitalize", "capital"), ("alert", "print"), ("strip", "trim"), ("indexof", "find"), ("substring", "part"), ("substr", "part"), ("slice", "part"), ("dict", "dictionary"), ("array", "list"),
    ("error", "refuse"), ("delete", "delete_file"), ("unlink", "delete_file"), ("remove_file", "delete_file"), ("read_file", "load"), ("readfile", "load"), ("write_file", "save"), ("writefile", "save"), ("position", "find"), ("index_of", "find"), ("index", "find"), ("uppercase", "upper"), ("lowercase", "lower"), ("to_upper", "upper"), ("to_lower", "lower"), ("reversed", "flipped"), ("startswith", "starts"), ("endswith", "ends"), ("starts_with", "starts"), ("ends_with", "ends"), ("ord", "code"), ("chr", "letter"),
    ("int", "number"), ("readline", "ask"), ("prompt", "ask"), ("gets", "ask"), ("avg", "average"), ("mean", "average"), ("filter", "only"), ("map", "each"), ("concat", "joined"),
    ("isdigit", "isnumber"), ("isnan", "isnumber"), ("exit", "quit"), ("sys_exit", "quit"),
];
pub fn name_for(w: &str) -> Option<&'static str> {
    let w = w.to_lowercase();
    NAMES.iter().find(|n| n.0 == w).map(|n| n.1)
}

// ---- small tools ----
// changes pieces of the code, but never inside "text"
fn change(s: &str, pairs: &[(&str, &str)]) -> String {
    let (mut out, mut i, mut quote) = (String::new(), 0, None::<char>);
    'next: while i < s.len() {
        let c = s[i..].chars().next().unwrap();
        if quote.is_none() {
            for (a, z) in pairs {
                if s[i..].starts_with(a) {
                    out.push_str(z);
                    i += a.len();
                    continue 'next;
                }
            }
        }
        match quote {
            Some(q) if c == q => quote = None,
            None if c == '"' || c == '\'' => quote = Some(c),
            _ => {}
        }
        out.push(c);
        i += c.len_utf8();
    }
    out
}
// a check from another language:  (x === 5 && !done)   ->   x = 5 and not done
pub fn check(s: &str) -> String {
    let s = change(bare(s.trim()), &[("&&", " and "), ("||", " or "), ("!==", "!="), ("===", "="), ("==", "="), ("!=", "!="), ("!", "not ")]);
    let mut words: Vec<&str> = s.split(' ').collect();
    words.retain(|w| !w.is_empty());
    words.join(" ")
}
// (x > 5)  ->  x > 5   when the brackets go around all of it
fn bare(s: &str) -> &str {
    let Some(inner) = s.strip_prefix('(').and_then(|x| x.strip_suffix(')')) else { return s };
    let mut d = 0;
    for c in inner.chars() {
        d += (c == '(') as i32 - (c == ')') as i32;
        if d < 0 {
            return s;
        }
    }
    inner.trim()
}
fn plain_name(s: &str) -> bool {
    !s.is_empty() && !s.starts_with(|c: char| c.is_ascii_digit()) && s.chars().all(|c| c.is_alphanumeric() || c == '_')
}
fn one_less(s: &str) -> String {
    match s.trim().parse::<i64>() {
        Ok(n) => (n - 1).to_string(),
        // range(1, length(names) + 1)
        _ => match s.trim().strip_suffix("1").and_then(|s| s.trim_end().strip_suffix('+')) {
            Some(s) if !s.trim().is_empty() && s.matches('(').count() == s.matches(')').count() => s.trim().to_string(),
            _ => format!("{} - 1", s.trim()),
        },
    }
}
// f(a, b), "x, y"   ->  the parts between the commas that aren't in brackets or text
pub fn parts(s: &str) -> Vec<String> {
    let (mut out, mut d, mut quote) = (vec![String::new()], 0, None::<char>);
    for c in s.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            None if c == '"' || c == '\'' => quote = Some(c),
            None if "([{".contains(c) => d += 1,
            None if ")]}".contains(c) => d -= 1,
            None if c == ',' && d == 0 => {
                out.push(String::new());
                continue;
            }
            _ => {}
        }
        out.last_mut().unwrap().push(c);
    }
    out.into_iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}
// a function's inputs, without their kinds and ready-made values:  int a, b: str = "x"
pub fn inputs(s: &str) -> String {
    // Map<String, int> prices   is one input
    let mut all: Vec<String> = Vec::new();
    for p in parts(s) {
        match all.last_mut().filter(|l| l.matches('<').count() > l.matches('>').count()) {
            Some(l) => { l.push_str(", "); l.push_str(&p); }
            None => all.push(p),
        }
    }
    let names: Vec<String> = all
        .iter()
        .filter_map(|p| {
            let (p, or) = p.split_once('=').map_or((p.as_str(), None), |(a, z)| (a, Some(z.trim())));
            // price: number      double price      const std::string &name
            let (n, kind) = match p.split_once(':').filter(|x| !x.1.starts_with(':') && !x.0.contains(' ')) {
                Some((n, k)) => (n.trim().trim_end_matches('?'), kind_of(k)),
                None => {
                    let n = p.split_whitespace().last()?.trim_matches(['*', '&']);
                    let k = p.trim_end().strip_suffix(n).map(|k| k.trim()).filter(|k| !k.is_empty()).and_then(kind_of);
                    (n, k)
                }
            };
            let n = if let Some(n) = n.strip_suffix("[]") { n } else { n };
            if n == "self" || n == "this" || !plain_name(n) {
                return None;
            }
            let kind = kind.map_or(String::new(), |k| format!(" as {}", k));
            Some(match or { Some(v) => format!("{}{} or {}", n, kind, v), None => format!("{}{}", n, kind) })
        })
        .collect();
    names.join(", ")
}
// what other languages call a kind of value:  double   List<String>   number[]   dict[str, int]
pub fn kind_of(k: &str) -> Option<String> {
    let k = k.trim().trim_start_matches("const ").trim_end_matches(['&', ' ']).trim();
    let k = k.strip_prefix("std::").or_else(|| k.strip_prefix("typing.")).unwrap_or(k).trim();
    if let Some(e) = k.strip_suffix("[]") {
        return kind_of(e).map(|e| format!("list of {}", e));
    }
    if let Some((c, e)) = k.split_once(['<', '[']).filter(|(_, e)| e.ends_with(['>', ']'])) {
        let e = &e[..e.len() - 1];
        return match c.trim().to_lowercase().as_str() {
            "list" | "array" | "arraylist" | "vector" | "vec" | "sequence" | "iterable" | "readonlyarray" | "collection" | "set" => kind_of(e).map(|e| format!("list of {}", e)),
            "map" | "dict" | "dictionary" | "hashmap" | "record" | "unordered_map" | "treemap" => e.split_once(',').and_then(|(a, b)| kind_of(b).filter(|_| kind_of(a).as_deref() == Some("text"))).map(|e| format!("dictionary of {}", e)),
            _ => None,
        };
    }
    Some(match k {
        "char *" | "char*" => "text",
        _ => match k.to_lowercase().as_str() {
            "number" | "int" | "float" | "double" | "long" | "short" | "integer" | "decimal" | "bigdecimal" | "unsigned int" | "unsigned" | "size_t" | "long long" | "i32" | "i64" | "u32" | "u64" | "usize" | "f32" | "f64" | "u8" => "number",
            "string" | "str" | "&str" | "text" | "string_view" => "text",
            "bool" | "boolean" => "yes/no",
            _ => return None,
        },
    }.to_string())
}
// public static double tax(double price, int years)     ->     its name, its inputs and what it gives
pub fn typed(t: &str) -> Option<(String, String, Option<String>)> {
    let t = t.trim().trim_end_matches('{').trim();
    let (head, args) = t.split_once('(')?;
    let args = args.strip_suffix(')')?;
    let mut w: Vec<&str> = head.split_whitespace().collect();
    let first = w.len();
    w.retain(|x| !matches!(*x, "public" | "private" | "protected" | "static" | "final" | "override" | "virtual" | "inline" | "extern" | "synchronized" | "constexpr"));
    let name = w.pop()?;
    let kind = w.join(" ");
    let known = kind == "void" || kind_of(&kind).is_some() || first > w.len() + 1 && !kind.is_empty() && kind.starts_with(|c: char| c.is_alphabetic());
    (plain_name(name) && known && !matches!(name, "if" | "while" | "for" | "switch") && !matches!(kind.as_str(), "new" | "return" | "else")).then(|| (name.to_string(), args.to_string(), kind_of(&kind)))
}

// which word a closing  }  stands for, for every line of a program written with  { }
pub fn closers(lines: &[String]) -> HashMap<usize, &'static str> {
    let (mut open, mut out) = (Vec::new(), HashMap::new());
    for (i, l) in lines.iter().enumerate() {
        let (code, _) = split_comment(l);
        let c = code.split("//").next().unwrap_or("").trim();
        if c.starts_with('}') {
            if let Some(k) = open.pop() {
                out.insert(i, k);
            }
        }
        if c.ends_with('{') {
            let head = c.trim_start_matches(['}', ' ']).to_lowercase();
            let head = if head.contains(".foreach(") { "for".to_string() } else { head };
            let w = head.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");
            open.push(match w {
                "if" | "else" => "if",
                "while" | "for" | "foreach" | "loop" | "do" | "repeat" => "loop",
                "switch" | "match" | "check" => "check",
                "try" | "catch" | "finally" => "try",
                _ => "function",
            });
        }
    }
    out
}

pub struct Said {
    pub msg: String,
    pub fix: String,
    pub line: Option<String>, // the whole line in Lakerek
}
fn said(msg: impl Into<String>, fix: impl Into<String>, line: impl Into<String>) -> Option<Said> {
    Some(Said { msg: msg.into(), fix: fix.into(), line: Some(line.into()) })
}
fn told(msg: impl Into<String>, fix: impl Into<String>) -> Option<Said> {
    Some(Said { msg: msg.into(), fix: fix.into(), line: None })
}

// `own` says if the program uses a word as a name of its own. `ends` is what a  }  on this line closes
pub fn look(raw: &str, own: &dyn Fn(&str) -> bool, ends: Option<&str>) -> Option<Said> {
    let (code, note) = split_comment(raw);
    let full = code.trim();
    // 2 ^ 3
    if full.contains('^') {
        let mut quote = None;
        let mut now = String::new();
        for c in full.chars() {
            match quote { Some(q) if q == c => quote = None, None if c == '"' || c == '\'' => quote = Some(c), _ => {} }
            if c == '^' && quote.is_none() { now.push_str("**") } else { now.push(c) }
        }
        if now != full {
            return said("Lakerek writes `to the power of` as `**`.", "like: 2 ** 10", if note.is_empty() { now } else { format!("{}  {}", now, note) });
        }
    }
    // x = 5;  // the score
    if let Some(p) = full.find("//").filter(|p| *p > 0 && !full[..*p].ends_with(':') && full[..*p].matches('"').count() % 2 == 0) {
        let (a, z) = (full[..p].trim(), full[p + 2..].trim());
        let sum = lex(z, 1).map_or(false, |t| t.len() < 2 || t[1..].iter().any(|x| matches!(x, Tok::Sym(s) if *s != "." && *s != ","))) && !a.ends_with([';', '{', '}']);
        if !sum {
            return said("Notes in Lakerek start with `#`.", "write # instead of //", format!("{}  # {}", a, z));
        }
    }
    if let Some(n) = full.strip_prefix("/*").map(|x| x.trim_end_matches("*/").trim()).or_else(|| full.strip_prefix("--").filter(|x| x.starts_with(' ')).map(|x| x.trim())) {
        return said("Notes in Lakerek start with `#`.", "write # at the start of the line instead.", format!("# {}", n));
    }
    if full.contains('`') {
        let t = full.replace('`', "\"").replace("${", "{");
        return said("Lakerek doesn't use ` around text.", "use \"  \" instead. You can still put values inside { }.", t);
    }
    let tail = |s: String| if note.is_empty() { s } else { format!("{}  {}", s, note) };
    let t = full.trim_end_matches(';').trim_end();
    // let a = 5, b = 7;
    if let Some(r) = ["let ", "var ", "const ", "int "].iter().find_map(|w| t.strip_prefix(w)).filter(|r| parts(r).len() > 1) {
        let each: Option<Vec<(String, String)>> = parts(r).iter().map(|p| p.split_once('=').map(|(a, z)| (a.trim().to_string(), z.trim().to_string())).filter(|(a, z)| plain_name(a) && !z.is_empty() && !z.starts_with(['=', '>']))).collect();
        if let Some(e) = each {
            let (names, values): (Vec<String>, Vec<String>) = e.into_iter().unzip();
            return said("Lakerek gives values to a few names at once like this.", "like: low, high = 1, 10", tail(format!("{} = {}", names.join(", "), values.join(", "))));
        }
    }
    // const double = x => x * 2       area = lambda w, h: w * h
    {
        let r = ["let ", "var ", "const "].iter().find_map(|w| t.strip_prefix(w)).unwrap_or(t);
        if let Some((n, f)) = r.split_once(" = ").filter(|(n, _)| plain_name(n)) {
            let made = if let Some(l) = f.strip_prefix("lambda ") {
                l.split_once(':').map(|(a, e)| (a.trim(), e.trim()))
            } else {
                f.split_once("=>").map(|(a, e)| (bare(a.trim()), e.trim())).filter(|(a, _)| parts(a).iter().all(|p| plain_name(p.split('=').next().unwrap_or("").trim())))
            };
            if let Some((a, e)) = made {
                let given = inputs(a);
                let e = if e == "{" { "" } else { e };
                return said("In Lakerek, a function starts with the word `function`.", "like: function double n = n * 2", tail(format!("function {}{}{} ={}{}", n, if given.is_empty() { "" } else { " " }, given, if e.is_empty() { "" } else { " " }, e)));
            }
        }
    }
    // throw new Error("no")      raise ValueError("no")
    if let Some(e) = t.strip_prefix("throw ").or_else(|| t.strip_prefix("raise ")).map(|e| e.trim().trim_start_matches("new ")).filter(|e| !e.is_empty()) {
        let what = e.split_once('(').and_then(|(_, a)| a.strip_suffix(')')).unwrap_or(e).trim();
        return said("Lakerek stops with a problem of your own like this.", "like: fail(\"there's no money left\")", tail(format!("fail({})", if what.is_empty() || plain_name(what) { "\"something went wrong\"" } else { what })));
    }
    // nums.filter(x => x > 2)       nums.map(x => x * 2)
    for (m, w) in [(".filter(", "only"), (".map(", "each"), (".find(", "first_where"), (".findIndex(", "place_where"), (".some(", "some"), (".every(", "every")] {
        let Some(p) = change(t, &[(m, "\u{1}")]).find('\u{1}') else { continue };
        let from = t[..p].rfind(|c: char| !(c.is_alphanumeric() || "_.".contains(c))).map_or(0, |k| k + 1);
        let mut d = 1;
        let end = t[p + m.len()..].char_indices().find(|(_, c)| { d += (*c == '(') as i32 - (*c == ')') as i32; d == 0 }).map(|x| x.0 + p + m.len());
        let Some(z) = end.filter(|_| from < p) else { continue };
        if let Some((v, e)) = t[p + m.len()..z].split_once("=>").map(|(v, e)| (bare(v.trim()), e.trim())).filter(|(v, e)| plain_name(v) && !e.starts_with('{')) {
            let e = crate::fix::rename(&if w != "each" { check(e) } else { e.to_string() }, v, "item");
            let (msg, how) = match w {
                "first_where" | "place_where" => ("Lakerek finds the first thing that fits with `first_where`, and its place with `place_where`.", "like: first_where(team, item.name = \"Sam\")"),
                "some" | "every" => ("Lakerek writes the list inside the brackets, and calls each thing `item`.", "like: some(nums, item > 3)   or   every(nums, item > 3)"),
                _ => ("Lakerek makes a new list from another one with `each` and `only`.", "like: each(nums, item * 2)   or   only(nums, item > 3)"),
            };
            return said(msg, how, tail(format!("{}{}({}, {}){}", &t[..from], w, &t[from..p], e, &t[z + 1..])));
        }
    }
    // names.forEach(n => print(n))   names.forEach((n) => {
    if let Some(p) = change(t, &[(".forEach(", "\u{1}")]).find('\u{1}').filter(|p| t[..*p].chars().all(|c| c.is_alphanumeric() || "_.".contains(c))) {
        let rest = t[p + 9..].trim_end_matches(';').trim_end();
        if let Some((v, e)) = rest.split_once("=>").map(|(v, e)| (bare(v.trim()), e.trim())).filter(|(v, _)| plain_name(v)) {
            let list = &t[..p];
            if e == "{" {
                return said("Lakerek goes through a list with a loop.", "like: loop name in names   and later:  end loop", tail(format!("loop {} in {}", v, list)));
            }
            if let Some(e) = e.strip_suffix(')') {
                return said("Lakerek goes through a list with a loop.", "like: loop name in names, print(name)", tail(format!("loop {} in {}, {}", v, list, e)));
            }
        }
    }
    // JSON.stringify(x)   localStorage.setItem("best", 5)   JSON.parse(raw)
    let has = |m: &str| change(t, &[(m, "\u{1}")]) != t;
    if has("JSON.stringify(") {
        return said("Lakerek's word for this is `json`.", "like: json(names)", tail(change(t, &[("JSON.stringify(", "json(")])));
    }
    if has("localStorage.getItem(") || has("localStorage.setItem(") {
        return said("Lakerek's words for this are `save` and `load`.", "or let it happen by itself: write  saved best = 0  once near the top, and `best` is still there next time.", tail(change(t, &[("localStorage.getItem(", "load("), ("localStorage.setItem(", "save(")])));
    }
    if has("JSON.parse(") || has("json.loads(") {
        return told("Lakerek turns JSON into your own things.", "say what they look like, then read them all:  thing cake has name or \"\", price or 0   and then   cakes = read_things(cake, raw).  For one value:  dig(raw, \"name\")");
    }
    // Math.max(4, 9)
    if !own("math") && ["Math.max(", "Math.min(", "Math.floor(", "Math.round(", "Math.abs(", "Math.sqrt(", "Math.ceil(", "Math.pow("].iter().any(|m| change(t, &[(m, "\u{1}")]) != t) {
        return said("Lakerek has these words on their own, without `Math.` in front.", "like: floor(4.7)   or   max(4, 9)", tail(change(t, &[("Math.ceil(", "ceiling("), ("Math.pow(", "power("), ("Math.random(", "Math.random("), ("Math.", "")])));
    }
    // counts = {}
    if let Some(n) = t.strip_suffix("{}").map(|x| x.trim_end()).filter(|x| x.ends_with('=')) {
        return said("Lakerek writes an empty `{}` as `dictionary()`.", "like: ages = dictionary()", tail(format!("{} dictionary()", n)));
    }
    // ", ".join(names)
    if let Some(p) = change(t, &[(".join(", "\u{1}")]).find('\u{1}') {
        let from = if t[..p].ends_with(['"', '\'']) { t[..p - 1].rfind(&t[p - 1..p]) } else { None };
        let mut d = 1;
        let end = t[p + 6..].char_indices().find(|(_, c)| { d += (*c == '(') as i32 - (*c == ')') as i32; d == 0 }).map(|x| x.0 + p + 6);
        if let (Some(a), Some(z)) = (from, end) {
            return said("In Lakerek, `join` takes the list first, then what goes between.", "like: join(names, \", \")", tail(format!("{}join({}, {}){}", &t[..a], &t[p + 6..z], &t[a..p], &t[z + 1..])));
        }
    }
    let braced = t.ends_with('{');
    let t = t.trim_end_matches('{').trim_end();
    let coloned = t.ends_with(':');
    let t = t.trim_end_matches(':').trim_end();
    // } else {     } else if (x) {     } catch (e) {
    let t = match t.strip_prefix('}') {
        Some(rest) if !rest.trim().trim_end_matches(';').is_empty() && rest.trim() != ")" => rest.trim(),
        Some(_) => {
            let k = ends?;
            return said("Lakerek doesn't use { }.", format!("the end of this part is written  end {}", k), tail(format!("end {}", k)));
        }
        None => t,
    };
    let low = t.to_lowercase();
    let word = low.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("").to_string();
    let after = t.get(word.len()..).unwrap_or("").trim();
    let was = |w: &str, now: &str| format!("Lakerek writes `{}` as `{}`.", w, now);
    // items.forEach(item => {
    if let Some((list, how)) = t.split_once(".forEach(").filter(|_| braced) {
        let n = how.trim_end().trim_end_matches("=>").trim().trim_start_matches("function").trim().trim_matches(['(', ')']).split(',').next().unwrap_or("").trim();
        if plain_name(n) {
            return said("Lakerek goes through a list with `loop`.", "finish it with  end loop", tail(format!("loop {} in {}", n, list)));
        }
    }
    // if (x == 5) break;     if x == 5: break
    if word == "if" && !own("if") && !braced && !coloned {
        let (mut d, mut quote, mut cut) = (0, None::<char>, None);
        for (i, c) in after.char_indices() {
            match quote {
                Some(q) if c == q => quote = None,
                Some(_) => {}
                None if c == '"' || c == '\'' => quote = Some(c),
                None if c == '(' || c == '[' => d += 1,
                None if c == ')' || c == ']' => {
                    d -= 1;
                    let rest = after[i + 1..].trim_start();
                    if d == 0 && after.starts_with('(') && rest.starts_with(|c: char| c.is_alphabetic()) && !["and ", "or ", "is ", "has ", "in ", "then "].iter().any(|w| rest.starts_with(w)) {
                        cut = Some((i + 1, i + 1));
                    }
                    if d == 0 && after.starts_with('(') {
                        if cut.is_some() { break }
                    }
                }
                None if c == ':' && d == 0 => {
                    cut = Some((i, i + 1));
                    break;
                }
                _ => {}
            }
        }
        if let Some((a, z)) = cut.filter(|c| !after[c.1..].trim().is_empty()) {
            let act = after[z..].trim();
            let act = look(act, own, None).and_then(|s| s.line).unwrap_or_else(|| act.to_string());
            return said("A one-line `if` has a comma before what to do.", "like: if age < 12, print(\"kid\")", tail(format!("if {}, {}", check(&after[..a]), act)));
        }
    }
    // loop i = 1 to 5
    if let Some((n, r)) = after.split_once('=').filter(|(n, r)| word == "loop" && plain_name(n.trim()) && r.contains(" to ")) {
        return said("To count, say how many rounds.", "like: loop 5", tail(format!("loop {} from {}", n.trim(), r.trim())));
    }
    match word.as_str() {
        w if own(w) => {}
        "next" if plain_name(after) => return said("Lakerek writes `next` as `end loop`.", "", tail("end loop".into())),
        // else if n > 5: print("big")
        "else" if after.to_lowercase().starts_with("if ") && !coloned && after.contains(':') => {
            if let Some(l) = look(after, own, None).and_then(|s| s.line).filter(|l| l.starts_with("if ") && l != after) {
                return said("A one-line `else if` has a comma before what to do.", "like: else if age < 12, print(\"kid\")", tail(format!("else {}", l)));
            }
        }
        "elif" | "elseif" | "elsif" if !after.is_empty() => return said(was(&word, "else if"), "write it as two words.", tail(format!("else if {}", check(after.trim_end_matches("then"))))),
        "else" if after.to_lowercase().starts_with("if") && (braced || coloned) => return said("Lakerek doesn't need the extra signs around a check.", "just write the check.", tail(format!("else if {}", check(&after[2..])))),
        "else" if after.is_empty() && (braced || coloned || full.starts_with('}')) => return said("In Lakerek, `else` stands on its own line.", "delete the signs around it.", tail("else".into())),
        "if" if (braced || coloned || after.contains("&&") || after.contains("||") || after.contains("===")) && !after.is_empty() => {
            if after.contains("__name__") {
                return said("A Lakerek program starts at its first line, so it doesn't need this.", "delete this line.", tail("if true".into()));
            }
            return said("Lakerek writes checks in plain words.", "leave out signs like : and { }, and join checks with the words `and` and `or`.", tail(format!("if {}", check(after))));
        }
        "while" | "until" if !after.is_empty() => return said(was(&word, &format!("loop {}", word)), format!("put `loop` in front, and finish with  end loop"), tail(format!("loop {} {}", word, check(after.trim_end_matches(" do"))))),
        "repeat" if !after.is_empty() && !after.starts_with('(') => return said(was("repeat", "loop"), "like: loop 5  ...  end loop", tail(format!("loop {}", after))),
        "do" if after.is_empty() => return said("Lakerek writes `do` as `loop`.", "like:  loop   then the lines   then  loopend if done   then  end loop", tail("loop".into())),
        "for" | "foreach" if !after.is_empty() => return for_loop(after, &tail),
        "def" | "func" | "fun" | "fn" | "sub" | "proc" | "function" if after.contains('(') || word != "function" => {
            let after = after.strip_prefix("async ").unwrap_or(after);
            let short = after.find('=').map_or(false, |e| after.find('(').map_or(true, |p| e < p));
            let (name, rest) = after.split_once('(').filter(|_| !short).unwrap_or_else(|| after.split_once(' ').unwrap_or((after, "")));
            let (takes, more) = rest.rsplit_once(')').map_or((rest, ""), |(a, z)| (a, z.trim()));
            let name = name.trim();
            if !name.split('.').all(plain_name) {
                return None;
            }
            let given = inputs(takes);
            // ): number {     -> str:
            let back = more.trim_start().strip_prefix("->").or_else(|| more.trim_start().strip_prefix(':')).and_then(kind_of).map_or(String::new(), |k| format!(" gives {}", k));
            if name == "main" && takes.trim().is_empty() {
                return told("A Lakerek program starts at its first line, so it doesn't need a `main`.", "delete this line and the one that ends it, and write its lines on their own.");
            }
            // fun add a b = a + b
            if !after.contains('(') || short {
                return said(was(&word, "function"), "like: function double n = n * 2", tail(format!("function {}", after)));
            }
            if word == "function" && !braced && !coloned {
                return None;
            }
            let body = more.split_once('=').filter(|_| !more.contains("=>")).map_or("", |x| x.1.trim());
            let line = format!("function {}{}{}{} ={}{}", name, if given.is_empty() { "" } else { " " }, given, back, if body.is_empty() { "" } else { " " }, body);
            return said(if word == "function" { "In Lakerek, a function starts with its name, its inputs and `=`.".to_string() } else { was(&word, "function") }, "like: function greet person =   and finish with  end function", tail(line));
        }
        // Lakerek has interfaces of its own
        "interface" if !braced && !coloned && !after.contains(" extends ") => return None,
        "class" | "struct" | "interface" => {
            let name = after.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");
            return told(was(&word, "thing"), format!("list its parts on one line, like: thing {} has name, health   and write its functions like: function {}.hit amount =", if name.is_empty() { "player" } else { name }, if name.is_empty() { "player" } else { name }));
        }
        "break" if after.is_empty() => return said(was("break", "loopend"), "it leaves the loop.", tail("loopend".into())),
        "break" if low.starts_with("break if ") => return said(was("break", "loopend"), "it leaves the loop.", tail(format!("loopend {}", after))),
        "exit" if after.is_empty() || after == "()" => return said("I don't know the word `exit`.", "to end the whole program, write  quit()", tail("quit()".into())),
        "stop" | "exit" | "leave" | "break" if matches!(after, "loop" | "the loop") => return said("Lakerek leaves a loop with `loopend`.", "it leaves the loop.", tail("loopend".into())),
        "do" if after.ends_with(" times") => return said(was("do", "loop"), "finish it with  end loop", tail(format!("loop {}", after))),
        "stop" if after.is_empty() => return said("I don't know the word `stop`.", "to leave a loop, write  loopend .  To end the whole program, write  quit() .", tail("loopend".into())),
        "continue" | "next" if after.is_empty() => return said(was(&word, "skip"), "it goes straight on to the next round.", tail("skip".into())),
        "pass" if after.is_empty() => return said("Lakerek doesn't need `pass`.", "delete it. A block can be empty.", tail(String::new())),
        "except" | "catch" | "rescue" => return said(was(&word, "if it fails"), "what went wrong is in  problem", tail("if it fails".into())),
        "try" if after.is_empty() && (braced || coloned) => return said("In Lakerek, `try` stands on its own line.", "delete the sign after it.", tail("try".into())),
        "finally" if after.is_empty() => return told("Lakerek has no `finally`.", "put those lines after  end try : they run either way.  In a function,  at the end, print(\"bye\")  also works."),
        "switch" | "match" if !after.is_empty() => return said(was(&word, "check"), "like:  check day   then   is 1, print(\"monday\")   then   end check", tail(format!("check {}", bare(after)))),
        "case" if !after.is_empty() => {
            let (v, act) = after.split_once(':').map_or((after, ""), |(a, z)| (a.trim(), z.trim()));
            return said(was("case", "is"), "like: is 1, print(\"monday\")", tail(if act.is_empty() { format!("is {}", v) } else { format!("is {}, {}", v, act) }));
        }
        "default" if after.is_empty() => return said(was("default", "otherwise"), "it goes last in a check.", tail("otherwise".into())),
        "endif" | "fi" if after.is_empty() => return said(was(&word, "end if"), "", tail("end if".into())),
        "endfor" | "endwhile" | "endloop" | "wend" | "done" if after.is_empty() => return said(was(&word, "end loop"), "", tail("end loop".into())),
        "endfunction" | "endfunc" if after.is_empty() => return said(was(&word, "end function"), "", tail("end function".into())),
        "end" => {
            let now = match after.to_lowercase().as_str() {
                "for" | "while" | "repeat" | "until" | "foreach" | "for each" => "end loop",
                "def" | "func" | "fun" | "fn" | "sub" => "end function",
                "switch" | "match" | "case" => "end check",
                "catch" | "except" => "end try",
                _ => return None,
            };
            return said(was(&low, now), "", tail(now.into()));
        }
        "console" | "system" | "std" | "fmt" if after.contains('(') => {
            let (_, a) = after.split_once('(')?;
            return said("Lakerek writes this as `print`.", "like: print(\"hello\")", tail(format!("print({}", a.trim().replace("std::endl", "newline"))));
        }
        "cout" => {
            let bits: Vec<String> = after.split("<<").map(|x| x.trim().to_string()).filter(|x| !x.is_empty() && !x.ends_with("endl") && x != "\"\\n\"").collect();
            return said("Lakerek writes this as `print`.", "like: print(\"hello\")", tail(format!("print({})", bits.join(", "))));
        }
        "cin" => {
            let n = after.trim_start_matches('>').trim();
            return if plain_name(n) { said("Lakerek writes this as `ask`.", "like: name = ask(\"What's your name? \")", tail(format!("{} = ask(\"{}? \")", n, n))) } else { None };
        }
        "println" | "printf" | "echo" | "puts" | "display" | "disp" | "alert" if !after.is_empty() => {
            let a = after.trim_start_matches('!').trim();
            return said(was(&word, "print"), "like: print(\"hello\")", tail(if a.starts_with('(') { format!("print{}", a) } else { format!("print({})", a) }));
        }
        "using" | "package" | "include" => return said("Lakerek doesn't need this line.", "delete it.", tail(String::new())),
        // public static double tax(double price) {
        _ if braced && typed(t).map_or(false, |x| x.0 != "main") && !matches!(word.as_str(), "int" | "float" | "double" | "long" | "bool" | "boolean" | "string" | "char" | "else" | "new" | "return") => {
            let (n, a, k) = typed(t)?;
            return said("In Lakerek, a function starts with the word `function`.", "like: function greet person =", tail(format!("function {} {}{} =", n, inputs(&a), k.map_or(String::new(), |k| format!(" gives {}", k))).replace("  ", " ")));
        }
        "let" | "var" | "const" | "val" | "int" | "float" | "double" | "long" | "bool" | "boolean" | "string" | "char" | "auto" | "dim" | "local" | "final" | "my" if !after.is_empty() => {
            let (left, value) = match after.split_once('=') { Some((a, z)) => (a.trim().trim_end_matches(':').trim(), z.trim()), None => (after, "") };
            let left = left.split(':').next().unwrap_or("").trim();
            let name = left.split_whitespace().last().unwrap_or("");
            // int add(int a, int b) {
            if let Some((n, a)) = after.split_once('(').filter(|(n, a)| braced && plain_name(n.trim()) && a.ends_with(')')) {
                return if n.trim() == "main" {
                    told("A Lakerek program starts at its first line, so it doesn't need a `main`.", "delete this line and the one that ends it, and write its lines on their own.")
                } else {
                    said("In Lakerek, a function starts with the word `function`.", "like: function greet person =", tail(format!("function {} {}{} =", n.trim(), inputs(&a[..a.len() - 1]), kind_of(&word).map_or(String::new(), |k| format!(" gives {}", k))).replace("  ", " ")))
                };
            }
            if !plain_name(name) || left.split_whitespace().count() > 2 {
                return None;
            }
            let first = if value.is_empty() { match word.as_str() { "string" | "char" => "\"\"", "bool" | "boolean" => "false", _ => "0" } } else { value };
            let line = format!("{}{} = {}", if word == "const" || word == "final" { "fixed " } else { "" }, name, first);
            return said(format!("Lakerek doesn't need `{}` in front of a name.", word), if word == "const" { "just write the name and its value. `fixed` in front means it can never change." } else { "just write the name and its value." }, tail(line));
        }
        _ => {}
    }
    // names.push("Sam")    names.append("Sam")
    if let Some((list, a)) = [".push(", ".append(", ".add(", ".push_back("].iter().filter(|m| !own(&m[1..m.len() - 1])).find_map(|m| t.split_once(m)).filter(|(l, a)| a.ends_with(')') && !l.is_empty() && l.chars().all(|c| c.is_alphanumeric() || "_.[]".contains(c))) {
        return said("To put something in a list, write `add`.", format!("like: add \"Sam\" to {}", list), tail(format!("add {} to {}", &a[..a.len() - 1], list)));
    }
    if let Some((list, a)) = [".remove(", ".discard("].iter().filter(|m| !own(&m[1..m.len() - 1])).find_map(|m| t.split_once(m)).filter(|(l, a)| a.ends_with(')') && !l.is_empty() && l.chars().all(|c| c.is_alphanumeric() || "_.[]".contains(c))) {
        return said("To take something out of a list, write `remove`.", format!("like: remove \"Sam\" from {}", list), tail(format!("remove {} from {}", &a[..a.len() - 1], list)));
    }
    // names.includes("Sam")
    for m in [".includes(", ".contains(", ".has("] {
        let Some(p) = change(t, &[(m, "\u{1}")]).find('\u{1}') else { continue };
        let from = t[..p].rfind(|c: char| !(c.is_alphanumeric() || "_.[]".contains(c))).map_or(0, |k| k + 1);
        let mut d = 1;
        let end = t[p + m.len()..].char_indices().find(|(_, c)| { d += (*c == '(') as i32 - (*c == ')') as i32; d == 0 }).map(|x| x.0 + p + m.len());
        if let Some(z) = end.filter(|_| from < p) {
            return said("To look for something in a list or in text, write `has`.", "like: if names has \"Sam\"", tail(format!("{}{} has {}{}", &t[..from], &t[from..p], &t[p + m.len()..z], &t[z + 1..])));
        }
    }
    // range(5)     list(range(2, 6))     [n * 2 for n in range(5)]
    if !own("range") && !["for ", "for(", "foreach", "loop "].iter().any(|w| t.starts_with(w)) {
        if let Some(new) = ranges(t) {
            return said("Lakerek makes a list of numbers with `each` and `count`.", "like: each(5, count)   for 0 to 4, or   numbers_between(2, 6)", tail(new));
        }
    }
    // sum(p.price for p in cart)     any(n > 3 for n in nums)     sorted(names, reverse=True)     max(people, key=lambda p: p.age)
    if let Some(l) = with_more(t) {
        return said(l.1, l.2, tail(l.0));
    }
    // [p for p in players if p.alive]     [x * 2 for x in nums]
    if let (Some(a), Some(z)) = (t.find('['), t.rfind(']')) {
        if let Some(new) = made_from(t.get(a + 1..z).unwrap_or("")) {
            return said("Lakerek makes a new list from another one with `each` and `only`.", "like: each(nums, item * 2)   or   only(nums, item > 3)", tail(format!("{}{}{}", &t[..a], new, &t[z + 1..])));
        }
    }
    // x > 3 ? "big" : "small"          "big" if x > 3 else "small"
    let inside = t.split_once('(').filter(|(f, a)| plain_name(f) && a.ends_with(')') && parts(&a[..a.len() - 1]).len() == 1);
    let pick = t.split_once(" = ").filter(|(a, _)| !a.contains(['(', '"', '\''])).map(|(a, z)| (format!("{} = ", a), z, "")).or_else(|| t.strip_prefix("return ").map(|z| ("return ".to_string(), z, ""))).or_else(|| inside.map(|(f, a)| (format!("{}(", f), &a[..a.len() - 1], ")")));
    if let Some((head, value, close)) = pick {
        let marked = change(value, &[(" ? ", "\u{1}"), (" : ", "\u{2}"), (" if ", "\u{3}"), (" else ", "\u{4}")]);
        let new = if let Some((c, (a, z))) = marked.split_once('\u{1}').and_then(|(c, r)| Some((c, r.split_once('\u{2}')?))) {
            Some((check(c), a, z))
        } else {
            marked.split_once('\u{3}').and_then(|(a, r)| Some((a, r.split_once('\u{4}')?))).map(|(a, (c, z))| (check(c), a, z))
        };
        if let Some((c, a, z)) = new.filter(|n| ![n.0.as_str(), n.1, n.2].iter().any(|x| x.contains(['\u{1}', '\u{2}', '\u{3}', '\u{4}']))) {
            return said("Lakerek picks between two values with `if`, `then` and `else`.", "like: size = if x > 3 then \"big\" else \"small\"", tail(format!("{}if {} then {} else {}{}", head, c, a, z, close)));
        }
    }
    // int(input("age? "))
    for f in ["int(input(", "int(ask(", "number(input("] {
        if let Some(p) = low.find(f).filter(|_| t.ends_with("))")) {
            let inner = &t[p + f.len()..t.len() - 2];
            return said("Lakerek asks for a whole number with `int.input`.", "it asks again if they type something else.", tail(format!("{}int.input({})", &t[..p], inner)));
        }
    }
    // new Dog("Rex")
    let made = change(t, &[("= new ", "= "), ("(new ", "("), (", new ", ", "), ("return new ", "return ")]);
    if made != t {
        return said("Lakerek doesn't need `new` to make a thing.", "just write its name and its parts, like: Dog(\"Rex\")", tail(made));
    }
    let fixed = change(t, &[(":=", "="), ("===", "="), ("!==", "!="), ("&&", "and"), ("||", "or"), ("<>", "!="), ("=+ ", "+= "), ("^", " ** "), (" mod ", " % "), (" div ", " // "), ("f\"", "\""), ("f'", "\"")]);
    if fixed != t && !(t.contains("f\"") && t.contains(|c: char| c == '(') && change(t, &[("f\"", "\"")]) == *t) {
        let sign = [(":=", "="), ("!==", "!="), ("===", "="), ("&&", "and"), ("||", "or"), ("<>", "!="), ("=+", "+="), ("^", "**"), (" mod ", "%"), (" div ", "//")].iter().find(|x| change(t, &[(x.0, "\u{1}")]) != t);
        return match sign {
            Some((a, z)) => said(was(a.trim(), z), format!("write {} instead.", z), tail(fixed.replace("  ", " "))),
            None => said("Text in Lakerek doesn't need an `f` in front.", "values in { } work in any text with double quotes.", tail(fixed)),
        };
    }
    None
}

// p.price for p in cart if p.count > 0     into   the list, its check and what's wanted of each one
fn from_words(inside: &str) -> Option<(String, String)> {
    let marked = change(inside, &[(" for ", "\u{1}"), (" in ", "\u{2}"), (" if ", "\u{3}")]);
    let (e, v, l) = marked.split_once('\u{1}').and_then(|(e, r)| r.split_once('\u{2}').map(|(v, l)| (e.trim(), v.trim(), l))).filter(|b| plain_name(b.1) && !b.2.contains(['\u{1}', '\u{2}']))?;
    let (list, only) = l.split_once('\u{3}').map_or((l.trim(), None), |(l, c)| (l.trim(), Some(c.replace('\u{3}', " if "))));
    let turn = |s: &str| crate::fix::rename(s, v, "item");
    let list = only.map_or(list.to_string(), |c| format!("only({}, {})", list, turn(&check(&c))));
    Some((list, turn(&check(&e.replace(['\u{2}'], " in ").replace('\u{3}', " if ")))))
}
// range(5)  ->  each(5, count)        range(2, 6)  ->  numbers_between(2, 5)
fn ranges(t: &str) -> Option<String> {
    let p = t.match_indices("range(").map(|x| x.0).find(|p| !t[..*p].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.') && t[..*p].matches('"').count() % 2 == 0)?;
    let mut d = 0;
    let z = p + t[p..].char_indices().find(|(_, c)| { d += (*c == '(') as i32 - (*c == ')') as i32; *c == ')' && d == 0 })?.0;
    let new = match parts(&t[p + 6..z]).as_slice() {
        [n] => format!("each({}, count)", n),
        [a, n] => format!("numbers_between({}, {})", a, one_less(n)),
        [a, n, by] => {
            let (a, n, by) = (a.parse::<i64>().ok()?, n.parse::<i64>().ok()?, by.parse::<i64>().ok().filter(|b| *b != 0)?);
            let rounds = ((n - a) as f64 / by as f64).ceil().max(0.0);
            format!("each({}, {} {} count * {})", rounds, a, if by < 0 { "-" } else { "+" }, by.abs())
        }
        _ => return None,
    };
    let (mut from, mut upto) = (&t[..p], &t[z + 1..]);
    if let (Some(a), Some(b)) = (from.strip_suffix("list("), upto.strip_prefix(')')) {
        (from, upto) = (a, b);
    }
    let now = format!("{}{}{}", from, new, upto);
    if let (Some(a), Some(z)) = (now.find('['), now.rfind(']')) {
        if let Some(new) = now.get(a + 1..z).and_then(made_from) {
            return Some(format!("{}{}{}", &now[..a], new, &now[z + 1..]));
        }
    }
    Some(now)
}
fn made_from(inside: &str) -> Option<String> {
    let (list, e) = from_words(inside)?;
    // each(each(5, count), item * 2)  is  each(5, count * 2)
    if let Some(n) = list.strip_prefix("each(").and_then(|l| l.strip_suffix(", count)")).filter(|_| e != "item") {
        return Some(format!("each({}, {})", n, crate::fix::rename(&e, "item", "count")));
    }
    Some(if e == "item" { list } else { format!("each({}, {})", list, e) })
}
// the new line, what's wrong and what to do
fn with_more(t: &str) -> Option<(String, String, String)> {
    let shut = |from: usize| {
        let (mut d, mut q) = (1, None);
        t[from..].char_indices().find(|(_, c)| {
            match q {
                Some(x) => if *c == x { q = None },
                None if matches!(c, '"' | '\'') => q = Some(*c),
                None => d += matches!(c, '(' | '[' | '{') as i32 - matches!(c, ')' | ']' | '}') as i32,
            }
            d == 0
        }).map(|x| x.0 + from)
    };
    let key = |a: &str| -> Option<String> {
        let (v, e) = a.trim().strip_prefix("key")?.trim_start().strip_prefix('=')?.trim_start().strip_prefix("lambda ")?.split_once(':')?;
        plain_name(v.trim()).then(|| crate::fix::rename(e.trim(), v.trim(), "item"))
    };
    let back = |a: &str| a.replace(' ', "").eq_ignore_ascii_case("reverse=true");
    let order = |list: &str, more: &[String]| -> Option<String> {
        let down = more.iter().any(|a| back(a));
        let by = more.iter().find_map(|a| key(a));
        if more.len() != down as usize + by.is_some() as usize || more.is_empty() {
            return None;
        }
        Some(match by {
            Some(k) => format!("sort({}, {}{})", list, k, if down { " down" } else { "" }),
            None => format!("flipped(sorted({}))", list),
        })
    };
    // names.sort(reverse=True)     people.sort(key=lambda p: p.age)     people.sort((a, b) => a.age - b.age)
    if let Some((list, a)) = t.split_once(".sort(").filter(|(l, a)| plain_name(l) && a.ends_with(')')) {
        let a = &a[..a.len() - 1];
        if let Some((v, e)) = a.split_once("=>") {
            let names: Vec<&str> = v.trim().trim_start_matches('(').trim_end_matches(')').split(',').map(|x| x.trim()).collect();
            if let ([x, y], Some((l, r))) = (&names[..], e.trim().split_once(" - ")) {
                let (kx, ky) = (crate::fix::rename(l.trim(), x, "item"), crate::fix::rename(r.trim(), y, "item"));
                let (bx, by) = (crate::fix::rename(l.trim(), y, "item"), crate::fix::rename(r.trim(), x, "item"));
                let by = if kx == ky && kx.contains("item") { Some((kx, "")) } else if bx == by && bx.contains("item") { Some((bx, " down")) } else { None };
                if let Some((k, down)) = by {
                    let new = if k == "item" { if down.is_empty() { format!("sort {}", list) } else { format!("{} = flipped(sorted({}))", list, list) } } else { format!("sort {} by {}{}", list, k, down) };
                    return Some((new, "Lakerek sorts a list by saying what to sort it by.".into(), "like: sort people by item.age   or   sort people by item.age down".into()));
                }
            }
        }
        let more: Vec<String> = parts(a);
        if let Some(new) = order(list, &more) {
            return Some((format!("{} = {}", list, new), "Lakerek sorts a list by saying what to sort it by.".into(), "like: sort people by item.age   or   sort people by item.age down".into()));
        }
    }
    for f in ["sorted(", "max(", "min(", "sum(", "any(", "all(", "len(", "length(", "list(", "set(", "average(", "join("] {
        for (p, _) in t.match_indices(f) {
            if t[..p].ends_with(|c: char| c.is_alphanumeric() || c == '_') || t[..p].matches('"').count() % 2 == 1 {
                continue;
            }
            let from = p + f.len();
            let Some(z) = shut(from) else { continue };
            let inside = &t[from..z];
            let word = &f[..f.len() - 1];
            if !inside.trim_start().starts_with(['[', '{']) {
                if let Some((list, e)) = from_words(inside) {
                    let new = match word {
                        "any" | "all" => format!("{}({}, {})", word, list, e),
                        "list" => made_from(inside).unwrap(),
                        "len" => format!("length({})", made_from(inside).unwrap()),
                        _ => format!("{}{})", f, made_from(inside).unwrap()),
                    };
                    return Some((format!("{}{}{}", &t[..p], new, &t[z + 1..]), "Lakerek goes through a list with `each` and `only`.".into(), "like: sum(each(cart, item.price))   or   any(nums, item > 3)".into()));
                }
            }
            let all: Vec<String> = parts(inside);
            if all.len() > 1 && matches!(word, "sorted" | "max" | "min") {
                let new = if word == "sorted" { order(&all[0], &all[1..]) } else { key(&all[1]).filter(|_| all.len() == 2).map(|k| format!("{}({}, {})", if word == "max" { "biggest" } else { "smallest" }, all[0], k)) };
                if let Some(new) = new {
                    return Some((format!("{}{}{}", &t[..p], new, &t[z + 1..]), "Lakerek says what to go by without `key` and `lambda`.".into(), "like: sort(people, item.age)   or   biggest(people, item.age)".into()));
                }
            }
        }
    }
    None
}

fn for_loop(after: &str, tail: &dyn Fn(String) -> String) -> Option<Said> {
    let how = "finish it with  end loop";
    // for x in range(5): print(x)
    if let Some(p) = counts::outside(after, ": ").filter(|p| !after.contains(';') && after[..*p].contains(" in ") && !after[*p + 2..].trim().is_empty()) {
        let s = for_loop(&after[..p], &|s| s)?;
        return said(s.msg, s.fix, tail(format!("{}, {}", s.line?, after[p + 2..].trim())));
    }
    let a = after.trim().strip_prefix("each ").unwrap_or(after).trim();
    let a = bare(a);
    // for (let i = 0; i < 10; i++)
    let three: Vec<&str> = a.split(';').map(|x| x.trim()).collect();
    if let [start, stop, step] = three[..] {
        let (n, from) = start.split_once('=')?;
        let n = n.split_whitespace().last()?.trim_end_matches(':');
        let down = step.contains("--") || step.contains("-=");
        let by = step.split_once("+=").or_else(|| step.split_once("-=")).map_or(String::new(), |x| format!(" by {}", x.1.trim()));
        let to = if let Some((_, z)) = stop.split_once("<=").or_else(|| stop.split_once(">=")) {
            z.trim().to_string()
        } else if let Some((_, z)) = stop.split_once('<') {
            one_less(z)
        } else if let Some((_, z)) = stop.split_once('>') {
            z.trim().parse::<i64>().map_or_else(|_| format!("{} + 1", z.trim()), |v| (v + 1).to_string())
        } else {
            return None;
        };
        return said("Lakerek counts with `loop 10`.", how, tail(format!("loop {} from {} {} {}{}", n, from.trim(), if down { "down to" } else { "to" }, to, by)));
    }
    let a = a.strip_prefix("const ").or_else(|| a.strip_prefix("let ")).or_else(|| a.strip_prefix("var ")).unwrap_or(a);
    // for i = 1 to 10      for i from 1 to 10
    let low = a.to_lowercase();
    if let Some((n, rest)) = a.split_once('=').filter(|_| low.contains(" to ")) {
        return said("Lakerek writes `for` as `loop`.", how, tail(format!("loop {} from {}", n.trim(), rest.trim().trim_end_matches(" do").replace(" step ", " by "))));
    }
    if low.contains(" from ") && low.contains(" to ") {
        return said("Lakerek writes `for` as `loop`.", how, tail(format!("loop {}", a)));
    }
    let (n, over) = a.split_once(" in ").or_else(|| a.split_once(" of ")).or_else(|| a.split_once(" : "))?;
    let over = over.trim().trim_end_matches(" do").trim();
    // for name, age in ages.items()       for i, name in enumerate(names)
    let n = bare(n.trim());
    let over = over.strip_suffix(".items()").or_else(|| over.strip_suffix(".keys()")).or_else(|| over.strip_prefix("enumerate(").and_then(|x| x.strip_suffix(')'))).unwrap_or(over);
    // for i in range(1, 11)       for i in 0..10
    if let Some(r) = over.strip_prefix("range(").and_then(|r| r.strip_suffix(')')) {
        let p = parts(r);
        let (from, to, by) = match p.as_slice() {
            [z] => ("0".to_string(), one_less(z), String::new()),
            [a, z] => (a.clone(), one_less(z), String::new()),
            [a, z, s] if s.starts_with('-') => return said("Lakerek counts with `loop 10`.", how, tail(format!("loop {} from {} down to {}{}", n, a, z.parse::<i64>().map_or_else(|_| format!("{} + 1", z), |v| (v + 1).to_string()), if s == "-1" { String::new() } else { format!(" by {}", &s[1..]) }))),
            [a, z, s] => (a.clone(), one_less(z), format!(" by {}", s)),
            _ => return None,
        };
        return said("Lakerek counts with `loop 10`.", how, tail(format!("loop {} from {} to {}{}", n, from, to, by)));
    }
    if let Some((a, z)) = over.split_once("..") {
        let to = match z.strip_prefix('=') { Some(z) => z.trim().to_string(), None => one_less(z) };
        return said("Lakerek counts with `loop 10`.", how, tail(format!("loop {} from {} to {}", n, a.trim(), to)));
    }
    said("Lakerek writes `for` as `loop`.", how, tail(format!("loop {} in {}", n, over)))
}

// a line that's nearly right: Lakerek can see what was meant
pub fn nearly(t: &str, own: &dyn Fn(&str) -> bool, msg: &str, hl: &str) -> Option<Said> {
    let low = t.to_lowercase();
    let word = low.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("").to_string();
    let after = t.get(word.len()..).unwrap_or("").trim();
    let bits: Vec<&str> = t.split_whitespace().collect();
    // "It's fine" between ' '
    if msg.starts_with("Some text starts with a quote mark") {
        if let (Some(a), Some(z)) = (t.find('\''), t.rfind('\'')) {
            let inner = t.get(a + 1..z).unwrap_or("");
            if inner.contains('\'') && !t.contains('"') && !inner.contains(['{', ',']) {
                return said("The `'` inside the words ends the text too early.", "put \" \" around the text instead.", format!("{}\"{}\"{}", &t[..a], inner, &t[z + 1..]));
            }
        }
        return None;
    }
    // x == 5
    if let Some((n, v)) = t.split_once("==").map(|(n, v)| (n.trim(), v.trim())).filter(|(n, v)| plain_name(n) && !v.is_empty() && !v.starts_with('=')) {
        return said("One `=` gives a name its value.", "just write the name, `=` and the value.", format!("{} = {}", n, v));
    }
    // x = x++
    if let Some((n, v)) = t.split_once('=').map(|(n, v)| (n.trim(), v.trim())).filter(|(n, v)| plain_name(n) && (*v == format!("{}++", n) || *v == format!("{}--", n))) {
        return said(format!("`{}` already changes `{}`, so it doesn't need the `=`.", v, n), "write only the short part.", v.to_string());
    }
    // if x > 3 and < 10
    if msg.starts_with("I didn't expect `") && ["<", ">", "<=", ">=", "=", "==", "!="].contains(&hl) {
        for j in [" and ", " or "] {
            let Some(p) = low.find(j) else { continue };
            let (a, z) = (&t[..p], t[p + j.len()..].trim_start());
            if !z.starts_with(['<', '>', '=', '!']) {
                continue;
            }
            let start = [" and ", " or ", "if ", "while ", "until ", "not ", "(", "= "].iter().filter_map(|w| a.to_lowercase().rfind(w).map(|k| k + w.len())).max().unwrap_or(0);
            let end = a[start..].find(['<', '>', '=', '!'])? + start;
            let who = a[start..end].trim();
            if !who.is_empty() {
                return said(format!("Say `{}` again after `{}`.", who, j.trim()), format!("each side of `{}` is a check of its own.", j.trim()), format!("{}{}{} {}", a, j, who, z));
            }
        }
        // <h1>Hello</h1>
        if let (true, Some((tag, rest))) = (page_on(), low.strip_prefix('<').and_then(|r| r.split_once(['>', ' ']))) {
            let tag = tag.trim_end_matches('/');
            let words = t.split_once('>').map(|x| x.1.rsplit_once("</").map_or(x.1, |y| y.0).trim()).unwrap_or("");
            let words = if words.contains('<') { "" } else { words };
            let of = |n: &str| low.find(&format!("{}=\"", n)).map(|p| t[p + n.len() + 2..].split('"').next().unwrap_or("").to_string());
            let now = match tag {
                "h1" | "h2" | "h3" if !words.is_empty() => format!("title \"{}\"", words),
                "p" | "span" | "b" | "li" | "div" if !words.is_empty() => format!("text \"{}\"", words),
                "br" => "gap".into(),
                "img" => format!("picture \"{}\" \"{}\"", of("src").unwrap_or_default(), of("alt").unwrap_or_else(|| "Say what's in it".into())),
                "a" if !words.is_empty() => format!("link \"{}\" \"{}\"", words, of("href").unwrap_or_default()),
                "button" if !words.is_empty() => format!("button \"{}\", notice \"Pressed\"", words),
                _ => return told("Lakerek pages don't need HTML tags.", "write  title,  text,  picture,  button,  row  or  card  instead."),
            };
            let _ = rest;
            return said("Lakerek pages don't need HTML tags.", "like: title \"My shop\"", now);
        }
        // if key = "left"
        if let Some(p) = low.find("key ").filter(|p| *p == 0 || low[..*p].ends_with(' ')) {
            let r = t[p + 4..].trim_start().trim_start_matches('=').trim_start();
            if let Some((k, rest)) = r.strip_prefix(['"', '\'']).and_then(|r| r.split_once(['"', '\''])) {
                return said("Ask about a key with `pressed`.", "like: if pressed left, x -= 5", format!("{}pressed {}{}", &t[..p], k.to_lowercase(), rest));
            }
        }
        return None;
    }
    // print("a", end="")     print(a, b, sep="-")
    if low.starts_with("print(") && t.ends_with(')') && (low.contains("end=") || low.contains("end =") || low.contains("sep=") || low.contains("sep =")) {
        let all = parts(&t[6..t.len() - 1]);
        let keep: Vec<String> = all.iter().filter(|p| !["end", "sep"].contains(&p.split('=').next().unwrap_or("").trim())).cloned().collect();
        if keep.len() < all.len() && !keep.is_empty() {
            return said("Lakerek's `print` has no `end` or `sep`: it puts a space between things and then goes to a new line.", "to put things together yourself, use + between texts.", format!("print({})", keep.iter().map(|k| k.trim()).collect::<Vec<_>>().join(", ")));
        }
    }
    if msg.starts_with("I don't understand `") {
        let simple = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.');
        // price * 1,18
        if hl == "," {
            for (p, _) in t.match_indices(',') {
                let l = t[..p].rsplit(|c: char| !c.is_ascii_digit()).next().unwrap_or("");
                let r: String = t[p + 1..].chars().take_while(|c| c.is_ascii_digit()).collect();
                if !l.is_empty() && !r.is_empty() && !t.contains(['(', '[']) {
                    return if r.len() == 3 && l.len() < 4 { said("Big numbers are written without commas.", "like: 1200", {
                        // every comma in it:  1,000,000
                        let (mut now, mut rest) = (t[..p].to_string(), &t[p..]);
                        while rest.starts_with(',') && rest.len() > 3 && rest[1..].chars().take_while(|c| c.is_ascii_digit()).count() == 3 {
                            now.push_str(&rest[1..4]);
                            rest = &rest[4..];
                        }
                        now + rest
                    }) } else { said("The part of a number after the point is written with a dot.", "like: 1.5", format!("{}.{}", &t[..p], &t[p + 1..])) };
                }
            }
        }
        // print("hi") if x > 3
        if hl == "if" && !t.starts_with("if") {
            if let Some((a, c)) = t.split_once(" if ").filter(|(a, _)| a.matches('"').count() % 2 == 0) {
                return said("The `if` goes first, then a comma and what to do.", "like: if age < 12, print(\"kid\")", format!("if {}, {}", c.trim(), a.trim()));
            }
        }
        // a = 5 b = 6
        if let Some(p) = low.find(&format!(" {} = ", hl.to_lowercase())).filter(|p| simple(hl) && t[..*p].contains(" = ")) {
            return told("This line has two instructions on it.", format!("put  {}  on a line of its own.", t[p..].trim()));
        }
    }
    // 5 x 3
    if !own("x") && low.contains(" x ") && !page_on() {
        if let Some((p, _)) = t.match_indices(" x ").find(|(p, _)| t[..*p].matches('"').count() % 2 == 0 && t[..*p].ends_with(|c: char| c.is_alphanumeric() || c == ')') && t[p + 3..].starts_with(|c: char| c.is_alphanumeric() || c == '(')
            // if x is 5
            && !["if", "loop", "return", "add", "and", "or", "not", "in", "to"].contains(&t[..*p].rsplit(|c: char| !c.is_alphanumeric()).next().unwrap_or("").to_lowercase().as_str()) && !["is", "in", "and", "or", "to", "has", "not"].contains(&t[p + 3..].split(|c: char| !c.is_alphanumeric()).next().unwrap_or("").to_lowercase().as_str())) {
            return said("Lakerek writes `x` between two numbers as `*`.", "like: 5 * 3", format!("{} * {}", &t[..p], &t[p + 3..]));
        }
    }
    // discount = 20%     print(price - 20%)
    for (p, _) in t.match_indices('%') {
        let after = t[p + 1..].trim_start();
        let n = t[..p].rsplit(|c: char| !c.is_ascii_digit() && c != '.').next().unwrap_or("");
        let (Ok(v), true) = (n.parse::<f64>(), (after.is_empty() || after.starts_with([')', ','])) && t[..p].matches('"').count() % 2 == 0) else { continue };
        let before = t[..p - n.len()].trim_end();
        let sign = before.chars().last().unwrap_or(' ');
        let part = |v: f64| format!("{}", (v * 10000.0).round() / 10000.0);
        let end = &t[p + 1..];
        // 100 - 20%
        if let (true, Some(b)) = (sign == '-' || sign == '+', before.strip_suffix(sign).map(|b| b.trim_end()).filter(|b| !b.ends_with(['=', '(', ',']))) {
            if b.rsplit(['=', '(', ',']).next().map_or(true, |x| x.contains(['+', '-', '*', '/'])) {
                return told(format!("Lakerek doesn't know `{}%`.", n), format!("{}% of a number is written: number * {}", n, part(v / 100.0)));
            }
            let now = if sign == '-' { 1.0 - v / 100.0 } else { 1.0 + v / 100.0 };
            return said(format!("Lakerek doesn't know `{}%`.", n), format!("{}% {} is the same as times {}.", n, if sign == '-' { "off" } else { "more" }, part(now)), format!("{} * {}{}", b, part(now), end));
        }
        return said(format!("Lakerek doesn't know `{}%`.", n), format!("write it as a part of 1: {}", part(v / 100.0)), format!("{}{}{}{}", before, if before.ends_with('(') { "" } else { " " }, part(v / 100.0), end));
    }
    // print("hi " name)
    if msg.starts_with("There's something missing before") {
        let p = if hl.starts_with('"') { t.match_indices(hl).map(|x| x.0).find(|p| *p > 0 && t[..*p].ends_with(' ')) } else { low.match_indices(&hl.to_lowercase()).map(|x| x.0).find(|p| t[..*p].trim_end().ends_with(['"', '\'']) && t[..*p].matches('"').count() % 2 == 0) }?;
        let text = hl.starts_with('"') || t[..p].trim_end().ends_with(['"', '\'']);
        if text && t.starts_with("print") && !t[..p].trim_end().ends_with([' ', '"']) || text && t.starts_with("print") && t[..p].trim_end().trim_end_matches('"').ends_with(' ') {
            return said("To put a text and a value together, write `+` between them.", "or put the value inside the text: \"hi {name}\"", format!("{} + {}", t[..p].trim_end(), &t[p..]));
        }
        return None;
    }
    // mouse_x     mouse clicked
    if msg.contains("never given a value") {
        for (was, now) in [("mouse_x", "mousex"), ("mouse.x", "mousex"), ("mouse_y", "mousey"), ("mouse.y", "mousey"), ("mouse clicked", "pressed click"), ("mouse pressed", "pressed click"), ("mouse_pressed", "pressed click"), ("mouse_down", "pressed click"), ("clicked", "pressed click")] {
            if !own(&hl.to_lowercase()) && was.starts_with(&hl.to_lowercase()) {
                if let Some(p) = low.find(was).filter(|p| !low[..*p].ends_with(|c: char| c.is_alphanumeric() || c == '_') && low[..*p].matches('"').count() % 2 == 0) {
                    return said(format!("Lakerek writes this as `{}`.", now), if now.starts_with('p') { "like: if pressed click, score += 1" } else { "like: circle mousex mousey 20 red" }, format!("{}{}{}", &t[..p], now, &t[p + was.len()..]));
                }
            }
        }
    }
    // {cart.length}
    if msg.starts_with("I don't know the word `") && msg.contains("can't do that") && ["length", "size", "count", "len"].contains(&hl.to_lowercase().as_str()) {
        if let Some(p) = low.find(&format!(".{}", hl.to_lowercase())) {
            let from = t[..p].rfind(|c: char| !c.is_alphanumeric() && c != '_' && c != '.').map_or(0, |k| k + 1);
            if from < p {
                return said("How many things are in a list is `length(list)`.", "like: length(names)", format!("{}length({}){}", &t[..from], &t[from..p], t[p + 1 + hl.len()..].strip_prefix("()").unwrap_or(&t[p + 1 + hl.len()..])));
            }
        }
    }
    // names[1:3]
    if msg.starts_with("Lakerek doesn't use `:`") {
        for (p, _) in t.match_indices('[').filter(|(p, _)| t[..*p].matches('"').count() % 2 == 0) {
            let from = t[..p].rfind(|c: char| !c.is_alphanumeric() && c != '_' && c != '.').map_or(0, |k| k + 1);
            let Some((inner, rest)) = t[p + 1..].split_once(']') else { continue };
            let Some((a, z)) = inner.split_once(':').filter(|(a, z)| from < p && !inner.contains(['"', '[', '-']) && !z.contains(':') && !(a.is_empty() && z.is_empty())) else { continue };
            let list = &t[from..p];
            let first = match a.trim() { "" => "0", n => n };
            let last = if z.trim().is_empty() { format!("length({})", list) } else { z.trim().to_string() };
            return said("Lakerek takes some things out of a list with `part`.", "like: part(names, 1, 3)   for places 1 and 2", format!("{}part({}, {}, {}){}", &t[..from], list, first, last, rest));
        }
    }
    // loop i in range(5)
    if word == "loop" && low.contains(" in range(") {
        return look(&format!("for {}:", after.trim_end_matches(':')), own, None);
    }
    // link "Shop" /shop
    if page_on() && ["link", "picture", "video", "photo"].contains(&word.as_str()) && t.matches('"').count() % 2 == 0 {
        if let Some((a, z)) = t.rsplit_once(' ').filter(|(_, z)| z.starts_with('/') || z.starts_with("http") || z.starts_with("www.")) {
            return said("An address goes between quote marks.", "like: link \"My shop\" \"/shop\"", format!("{} \"{}\"", a, z));
        }
    }
    // write "Score: " score 10 10
    if word == "write" && after.starts_with('"') && !own("write") {
        if let Some((words, rest)) = after[1..].split_once('"') {
            let r: Vec<&str> = rest.split([' ', ',', '+']).filter(|x| !x.is_empty()).collect();
            let (name, at) = match r.len() { 2 | 3 if r[0].parse::<f64>().is_ok() || !own(r[0]) => ("", 0), 3 | 4 => (r[0], 1), _ => ("", 9) };
            if at < 9 && r.len() >= at + 2 && (name.is_empty() || own(name)) {
                let look = r.get(at + 2).map_or(String::new(), |c| format!(" {}", c));
                return said("`write` starts with where the words go.", "like: write 10 10 \"Score: {score}\" white", format!("write {} {} \"{}{}\"{}", r[at], r[at + 1], words, if name.is_empty() { String::new() } else { format!("{{{}}}", name) }, look));
            }
        }
    }
    // button "Add", cart.push("tea")
    if let Some(p) = t.rfind(", ").filter(|p| *p > 0 && t[..*p].matches('"').count() % 2 == 0 && ["button", "if", "loop", "else", "on"].contains(&word.as_str())) {
        if let Some(Said { msg, fix, line: Some(l) }) = look(&t[p + 2..], own, None) {
            return said(msg, fix, format!("{}, {}", &t[..p], l.trim()));
        }
    }
    // picture cat.png
    if msg.contains("never given a value") && !hl.is_empty() {
        for (p, _) in low.match_indices(&format!("{}.", hl.to_lowercase())) {
            let from = t[..p].rfind([' ', ',', '(']).map_or(0, |k| k + 1);
            let name = t[from..].split([' ', ',', ')']).next().unwrap_or("");
            let end = name.rsplit('.').next().unwrap_or("").to_lowercase();
            if ["png", "jpg", "jpeg", "webp", "gif", "svg", "mp3", "wav", "ogg", "m4a", "mp4", "txt", "csv", "json", "pdf", "glb", "html"].contains(&end.as_str()) && !name.contains(['"', '\'']) {
                return said("The name of a file goes between quote marks.", "like: \"cat.png\"", format!("{}\"{}\"{}", &t[..from], name, &t[from + name.len()..]));
            }
        }
        // text Hello there
        if page_on() && ["text", "title"].contains(&word.as_str()) && !own(&word) && !after.contains(['"', '\'', '(', '{', '+', ',']) && after.contains(' ') {
            return said("Words to show go between quote marks.", "like: text \"Hello!\"", format!("{} \"{}\"", word, after));
        }
        // loop forever
        if word == "loop" && after.eq_ignore_ascii_case("forever") {
            return said("`loop` on its own already goes on forever.", "leave out `forever`.", "loop");
        }
    }
    if word == "loop" {
        // loop names as n
        if let [_, list, how, n] = bits[..] {
            if how == "as" && plain_name(n) {
                return said("Say the name for each thing first.", format!("like: loop {} in {}", n, list), format!("loop {} in {}", n, list));
            }
        }
        // the older way to count, with a step
        if low.contains(" to ") && low.contains(" step ") {
            return said("To count, say how many rounds.", "like: loop 5", t.replace(" step ", " by "));
        }
        // loop i in 1..5
        if let Some((n, (a, z))) = after.split_once(" in ").and_then(|(n, r)| Some((n.trim(), r.split_once("..")?))).filter(|x| plain_name(x.0)) {
            return said("To count, say how many rounds.", "like: loop 5", format!("loop {} from {} to {}", n, a.trim(), z.trim_start_matches(['.', '=']).trim()));
        }
    }
    // add 5 names     remove "a" names
    if let ("add" | "remove", Some((v, n))) = (word.as_str(), after.rsplit_once(' ')) {
        let j = if word == "add" { "to" } else { "from" };
        if msg.starts_with("Write `") && plain_name(n) && !low.contains(&format!(" {} ", j)) {
            return said(format!("`{}` needs the little word `{}` before the list.", word, j), format!("like: {} \"Jo\" {} names", word, j), format!("{} {} {} {}", word, v.trim(), j, n));
        }
    }
    // button "Add" count += 1
    if word == "button" && after.starts_with('"') && !own("button") && !low.ends_with("goes to") && !low.contains(" goes to ") {
        if let Some((name, act)) = after[1..].split_once('"').map(|(n, a)| (n, a.trim())).filter(|(_, a)| !a.is_empty() && !a.starts_with(',')) {
            return said("A one-line `button` has a comma before what to do.", "like: button \"Add\", count += 1", format!("button \"{}\", {}", name, act));
        }
    }
    if own(&word) {
        return None;
    }
    let was = |now: &str| format!("Lakerek writes `{}` as `{}`.", word, now);
    // inside quotes, or the first words in them:  img src="cat.png" alt="A cat"
    let quoted = || -> Vec<&str> { after.split('"').skip(1).step_by(2).collect() };
    let new = msg.starts_with("I don't know the word") || matches!(word.as_str(), "image" | "photo" | "img" | "a" | "href");
    if page_on() && new {
        match word.as_str() {
            "h1" | "h2" | "h3" | "h4" | "heading" | "header" if after.starts_with(['"', '\'']) => return said(was("title"), "like: title \"My shop\"", format!("title {}", after)),
            "p" | "paragraph" | "span" | "label" | "say" if after.starts_with(['"', '\'']) => return said(was("text"), "like: text \"Hello!\"", format!("text {}", after)),
            "img" | "image" | "photo" if after.contains('"') => {
                let q = quoted();
                let words = q.get(1).copied().unwrap_or("Say what's in it");
                return said(was("picture"), "the second text says what's in it, for people who can't see it.", format!("picture \"{}\" \"{}\"", q[0], words));
            }
            "br" | "spacer" | "space" => return said(was("gap"), "it leaves some room.", "gap"),
            "div" | "section" | "container" | "box" if after.is_empty() => return said(was("column"), "finish it with  end column .  Or `card` for a box with an edge, `row` for things side by side.", "column"),
            "a" | "href" if quoted().len() > 1 => return said(was("link"), "the words first, then the address.", { let q = quoted(); let (a, z) = if q[0].contains("//") || q[0].starts_with('/') { (q[1], q[0]) } else { (q[0], q[1]) }; format!("link \"{}\" \"{}\"", a, z) }),
            "ul" | "ol" | "li" => return told("Lakerek pages have no list tags.", "loop over your list and write a `text` for each thing:  loop n in names, text n"),
            "onclick" | "on_click" => return told("What a button does goes after the button.", "like: button \"Add\", count += 1"),
            _ => {}
        }
    }
    let args = after.trim_start_matches('(').trim_end_matches(')').trim();
    match word.as_str() {
        _ if !new => {}
        "rect" | "rectangle" | "square" | "fillrect" | "draw_rect" | "drawrect" if !args.is_empty() => return said(was("box"), "across, down, width, height, colour, like: box 10 10 50 30 red", if after.starts_with('(') { format!("box({})", args) } else { format!("box {}", args) }),
        "ellipse" | "oval" | "draw_circle" | "drawcircle" | "fillcircle" if !args.is_empty() => return said(was("circle"), "across, down, size, colour, like: circle 200 150 20 blue", if after.starts_with('(') { format!("circle({})", args) } else { format!("circle {}", args) }),
        "draw_text" | "drawtext" | "filltext" | "text" => return told(format!("Lakerek writes `{}` as `write`.", word), "across, down, then the words, like: write 10 10 \"score: 5\" white"),
        "sleep" | "delay" | "pause" if !args.is_empty() => return said(was("wait"), "in seconds, like: wait 0.5", format!("wait {}", args)),
        "cls" | "clrscr" if args.is_empty() => return said(was("clear"), "", "clear()"),
        _ => {}
    }
    // keyDown("left")   isKeyPressed('a')
    for k in ["keydown(", "key_down(", "iskeydown(", "is_key_down(", "keypressed(", "key_pressed(", "iskeypressed(", "is_key_pressed(", "is_pressed("] {
        if let Some(p) = low.find(k) {
            let r = &t[p + k.len()..];
            if let Some((key, rest)) = r.split_once(')') {
                let key = key.trim().trim_matches(['"', '\'']).to_lowercase();
                if plain_name(&key) {
                    return said("Ask about a key with `pressed`.", "like: if pressed left, x -= 5", format!("{}pressed {}{}", &t[..p], key.trim_start_matches("arrow"), rest));
                }
            }
        }
    }
    None
}

// the words other languages use for logs, settings and showing things, in one step:  logging.info("hi")   process.env.PORT || "80"   cout << "hi " << name;
pub fn at_work(l: &str) -> Option<String> {
    let mut t = l.to_string();
    // only outside text
    let outside = |t: &str, p: usize| t[..p].matches('"').count() % 2 == 0;
    let swap = |t: &mut String, was: &str, now: &str| {
        while let Some(p) = t.find(was).filter(|p| outside(t, *p) && !t[..*p].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.')) {
            t.replace_range(p..p + was.len(), now);
        }
    };
    for who in ["logging", "logger", "LOGGER", "log", "console", "LOG", "Log"] {
        for (how, now) in [("info", "log"), ("debug", "log"), ("warning", "log_warning"), ("warn", "log_warning"), ("error", "log_problem"), ("exception", "log_problem"), ("critical", "log_problem"), ("severe", "log_problem")] {
            swap(&mut t, &format!("{}.{}(", who, how), &format!("{}(", now));
        }
    }
    swap(&mut t, "System.err.println(", "log_problem(");
    for was in ["os.getenv(", "os.environ.get(", "System.getenv(", "std::getenv(", "getenv("] {
        swap(&mut t, was, "setting(");
    }
    for (was, close) in [("os.environ[", ']'), ("process.env[", ']')] {
        while let Some(p) = t.find(was).filter(|p| outside(&t, *p)) {
            let z = p + t[p..].find(close)?;
            let name = t[p + was.len()..z].replace('\'', "\"");
            t.replace_range(p..z + 1, &format!("setting({})", name));
        }
    }
    while let Some(p) = t.find("process.env.").filter(|p| outside(&t, *p)) {
        let from = p + 12;
        let z = t[from..].find(|c: char| !c.is_alphanumeric() && c != '_').map_or(t.len(), |k| from + k);
        t = format!("{}setting(\"{}\"){}", &t[..p], &t[from..z], &t[z..]);
    }
    // these give nothing when the setting isn't there, where  setting("PORT")  stops
    if ["getenv(", "process.env"].iter().any(|w| l.contains(w)) && !t.contains("||") && !t.contains("??") {
        if let Some(p) = t.find("setting(\"") {
            if let Some(z) = t[p..].find(')').map(|k| p + k).filter(|z| !t[p..*z].contains(',')) {
                t.insert_str(z, ", \"\"");
            }
        }
    }
    // setting("PORT") || "80"
    if let Some(p) = t.find("setting(\"") {
        if let Some(z) = t[p..].find("\")").map(|k| p + k + 1) {
            let after = t[z + 1..].trim_start().to_string();
            if let Some(more) = after.strip_prefix("||").or(after.strip_prefix("??")) {
                let more = more.trim().trim_end_matches(';').trim().to_string();
                let bare = more.trim_matches(['"', '\'']).to_string();
                if !bare.is_empty() && !bare.contains(['"', '\'', '(', ')']) && (more != bare || more.parse::<f64>().is_ok()) {
                    t = format!("{}, \"{}\")", &t[..z], bare);
                }
            }
        }
    }
    let gap = l.len() - l.trim_start().len();
    let bare = t.trim().trim_end_matches(';').trim_end().to_string();
    // cout << "hi " << name << endl
    for (who, now) in [("std::cout", "print"), ("cout", "print"), ("std::cerr", "log_problem"), ("cerr", "log_problem")] {
        if let Some(rest) = bare.strip_prefix(who).filter(|r| r.trim_start().starts_with("<<")) {
            let parts: Vec<&str> = rest.split("<<").map(|p| p.trim()).filter(|p| !p.is_empty() && !["std::endl", "endl", "\"\\n\"", "'\\n'"].contains(p)).collect();
            if parts.iter().all(|p| p.matches('"').count() % 2 == 0) {
                let parts: Vec<String> = parts.iter().map(|p| p.strip_suffix("\\n\"").map_or(p.to_string(), |p| format!("{}\"", p))).map(|p| if parts.len() > 1 && !p.starts_with('"') && p.contains(['+', '-', '?', '<', '>']) { format!("({})", p.trim_matches(['(', ')'])) } else { p }).collect();
                let one = if parts.len() == 1 || parts.first().map_or(false, |p| p.starts_with('"')) { parts.join(" + ") } else { format!("text({}) + {}", parts.first().cloned().unwrap_or_default(), parts[1.min(parts.len())..].join(" + ")).trim_end_matches(" + ").to_string() };
                t = format!("{}{}({})", &l[..gap], now, one);
            }
        }
    }
    // printf("%s has %d\n", name, n)     fprintf(stderr, "bad\n")
    let (call, now) = match bare.strip_prefix("fprintf(stderr,") { Some(r) => (Some(r.trim_start().to_string()), "log_problem"), None => (["printf(", "System.out.printf(", "System.out.format("].iter().find_map(|w| bare.strip_prefix(w)).map(String::from), "print") };
    if let Some(inner) = call.as_deref().and_then(|c| c.strip_suffix(')')) {
        let all = parts(inner);
        if let Some(said) = all.first().map(|s| s.trim()).and_then(|s| s.strip_prefix('"')).and_then(|s| s.strip_suffix('"')) {
            let mut given = all[1..].iter().map(|a| a.trim().to_string());
            let mut out = String::new();
            let mut rest = said.strip_suffix("\\n").or(said.strip_suffix("%n")).unwrap_or(said);
            let mut good = true;
            while let Some(p) = rest.find('%') {
                out.push_str(&rest[..p]);
                let Some(k) = rest[p + 1..].find(|c: char| c.is_ascii_alphabetic() || c == '%').map(|k| p + 1 + k) else { good = false; break };
                let how = rest[p + 1..k].to_string();
                let mut end = k + 1;
                match &rest[k..k + 1] {
                    "%" => out.push('%'),
                    _ => {
                        while rest[k..end].ends_with(['l', 'z', 'h']) && rest[end..].starts_with(|c: char| c.is_ascii_alphabetic()) { end += 1; }
                        match given.next() {
                            Some(a) if a.starts_with('"') => out.push_str(a.trim_matches('"')),
                            Some(a) if a.contains('"') => { good = false; break }
                            Some(a) => out.push_str(&match how.strip_prefix('.') {
                                _ if how.is_empty() => format!("{{{}}}", a),
                                Some(d) => format!("{{{}:.{}f}}", a, d),
                                None if how.starts_with('-') => format!("{{{}:<{}}}", a, &how[1..]),
                                None => format!("{{{}:>{}{}}}", a, how, if how.contains('.') { "f" } else { "" }),
                            }),
                            None => { good = false; break }
                        }
                    }
                }
                rest = &rest[end..];
            }
            if good && given.next().is_none() {
                t = format!("{}{}(\"{}{}\")", &l[..gap], now, out, rest);
            }
        }
    }
    (t != l).then_some(t)
}
