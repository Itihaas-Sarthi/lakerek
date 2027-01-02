// lakerek explain: what a program does, line by line, in plain English. No internet and no AI: it reads the program the way the compiler does
use super::*;

thread_local! {
    static TREE: std::cell::RefCell<Option<(Vec<St>, Vec<Func>)>> = std::cell::RefCell::new(None);
}
// called when a program has no mistakes left
pub fn keep(top: &[St], defs: &[Func]) {
    TREE.with(|t| *t.borrow_mut() = Some((top.to_vec(), defs.to_vec())));
}

type Said = (usize, usize, String); // the line, how deep it is, the words

struct Ex<'a> {
    src: Vec<&'a str>,
    things: HashMap<String, Vec<String>>,
    own: HashSet<String>,
    made: std::cell::RefCell<HashSet<String>>, // names that have a value by now
    out: std::cell::RefCell<Vec<Said>>,
}

const DRAW: &[&str] = &["circle", "box", "triangle", "line", "write", "roundbox"];

fn numtxt(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 { format!("{}", n as i64) } else { format!("{}", n) }
}
// words that answer yes or no
fn yes_no(n: &str) -> bool {
    GAME.iter().any(|g| g.0 == n && g.2 == 'y') || ["is_", "can_", "has_", "are_"].iter().any(|p| n.starts_with(p)) || matches!(n, "between" | "pressed" | "click" | "starts" | "ends" | "chance" | "online" | "on_phone" | "fits" | "same_letters")
}
fn colour(e: &Expr) -> Option<String> {
    match e {
        Expr::Str(s) if s.len() < 14 && s.chars().all(|c| c.is_ascii_alphabetic()) => Some(format!("{} ", s)),
        Expr::Str(s) if s.starts_with('#') => Some(format!("{} ", s)),
        _ => None,
    }
}
fn a_or_an(w: &str) -> String {
    format!("{} {}", if w.to_lowercase().starts_with(['a', 'e', 'i', 'o', 'u']) && !w.to_lowercase().starts_with("uni") && !w.to_lowercase().starts_with("use") { "an" } else { "a" }, w)
}
fn listed(v: &[String], last: &str) -> String {
    match v {
        [] => String::new(),
        [a] => a.clone(),
        [a @ .., z] => format!("{} {} {}", a.join(", "), last, z),
    }
}
fn upper_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
fn count_of(n: usize, what: &str) -> String {
    format!("{} {}{}", n, what, if n == 1 { "" } else { "s" })
}

impl Ex<'_> {
    fn is_text(&self, e: &Expr) -> bool {
        match e {
            Expr::Str(_) => true,
            Expr::Bin("+", a, b) => self.is_text(a) || self.is_text(b),
            Expr::Call(n, _) => matches!(n.as_str(), "text" | "lw_show" | "join" | "upper" | "lower"),
            _ => false,
        }
    }
    // "Hi {name}"
    fn words(&self, e: &Expr, out: &mut String) {
        match e {
            Expr::Str(s) => out.push_str(s),
            Expr::Bin("+", a, b) if self.is_text(e) => {
                self.words(a, out);
                self.words(b, out);
            }
            Expr::Call(n, a) if (n == "text" && a.len() == 1) || n == "lw_show" => match &a[0] {
                Expr::Call(m, _) if m == "text" => self.words(&a[0], out),
                x => out.push_str(&format!("{{{}}}", self.code(x))),
            },
            x => out.push_str(&format!("{{{}}}", self.code(x))),
        }
    }
    // the way it's written in the program, for inside { }
    fn code(&self, e: &Expr) -> String {
        let args = |a: &[Expr]| a.iter().map(|x| self.code(x)).collect::<Vec<_>>().join(", ");
        match e {
            Expr::Str(_) | Expr::Num(_) | Expr::Bool(_) | Expr::Var(_) | Expr::Quant(..) => self.e(e),
            Expr::Bin(op, a, b) => format!("{} {} {}", self.code(a), if *op == "==" { "=" } else { op }, self.code(b)),
            Expr::Not(a) => format!("not {}", self.code(a)),
            Expr::Neg(a) => format!("-{}", self.code(a)),
            Expr::Dot(o, f, a) => format!("{}.{}{}", self.code(o), f, a.as_ref().map_or(String::new(), |a| format!("({})", args(a)))),
            Expr::Index(o, i) => format!("{}[{}]", self.code(o), self.code(i)),
            Expr::Each(pick, o, v) => format!("{}({}, {})", if *pick { "only" } else { "each" }, self.code(o), self.code(v)),
            Expr::Call(n, a) if n == "lw_show" || n == "text" => a.first().map_or(String::new(), |x| self.code(x)),
            Expr::Call(n, a) if n == "either__" && a.len() == 3 => format!("if {} then {} else {}", self.code(&a[0]), self.code(&a[1]), self.code(&a[2])),
            Expr::Call(n, a) => format!("{}({})", n, args(a)),
        }
    }
    fn all(&self, a: &[Expr], last: &str) -> String {
        listed(&a.iter().map(|x| self.e(x)).collect::<Vec<_>>(), last)
    }
    // a list with only the first few of a long one
    fn some(&self, a: &[Expr]) -> String {
        if a.len() > 5 { format!("{} and {} more", a[..3].iter().map(|x| self.e(x)).collect::<Vec<_>>().join(", "), a.len() - 3) } else { self.all(a, "and") }
    }
    fn thing(&self, n: &str, a: &[Expr]) -> String {
        let parts = &self.things[n];
        let with: Vec<String> = a.iter().enumerate().map(|(i, x)| match parts.get(i) { Some(p) => format!("{} {}", p, self.e(x)), None => self.e(x) }).collect();
        format!("{}{}", a_or_an(n), if with.is_empty() { String::new() } else { format!(" with {}", listed(&with, "and")) })
    }
    fn e(&self, e: &Expr) -> String {
        let sum = |x: &Expr| if matches!(x, Expr::Bin("+" | "-", ..)) && !self.is_text(x) || matches!(x, Expr::Index(..)) || matches!(x, Expr::Call(..)) && self.e(x).contains(' ') { format!("({})", self.e(x)) } else { self.e(x) };
        match e {
            Expr::Num(n) => numtxt(*n),
            Expr::Str(s) if s.is_empty() => "empty text".into(),
            Expr::Str(s) if s.chars().count() > 90 => format!("\"{}...\"", s.chars().take(70).collect::<String>().replace('\n', " ")),
            Expr::Str(s) => format!("\"{}\"", s.replace('\n', " ")),
            Expr::Bool(b) => if *b { "yes".into() } else { "no".into() },
            Expr::Var(n) => n.clone(),
            Expr::Bin("+", ..) if self.is_text(e) => {
                let mut t = String::new();
                self.words(e, &mut t);
                self.e(&Expr::Str(t))
            }
            Expr::Bin("-", a, b) if matches!(&**a, Expr::Num(n) if *n == 0.0) => format!("minus {}", sum(b)),
            Expr::Bin(op @ ("+" | "-"), a, b) => format!("{} {} {}", if matches!(&**a, Expr::Bin(..)) { self.e(a) } else { sum(a) }, op, if *op == "-" || !matches!(&**b, Expr::Bin(..)) { sum(b) } else { self.e(b) }),
            // total + 18%
            Expr::Bin("*", a, b) if matches!(&**b, Expr::Bin("+" | "-", o, p) if matches!(**o, Expr::Num(n) if n == 1.0) && matches!(&**p, Expr::Bin("/", _, h) if matches!(**h, Expr::Num(n) if n == 100.0))) => match &**b {
                Expr::Bin(op, _, p) => match &**p { Expr::Bin(_, n, _) => format!("{} {} {}%", sum(a), if *op == "+" { "plus" } else { "minus" }, sum(n)), _ => String::new() },
                _ => String::new(),
            },
            // 18% of total
            Expr::Bin("*", a, b) if matches!(&**a, Expr::Bin("/", _, h) if matches!(**h, Expr::Num(n) if n == 100.0)) => match &**a { Expr::Bin(_, n, _) => format!("{}% of {}", sum(n), sum(b)), _ => String::new() },
            Expr::Bin("*", a, b) => format!("{} times {}", sum(a), sum(b)),
            Expr::Bin("/", a, b) => format!("{} divided by {}", sum(a), sum(b)),
            Expr::Bin("%", a, b) => format!("what's left after dividing {} by {}", self.e(a), self.e(b)),
            // ages["Sam"] or 0       name or "friend"
            Expr::Bin("or", a, b) if matches!(**a, Expr::Index(..)) => format!("({}, or {} if there's none)", self.e(a), self.e(b)),
            Expr::Bin("or", a, b) if self.is_text(b) => format!("({}, or {} when it's empty)", self.e(a), self.e(b)),
            Expr::Bin(..) | Expr::Not(_) | Expr::Quant(..) => format!("whether {}", self.yes(e)),
            Expr::Neg(a) => format!("-{}", sum(a)),
            Expr::Dot(o, f, None) => match &**o { Expr::Var(n) => format!("{}'s {}", n, f), _ => format!("the {} of {}", f, self.e(o)) },
            Expr::Dot(o, f, Some(a)) => format!("{} from {}{}", f, self.e(o), if a.is_empty() { String::new() } else { format!(" with {}", self.all(a, "and")) }),
            Expr::Index(o, i) => match &**i {
                Expr::Num(n) => format!("number {} in {}", numtxt(*n), self.e(o)),
                Expr::Str(k) => format!("the \"{}\" in {}", k, self.e(o)),
                i => format!("the one at {} in {}", self.e(i), self.e(o)),
            },
            Expr::Each(true, o, c) => format!("the ones in {} where {}", self.e(o), self.yes(c)),
            Expr::Each(false, o, v) => format!("a list with {} for each one in {}", self.e(v), self.e(o)),
            Expr::Call(n, a) => self.call(n, a),
        }
    }
    fn call(&self, n: &str, a: &[Expr]) -> String {
        let n = plain(n);
        let s = |i: usize| a.get(i).map_or(String::new(), |x| self.e(x));
        if self.things.contains_key(n) {
            return self.thing(n, a);
        }
        if self.own.contains(n) {
            return format!("the answer from `{}`{}", n.rsplit('.').next().unwrap_or(n), if a.is_empty() { String::new() } else { format!(" with {}", self.all(a, "and")) });
        }
        match (n, a.len()) {
            ("db_read", _) => format!("every {} in the database{}", s(0).trim_matches('"'), if a.len() > 1 { format!(" that fits {}{}", s(1), if a.len() > 2 { format!(", with {} for the ?", self.all(&a[2..], "and")) } else { String::new() }) } else { String::new() }),
            ("db_number" | "db_text", _) => format!("the database's answer to {}{}", s(0), if a.len() > 1 { format!(", with {} for the ?", self.all(&a[1..], "and")) } else { String::new() }),
            ("db_add", 1) => format!("the number the database gives to {}", s(0)),
            ("signed_in", 0) => "who is signed in".into(),
            ("request_id", 0) => "this visit's own number".into(),
            ("sent_text", 0) => "everything the visitor sent".into(),
            ("asked", 1) => format!("everything the program sent to {}", s(0)),
            ("make_token", 3) => format!("a token that says who {} is, for {} minutes", s(0), s(2)),
            ("cloud_load", 1) => format!("what's in the cloud file {}", s(0)),
            ("cloud_files", 1) => format!("the names of the cloud files in {}", s(0)),
            ("cloud_secret", 1) => format!("the secret {}, from the cloud", s(0)),
            ("queue_next", 1) => format!("the next job in the queue {}", s(0)),
            ("bedrock", 2) => format!("what the AI {} on Amazon Bedrock says to {}", s(0), s(1)),
            ("azure_ai", 2) => format!("what the AI {} on Azure says to {}", s(0), s(1)),
            ("either__", 3) => {
                let (mut t, mut a) = (String::new(), a);
                loop {
                    t.push_str(&format!("{} if {}, ", self.e(&a[1]), self.yes(&a[0])));
                    match &a[2] { Expr::Call(n, z) if n == "either__" && z.len() == 3 => a = z, z => break format!("{}and {} if not", t, self.e(z)) }
                }
            }
            ("list", 0) => "an empty list".into(),
            ("list", _) => format!("a list of {}", self.some(a)),
            ("dictionary", 0) => "an empty dictionary".into(),
            ("dictionary", k) if k <= 8 => format!("a dictionary where {}", listed(&a.chunks(2).map(|p| format!("{} is {}", self.e(&p[0]), p.get(1).map_or(String::new(), |x| self.e(x)))).collect::<Vec<_>>(), "and")),
            ("dictionary", k) => format!("a dictionary of {} values", k / 2),
            ("grid", 3) => format!("a grid {} across and {} down, filled with {}", s(0), s(1), s(2)),
            ("ask" | "input", 1) => format!("the answer to {}", s(0)),
            ("int.input", 1) => format!("the whole number typed after {}", s(0)),
            ("number", 1) => match &a[0] { Expr::Call(m, b) if m == "ask" || m == "input" => format!("the number typed after {}", self.all(b, "and")), _ => format!("{} as a number", s(0)) },
            ("text" | "lw_show", _) => s(0),
            ("random", 2) => format!("a random number from {} to {}", s(0), s(1)),
            ("pick", 1) => format!("a random one from {}", s(0)),
            ("round", 1) => format!("{}, rounded", s(0)),
            ("round", 2) => format!("{}, rounded to {} places", s(0), s(1)),
            ("floor", 1) => format!("{}, rounded down", s(0)),
            ("ceiling", 1) => format!("{}, rounded up", s(0)),
            ("sqrt", 1) => format!("the square root of {}", s(0)),
            ("abs", 1) => format!("{} without its minus sign", s(0)),
            ("length", 1) if matches!(&a[0], Expr::Call(n, _) if plain(n) == "db_read") => format!("the number of {}", s(0).replacen("every ", "", 1).replacen(" in the database", " things in the database", 1)),
            ("length", 1) => if self.is_text(&a[0]) { format!("how many letters are in {}", s(0)) } else { format!("the length of {}", s(0)) },
            ("sum", 1) if matches!(a[0], Expr::Each(false, ..)) => match &a[0] { Expr::Each(_, o, v) => format!("the total of {} for each one in {}", self.e(v), self.e(o)), _ => String::new() },
            ("sum", 1) => format!("the total of {}", s(0)),
            ("average", 1) => format!("the average of {}", s(0)),
            ("numbers_between", 2) => format!("the numbers from {} to {}", s(0), s(1)),
            ("first_few" | "last_few", 2) => format!("the {} {} of {}", &n[..n.find('_').unwrap_or(0)], s(1), s(0)),
            ("first" | "last", 1) => format!("the {} one of {}", n, s(0)),
            ("biggest_place" | "smallest_place", 1) => match &a[0] { Expr::Each(_, _, v) => format!("the {} {}", &n[..n.find('_').unwrap_or(0)], self.e(v)), _ => format!("the place of the {} one", &n[..n.find('_').unwrap_or(0)]) },
            ("biggest", 1) => format!("the biggest in {}", s(0)),
            ("smallest", 1) => format!("the smallest in {}", s(0)),
            ("max", _) => format!("the biggest of {}", self.all(a, "and")),
            ("min", _) => format!("the smallest of {}", self.all(a, "and")),
            ("upper", 1) => format!("{} in big letters", s(0)),
            ("lower", 1) => format!("{} in small letters", s(0)),
            ("trim", 1) => format!("{} without spaces around it", s(0)),
            ("join", 2) => format!("everything in {} in one text, with {} in between", s(0), s(1)),
            ("split", 2) => format!("the pieces of {}, cut at each {}", s(0), s(1)),
            ("part", 3) => format!("places {} to {} of {}", s(1), s(2), s(0)),
            ("replace", 3) => format!("{} with {} in place of {}", s(0), s(2), s(1)),
            ("find", 2) => format!("where {} is in {}", s(1), s(0)),
            ("place_where" | "first_where", _) if matches!(a.last(), Some(Expr::Each(false, ..))) || matches!(a[0], Expr::Each(false, ..)) || matches!(a.get(1), Some(Expr::Each(false, ..))) => match a.iter().find(|x| matches!(x, Expr::Each(..))) {
                Some(Expr::Each(_, o, c)) => format!("{} in {} where {}{}", if n == "place_where" { "the place" } else { "the first one" }, self.e(o), self.yes(c), if n == "first_where" && a.len() > 2 { format!(", or {} when none does", self.e(&a[a.len() - 1])) } else { String::new() }),
                _ => String::new(),
            },
            ("place_where", 2) => format!("the place in {} where {}", s(0), self.yes(&a[1])),
            ("first_where", _) => format!("the first one in {} where {}{}", s(0), self.yes(&a[1]), if a.len() > 2 { format!(", or {}", s(2)) } else { String::new() }),
            ("sorted", 1) => format!("{} in order", s(0)),
            ("setting", 1) => format!("the setting {}", s(0)),
            ("setting", 2) => format!("the setting {}, or {} if there isn't one", s(0), s(1)),
            ("cookie", 1) => format!("what the visitor's browser remembers as {}", s(0)),
            ("problem_kind", 0) => "the kind of problem it was".into(),
            ("lock", 1) => format!("{}, scrambled so it's safe to save", s(0)),
            ("load", 1) => format!("what's in the file {}", s(0)),
            ("fetch", _) => format!("what {} answers", s(0)),
            ("red" | "green" | "blue" | "yellow" | "purple" | "cyan", 1) => format!("{} in {}", s(0), n),
            ("visit", _) => format!("the answer to {}{}", s(0), if a.len() > 1 { format!(" when it's sent {}", s(1)) } else { String::new() }),
            ("dig", 2) => format!("the {} part of {}", s(1), s(0)),
            ("first" | "last", 1) => format!("the {} one in {}", n, s(0)),
            ("only_once" | "unique", 1) => format!("{} with nothing twice", s(0)),
            ("json", 1) => format!("{} written as JSON", s(0)),
            ("rupees" | "dollars" | "pounds" | "euros", 1) => format!("{} in {}", s(0), n),
            ("seconds", 0) => "how many seconds the program has been running".into(),
            ("frametime", 0) => "the time since the last picture".into(),
            ("today", 0) => "today's date".into(),
            ("now", 0) => "the time right now".into(),
            ("mousex", 0) => "how far across the mouse is".into(),
            ("mousey", 0) => "how far down the mouse is".into(),
            ("sin" | "cos", 1) => format!("the {} of {} degrees", n, s(0)),
            _ if yes_no(n) => format!("whether {}", self.yes(&Expr::Call(n.into(), a.to_vec()))),
            (_, 0) => format!("`{}`", n),
            _ => format!("`{}` of {}", n, self.all(a, "and")),
        }
    }
    // a check
    fn yes(&self, e: &Expr) -> String {
        let part = |x: &Expr| match x { Expr::Bin("or", ..) => format!("({})", self.yes(x)), _ => self.yes(x) };
        match e {
            Expr::Bin("and", a, b) => format!("{} and {}", part(a), part(b)),
            Expr::Bin("or", a, b) => format!("{} or {}", self.yes(a), self.yes(b)),
            Expr::Bin("==", a, b) if matches!(&**b, Expr::Num(n) if *n == 0.0) && matches!(&**a, Expr::Call(n, _) if n == "length") => match &**a { Expr::Call(_, x) => format!("{} is empty", self.e(&x[0])), _ => unreachable!() },
            Expr::Bin("==", a, b) => format!("{} is {}", self.e(a), self.e(b)),
            Expr::Bin("!=", a, b) => format!("{} isn't {}", self.e(a), self.e(b)),
            Expr::Bin("<", a, b) => format!("{} is less than {}", self.e(a), self.e(b)),
            Expr::Bin(">", a, b) => format!("{} is more than {}", self.e(a), self.e(b)),
            Expr::Bin("<=", a, b) => format!("{} is {} or less", self.e(a), self.e(b)),
            Expr::Bin(">=", a, b) => format!("{} is {} or more", self.e(a), self.e(b)),
            Expr::Bin("has", a, b) => format!("{} has {} in it", self.e(a), self.e(b)),
            Expr::Not(a) => match &**a {
                Expr::Bin("has", a, b) => format!("{} doesn't have {} in it", self.e(a), self.e(b)),
                Expr::Bin("==", a, b) => format!("{} isn't {}", self.e(a), self.e(b)),
                Expr::Bin("!=", a, b) => format!("{} is {}", self.e(a), self.e(b)),
                Expr::Bin("<", a, b) => format!("{} is {} or more", self.e(a), self.e(b)),
                Expr::Bin(">", a, b) => format!("{} is {} or less", self.e(a), self.e(b)),
                Expr::Bin("<=", a, b) => format!("{} is more than {}", self.e(a), self.e(b)),
                Expr::Bin(">=", a, b) => format!("{} is less than {}", self.e(a), self.e(b)),
                Expr::Var(_) | Expr::Dot(_, _, None) | Expr::Index(..) => format!("{} is no", self.e(a)),
                Expr::Call(n, _) if !yes_no(n) || self.own.contains(n) => { let t = self.yes(a); t.strip_suffix(" says yes").map_or(t.clone(), |t| format!("{} says no", t)) }
                Expr::Call(n, a) if n == "pressed" => format!("the {} key isn't held down", self.key(a)),
                a => format!("it's not true that {}", self.yes(a)),
            },
            Expr::Var(_) | Expr::Dot(_, _, None) | Expr::Index(..) => format!("{} is yes", self.e(e)),
            Expr::Quant(all, o, c) => format!("{} in {} fits this: {}", if *all { "every one" } else { "at least one" }, self.e(o), self.yes(c)),
            Expr::Bool(b) => if *b { "always".into() } else { "never".into() },
            Expr::Call(n, a) => match (n.as_str(), a.len()) {
                ("confirm", 1) => format!("people say yes to {}", self.e(&a[0])),
                ("between", 3) => format!("{} is from {} to {}", self.e(&a[0]), self.e(&a[1]), self.e(&a[2])),
                ("pressed", _) => format!("the {} key is held down", self.key(a)),
                ("tapped", _) => format!("the {} key was just pressed", self.key(a)),
                ("click", 0) => "the mouse button is down".into(),
                ("starts", 2) => format!("{} starts with {}", self.e(&a[0]), self.e(&a[1])),
                ("ends", 2) => format!("{} ends with {}", self.e(&a[0]), self.e(&a[1])),
                ("chance", 1) => format!("luck is with you ({} times out of 100)", self.e(&a[0])),
                ("every_seconds", 1) => format!("{} seconds have gone by again", self.e(&a[0])),
                ("game_button", _) => format!("the button {} is clicked", a.iter().find(|x| self.is_text(x)).map_or(String::new(), |x| self.e(x))),
                _ if self.own.contains(n) => format!("`{}`{} says yes", n.rsplit('.').next().unwrap_or(n), if a.is_empty() { String::new() } else { format!(" with {}", self.all(a, "and")) }),
                _ => format!("`{}`{} says yes", n, if a.is_empty() { String::new() } else { format!(" of {}", self.all(a, "and")) }),
            },
            _ => self.e(e),
        }
    }
    fn key(&self, a: &[Expr]) -> String {
        match a.first() { Some(Expr::Str(s)) => s.clone(), Some(x) => self.e(x), None => String::new() }
    }

    fn put(&self, line: usize, deep: usize, words: String) {
        let words = words.replace(" a orange ", " an orange ").replace(" a empty ", " an empty ");
        self.out.borrow_mut().push((line, deep, upper_first(&words) + if words.ends_with([':', '.', '!', '?']) || [".\"", "!\"", "?\""].iter().any(|e| words.ends_with(e)) { "" } else { "." }));
    }
    // the words for a line that does one thing
    fn one(&self, st: &St) -> Option<String> {
        let first = |n: &str| self.made.borrow_mut().insert(n.to_string());
        let start = self.src.get(st.line.wrapping_sub(1)).map_or("", |l| l.trim()).to_lowercase();
        Some(match &st.s {
            S::Assign(n, Expr::Bin(op @ ("+" | "-" | "*" | "/"), a, b)) if matches!(&**a, Expr::Var(v) if v == n) => match *op {
                "+" if self.is_text(b) => format!("puts {} at the end of {}", self.e(b), n),
                "+" => format!("adds {} to {}", self.e(b), n),
                "-" => format!("takes {} away from {}", self.e(b), n),
                "*" => format!("makes {} {} times as big", n, self.e(b)),
                _ => format!("divides {} by {}", n, self.e(b)),
            },
            S::Assign(n, Expr::Not(a)) if matches!(&**a, Expr::Var(v) if v == n) => format!("flips {}: yes becomes no, and no becomes yes", n),
            S::Assign(n, Expr::Call(f, a)) if (f == "ask" || f == "input") && a.len() == 1 => format!("asks {} and keeps the answer in {}", self.e(&a[0]), n),
            S::Assign(n, e) => {
                let new = first(n);
                let v = self.e(e);
                if start.starts_with("saved ") {
                    format!("remembers {} for the next time the program runs. The first time it's {}", n, v)
                } else if start.starts_with("fixed ") {
                    format!("sets {} to {}. It can never change", n, v)
                } else if new && matches!(e, Expr::Call(f, _) if f == "list" || f == "dictionary" || f == "grid") {
                    format!("makes {} called {}{}", v.split(' ').take(2 + v.starts_with("an empty") as usize).collect::<Vec<_>>().join(" "), n, v.split_once(' ').and_then(|x| x.1.split_once(' ')).filter(|_| !v.starts_with("an empty")).map_or(String::new(), |x| format!(": {}", x.1.trim_start_matches("of ").trim_start_matches("where "))))
                } else {
                    format!("{} {} to {}", if new { "sets" } else { "changes" }, n, v)
                }
            }
            S::Live(n, e) if start.starts_with("saved ") => { first(n); format!("remembers {} for the next time the program runs. The first time it's {}", n, self.e(e)) }
            S::Live(n, e) => { first(n); format!("shares {} with everyone who has the program open. It starts as {}", n, self.e(e)) }
            S::Add(e, n) => format!("adds {} to {}", self.e(e), n),
            S::Remove(e, n) => format!("takes {} out of {}", self.e(e), n),
            S::AddAt(e, p, true) => format!("adds {} to {}", self.e(e), self.e(p)),
            S::AddAt(e, p, false) => format!("takes {} out of {}", self.e(e), self.e(p)),
            S::SetItem(n, i, e) => self.change(&Expr::Index(Box::new(Expr::Var(n.clone())), Box::new(i.clone())), e),
            S::SetField(n, f, e) => self.change(&Expr::Dot(Box::new(Expr::Var(n.clone())), f.clone(), None), e),
            S::Put(p, e) => self.change(p, e),
            S::SortBy(l, by, down) => format!("puts {} in order of {}{}", self.e(l), self.e(by).replace("item's ", ""), if *down { ", the biggest first" } else { "" }),
            S::Break(None) => "stops the loop".into(),
            S::Break(Some(c)) => format!("stops the loop if {}", self.yes(c)),
            S::Skip(None) => "goes on to the next round".into(),
            S::Skip(Some(c)) => format!("goes on to the next round if {}", self.yes(c)),
            S::Return(None) => "stops here and goes back".into(),
            S::Return(Some(e)) => format!("gives back {}", self.e(e)),
            S::Import(m, _) => format!("gets the {} library, to use its words", m),
            S::Leave(e, n) => format!("takes {} out of {} when someone closes the page", self.e(e), self.e(n)),
            S::Pause => "stops, and shows every value".into(),
            S::Start(e) => format!("starts {} on the side, and goes on without waiting for it", match e { Expr::Call(n, a) => format!("`{}`{}", n, if a.is_empty() { String::new() } else { format!(" with {}", self.all(a, "and")) }), e => self.e(e) }),
            S::WaitAll => "waits until everything that was started is done".into(),
            S::Expect(e) => format!("checks that {}", self.yes(e)),
            S::Needs(e) => format!("needs this to be true first: {}", self.yes(e)),
            S::Promise(e) => format!("promises that {}", self.yes(e)),
            S::Always(e) => format!("at the start of each round, {}", self.yes(e)),
            S::Prove(e) => format!("proves that {}", self.yes(e)),
            S::Shrinks(e) => format!("{} gets smaller each round, so it has to stop", self.e(e)),
            S::Do(e) => self.act(e),
            S::Ui(u, b) if b.is_empty() || u.kind == "button" && b.len() == 1 && b[0].line == st.line => self.ui(u, b),
            _ => return None,
        })
    }
    fn change(&self, p: &Expr, e: &Expr) -> String {
        let same = |a: &Expr| format!("{:?}", a) == format!("{:?}", p);
        match e {
            Expr::Bin("+", a, b) if same(a) && !self.is_text(b) => format!("adds {} to {}", self.e(b), self.e(p)),
            Expr::Bin("-", a, b) if same(a) => format!("takes {} away from {}", self.e(b), self.e(p)),
            Expr::Not(a) if same(a) => format!("flips {} between yes and no", self.e(p)),
            _ => format!("changes {} to {}", self.e(p), self.e(e)),
        }
    }
    // a line that does something
    fn act(&self, e: &Expr) -> String {
        let Expr::Call(n, a) = e else {
            return match e { Expr::Dot(o, f, Some(a)) => format!("does `{}` for {}{}", f, self.e(o), if a.is_empty() { String::new() } else { format!(" with {}", self.all(a, "and")) }), e => format!("works out {}", self.e(e)) };
        };
        let n = &plain(n).to_string();
        let s = |i: usize| a.get(i).map_or(String::new(), |x| self.e(x));
        if n == "lw_empty" {
            return format!("empties {}", s(0));
        }
        if self.own.contains(n) {
            return match n.split_once('.') {
                Some((_, f)) => format!("does `{}` for {}{}", f, s(0), if a.len() < 2 { String::new() } else { format!(" with {}", self.all(&a[1..], "and")) }),
                None => format!("does `{}`{}", n, if a.is_empty() { String::new() } else { format!(" with {}", self.all(a, "and")) }),
            };
        }
        let last = a.last().and_then(colour);
        let c = last.clone().unwrap_or_default();
        match (n.as_str(), a.len()) {
            ("print", 0) => "shows an empty line".into(),
            ("print", _) => format!("shows {}", self.all(a, "and")),
            ("wait", 1) => format!("waits {} second{}", s(0), if s(0) == "1" { "" } else { "s" }),
            ("sort", 1) => format!("puts {} in order", s(0)),
            ("shuffle", 1) => format!("mixes up {}", s(0)),
            ("reverse", 1) => format!("turns {} around, so the last one is first", s(0)),
            ("save", 2) => format!("saves {} in the file {}", s(1), s(0)),
            ("open_database", 1) => format!("opens the database {}, and makes it if it isn't there", s(0)),
            ("close_database", 0) => "closes the database".into(),
            ("db_add", 1) => format!("puts {} in the database", s(0)),
            ("db_change", 1) => format!("saves the changes to {} in the database", s(0)),
            ("db_remove", 1) => format!("takes {} out of the database", s(0)),
            ("sign_in_key", 1) => format!("makes and checks tokens with the key in {}", s(0)),
            ("sign_in_with", 2) => format!("lets people sign in with {}, when it's for {}", s(0), s(1)),
            ("must_be", 1) => format!("lets only {} go on", s(0)),
            ("pretend_sign_in", 1) => format!("acts as if {} is signed in", s(0)),
            ("pretend_sign_in", 2) => format!("acts as if {} is signed in, as {}", s(0), s(1)),
            ("health_pages", _) => "answers at /health if it's well, and gives its numbers at /metrics".into(),
            ("log_visits", 0) => "writes every visit in the log".into(),
            ("log_as", 1) => format!("writes the log as {}", s(0)),
            ("limit", 2) => format!("lets each visitor do this {} times in {} seconds", s(0), s(1)),
            ("count_up", 1) => format!("adds 1 to the count {}", s(0)),
            ("measure", 2) => format!("notes that {} is {} now", s(0), s(1)),
            ("keep_history", 0) => "writes down who changes what in the database".into(),
            ("db_step", 2) => format!("does this once on every database, as {}: {}", s(0), s(1)),
            ("pretend", 2) => format!("acts as if {} answers {}", s(0), s(1)),
            ("pretend_problem", 2) => format!("acts as if {} goes wrong with {}", s(0), s(1)),
            ("pretend_time", 1) => format!("acts as if it's {} now", s(0)),
            ("cloud_save", 2) => format!("saves {} in the cloud file {}", s(1), s(0)),
            ("cloud_delete", 1) => format!("deletes the cloud file {}", s(0)),
            ("queue_add", 2) => format!("puts {} in the queue {}", s(1), s(0)),
            ("queue_done", _) => format!("takes the finished job {} out of the queue", s(a.len() - 1)),
            ("db_run", _) => format!("tells the database: {}", s(0)),
            ("log", 1) => format!("writes {} in the log, with the date and time", s(0)),
            ("log_warning", 1) => format!("writes {} in the log as a warning", s(0)),
            ("log_problem", 1) => format!("writes {} in the log as a problem", s(0)),
            ("log_to", 1) => format!("keeps the log in {}", s(0)),
            ("give_cookie", 3) => format!("asks the visitor's browser to remember {} as {} for {} days", s(1), s(0), s(2)),
            ("append", 2) => format!("adds {} to the end of the file {}", s(1), s(0)),
            ("clear", 0) => "wipes the screen".into(),
            ("beep", 0) => "makes a beep".into(),
            ("sound", 2) => format!("plays a sound of {} Hz for {} seconds", s(0), s(1)),
            ("effect", 1) => format!("plays the {} sound", s(0).trim_matches('"')),
            ("music", _) => format!("plays the {} music in the background", s(0).trim_matches('"')),
            ("say", 1) => format!("says {} out loud", s(0)),
            ("window", _) => format!("opens a window {} wide and {} tall{}", s(0), s(1), if a.len() > 2 { format!(", called {}", s(2)) } else { String::new() }),
            ("bigscreen", _) => format!("opens a window as big as the page{}", if a.is_empty() { String::new() } else { format!(", called {}", s(0)) }),
            ("circle", 4) => format!("draws a {}circle at {} across and {} down, {} from its middle to its edge", c, s(0), s(1), s(2)),
            ("box", 5) => format!("draws a {}box at {} across and {} down, {} wide and {} tall", c, s(0), s(1), s(2), s(3)),
            ("roundbox", _) if a.len() > 4 => format!("draws a {}box with round corners at {} across and {} down, {} wide and {} tall", c, s(0), s(1), s(2), s(3)),
            ("line", 5) => format!("draws a {}line from {} across, {} down to {} across, {} down", c, s(0), s(1), s(2), s(3)),
            ("triangle", 7) => format!("draws a {}triangle", c),
            ("write", _) if a.len() >= 3 => format!("writes {} at {} across and {} down{}", s(2), s(0), s(1), last.map_or(String::new(), |c| format!(", in {}", c.trim()))),
            ("image", _) if a.len() > 2 => format!("draws the picture {} at {} across and {} down", s(0), s(1), s(2)),
            ("sparks", _) => format!("throws out sparks at {} across and {} down", s(0), s(1)),
            ("shake", _) => "shakes the picture for a moment".into(),
            ("float_text", _) if a.len() > 2 => format!("lets {} rise from {} across and {} down", s(2), s(0), s(1)),
            ("camera_follow", 2) => format!("keeps {} across and {} down in the middle of the window", s(0), s(1)),
            ("camera_off", 0) => "draws the rest in its fixed place in the window".into(),
            ("notice", _) => format!("shows the short message {} at the bottom of the page", s(0)),
            ("confetti", 0) => "throws confetti over the page".into(),
            ("print_page", 0) => "prints the page".into(),
            ("go_to", 1) => format!("opens the page {}", s(0)),
            ("share_it", _) => format!("opens the share menu with {}", s(0)),
            ("copy_text", 1) => format!("copies {}", s(0)),
            ("listen" | "serve", 1) => format!("starts answering web requests at port {}", s(0)),
            ("refuse", 2) => format!("says no with code {} and {}", s(0), s(1)),
            ("camera", _) if a.len() > 3 => format!("looks from {} across, {} up and {} forward", s(0), s(1), s(2)),
            ("light", _) if a.len() > 2 => format!("puts a lamp at {} across, {} up and {} forward", s(0), s(1), s(2)),
            ("fog", 2) => format!("makes things fade from {} away, until they're gone at {}", s(0), s(1)),
            ("spin", _) => format!("turns the next shapes by {} degrees", self.all(a, "and")),
            ("cube" | "ball" | "block" | "cone" | "tube", _) if a.len() > 3 => format!("puts a {}{} at {} across, {} up and {} forward", c, n, s(0), s(1), s(2)),
            ("model" | "stamp", _) => format!("draws a {}", n),
            ("wipe", 0) => "wipes the picture".into(),
            ("grab_mouse", 0) => "hides the mouse, so moving it looks around".into(),
            ("fail", 2) => format!("stops with the problem {}, which is the kind {}", s(0), s(1)),
            ("fail", 1) => format!("stops the program with the message {}", s(0)),
            ("quit", 0) => "ends the program".into(),
            ("send", _) => format!("sends {} to {}", if a.len() > 1 { s(1) } else { "a message".into() }, s(0)),
            _ if DRAW.contains(&n.as_str()) => format!("draws a {}", n),
            (_, 0) => format!("does `{}`", n),
            _ => format!("does `{}` with {}", n, self.all(a, "and")),
        }
    }
    fn ui(&self, u: &Ui, b: &[St]) -> String {
        let s = |i: usize| u.args.get(i).map_or(String::new(), |x| self.e(x));
        let to = u.bind.clone().or_else(|| u.place.as_ref().map(|p| self.e(p))).unwrap_or_default();
        let look = if u.look.is_empty() { String::new() } else { format!(", {}", u.look.join(" and ")) };
        match u.kind {
            "title" => format!("shows the heading {}{}", s(0), look),
            "text" => format!("shows {}{}", s(0), look),
            "button" => {
                let does = b.iter().filter_map(|x| self.one(x)).collect::<Vec<_>>();
                format!("shows a button {}{}", s(0), if does.is_empty() { String::new() } else { format!(". A press {}", listed(&does, "and")) })
            }
            "input" | "textbox" => format!("shows a box to type in{}. What's typed goes in {}", if u.args.is_empty() { String::new() } else { format!(", with the words {}", s(0)) }, to),
            "checkbox" => format!("shows a tick box {} that turns {} on and off", s(0), to),
            "slider" => format!("shows a slider {} that sets {}, from {} to {}", s(2), to, s(0), s(1)),
            "choose" => format!("lets people choose one from {}, which goes in {}", s(0), to),
            "date" => format!("lets people pick a day, which goes in {}", to),
            "photo" => format!("lets people add a photo, which goes in {}", to),
            "rate" => format!("lets people give 1 to 5 stars, which goes in {}", to),
            "tabs" => format!("shows tabs for {}. The open one is kept in {}", s(0), to),
            "picture" => format!("shows the picture {}{}", s(0), if u.args.len() > 1 { format!(" ({})", s(1).trim_matches('"')) } else { String::new() }),
            "link" => format!("shows a {} {} that opens {}", if u.look.iter().any(|l| l == "button") { "button" } else { "link" }, s(0), s(1)),
            "table" => format!("shows {} as a table", s(0)),
            "chart" => format!("draws a chart of {}", s(0)),
            "pie_chart" | "line_chart" => format!("draws a {} chart of {}", u.kind.trim_end_matches("_chart"), s(0)),
            "tracker" => format!("shows the steps {}, now at step {}", s(0).trim_start_matches("a list of "), s(1)),
            "before_after" => format!("shows {} over {}, with a line to drag between them", s(1), s(0)),
            "qr_code" => format!("shows a QR code of {}", match u.args.first() { Some(Expr::Call(_, a)) if a.len() == 1 => self.e(&a[0]), _ => s(0) }),
            "stars" => format!("shows {} stars out of 5", s(0)),
            "slides" => format!("shows {} as slides", s(0)),
            "progress" => format!("shows how far {} is on the way to {}", s(0), s(1)),
            "countdown" => format!("counts down to {}", s(0)),
            "video" => format!("shows the video {}", s(0)),
            "gap" => "leaves some space".into(),
            "theme" => format!("sets the colours of the page: {}", self.all(&u.args, "and")),
            k => format!("shows {} {}", a_or_an(k), self.all(&u.args, "and")).trim_end().to_string(),
        }
    }

    // lines inside something. A single short one goes on the same line
    fn inside(&self, head: String, line: usize, deep: usize, b: &[St]) {
        if let [x] = b {
            if x.line == line {
                if let Some(w) = self.one(x) {
                    return self.put(line, deep, format!("{} {}", head, w));
                }
            }
        }
        self.put(line, deep, head);
        self.block(b, deep + 1);
    }
    fn block(&self, b: &[St], deep: usize) {
        for st in b {
            self.st(st, deep);
        }
    }
    fn st(&self, st: &St, deep: usize) {
        if let Some(w) = self.one(st) {
            return self.put(st.line, deep, w);
        }
        if matches!(&st.s, S::Do(Expr::Call(n, _)) if n == "db_begin") {
            return;
        }
        match &st.s {
            S::If(arms, els) => {
                for (i, (line, c, b)) in arms.iter().enumerate() {
                    self.inside(format!("{} {}:", if i == 0 { "if" } else { "or else, if" }, self.yes(c)), *line, deep, b);
                }
                if let Some(b) = els {
                    // its line: the one above what's in it, when that says else
                    let at = b.first().map_or(st.line, |x| (1..=x.line).rev().take(3).find(|l| { let t = self.src.get(l - 1).map_or(String::new(), |t| t.trim().to_lowercase()); t.starts_with("else") || t.starts_with("otherwise") }).unwrap_or(x.line));
                    self.inside("if not:".into(), at, deep, b);
                }
            }
            S::Loop(over, b) => {
                let (mut head, mut rest) = (String::new(), &b[..]);
                match (over, &b[..]) {
                    (None, [St { s: S::Break(Some(Expr::Not(c))), line }, r @ ..]) if *line == st.line => {
                        head = format!("again and again, as long as {}:", self.yes(c));
                        rest = r;
                    }
                    (None, [St { s: S::Break(Some(c)), line }, r @ ..]) if *line == st.line => {
                        head = format!("again and again, until {}:", self.yes(c));
                        rest = r;
                    }
                    (Some(Expr::Call(f, a)), [St { s: S::Span(n, down), .. }, r @ ..]) if f == "span__" => {
                        let by = a.get(2).map(|x| self.e(x)).filter(|x| x != "1").map_or(String::new(), |x| format!(", {} at a time", x));
                        head = format!("counts {} {} from {} to {}{}, and for each number:", n, if *down { "down" } else { "up" }, self.e(&a[0]), self.e(&a[1]), by);
                        self.made.borrow_mut().insert(n.clone());
                        rest = r;
                    }
                    (Some(o), [St { s: S::Name(n), .. }, r @ ..]) => {
                        head = format!("for each one in {}, called {}:", self.e(o), n);
                        self.made.borrow_mut().insert(n.clone());
                        rest = r;
                    }
                    _ => {}
                }
                if head.is_empty() {
                    head = match over {
                        None => "again and again:".into(),
                        Some(Expr::Num(n)) => format!("{} times:", numtxt(*n)),
                        Some(o @ Expr::Var(n)) if self.counts(n) => format!("{} times:", self.e(o)),
                        Some(o @ (Expr::Var(_) | Expr::Dot(..) | Expr::Each(..) | Expr::Index(..))) => format!("for each one in {}:", self.e(o)),
                        Some(o) => format!("as many times as {}:", self.e(o)),
                    };
                }
                self.inside(head, st.line, deep, rest);
            }
            // all or nothing
            S::Try(a, b) if matches!(b.first().map(|x| &x.s), Some(S::Do(Expr::Call(n, _))) if n == "db_undo") => {
                self.inside("all of this happens in the database, or none of it:".into(), st.line, deep, &a[..a.len().saturating_sub(1)]);
            }
            // try ... always:  the last part comes again right after this
            S::Try(a, b) if matches!(b.first().map(|x| &x.s), Some(S::Assign(n, _)) if n == "lw_said") => {
                if let [St { s: S::Try(..), .. }] = &a[..] {
                    self.st(&a[0], deep);
                } else {
                    self.inside("tries this:".into(), st.line, deep, a);
                }
                self.put(b[0].line, deep, "then, whether that worked or not:".into());
            }
            S::Try(a, b) => {
                self.inside("tries this:".into(), st.line, deep, a);
                let at = b.first().map_or(st.line, |x| (1..=x.line).rev().take(3).find(|l| self.src.get(l - 1).map_or(false, |t| t.trim().to_lowercase().starts_with("if it"))).unwrap_or(x.line));
                self.inside("if that goes wrong:".into(), at, deep, b);
            }
            S::Ui(u, b) => {
                let s = |i: usize| u.args.get(i).map_or(String::new(), |x| self.e(x));
                let look = if u.look.is_empty() { String::new() } else { format!(", {}", u.look.join(" and ")) };
                let head = match u.kind {
                    "page" => format!("the page {}:", s(0)),
                    "row" => "side by side:".into(),
                    "column" => "underneath each other:".into(),
                    "card" => format!("in a box{}:", look),
                    "hero" => format!("the big part at the top{}:", look),
                    "section" => format!("a part of the page{}{}:", if u.args.is_empty() { String::new() } else { format!(" called {}", s(0)) }, look),
                    "menu" => "the menu at the top:".into(),
                    "footer" => "the bottom of the page:".into(),
                    "grid" => "as many side by side as fit:".into(),
                    "button" => format!("shows a button {}. A press does this:", s(0)),
                    "popup" => format!("a window over the page{}, open while {} is yes:", if u.args.is_empty() { String::new() } else { format!(" called {}", s(u.args.len() - 1)) }, u.bind.clone().unwrap_or_default()),
                    "every" => format!("every {} seconds, while the page is open:", s(0)),
                    "fold" => format!("a question that opens, {}:", s(0)),
                    "on" => format!("on {}:", s(0)),
                    "tag" => format!("a {} piece of the page:", s(0)),
                    k => format!("{}:", k),
                };
                self.put(st.line, deep, head);
                self.block(b, deep + 1);
            }
            _ => {}
        }
    }
    // does this name hold a number? Its first value says so
    fn counts(&self, n: &str) -> bool {
        self.src.iter().filter_map(|l| l.trim().split_once('=')).find(|(a, _)| a.trim().rsplit(' ').next() == Some(n)).map_or(false, |(_, v)| { let v = v.trim(); v.starts_with(|c: char| c.is_ascii_digit()) || v.starts_with("number(") || v.starts_with("random(") || v.starts_with("int.input(") })
    }
}

pub fn explain(src: &str, only: Option<usize>, name: &str) -> String {
    no_marks(&all_of(src, only, name))
}
fn all_of(src: &str, only: Option<usize>, name: &str) -> String {
    let (top, defs) = TREE.with(|t| t.borrow_mut().take()).unwrap_or_default();
    let lines: Vec<&str> = src.lines().collect();
    let mine = |f: &&Func| f.line >= 1 && f.line <= lines.len() && !f.name.ends_with("__") && lines.get(f.line - 1).map_or(false, |l| { let l = l.trim().to_lowercase(); ["function", "remember", "test", "when"].iter().any(|w| l.starts_with(w)) });
    let defs: Vec<&Func> = defs.iter().filter(mine).collect();
    // copies for other kinds of values say the same thing
    let mut once = HashSet::new();
    let defs: Vec<&Func> = defs.into_iter().filter(|f| once.insert((f.line, plain(&f.name).to_string()))).collect();
    let code = |l: &str| split_comment(l).0.trim().to_string();
    // thing good has name, price or 5
    let mut things: HashMap<String, Vec<String>> = HashMap::new();
    let mut said_things = Vec::new();
    let mut inside: Option<(usize, String, Vec<String>)> = None;
    for (i, l) in lines.iter().enumerate() {
        let l = code(l);
        let l = l.strip_prefix("private ").unwrap_or(&l).to_string();
        // interface payable has total as number, can pay amount as number
        let rules = |t: &str| -> Vec<String> {
            let mut can = false;
            t.split(',').filter_map(|p| {
                let mut w = p.split_whitespace().peekable();
                match w.peek().copied() { Some("has") => { can = false; w.next(); } Some("can") => { can = true; w.next(); return w.next().map(|n| format!("can `{}`", n)); } _ => if can { return None } }
                w.next().map(|n| format!("has {}", a_or_an(n)))
            }).collect()
        };
        if let Some((at, n, mut all)) = inside.take() {
            if l.starts_with("end") {
                said_things.push((at, 0, format!("A thing is `{}` when it {}.", n, listed(&all, "and"))));
            } else {
                all.extend(rules(&l));
                inside = Some((at, n, all));
            }
            continue;
        }
        if let Some(r) = l.strip_prefix("interface ").filter(|r| !r.trim_start().starts_with('=')) {
            let (n, rest) = r.split_once(' ').unwrap_or((r, ""));
            if rest.trim().is_empty() { inside = Some((i + 1, n.to_string(), Vec::new())); } else { said_things.push((i + 1, 0, format!("A thing is `{}` when it {}.", n, listed(&rules(rest), "and")))); }
            continue;
        }
        let l = if l.starts_with("thing ") { kinds::bare(&l) } else { l };
        let Some((n, parts)) = l.strip_prefix("thing ").and_then(|r| r.split_once(" has ")) else { continue };
        let (n, base) = n.split_once(" is a").map_or((n.trim(), None), |(a, b)| (a.trim(), Some(b.trim_start_matches('n').trim())));
        let (n, faces) = n.split_once(" is ").map_or((n, ""), |(a, b)| (a.trim(), b));
        let new: Vec<String> = parts.split(',').map(|p| p.trim().split(' ').next().unwrap_or("").to_string()).filter(|p| !p.is_empty()).collect();
        let mut all = base.and_then(|b| things.get(&b.to_lowercase()).cloned()).unwrap_or_default();
        all.extend(new.iter().cloned());
        things.insert(n.to_lowercase(), all);
        said_things.push((i + 1, 0, match base {
            Some(b) => format!("{} is a kind of {} that also has {}.", upper_first(&a_or_an(n)), b, listed(&new, "and")),
            None => format!("Every {} has {}: {}.", n, if new.len() == 1 { "one part" } else { "these parts" }, listed(&new, "and")) + &if faces.is_empty() { String::new() } else { format!(" It's {}.", listed(&faces.replace(" and ", ",").split(',').map(|f| f.trim().to_string()).filter(|f| !f.is_empty()).collect::<Vec<_>>(), "and")) },
        }));
    }
    let x = Ex {
        src: lines.clone(),
        things,
        own: defs.iter().map(|f| f.name.clone()).collect(),
        made: Default::default(),
        out: std::cell::RefCell::new(said_things),
    };
    let ours: Vec<&St> = top.iter().filter(|s| s.line >= 1 && s.line <= lines.len()).collect();
    ours.iter().for_each(|s| x.st(s, 0));
    let vars = x.made.borrow().clone();
    for f in &defs {
        *x.made.borrow_mut() = vars.clone();
        f.params.iter().for_each(|p| { x.made.borrow_mut().insert(p.clone()); });
        let line = code(lines[f.line - 1]);
        let low = line.to_lowercase();
        let short = f.name.rsplit('.').next().unwrap_or(&f.name).to_string();
        let gets = f.params.iter().filter(|p| *p != "me").cloned().collect::<Vec<_>>();
        let head = if low.starts_with("test") {
            format!("a test, {}:", line[4..].trim())
        } else if low.starts_with("when") {
            // when get "/jobs", return ...   the answer is told after it
            let what = line[4..].trim().trim_start_matches("get ");
            let what = if f.one.is_some() || f.body.len() == 1 { what.find(" return ").map_or(what, |i| what[..i].trim_end().trim_end_matches(',')) } else { what };
            format!("when a browser asks for {}:", what.replace('"', ""))
        } else {
            let of = f.name.split_once('.').map_or(String::new(), |(t, _)| format!(", for {}", a_or_an(t)));
            format!("how to do `{}`{}{}:", short, of, if gets.is_empty() { String::new() } else { format!(", given {}", listed(&gets, "and")) })
        };
        if let Some(e) = &f.one {
            let acts = matches!(e, Expr::Call(n, _) if DRAW.contains(&n.as_str()) || matches!(n.as_str(), "print" | "save" | "effect" | "notice"));
            x.put(f.line, 0, format!("{} {}", head, if acts { x.act(e) } else { format!("gives back {}", x.e(e)) }));
        } else {
            x.inside(head, f.line, 0, &f.body);
        }
    }
    let mut out = x.out.into_inner();
    out.retain(|s| s.2 != "Does `db_begin`.");
    out.sort_by_key(|s| s.0);
    if let Some(n) = only {
        // that line, and what's inside it
        let Some(i) = out.iter().position(|s| s.0 == n) else {
            return format!("Line {} doesn't do anything by itself{}\n", n, if lines.get(n.wrapping_sub(1)).map_or(true, |l| l.trim().is_empty()) { ": it's empty." } else if lines[n - 1].trim().starts_with('#') { ": it's a note for people." } else { ": it belongs to the lines around it." });
        };
        let deep = out[i].1;
        let end = (i + 1..out.len()).find(|j| out[*j].0 != n && out[*j].1 <= deep).unwrap_or(out.len());
        out = out[i..end].iter().map(|s| (s.0, s.1.saturating_sub(deep), s.2.clone())).collect();
    }
    let wide = out.iter().map(|s| s.0).max().unwrap_or(1).to_string().len();
    let mut text = String::new();
    if only.is_none() {
        text.push_str(&format!("What {} does\n\n{}\n\n", name, about(&lines, &ours, &defs, x.things.len())));
    }
    let mut last = 0;
    for (l, deep, w) in &out {
        let at = if *l == last { " ".repeat(wide) } else { format!("{:>w$}", l, w = wide) };
        if *deep == 0 && last != 0 && *l > last + 1 {
            text.push('\n');
        }
        text.push_str(&format!("  {}  {}{}\n", at, "   ".repeat(*deep), w));
        last = *l;
    }
    text
}

// a few words on the whole program
fn about(lines: &[&str], top: &[&St], defs: &[&Func], things: usize) -> String {
    let starts = |w: &str| lines.iter().filter(|l| l.trim().to_lowercase().starts_with(w)).count();
    let title = |k: &str| top.iter().find_map(|s| match &s.s {
        S::Ui(u, _) if u.kind == k => match u.args.first() { Some(Expr::Str(t)) => Some(format!(" called \"{}\"", t)), _ => Some(String::new()) },
        S::Do(Expr::Call(n, a)) if n == k => Some(match a.iter().find_map(|x| match x { Expr::Str(t) => Some(t), _ => None }) { Some(t) => format!(" called \"{}\"", t), None => String::new() }),
        _ => None,
    });
    let what = if let Some(t) = title("page") { format!("a web page{}", t) } else if let Some(t) = title("window").or_else(|| title("bigscreen")) { format!("a game or drawing in a window{}", t) } else if starts("when ") > 0 { "a server that answers web requests".into() } else { "a program that runs in a text window".into() };
    let tests = starts("test ");
    let funcs = defs.iter().filter(|f| lines[f.line - 1].trim().to_lowercase().starts_with(['f', 'r'])).count();
    let mut has: Vec<String> = Vec::new();
    for (n, w) in [(funcs, "function"), (things, "kind of thing"), (tests, "test")] {
        if n > 0 {
            has.push(if w.starts_with("kind") && n > 1 { format!("{} kinds of thing", n) } else { count_of(n, w) });
        }
    }
    let kept: Vec<String> = lines.iter().filter_map(|l| l.trim().strip_prefix("saved ")).filter_map(|l| l.split_once('=')).map(|x| x.0.trim().to_string()).filter(|n| !n.contains(' ')).collect();
    let mut s = format!("This is {}.", what);
    if !has.is_empty() {
        s.push_str(&format!(" It has {}.", listed(&has, "and")));
    }
    if !kept.is_empty() {
        s.push_str(&format!(" It remembers {} for next time.", listed(&kept, "and")));
    }
    if starts("live ") > 0 {
        s.push_str(" People who have it open at the same time see the same thing.");
    }
    s
}
