// Lakerek compiler: reads .lak files, checks them, and turns them into a native .exe.
// Pipeline: lex (words -> tokens) -> parse (tokens -> tree) -> check (work out types)
//           -> generate native code (via Rust's optimiser, LLVM).

mod logic;
mod prove;
mod tryout;

use std::collections::{HashMap, HashSet};
use std::io::{IsTerminal, Read};
use std::path::{Path, PathBuf};
use std::process::Command;

const VERSION: &str = "1.1.0";
// `lakerek debug`: stop before every line
static DEBUG_MODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
// `lakerek test`: run the test blocks instead of the program
static TEST_MODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const RUNTIME_JS: &str = concat!(include_str!("runtime.js"), "\n", include_str!("runtime_gl.js"), "\n", include_str!("runtime_page.js"), "\n", include_str!("runtime_model.js"), "\n", include_str!("runtime_game.js"));
// keeps a browser page awake during long loops
const SKIP: &str = "\u{8}"; // before a `skip`: the main loop of a window program shows its picture here
const JS_TICK: &str = "\u{5}"; // settled by settle_js, once it's known which functions have to wait for something
const JS_CALL: &str = "\u{1}"; // goes before the name of one of your functions
const JS_WAITS: &str = "if (--$n < 0) await tick(); ";
// Browser code: a function that never waits (no ask, wait, fetch, show...) becomes a plain fast function.
// The others stay async, and so does everything that calls them.
fn settle_js(main: &str, fns: &str) -> (String, String) {
    let parts: Vec<(&str, &str)> = fns.split('\u{2}').skip(1).filter_map(|p| p.split_once('\u{3}')).collect();
    let names = |body: &str| -> Vec<String> { body.split('\u{1}').skip(1).map(|x| x.split('(').next().unwrap_or("").to_string()).collect() };
    let mut waits: HashSet<String> = parts.iter().filter(|(_, b)| b.contains("await ") || b.contains('\u{6}')).map(|(n, _)| n.to_string()).collect();
    // a function begun with `start` runs beside the others, so it has to let them have a turn
    for text in parts.iter().map(|p| p.1).chain([main]) {
        for j in text.split("$job(\u{1}").skip(1) {
            waits.insert(j.split('(').next().unwrap_or("").to_string());
        }
    }
    let calls: Vec<(&str, Vec<String>)> = parts.iter().map(|(n, b)| (*n, names(b))).collect();
    loop {
        let before = waits.len();
        for (n, c) in &calls {
            if c.iter().any(|x| waits.contains(x)) {
                waits.insert(n.to_string());
            }
        }
        if waits.len() == before {
            break;
        }
    }
    let settle = |text: &str, slow: bool| {
        let mut out = String::with_capacity(text.len());
        for (i, p) in text.split('\u{1}').enumerate() {
            if i > 0 && !out.ends_with("$job(") && waits.contains(p.split('(').next().unwrap_or("")) {
                out.push_str("await ");
            }
            out.push_str(p);
        }
        let stuck = "if (--$n < -1e9) $stuck(); ";
        out.replace('\u{5}', if slow { JS_WAITS } else { "" }).replace('\u{6}', JS_WAITS).replace('\u{7}', if slow { JS_WAITS } else { stuck })
    };
    let mut out = String::new();
    for (n, b) in &parts {
        let slow = waits.contains(*n);
        out.push_str(&format!("{}function {}{}", if slow { "async " } else { "" }, n, settle(b, slow)));
    }
    (settle(main, true), out)
}
// code that can safely be written twice: names, numbers and sums, nothing that does something
fn twice_ok(c: &str) -> bool {
    let c = c.replace("Math.floor(", "(").replace("Math.trunc(", "(").replace("thf(", "(").replace("div(", "(").replace("rem(", "(");
    let b = c.as_bytes();
    c.len() < 240
        && c.chars().all(|x| x.is_ascii_alphanumeric() || " _.$+-*/(),".contains(x))
        && !b.windows(2).any(|w| w[1] == b'(' && (w[0].is_ascii_alphanumeric() || w[0] == b'_' || w[0] == b'$'))
}
fn js_get(l: &str, i: &str, ln: usize) -> String {
    if twice_ok(l) && twice_ok(i) { format!("({l}[{i} - 1] ?? lget({l}, {i}, {ln}))") } else { format!("lget({l}, {i}, {ln})") }
}
const PRELUDE: &str = include_str!("prelude.rs");
const PRELUDE_PY: &str = include_str!("prelude_py.rs");
const PRELUDE_WIN: &str = include_str!("prelude_win.rs");
const PRELUDE_WIN_STUB: &str = include_str!("prelude_win_stub.rs");
// the system the exe is made for: this one, or LAKEREK_TARGET=linux / mac (used to test)
fn target_windows() -> bool {
    match std::env::var("LAKEREK_TARGET").as_deref() {
        Ok("linux") | Ok("mac") => false,
        Ok("windows") => true,
        _ => cfg!(windows),
    }
}
const PRELUDE_WEB: &str = include_str!("prelude_web.rs");
const PRELUDE_NET: &str = include_str!("prelude_net.rs");
const PRELUDE_API: &str = include_str!("prelude_api.rs");
const API_DOCS: &str = include_str!("api_docs.html");
const NET_WORDS: &[&str] = &["json", "dig", "dig_all", "fetch", "send", "env", "args", "files", "exists", "command"];
const API_WORDS: &[&str] = &["serve", "share", "refuse", "header", "html", "visit", "cookie", "give_cookie", "limit"];
// words about files, programs and servers, which a browser page isn't allowed to touch
const EXE_WORDS: &[&str] = &["env", "args", "files", "command", "lock", "unlocks"];
const WEB_WORDS: &[&str] = &["listen", "visitor", "method", "posted", "reply", "reply_file", "notfound"];
const WIN_WORDS: &[&str] = &["window", "color", "circle", "box", "line", "write", "show", "key", "pressed", "mousex", "mousey", "click", "rightclick", "camera", "cube"];
// 3D shapes and light. A program can use these as its own names instead.
const WIN_SOFT: &[&str] = &["ball", "block", "cone", "tube", "spin", "light", "fog"];
// words for big games in a browser: name, what goes in (n number, t text, l list of numbers, capital = can be left out),
// what comes out (n number, t text, y yes/no, - nothing), how to write it
const GAME: &[(&str, &str, char, &str)] = &[
    ("bigscreen", "t", '-', "bigscreen \"My game\""),
    ("screenwide", "", 'n', "screenwide()"),
    ("screentall", "", 'n', "screentall()"),
    ("frametime", "", 'n', "frametime()"),
    ("sharpness", "n", '-', "sharpness 1"),
    ("wipe", "", '-', "wipe()"),
    ("see_through", "n", '-', "see_through 0.5"),
    ("letter_size", "n", '-', "letter_size 24"),
    ("letters_from", "t", '-', "letters_from \"middle\""),
    ("textwide", "t", 'n', "textwide(\"hello\")"),
    ("sprite", "lnn", 'n', "sprite(pixels, 16, 16)"),
    ("stamp", "nnnnn", '-', "stamp(picture, 10, 10, 32, 32)"),
    ("tapped", "t", 'y', "tapped space"),
    ("typed", "", 't', "typed()"),
    ("wheel", "", 'n', "wheel()"),
    ("grab_mouse", "", '-', "grab_mouse()"),
    ("free_mouse", "", '-', "free_mouse()"),
    ("grabbed", "", 'y', "grabbed()"),
    ("movedx", "", 'n', "movedx()"),
    ("movedy", "", 'n', "movedy()"),
    ("make_sound", "l", 'n', "make_sound(wave)"),
    ("play", "nNNN", '-', "play(boom)"),
    ("gpu_shader", "tt", 'n', "gpu_shader(corners, colours)"),
    ("gpu_use", "n", '-', "gpu_use shader"),
    ("gpu_give", "tnNNN", '-', "gpu_give(\"sun\", 0, 1, 0)"),
    ("gpu_matrix", "tl", '-', "gpu_matrix(\"view\", view)"),
    ("gpu_mesh", "lt", 'n', "gpu_mesh(points, \"3 3 2\")"),
    ("gpu_quads", "lt", 'n', "gpu_quads(points, \"4\")"),
    ("gpu_remesh", "nlN", '-', "gpu_remesh(mesh, points)"),
    ("gpu_draw", "n", '-', "gpu_draw mesh"),
    ("gpu_drop", "n", '-', "gpu_drop mesh"),
    ("gpu_layers", "lnn", 'n', "gpu_layers(pixels, 16, 40)"),
    ("gpu_picture", "lnn", 'n', "gpu_picture(pixels, 64, 64)"),
    ("gpu_target", "nnt", 'n', "gpu_target(2048, 2048, \"depth\")"),
    ("gpu_draw_to", "n", '-', "gpu_draw_to 0"),
    ("gpu_show", "tnn", '-', "gpu_show(\"photo\", picture, 0)"),
    ("gpu_mode", "t", '-', "gpu_mode \"glass\""),
    ("gpu_wipe", "nnn", '-', "gpu_wipe 0 0 0"),
];
fn game_word(n: &str) -> Option<&'static (&'static str, &'static str, char, &'static str)> {
    GAME.iter().find(|g| g.0 == n)
}
// what a page is made of. The first five go around other lines and need an `end`.
const PAGE_BLOCKS: &[&str] = &["page", "row", "column", "card", "button", "grid"];
const PAGE_WORDS: &[&str] = &["title", "text", "input", "checkbox", "slider", "choose", "picture", "link", "gap", "chart", "progress", "tabs", "model", "theme", "app"];
const LOOKS: &[&str] = &["big", "small", "bold", "center"];
fn page_like(w: &str) -> &'static str {
    match w {
        "page" => "page \"My page\"",
        "button" => "button \"Add one\"",
        "title" => "title \"Hello\"",
        "text" => "text \"Score: {score}\"",
        "input" => "input name \"Your name\"",
        "checkbox" => "checkbox done \"Finished\"",
        "slider" => "slider size 1 100 \"Size\"",
        "choose" => "choose colour [\"red\", \"blue\"] \"Colour\"",
        "picture" => "picture \"cat.jpg\" \"A sleepy cat\"",
        "link" => "link \"Lakerek\" \"https://example.com\"",
        "chart" => "chart sales months \"Sales this year\"",
        "progress" => "progress score 100 \"Next level\"",
        "tabs" => "tabs where [\"Shop\", \"Cart\"]",
        "model" => "model \"boat.glb\" \"A little boat\"",
        "theme" => "theme \"dark\" orange",
        "app" => "app \"My app\" \"icon.png\"",
        "grid" => "grid",
        _ => "row",
    }
}
const COLOURS: &[&str] = &["red", "green", "blue", "yellow", "orange", "purple", "pink", "white", "black", "gray", "grey", "cyan", "brown", "darkgreen", "darkgray", "darkgrey", "sky", "sand"];
// shapes: how many numbers they need before the (optional) colour
fn shape_arity(n: &str) -> Option<usize> {
    match n {
        "circle" | "write" => Some(3),
        "box" | "line" => Some(4),
        "cube" => Some(3),
        "ball" => Some(4),
        "block" => Some(6),
        "cone" | "tube" | "roundbox" => Some(5),
        _ => None,
    }
}

// ----------------------------------------------------------------- mistakes

#[derive(Clone, Debug, Default)]
struct Diag {
    line: usize,
    msg: String,         // what is wrong, in plain English
    fix: String,         // what to do about it
    hl: Option<String>,  // the part of the line to paint red
    swap: Option<String>, // what to put in place of the red part
    instead: Option<String>, // or: the whole corrected line
    stop: bool,          // the shape of the program is broken: stop looking for more
}

fn dg(line: usize, msg: impl Into<String>, fix: impl Into<String>) -> Diag {
    Diag { line, msg: msg.into(), fix: fix.into(), ..Default::default() }
}

impl Diag {
    fn hl(mut self, h: &str) -> Self {
        self.hl = Some(h.to_string());
        self
    }
    fn swap(mut self, s: &str) -> Self {
        self.swap = Some(s.to_string());
        self
    }
    fn instead(mut self, s: String) -> Self {
        self.instead = Some(s);
        self
    }
    fn stop(mut self) -> Self {
        self.stop = true;
        self
    }
}

type R<T> = Result<T, Diag>;

fn lev(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let c = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + c);
        }
        prev = cur;
    }
    prev[b.len()]
}

// the closest known word, if the typo is small
fn suggest<'a>(w: &str, cands: impl Iterator<Item = &'a str>) -> Option<String> {
    let lim = if w.chars().count() <= 3 { 1 } else { 2 };
    let mut best: Option<(usize, String)> = None;
    for c in cands {
        if c == w {
            continue;
        }
        let d = lev(w, c);
        if d <= lim && best.as_ref().map_or(true, |b| d < b.0) {
            best = Some((d, c.to_string()));
        }
    }
    best.map(|b| b.1)
}

// ----------------------------------------------------------------- lexer

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Str(String),
    Tpl(String), // "text with {name} in it"
    Id(String),
    Sym(&'static str),
}

impl Tok {
    fn is(&self, s: &str) -> bool {
        matches!(self, Tok::Sym(x) if *x == s || (*x == "-n" && s == "-"))
    }
    fn id(&self) -> Option<&str> {
        match self {
            Tok::Id(s) => Some(s.as_str()),
            _ => None,
        }
    }
    fn show(&self) -> String {
        match self {
            Tok::Num(v) => format!("{}", v),
            Tok::Str(s) | Tok::Tpl(s) => format!("\"{}\"", s),
            Tok::Id(s) => s.clone(),
            Tok::Sym("[i") => "[".to_string(),
            Tok::Sym("-n") => "-".to_string(),
            Tok::Sym(s) => s.to_string(),
        }
    }
}

thread_local! {
    static LONG: std::cell::RefCell<Vec<String>> = std::cell::RefCell::new(Vec::new()); // text written over many lines
}
// name = """   ...lines...   """   becomes one piece of text on the first line, and the other lines are left empty
fn long_texts(raw: &[String]) -> R<Vec<String>> {
    LONG.with(|l| l.borrow_mut().clear());
    let mut out = raw.to_vec();
    let mut i = 0;
    while i < raw.len() {
        let (code, _) = split_comment(&raw[i]);
        let Some(p) = raw[i].find("\"\"\"").filter(|p| *p <= code.len() && lex(&raw[i][..*p], i + 1).is_ok()) else {
            i += 1;
            continue;
        };
        let mut body = raw[i][p + 3..].to_string();
        let mut j = i;
        while !body.contains("\"\"\"") {
            j += 1;
            let Some(l) = raw.get(j) else {
                return Err(dg(i + 1, "Some long text starts with \"\"\" but never ends.", "put \"\"\" on its own line after the text.").hl("\"\"\"").stop());
            };
            body.push('\n');
            body.push_str(l);
            out[j] = String::new();
        }
        let (text, rest) = body.split_once("\"\"\"").map(|(a, b)| (a.to_string(), b.to_string())).unwrap();
        let text = text.strip_prefix('\n').unwrap_or(&text).to_string();
        // the last line only holds the quote marks, so it isn't part of the text
        let text = match text.rfind('\n') { Some(k) if text[k..].trim().is_empty() => text[..k].to_string(), _ => text };
        let k = LONG.with(|l| { l.borrow_mut().push(text); l.borrow().len() - 1 });
        out[i] = format!("{}\u{E000}{}\u{E001}{}", &raw[i][..p], k, rest);
        i = j + 1;
    }
    Ok(out)
}

fn lex(src: &str, ln: usize) -> R<Vec<Tok>> {
    let c: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out: Vec<Tok> = Vec::new();
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch == '#' {
            break;
        }
        if ch == '\u{E000}' {
            let st = i + 1;
            while i < c.len() && c[i] != '\u{E001}' {
                i += 1;
            }
            let k: usize = c[st..i].iter().collect::<String>().parse().unwrap_or(0);
            out.push(Tok::Str(LONG.with(|l| l.borrow().get(k).cloned().unwrap_or_default())));
            i += 1;
            continue;
        }
        if ch.is_ascii_digit() || (ch == '.' && i + 1 < c.len() && c[i + 1].is_ascii_digit()) {
            let st = i;
            while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.' || c[i] == '_') {
                i += 1;
            }
            let s: String = c[st..i].iter().collect();
            let v = s.replace('_', "").parse::<f64>().map_err(|_| {
                dg(ln, format!("`{}` isn't a number I can read.", s), "write numbers like 42 or 3.5 (only one dot).").hl(&s)
            })?;
            out.push(Tok::Num(v));
            continue;
        }
        if ch.is_alphabetic() || ch == '_' {
            let st = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            let word: String = c[st..i].iter().collect();
            // `int.input` is one word: ask for a whole number
            if word.eq_ignore_ascii_case("int") && c[i..].iter().take(6).collect::<String>().eq_ignore_ascii_case(".input") && !c.get(i + 6).map_or(false, |x| x.is_alphanumeric() || *x == '_') {
                i += 6;
                out.push(Tok::Id("int.input".to_string()));
                continue;
            }
            // Python names keep their capital letters (after a dot, or on an import line)
            let keep = matches!(out.last(), Some(Tok::Sym("."))) || out.first().and_then(|t| t.id()) == Some("import");
            out.push(Tok::Id(if keep { word } else { word.to_lowercase() }));
            continue;
        }
        if matches!(ch, '"' | '\'' | '“' | '”' | '‘' | '’') {
            let close: &[char] = if matches!(ch, '"' | '“' | '”') { &['"', '“', '”'] } else { &['\'', '‘', '’'] };
            let q = if close[0] == '"' { '"' } else { '\'' };
            let st = i;
            i += 1;
            while i < c.len() && !close.contains(&c[i]) {
                i += 1;
            }
            if i >= c.len() {
                let rest: String = c[st..].iter().collect();
                return Err(dg(ln, "Some text starts with a quote mark but never ends.", format!("add a closing {} at the end of the text.", q))
                    .hl(&rest)
                    .instead({
                        let mut fixed = format!("{}{}", src.trim_end(), q);
                        let open = fixed.matches('(').count().saturating_sub(fixed.matches(')').count());
                        fixed.push_str(&")".repeat(open));
                        fixed
                    }));
            }
            let text: String = c[st + 1..i].iter().collect();
            out.push(if q == '"' && text.contains('{') && text.contains('}') { Tok::Tpl(text) } else { Tok::Str(text) });
            i += 1;
            continue;
        }
        let two: String = c[i..(i + 2).min(c.len())].iter().collect();
        if two == "=>" || two == "=<" {
            let good = if two == "=>" { ">=" } else { "<=" };
            return Err(dg(ln, format!("`{}` is written the other way round.", two), format!("write {} instead.", good)).hl(&two).swap(good));
        }
        if let Some(s) = ["<=", ">=", "==", "!="].iter().find(|s| **s == two) {
            out.push(Tok::Sym(s));
            i += 2;
            continue;
        }
        // in  ball 2 -1 5 1  the -1 is a number of its own
        if ch == '-' && i > 0 && c[i - 1] == ' ' && c.get(i + 1).map_or(false, |x| !x.is_whitespace()) {
            out.push(Tok::Sym("-n"));
            i += 1;
            continue;
        }
        // names[2] is one thing out of a list, but  [2]  on its own is a new list
        if ch == '[' {
            let close = i > 0 && (c[i - 1].is_alphanumeric() || matches!(c[i - 1], '_' | ']' | ')'));
            out.push(Tok::Sym(if close { "[i" } else { "[" }));
            i += 1;
            continue;
        }
        if let Some(s) = ["<", ">", "=", "+", "-", "*", "/", "%", "(", ")", "]", ",", "."].iter().find(|s| s.starts_with(ch)) {
            out.push(Tok::Sym(s));
            i += 1;
            continue;
        }
        let cs = ch.to_string();
        let d = match ch {
            ':' => dg(ln, "Lakerek doesn't use `:`.", "delete it. The lines underneath already belong to this line.").swap(""),
            '{' | '}' => dg(ln, "Lakerek doesn't use { }.", "delete it. Blocks finish with end if, end loop or end function.").swap(""),
            ';' => dg(ln, "Lakerek doesn't need `;`.", "delete it. Each line is already its own instruction.").swap(""),
            '\\' => dg(ln, "Lakerek doesn't use `\\`.", "to have quote marks inside text, put single quotes around it, like: 'she said \"hi\"'"),
            '&' => dg(ln, "Lakerek writes `&` as a word.", "write `and` instead.").swap("and"),
            '|' => dg(ln, "Lakerek writes `|` as a word.", "write `or` instead.").swap("or"),
            '!' => dg(ln, "Lakerek writes `!` as a word.", "write `not` instead.").swap("not "),
            _ => dg(ln, format!("I don't know what `{}` means.", ch), "delete it, or check this line for a typo."),
        };
        return Err(d.hl(&cs));
    }
    Ok(out)
}

// ----------------------------------------------------------------- syntax tree

#[derive(Clone, Debug)]
enum Expr {
    Num(f64),
    Str(String),
    Bool(bool),
    Var(String),
    Bin(&'static str, Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Call(String, Vec<Expr>),
    Dot(Box<Expr>, String, Option<Vec<Expr>>), // python: thing.name or thing.name(...)
    Index(Box<Expr>, Box<Expr>),                // names 2  -> the 2nd thing in names
    Quant(bool, Box<Expr>, Box<Expr>),          // every nums, item > 0   (true) / some nums, item > 0   (false)
}

#[derive(Clone, Debug)]
enum S {
    Assign(String, Expr),
    Do(Expr),
    If(Vec<(usize, Expr, Vec<St>)>, Option<Vec<St>>),
    Loop(Option<Expr>, Vec<St>),
    Break(Option<Expr>),
    Skip(Option<Expr>), // skip if x < 0: go on to the next round
    Return(Option<Expr>),
    Import(String, String), // module, name to use
    Add(Expr, String),
    Remove(Expr, String),
    SetItem(String, Expr, Expr),
    SetField(String, String, Expr), // p.health = 90
    Try(Vec<St>, Vec<St>),          // try ... if it fails ... end try
    Pause,                          // stop and show every variable
    Start(Expr),                    // start f x: run a function in the background
    WaitAll,                        // wait for all: until every started function is done
    Expect(Expr),                   // expect total = 10  (inside a test)
    Needs(Expr),                    // import "proof": what a function's inputs must be like
    Promise(Expr),                  // what's always true about its answer
    Always(Expr),                   // what's true at the start of every round of a loop
    Prove(Expr),                    // what's always true right here
    Shrinks(Expr),                  // what gets smaller, so it has to stop
    Ui(Ui, Vec<St>),                // page, row, button, text...
}

// one line of a page
#[derive(Clone, Debug)]
struct Ui {
    kind: &'static str,
    args: Vec<Expr>,
    look: Vec<String>,    // colours, big, small, bold, center
    bind: Option<String>, // the variable an input box changes
}

#[derive(Clone, Debug)]
struct St {
    line: usize,
    s: S,
}

#[derive(Clone)]
struct Func {
    name: String,
    params: Vec<String>,
    locals: Vec<String>, // made inside the function and not used by the main program: each call gets its own
    body: Vec<St>,
    one: Option<Expr>,
    line: usize,
}

const BUILTINS: &[(&str, i32, &str)] = &[
    ("print", -1, "print(\"hello\")"),
    ("together", 2, "together(square, numbers)"),
    ("ask", 1, "ask(\"ur name? \")"),
    ("input", 1, "input(\"ur name? \")"),
    ("int.input", 1, "int.input(\"age? \")"),
    ("number", 1, "number(\"42\")"),
    ("text", 1, "text(5)"),
    ("random", 2, "random(1, 10)"),
    ("round", 1, "round(2.5)"),
    ("sqrt", 1, "sqrt(16)"),
    ("abs", 1, "abs(-3)"),
    ("length", 1, "length(\"hello\")"),
    ("wait", 1, "wait(1)"),
    ("list", -1, "list(\"Sam\", \"Alex\")"),
    ("pick", 1, "pick(names)"),
    ("save", 2, "save(\"score.txt\", 120)"),
    ("load", 1, "load(\"score.txt\")"),
    ("clear", 0, "clear()"),
    ("beep", 0, "beep()"),
    ("sound", 2, "sound(440, 0.5)"),
    ("red", 1, "red(\"game over\")"),
    ("green", 1, "green(\"u win\")"),
    ("blue", 1, "blue(\"hi\")"),
    ("yellow", 1, "yellow(\"hi\")"),
    ("purple", 1, "purple(\"hi\")"),
    ("cyan", 1, "cyan(\"hi\")"),
    ("window", 2, "window(400, 300)"),
    ("color", 1, "color(\"red\")"),
    ("circle", 3, "circle(200, 150, 20)"),
    ("box", 4, "box(10, 10, 50, 30)"),
    ("line", 4, "line(0, 0, 100, 100)"),
    ("write", 3, "write(10, 10, \"score: 5\")"),
    ("show", 0, "show()"),
    ("key", 1, "key(\"right\")"),
    ("pressed", 1, "pressed left"),
    ("mousex", 0, "mousex()"),
    ("mousey", 0, "mousey()"),
    ("click", 0, "click()"),
    ("rightclick", 0, "rightclick()"),
    ("floor", 1, "floor(2.7)"),
    ("sin", 1, "sin(30)"),
    ("cos", 1, "cos(60)"),
    ("camera", 5, "camera x y z turn look"),
    ("cube", 3, "cube 1 2 3 green"),
    ("now", 0, "now()"),
    ("append", 2, "append(\"log.txt\", \"hello\")"),
    ("readlines", 1, "readlines(\"log.txt\")"),
    ("split", 2, "split(\"a,b\", \",\")"),
    ("replace", 3, "replace(\"hi\", \"h\", \"H\")"),
    ("safe", 1, "safe(name)"),
    ("isnumber", 1, "isnumber(\"42\")"),
    ("listen", 1, "listen(8080)"),
    ("visitor", 0, "visitor()"),
    ("method", 0, "method()"),
    ("posted", 1, "posted(\"email\")"),
    ("reply", 1, "reply(\"hello\")"),
    ("reply_file", 1, "reply_file(\"public/index.html\")"),
    ("notfound", 0, "notfound()"),
    ("dictionary", -1, "dictionary(\"Sam\", 16, \"Alex\", 15)"),
    ("keys", 1, "keys(ages)"),
    ("part", 3, "part(\"hello\", 2, 4)"),
    ("sort", 1, "sort(names)"),
    ("reverse", 1, "reverse(names)"),
    ("join", 2, "join(names, \", \")"),
];
// newer built-in words. If a program already uses one as its own name, its own name wins.
const SOFT: &[(&str, i32, &str)] = &[
    ("min", 2, "min(a, b)"),
    ("max", 2, "max(a, b)"),
    ("power", 2, "power(2, 10)"),
    ("ceiling", 1, "ceiling(2.1)"),
    ("upper", 1, "upper(name)"),
    ("lower", 1, "lower(name)"),
    ("trim", 1, "trim(answer)"),
    ("find", 2, "find(names, \"Sam\")"),
    ("seconds", 0, "seconds()"),
    ("sum", 1, "sum(scores)"),
    ("average", 1, "average(scores)"),
    ("biggest", 1, "biggest(scores)"),
    ("smallest", 1, "smallest(scores)"),
    ("unique", 1, "unique(names)"),
    ("shuffle", 1, "shuffle(cards)"),
    ("fill", 2, "fill(100, 0)"),
    ("clamp", 3, "clamp(health, 0, 100)"),
    ("mix", 3, "mix(10, 20, 0.5)"),
    ("angle", 2, "angle(across, up)"),
    ("clock", 0, "clock()"),
    ("today", 0, "today()"),
    ("timenow", 0, "timenow()"),
    ("say", 1, "say(\"hello\")"),
    ("secret", 1, "secret(12)"),
    ("hash", 1, "hash(\"hello\")"),
    ("seal", 2, "seal(message, key)"),
    ("sealed", 3, "sealed(message, key, mark)"),
    ("lock", 1, "lock(password)"),
    ("unlocks", 2, "unlocks(password, locked)"),
    ("roundbox", 5, "roundbox 10 10 200 80 12 blue"),
    ("starts", 2, "starts(name, \"S\")"),
    ("ends", 2, "ends(file, \".png\")"),
    ("ball", 4, "ball 0 1 5 1 red"),
    ("block", 6, "block 0 0 5 2 1 1 blue"),
    ("cone", 5, "cone 0 0 5 1 2 green"),
    ("tube", 5, "tube 0 0 5 1 2 yellow"),
    ("spin", 2, "spin 45 0"),
    ("light", 3, "light 3 8 0"),
    ("fog", 2, "fog 20 80"),
    ("json", 1, "json(names)"),
    ("dig", 2, "dig(answer, \"player.name\")"),
    ("dig_all", 2, "dig_all(answer, \"players.name\")"),
    ("fetch", 1, "fetch(\"https://example.com\")"),
    ("send", 2, "send(\"https://example.com/scores\", score)"),
    ("env", 1, "env(\"PATH\")"),
    ("args", 0, "args()"),
    ("files", 1, "files(\"photos\")"),
    ("exists", 1, "exists(\"score.txt\")"),
    ("command", 1, "command(\"git status\")"),
    ("serve", -1, "serve 8080"),
    ("share", 1, "share \"public\""),
    ("refuse", 2, "refuse 404 \"No such player\""),
    ("header", 1, "header(\"Authorization\")"),
    ("html", 1, "html(\"<h1>Hi</h1>\")"),
    ("cookie", 1, "cookie(\"visit\")"),
    ("give_cookie", 3, "give_cookie \"visit\", key, 30"),
    ("limit", -1, "limit 5, 60"),
    ("visit", -1, "visit(\"/hello/Sam\")"),
];

// when get "/players/{id}"  ...  end when
#[derive(Clone)]
struct RouteDef {
    func: String,
    method: String,
    path: String,
    kinds: Vec<Option<String>>, // what you said each input is: number, text, yesno, list, or a thing
    in_path: usize,             // the first few inputs come from the address
    line: usize,
}
// turns a `when` line into a function line, and remembers the route
fn route_line(ln: usize, t: &[Tok], n: usize, things: &HashSet<String>) -> R<(Vec<Tok>, RouteDef)> {
    let like = "like: when get \"/hello/{name}\"";
    let method = match t.get(1).and_then(|x| x.id()) {
        Some(m) if ["get", "post", "put", "patch", "delete"].contains(&m) => m.to_string(),
        _ => return Err(dg(ln, "After `when`, write how it's asked: get, post, put, patch or delete.", like).hl("when").stop()),
    };
    let path = match t.get(2) {
        Some(Tok::Str(p)) | Some(Tok::Tpl(p)) => p.clone(),
        _ => return Err(dg(ln, format!("Write the address in quotes after `{}`.", method), like).hl(&method).stop()),
    };
    let mut inside = false;
    let odd = path.chars().any(|c| {
        inside = c == '{' || (inside && c != '}');
        matches!(c, '?' | '#' | '\\' | '"') || (c == ' ' && !inside)
    });
    if !path.starts_with('/') || odd {
        return Err(dg(ln, format!("\"{}\" can't be an address.", path), "it starts with / and has no spaces, like: \"/players/{id}\"").hl(&path).stop());
    }
    let mut names: Vec<String> = Vec::new();
    let mut kinds = Vec::new();
    let is_kind = |k: &str| ["number", "text", "yesno", "list"].contains(&k) || things.contains(k);
    let mut clean = Vec::new();
    for part in path.split('/').skip(1) {
        if !part.contains(['{', '}']) {
            clean.push(part.to_string());
            continue;
        }
        let inner = part.strip_prefix('{').and_then(|x| x.strip_suffix('}')).map(|x| x.split_whitespace().map(|w| w.to_lowercase()).collect::<Vec<_>>());
        let good = |n: &str| !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_') && !n.chars().next().unwrap().is_ascii_digit();
        let (k, n) = match inner.as_deref() {
            Some([n]) if good(n) => (None, n.clone()),
            Some([k, n]) if is_kind(k) && good(n) => (Some(k.clone()), n.clone()),
            _ => return Err(dg(ln, format!("I don't understand `{}` in the address.", part), "put one name in the { }, like: \"/players/{id}\"  or  \"/players/{number id}\"").hl(part).stop()),
        };
        if reserved(&n) {
            return Err(dg(ln, format!("`{}` is a special Lakerek word, so it can't be an input name.", n), format!("pick another name, like: my_{}", n)).hl(&n).stop());
        }
        clean.push(format!("{{{}}}", n));
        names.push(n);
        kinds.push(k);
    }
    let in_path = names.len();
    let mut k = 3;
    while k < t.len() {
        if t[k].is(",") || (t[k].is("=") && k + 1 == t.len()) {
            k += 1;
            continue;
        }
        let Some(w) = t[k].id() else {
            return Err(dg(ln, format!("I didn't expect `{}` here.", t[k].show()), "after the address, write the names of what gets sent, like: when post \"/players\" name, number health").hl(&t[k].show()).stop());
        };
        match t.get(k + 1).and_then(|x| x.id()) {
            Some(n) if is_kind(w) => {
                kinds.push(Some(w.to_string()));
                names.push(n.to_string());
                k += 2;
            }
            _ => {
                // when post "/players" player   -> one player, called player? it needs a name of its own
                if things.contains(w) {
                    return Err(dg(ln, format!("Give this {} a name too.", w), format!("like: when {} \"{}\" {} p", method, path, w)).hl(w).stop());
                }
                kinds.push(None);
                names.push(w.to_string());
                k += 1;
            }
        }
    }
    if let Some(n) = names.iter().enumerate().find(|(i, n)| names[..*i].contains(n)).map(|x| x.1) {
        return Err(dg(ln, format!("`{}` is written twice.", n), "give each input its own name.").hl(n).stop());
    }
    let func = format!("when_{}", n);
    let mut f = vec![Tok::Id("function".into()), Tok::Id(func.clone())];
    f.extend(names.into_iter().map(Tok::Id));
    f.push(Tok::Sym("="));
    Ok((f, RouteDef { func, method: method.to_uppercase(), path: format!("/{}", clean.join("/")), kinds, in_path, line: ln }))
}
// is this value used like a number somewhere?
fn used_as_number(c: &C, mine: &HashMap<String, Ty>, bodies: &[&[St]], is: &dyn Fn(&Expr) -> bool) -> Option<Ty> {
    let mut found = None;
    for b in bodies {
        prove::walk_b(b, &mut |st| if let S::Loop(Some(e), _) = &st.s { if is(e) { found.get_or_insert(Ty::Num); } }, &mut |_, _| {});
        prove::walk_b(b, &mut |_| {}, &mut |e, _| {
            let t = match e {
                Expr::Bin("-" | "*" | "/" | "%" | "<" | ">" | "<=" | ">=", a, b) if is(a) || is(b) => Some(Ty::Num),
                Expr::Bin("+" | "==" | "!=", a, b) => {
                    let other = if is(a) { b } else if is(b) { a } else { return };
                    match &**other {
                        Expr::Num(_) => Some(Ty::Num),
                        Expr::Bool(_) => Some(Ty::Bool),
                        Expr::Str(_) => Some(Ty::Text),
                        Expr::Var(v) => mine.get(v).or_else(|| c.vars.get(v)).copied(),
                        Expr::Dot(_, part, _) => c.things.iter().enumerate().find_map(|(i, t)| t.1.iter().position(|p| *p == part.to_lowercase()).and_then(|k| c.tf[i][k])),
                        _ => None,
                    }
                }
                Expr::Index(_, i) if is(i) => Some(Ty::Num),
                Expr::Not(a) if is(a) => Some(Ty::Bool),
                Expr::Neg(a) if is(a) => Some(Ty::Num),
                Expr::Bin("and" | "or", a, b) if is(a) || is(b) => Some(Ty::Bool),
                Expr::Call(n, a) => match a.iter().position(|x| is(x)) {
                    Some(_) if ["round", "sqrt", "abs", "floor", "ceiling", "min", "max", "power", "random", "wait", "sin", "cos", "whole"].contains(&n.as_str()) => Some(Ty::Num),
                    Some(k) => c.fp.get(n).and_then(|f| f.get(k).copied().flatten()).or_else(|| c.things.iter().position(|t| t.0 == *n).and_then(|t| c.tf[t].get(k).copied().flatten())),
                    None => None,
                },
                _ => None,
            };
            if let Some(t) = t {
                found.get_or_insert(t);
            }
        });
    }
    found
}
// inputs of `when` blocks, and the parts of things that only ever come from outside
fn guess_routes(c: &mut C, routes: &[RouteDef], defs: &[Func], top: &[St]) {
    let mut set: Vec<(String, usize, Ty)> = Vec::new();
    let mut parts: Vec<(usize, usize, Ty)> = Vec::new();
    for r in routes {
        let Some(f) = defs.iter().find(|f| f.name == r.func) else { continue };
        let mine: HashMap<String, Ty> = f.params.iter().chain(&f.locals).zip(&c.fp[&f.name]).filter_map(|(n, t)| t.map(|t| (n.clone(), t))).collect();
        for (i, p) in f.params.iter().enumerate() {
            match c.fp[&f.name][i] {
                None => {
                    let t = used_as_number(c, &mine, &[&f.body], &|e| matches!(e, Expr::Var(n) if n == p)).filter(|t| !matches!(t, Ty::Unit | Ty::Py)).unwrap_or(Ty::Text);
                    set.push((f.name.clone(), i, t));
                }
                Some(Ty::List(E::Unknown)) => {
                    let sum = format!("{:?}", f.body);
                    let num = ["\"*\", Var(\"item\")", "\"+\", Var(\"item\"), Num", "\"-\", Var(\"item\")", "\">\", Var(\"item\")", "\"<\", Var(\"item\")", "\"/\", Var(\"item\")", "\"-\", Index(Var(", "\"*\", Index(Var("].iter().any(|k| sum.contains(k))
                        || used_as_number(c, &mine, &[&f.body], &|e| matches!(e, Expr::Var(n) if n == "item")) == Some(Ty::Num);
                    set.push((f.name.clone(), i, Ty::List(if num { E::Num } else { E::Text })));
                }
                Some(Ty::Thing(ti)) => {
                    for (k, part) in c.things[ti as usize].1.iter().enumerate() {
                        if c.tf[ti as usize][k].is_none() {
                            let bodies: Vec<&[St]> = defs.iter().map(|d| &d.body[..]).chain([top]).collect();
                            let t = used_as_number(c, &mine, &bodies, &|e| matches!(e, Expr::Dot(_, q, None) if q.to_lowercase() == *part)).filter(|t| !matches!(t, Ty::Unit | Ty::Py)).unwrap_or(Ty::Text);
                            parts.push((ti as usize, k, t));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    c.changed |= !set.is_empty() || !parts.is_empty();
    for (f, i, t) in set {
        c.fp.get_mut(&f).unwrap()[i] = Some(t);
    }
    for (t, k, ty) in parts {
        c.tf[t][k] = Some(ty);
    }
}
fn jstr(s: &str) -> String {
    let mut o = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push(' '),
            c => o.push(c),
        }
    }
    o + "\""
}
// a kind of value for the docs page: (JSON schema, example)
fn schema(c: &C, t: Ty, depth: u32) -> (String, String) {
    match t {
        Ty::Num => ("{\"type\":\"number\",\"description\":\"a number\"}".into(), "1".into()),
        Ty::Bool => ("{\"type\":\"boolean\",\"description\":\"true or false\"}".into(), "true".into()),
        Ty::List(e) => {
            let (s, x) = schema(c, elem(e), depth + 1);
            (format!("{{\"type\":\"array\",\"description\":\"a list\",\"items\":{}}}", s), format!("[{}]", x))
        }
        Ty::Dict(e) => {
            let (s, x) = schema(c, elem(e), depth + 1);
            (format!("{{\"type\":\"object\",\"description\":\"a dictionary\",\"additionalProperties\":{}}}", s), format!("{{\"a\":{}}}", x))
        }
        Ty::Thing(i) if depth < 5 => {
            let ps: Vec<(String, (String, String))> = c.things[i as usize].1.iter().zip(&c.tf[i as usize]).map(|(p, t)| (p.clone(), schema(c, t.unwrap_or(Ty::Text), depth + 1))).collect();
            (
                format!("{{\"type\":\"object\",\"title\":{},\"properties\":{{{}}},\"required\":[{}]}}", jstr(&c.things[i as usize].0), ps.iter().map(|(p, s)| format!("{}:{}", jstr(p), s.0)).collect::<Vec<_>>().join(","), ps.iter().map(|p| jstr(&p.0)).collect::<Vec<_>>().join(",")),
                format!("{{{}}}", ps.iter().map(|(p, s)| format!("{}:{}", jstr(p), s.1)).collect::<Vec<_>>().join(",")),
            )
        }
        Ty::Thing(_) => ("{\"type\":\"object\"}".into(), "{}".into()),
        _ => ("{\"type\":\"string\",\"description\":\"text\"}".into(), "\"text\"".into()),
    }
}
// one input that isn't a plain value is the whole message; otherwise inputs are its parts
fn whole_body(r: &RouteDef, tys: &[Ty]) -> bool {
    tys.len() == r.in_path + 1 && matches!(tys[r.in_path], Ty::Thing(_) | Ty::List(_) | Ty::Dict(_))
}
// the code that connects each `when` block to the server, and the docs
fn api_code(c: &C, routes: &[RouteDef], raw: &[String]) -> String {
    let mut out = String::new();
    let mut table = String::new();
    let mut paths: Vec<(String, Vec<String>)> = Vec::new();
    for r in routes {
        let names = &c.fnames[&r.func];
        let tys: Vec<Ty> = c.fp[&r.func][..names.len()].iter().map(|t| t.unwrap()).collect();
        let whole = whole_body(r, &tys);
        let mut lets = String::new();
        let mut give = String::new();
        for (i, (n, t)) in names.iter().zip(&tys).enumerate() {
            lets.push_str(&format!("let a{}: {} = q.{}({:?})?;\n", i, rty(*t), if whole && i == r.in_path { "all" } else { "get" }, n));
            give.push_str(&format!(", a{}", i));
        }
        let kind = if c.contracts.contains(&r.func) { "c" } else { "f" };
        let ret = c.fr[&r.func].unwrap_or(Ty::Unit);
        let end = match ret {
            Ty::Unit => format!("{}_{}(g{});\nOk(Out {{ code: 200, kind: \"application/json; charset=utf-8\".into(), body: b\"{{\\\"ok\\\":true}}\".to_vec() }})", kind, rid(&r.func), give),
            Ty::Text => format!("let r = {}_{}(g{});\nOk(r.reply())", kind, rid(&r.func), give),
            _ => format!("let r = {}_{}(g{});\nOk(AsJson(&r).reply())", kind, rid(&r.func), give),
        };
        out.push_str(&format!("fn h_{}(g: &mut G, q: &ApiIn) -> Result<Out, String> {{\n{}{}\n}}\n", rid(&r.func), lets, end));
        table.push_str(&format!("    Route {{ method: {:?}, path: {:?}, run: h_{} }},\n", r.method, r.path, rid(&r.func)));
        // the docs: the comment right above a `when` says what it's for
        let above = r.line.checked_sub(2).and_then(|k| raw.get(k)).map(|l| l.trim()).filter(|l| l.starts_with('#')).map(|l| l.trim_start_matches('#').trim().to_string()).unwrap_or_default();
        let sends = r.method != "GET" && r.method != "DELETE";
        let mut ps = Vec::new();
        for (i, (n, t)) in names.iter().zip(&tys).enumerate() {
            if i < r.in_path || !sends {
                ps.push(format!("{{\"name\":{},\"in\":\"{}\",\"required\":true,\"schema\":{}}}", jstr(n), if i < r.in_path { "path" } else { "query" }, schema(c, *t, 0).0));
            }
        }
        let mut body = String::new();
        if sends && names.len() > r.in_path {
            let rest: Vec<(&String, (String, String))> = names.iter().zip(&tys).skip(r.in_path).map(|(n, t)| (n, schema(c, *t, 0))).collect();
            let (s, x) = if whole {
                rest[0].1.clone()
            } else {
                (
                    format!("{{\"type\":\"object\",\"properties\":{{{}}},\"required\":[{}]}}", rest.iter().map(|(n, s)| format!("{}:{}", jstr(n), s.0)).collect::<Vec<_>>().join(","), rest.iter().map(|(n, _)| jstr(n)).collect::<Vec<_>>().join(",")),
                    format!("{{{}}}", rest.iter().map(|(n, s)| format!("{}:{}", jstr(n), s.1)).collect::<Vec<_>>().join(",")),
                )
            };
            body = format!(",\"requestBody\":{{\"required\":true,\"content\":{{\"application/json\":{{\"schema\":{},\"example\":{}}}}}}}", s, x);
        }
        let ans = match ret {
            Ty::Text => "\"text/plain\":{\"schema\":{\"type\":\"string\"}}".to_string(),
            t => format!("\"application/json\":{{\"schema\":{}}}", if t == Ty::Unit { "{\"type\":\"object\"}".to_string() } else { schema(c, t, 0).0 }),
        };
        let one = format!("\"{}\":{{\"summary\":{},\"parameters\":[{}]{},\"responses\":{{\"200\":{{\"description\":\"it worked\",\"content\":{{{}}}}}}}}}", r.method.to_lowercase(), jstr(&above), ps.join(","), body, ans);
        match paths.iter_mut().find(|p| p.0 == r.path) {
            Some(p) => p.1.push(one),
            None => paths.push((r.path.clone(), vec![one])),
        }
    }
    let spec = format!("{{\"openapi\":\"3.1.0\",\"info\":{{\"title\":\"Lakerek API\",\"version\":\"1\"}},\"paths\":{{{}}}}}", paths.iter().map(|(p, v)| format!("{}:{{{}}}", jstr(p), v.join(","))).collect::<Vec<_>>().join(","));
    out.push_str(&format!("static API: &[Route] = &[\n{}];\nstatic API_SPEC: &str = {:?};\nstatic API_DOCS: &str = {:?};\n", table, spec, API_DOCS));
    out
}
// only there after  import "proof"
const PROOF_WORDS: &[&str] = &["needs", "promise", "always", "prove", "shrinks", "every", "some"];
const PROOF_BUILTINS: &[(&str, i32, &str)] = &[("whole", 1, "whole(n)"), ("before", 1, "before(hero.health)")];
thread_local! {
    static PROOF_ON: std::cell::Cell<bool> = std::cell::Cell::new(false);
    static PAGE_ON: std::cell::Cell<bool> = std::cell::Cell::new(false); // the program has a `page`
    static BROWSER_ON: std::cell::Cell<bool> = std::cell::Cell::new(false); // it uses words only a browser has
    static SHADOW: std::cell::RefCell<HashSet<String>> = std::cell::RefCell::new(HashSet::new());
    static PROOF_IN: std::cell::RefCell<Option<prove::Input>> = std::cell::RefCell::new(None);
    static GRADES: std::cell::RefCell<HashMap<String, bool>> = std::cell::RefCell::new(HashMap::new());
    static REPORT: std::cell::RefCell<Option<prove::Report>> = std::cell::RefCell::new(None);
}
thread_local! {
    static LIB: std::cell::RefCell<LibIn> = std::cell::RefCell::new(LibIn::default());
}
// the words from more.lak that this program uses
#[derive(Default)]
struct LibIn {
    from: usize,                           // their lines come after this one
    lines: Vec<(usize, String)>,           // where each one starts
    texty: HashMap<String, Vec<bool>>,     // which inputs are turned into text first
}
struct LibWord {
    name: String,
    like: String, // empty for the helpers
    code: Vec<&'static str>,
}
fn lib_words() -> &'static [LibWord] {
    static L: std::sync::OnceLock<Vec<LibWord>> = std::sync::OnceLock::new();
    L.get_or_init(|| {
        let mut out: Vec<LibWord> = Vec::new();
        let (mut like, mut on) = (String::new(), false);
        for l in include_str!("more.lak").lines() {
            if let Some(x) = l.strip_prefix("#like ") {
                like = x.trim().to_string();
            } else if let Some(x) = l.strip_prefix("function ") {
                out.push(LibWord { name: x.split(' ').next().unwrap().to_string(), like: std::mem::take(&mut like), code: vec![l] });
                on = true;
            } else if on {
                out.last_mut().unwrap().code.push(l);
                on = l != "end function";
            }
        }
        out
    })
}
fn lib_names() -> impl Iterator<Item = &'static str> {
    lib_words().iter().filter(|w| !w.like.is_empty()).map(|w| w.name.as_str())
}
fn lib_like(n: &str) -> Option<String> {
    let on = LIB.with(|l| l.borrow().texty.contains_key(n));
    lib_words().iter().find(|w| on && w.name == n && !w.like.is_empty()).map(|w| w.like.clone())
}
// every word on a line that isn't a part of something (hero.sign), with the ones inside "{ }"
fn free_words(t: &[Tok], out: &mut Vec<String>) {
    for (i, x) in t.iter().enumerate() {
        match x {
            Tok::Id(n) if i == 0 || !t[i - 1].is(".") => out.push(n.to_lowercase()),
            Tok::Tpl(s) => {
                for (k, _) in s.match_indices('{') {
                    let inner = &s[k + 1..];
                    let inner = &inner[..inner.find('}').unwrap_or(0)];
                    if let Ok(t) = lex(inner, 0) {
                        free_words(&t, out);
                    }
                }
            }
            _ => {}
        }
    }
}
// puts the words this program uses, and hasn't made itself, after its last line
fn add_lib(lines: &mut Vec<(usize, Vec<Tok>)>) -> R<()> {
    let mut own: HashSet<String> = HashSet::new();
    let mut used: Vec<String> = Vec::new();
    for (_, t) in lines.iter() {
        free_words(t, &mut used);
        let first = t.first().and_then(|x| x.id()).unwrap_or("");
        let names: Vec<&Tok> = match first {
            "function" if t.get(2).map_or(false, |x| x.is(".")) => t.iter().skip(4).take_while(|x| !x.is("=")).collect(),
            "function" => t.iter().skip(1).take_while(|x| !x.is("=")).collect(),
            "import" => t.last().into_iter().collect(),
            "thing" | "fixed" => t.get(1).into_iter().collect(),
            "loop" if t.get(2).and_then(|x| x.id()) == Some("in") => t.get(1).into_iter().collect(),
            "input" | "checkbox" | "slider" | "choose" if page_on() => t.get(1).into_iter().collect(),
            _ if t.get(1).map_or(false, |x| x.is("=")) => t.first().into_iter().collect(),
            _ => vec![],
        };
        own.extend(names.iter().filter_map(|x| x.id()).map(|n| n.to_lowercase()));
    }
    let from = lines.len();
    let mut lib = LibIn { from, ..Default::default() };
    let mut want: Vec<bool> = lib_words().iter().map(|_| false).collect();
    let mut todo: Vec<String> = used.into_iter().filter(|n| !own.contains(n) && !reserved(n) && !n.starts_with("lw_")).collect();
    while let Some(n) = todo.pop() {
        if let Some(k) = lib_words().iter().position(|w| w.name == n).filter(|k| !want[*k]) {
            want[k] = true;
            for l in &lib_words()[k].code {
                free_words(&lex(l, 0)?, &mut todo);
            }
        }
    }
    for (w, _) in lib_words().iter().zip(&want).filter(|x| *x.1) {
        lib.lines.push((lines.len() + 1, w.name.clone()));
        let inputs = w.code[0].split(' ').skip(2).take_while(|x| *x != "=").map(|x| x.starts_with("lt_")).collect();
        lib.texty.insert(w.name.clone(), inputs);
        for l in &w.code {
            let ln = lines.len() + 1;
            lines.push((ln, lex(l, ln)?));
        }
    }
    LIB.with(|l| *l.borrow_mut() = lib);
    Ok(())
}
// a mistake found inside one of those words is really about the line that used it
fn lib_mistake(d: Diag, src: &str) -> Diag {
    let Some(name) = LIB.with(|l| {
        let l = l.borrow();
        if d.line <= l.from { None } else { l.lines.iter().rev().find(|x| x.0 <= d.line).map(|x| x.1.clone()) }
    }) else { return d };
    let mut hit: Option<(usize, String)> = None;
    for (i, l) in src.lines().enumerate() {
        let mut w = Vec::new();
        free_words(&lex(l, i + 1).unwrap_or_default(), &mut w);
        if let Some(n) = w.into_iter().find(|n| *n == name || (name.starts_with("lw_") && lib_like(n).is_some())) {
            hit = Some((i + 1, n));
            break;
        }
    }
    let Some((line, n)) = hit else { return d };
    dg(line, format!("`{}` can't work with what it's given here.", n), format!("use it like: {}", lib_like(&n).unwrap_or(n.clone()))).hl(&n)
}
fn proof_on() -> bool {
    PROOF_ON.with(|p| p.get())
}
fn page_on() -> bool {
    PAGE_ON.with(|p| p.get())
}
fn game_list() -> &'static [(&'static str, i32, &'static str)] {
    static L: std::sync::OnceLock<Vec<(&'static str, i32, &'static str)>> = std::sync::OnceLock::new();
    L.get_or_init(|| GAME.iter().map(|g| (g.0, if g.1.chars().any(|c| c.is_uppercase()) { -1 } else { g.1.len() as i32 }, g.3)).collect())
}
fn browser_on() -> bool {
    BROWSER_ON.with(|p| p.get())
}
fn all_builtins() -> impl Iterator<Item = &'static (&'static str, i32, &'static str)> {
    let on = proof_on();
    BUILTINS.iter().chain(SOFT.iter().chain(game_list()).filter(|b| !SHADOW.with(|s| s.borrow().contains(b.0)))).chain(PROOF_BUILTINS.iter().filter(move |_| on))
}
const KEYWORDS: &[&str] = &[
    "if", "else", "end", "loop", "loopend", "function", "return", "and", "or", "not",
    "true", "false", "yes", "no", "import", "as", "has",
    "check", "is", "otherwise", "fixed", "thing", "try", "pause", "start", "expect",
];

fn builtin(n: &str) -> Option<i32> {
    all_builtins().find(|b| b.0 == n).map(|b| b.1)
}
fn example(n: &str) -> String {
    all_builtins().find(|b| b.0 == n).map_or(String::new(), |b| b.2.to_string())
}
fn reserved(n: &str) -> bool {
    KEYWORDS.contains(&n) || builtin(n).is_some() || (proof_on() && PROOF_WORDS.contains(&n))
}

// ----------------------------------------------------------------- expression parser

struct EP<'a> {
    t: &'a [Tok],
    p: usize,
    ln: usize,
    funcs: &'a HashMap<String, usize>,
    imports: &'a HashSet<String>, // imported names win over built-in words
    juxt: usize,                  // >0 while reading inputs written without brackets
    split: bool,                  // ... where  2 -1  is two numbers
    known: &'a HashSet<String>,   // every variable name in the program
}

fn b(e: Expr) -> Box<Expr> {
    Box::new(e)
}

impl<'a> EP<'a> {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.p)
    }
    fn sym(&mut self, s: &str) -> bool {
        if self.peek().map_or(false, |t| t.is(s)) {
            self.p += 1;
            true
        } else {
            false
        }
    }
    fn kw(&mut self, k: &str) -> bool {
        if self.peek().and_then(|t| t.id()) == Some(k) {
            self.p += 1;
            true
        } else {
            false
        }
    }
    fn at_stop(&self) -> bool {
        match self.peek() {
            None => true,
            Some(t) => t.is(")") || t.is("]") || t.is(",") || (t.id() == Some("then") && !self.known.contains("then")) || (t.id() == Some("between") && self.has_between()),
        }
    }

    fn expr(&mut self) -> R<Expr> {
        let mut l = self.and()?;
        while self.kw("or") {
            let r = self.and()?;
            l = Expr::Bin("or", b(l), b(r));
        }
        Ok(l)
    }
    fn and(&mut self) -> R<Expr> {
        let mut l = self.not()?;
        while self.kw("and") {
            let r = self.not()?;
            l = Expr::Bin("and", b(l), b(r));
        }
        Ok(l)
    }
    fn not(&mut self) -> R<Expr> {
        if self.kw("not") {
            Ok(Expr::Not(b(self.not()?)))
        } else {
            self.cmp()
        }
    }
    fn cmp_op(&mut self) -> Option<&'static str> {
        if self.kw("has") {
            return Some("has");
        }
        for (s, op) in [("<=", "<="), (">=", ">="), ("==", "=="), ("!=", "!="), ("<", "<"), (">", ">"), ("=", "==")] {
            if self.sym(s) {
                return Some(op);
            }
        }
        None
    }
    fn has_between(&self) -> bool {
        self.funcs.get("between") == Some(&3)
    }
    fn soft_kw(&mut self, w: &str) -> bool {
        !self.known.contains(w) && self.kw(w)
    }
    fn cmp(&mut self) -> R<Expr> {
        let l = self.add()?;
        if self.has_between() && self.soft_kw("between") {
            let low = self.add()?;
            if !self.kw("and") {
                return Err(dg(self.ln, "`between` needs two numbers with `and` in the middle.", "like: if age between 13 and 19").hl("between"));
            }
            return Ok(Expr::Call("between".into(), vec![l, low, self.add()?]));
        }
        if let Some(op) = self.cmp_op() {
            let r = self.add()?;
            if self.cmp_op().is_some() {
                return Err(dg(self.ln, "Only compare two things at a time.", "join checks with `and`, like: age > 12 and age < 20"));
            }
            return Ok(Expr::Bin(op, b(l), b(r)));
        }
        Ok(l)
    }
    fn add(&mut self) -> R<Expr> {
        let mut l = self.mul()?;
        loop {
            if self.sym("+") {
                l = Expr::Bin("+", b(l), b(self.mul()?));
            } else if self.split && self.juxt > 0 && matches!(self.peek(), Some(Tok::Sym("-n"))) {
                return Ok(l);
            } else if self.sym("-") {
                l = Expr::Bin("-", b(l), b(self.mul()?));
            } else {
                return Ok(l);
            }
        }
    }
    fn mul(&mut self) -> R<Expr> {
        let mut l = self.unary()?;
        loop {
            let op = if self.sym("*") { "*" } else if self.sym("/") { "/" } else if self.sym("%") { "%" } else { return Ok(l) };
            l = Expr::Bin(op, b(l), b(self.unary()?));
        }
    }
    fn unary(&mut self) -> R<Expr> {
        if self.sym("-") {
            return Ok(Expr::Neg(b(self.unary()?)));
        }
        let mut e = self.primary()?;
        loop {
            // split(line, ",")[2]
            if self.sym("[i") {
                let saved = std::mem::replace(&mut self.juxt, 0);
                let i = self.expr();
                self.juxt = saved;
                let i = i?;
                if !self.sym("]") {
                    return Err(dg(self.ln, "A `[` is never closed.", "add a `]` after the number.").hl("["));
                }
                e = Expr::Index(b(e), b(i));
                continue;
            }
            if !self.sym(".") {
                break;
            }
            let name = match self.peek() {
                Some(Tok::Id(n)) => n.clone(),
                _ => return Err(dg(self.ln, "Write a name after the dot.", "like: math.sqrt(16)").hl(".")),
            };
            self.p += 1;
            let low = name.to_lowercase();
            let arity = self.funcs.iter().find(|(k, _)| k.contains('.') && k.ends_with(&format!(".{}", low))).map(|(_, a)| *a - 1);
            let args = if self.sym("(") {
                Some(self.args(&name)?)
            } else if let Some(n) = arity {
                // a thing's function: hero.hit 10
                let mut a = Vec::new();
                if n >= 2 {
                    self.juxt += 1;
                }
                for i in 0..n {
                    if self.at_stop() && !self.peek().map_or(false, |t| t.is(",")) {
                        break;
                    }
                    if i > 0 {
                        self.sym(",");
                    }
                    let x = self.unary();
                    if x.is_err() && n >= 2 {
                        self.juxt -= 1;
                    }
                    a.push(x?);
                }
                if n >= 2 {
                    self.juxt -= 1;
                }
                Some(a)
            } else {
                None
            };
            e = Expr::Dot(b(e), name, args);
        }
        Ok(e)
    }
    // inputs inside ( ), after the ( was read
    fn args(&mut self, n: &str) -> R<Vec<Expr>> {
        let saved = std::mem::replace(&mut self.juxt, 0);
        let r = self.args_in(n);
        self.juxt = saved;
        r
    }
    fn args_in(&mut self, n: &str) -> R<Vec<Expr>> {
        let mut args = Vec::new();
        if self.sym(")") {
            return Ok(args);
        }
        loop {
            args.push(self.expr()?);
            if self.sym(")") {
                return Ok(args);
            }
            if !self.sym(",") {
                return Err(match self.peek() {
                    None => dg(self.ln, format!("The `(` after `{}` is missing its closing `)`.", n), "add `)` at the end."),
                    Some(t) => dg(self.ln, format!("Inside `{}(...)` I didn't expect `{}`.", n, t.show()), "put commas between the inputs, like: random(1, 10)").hl(&t.show()),
                });
            }
        }
    }
    fn primary(&mut self) -> R<Expr> {
        let t = match self.peek() {
            None => return Err(dg(self.ln, "This line stops too early: something is missing at the end.", "finish it, like: age < 12   or   \"hello\"")),
            Some(t) => t.clone(),
        };
        self.p += 1;
        match t {
            Tok::Num(v) => Ok(Expr::Num(v)),
            Tok::Str(s) => Ok(Expr::Str(s)),
            Tok::Tpl(s) => self.template(&s),
            // [4, 8, 2]  is the same as  list(4, 8, 2)
            Tok::Sym("[") => {
                let saved = std::mem::replace(&mut self.juxt, 0);
                let mut args = Vec::new();
                while !self.peek().map_or(true, |t| t.is("]")) {
                    args.push(self.expr()?);
                    if !self.sym(",") {
                        break;
                    }
                }
                self.juxt = saved;
                if !self.sym("]") {
                    return Err(dg(self.ln, "A `[` is missing its closing `]`.", "a list looks like: [4, 8, 2]").hl("["));
                }
                Ok(Expr::Call("list".into(), args))
            }
            Tok::Sym("(") => {
                let saved = std::mem::replace(&mut self.juxt, 0);
                let e = self.expr()?;
                self.juxt = saved;
                if !self.sym(")") {
                    return Err(dg(self.ln, "A `(` is missing its closing `)`.", "add `)` where the bracket should end.").hl("("));
                }
                Ok(e)
            }
            Tok::Id(n) => match n.as_str() {
                "true" | "yes" => Ok(Expr::Bool(true)),
                "false" | "no" => Ok(Expr::Bool(false)),
                // every nums, item > 0   /   some(nums, item = 3)
                "every" | "some" if proof_on() => {
                    let how = || dg(self.ln, format!("Write `{}`, then a list (or how many), a comma, and a check.", n), format!("like: {} nums, item > 0", n)).hl(&n);
                    let how = how();
                    let br = self.sym("(");
                    let saved = std::mem::replace(&mut self.juxt, 0);
                    let over = self.add()?;
                    if !self.sym(",") {
                        return Err(how);
                    }
                    let check = self.expr()?;
                    self.juxt = saved;
                    if br && !self.sym(")") {
                        return Err(dg(self.ln, format!("The `(` after `{}` is missing its closing `)`.", n), "add `)` where the check ends.").hl(&n));
                    }
                    Ok(Expr::Quant(n == "every", b(over), b(check)))
                }
                // size = if big then 10 else 5
                "if" => {
                    let how = |ln| dg(ln, "An `if` inside a line needs `then` and `else`.", "like: size = if big then 10 else 5").hl("if");
                    let saved = std::mem::replace(&mut self.juxt, 0);
                    let c = self.expr()?;
                    self.sym(",");
                    if !self.soft_kw("then") {
                        return Err(how(self.ln));
                    }
                    let a = self.expr()?;
                    self.sym(",");
                    if !self.kw("else") {
                        return Err(how(self.ln));
                    }
                    let z = self.expr()?;
                    self.juxt = saved;
                    Ok(Expr::Call("either__".into(), vec![c, a, z]))
                }
                _ if self.imports.contains(&n) => Ok(Expr::Var(n)),
                _ if builtin(&n).is_some() || self.funcs.contains_key(&n) => self.call(n),
                _ if KEYWORDS.contains(&n.as_str()) => Err(dg(self.ln, format!("`{}` can't go here.", n), "check the order of the words on this line.").hl(&n)),
                // the start of a new line inside some text
                "newline" if !self.known.contains("newline") => Ok(Expr::Str("\n".into())),
                _ => {
                    if self.sym("[i") {
                        let saved = std::mem::replace(&mut self.juxt, 0);
                        let i = self.expr()?;
                        self.juxt = saved;
                        if !self.sym("]") {
                            return Err(dg(self.ln, "A `[` is missing its closing `]`.", format!("like: {}[2]", n)).hl("["));
                        }
                        return Ok(Expr::Index(b(Expr::Var(n)), b(i)));
                    }
                    // names (i + 1)  -> a place worked out in brackets
                    if self.juxt == 0 && self.known.contains(&n) && self.peek().map_or(false, |t| t.is("(")) {
                        let i = self.primary()?;
                        return Ok(Expr::Index(b(Expr::Var(n)), b(i)));
                    }
                    if self.peek().map_or(false, |t| t.is("(")) {
                        let names: Vec<&str> = all_builtins().map(|b| b.0).chain(self.funcs.keys().map(|s| s.as_str())).chain(lib_names().map(|s| -> &str { s })).collect();
                        let d = dg(self.ln, format!("I don't know a word called `{}`.", n), "");
                        return Err(match suggest(&n, names.into_iter()) {
                            Some(s) => Diag { fix: format!("did you mean `{}`?", s), ..d }.hl(&n).swap(&s),
                            None => Diag { fix: format!("make it first, like: function {} =", n), ..d }.hl(&n),
                        });
                    }
                    // names 2  /  names count  -> one thing out of a list
                    let idx = match self.peek() {
                        Some(Tok::Num(_)) | Some(Tok::Str(_)) => self.juxt == 0,
                        Some(Tok::Id(x)) => self.juxt == 0 && !KEYWORDS.contains(&x.as_str()) && !matches!(x.as_str(), "to" | "from") && (!matches!(x.as_str(), "then" | "between") || self.known.contains(x)),
                        _ => false,
                    };
                    if idx {
                        let i = self.unary()?;
                        return Ok(Expr::Index(b(Expr::Var(n)), b(i)));
                    }
                    Ok(Expr::Var(n))
                }
            },
            other => {
                let s = other.show();
                Err(dg(self.ln, format!("I didn't expect `{}` here.", s), "check this part of the line for a typo.").hl(&s))
            }
        }
    }
    // "score: {score}"  ->  "score: " + text(score). A { } that isn't a value stays as it is.
    fn template(&mut self, s: &str) -> R<Expr> {
        let mut parts: Vec<Expr> = Vec::new();
        let mut lit = String::new();
        let mut rest = s;
        while let Some(a) = rest.find('{') {
            let Some(len) = rest[a..].find('}') else { break };
            let inner = &rest[a + 1..a + len];
            let parsed = lex(inner, self.ln).ok().filter(|t| !t.is_empty()).and_then(|t| {
                let mut ep = EP { t: &t, p: 0, ln: self.ln, funcs: self.funcs, imports: self.imports, juxt: 0, split: false, known: self.known };
                match ep.expr() {
                    Ok(e) if ep.p == t.len() => Some(e),
                    _ => None,
                }
            });
            lit.push_str(&rest[..a]);
            match parsed {
                Some(e) => {
                    if !lit.is_empty() {
                        parts.push(Expr::Str(std::mem::take(&mut lit)));
                    }
                    parts.push(Expr::Call("text".into(), vec![e]));
                }
                None => lit.push_str(&rest[a..a + len + 1]),
            }
            rest = &rest[a + len + 1..];
        }
        lit.push_str(rest);
        if !lit.is_empty() || parts.is_empty() {
            parts.push(Expr::Str(lit));
        }
        let mut it = parts.into_iter();
        let first = it.next().unwrap();
        Ok(it.fold(first, |acc, p| Expr::Bin("+", b(acc), b(p))))
    }
    fn call(&mut self, n: String) -> R<Expr> {
        let arity = builtin(&n).unwrap_or_else(|| self.funcs[&n] as i32);
        let mut args = Vec::new();
        // pressed left  /  pressed space  /  pressed a
        if (n == "pressed" || n == "tapped") && !self.peek().map_or(false, |t| t.is("(")) {
            let k = match self.peek() {
                Some(Tok::Id(k)) => k.clone(),
                Some(Tok::Str(k)) => k.clone(),
                Some(Tok::Num(v)) => format!("{}", v),
                _ => return Err(dg(self.ln, "Write which key after `pressed`.", "like: if pressed left, x = x - 5").hl("pressed")),
            };
            let named = ["left", "right", "up", "down", "space", "enter", "escape", "shift", "tab", "ctrl", "alt", "backspace", "click", "rightclick", "middleclick"];
            let one_char = k.chars().count() == 1 && k.chars().all(|c| c.is_ascii_alphanumeric());
            if !one_char && !named.contains(&k.to_lowercase().as_str()) {
                let d = dg(self.ln, format!("`{}` isn't a key I know.", k), "use a letter, a digit, or: left, right, up, down, space, enter, escape, shift").hl(&k);
                return Err(match suggest(&k, named.iter().copied()) {
                    Some(s) => d.swap(&s),
                    None => d,
                });
            }
            self.p += 1;
            return Ok(Expr::Call(n, vec![Expr::Str(k)]));
        }
        if n == "together" {
            let bad = |ln: usize| dg(ln, "`together` needs one of your functions, then a list.", "like: results = together(square, numbers)").hl("together");
            let br = self.sym("(");
            let f = match self.peek() {
                Some(Tok::Id(f)) if self.funcs.contains_key(&f.to_lowercase()) => f.to_lowercase(),
                _ => return Err(bad(self.ln)),
            };
            self.p += 1;
            if !self.sym(",") {
                return Err(bad(self.ln));
            }
            let list = self.expr()?;
            if br && !self.sym(")") {
                return Err(dg(self.ln, "A `(` is never closed.", "add a `)` at the end.").hl("together"));
            }
            return Ok(Expr::Call(n, vec![Expr::Str(f), list]));
        }
        let draw = shape_arity(&n).is_some() || ["window", "camera", "spin", "light", "fog"].contains(&n.as_str());
        let bracketed = self.peek().map_or(false, |t| t.is("("));
        if self.sym("(") {
            args = self.args(&n)?;
        } else if arity < 0 {
            while !self.at_stop() {
                args.push(self.expr()?);
                if !self.sym(",") {
                    break;
                }
            }
        } else {
            let space = ["camera", "spin", "light", "ball", "block", "cone", "tube"].contains(&n.as_str());
            // a shape's inputs read the old way (2 -1 is a sum), unless that leaves too few of them
            if draw && !space && arity >= 2 {
                let (p, j) = (self.p, self.juxt);
                self.juxt += 1;
                let mut k = 0;
                while k < arity && !self.at_stop() && self.add().is_ok() {
                    k += 1;
                    self.sym(",");
                }
                (self.p, self.juxt) = (p, j);
                self.split = k < arity;
            }
            let was = self.split;
            self.split |= space;
            // these start a line and give nothing back, so the rest of the line is their last input:  refuse 400 "Too many: " + n
            let whole = self.p == 1 && ["refuse", "share", "say"].contains(&n.as_str());
            if arity >= 2 {
                self.juxt += 1;
            }
            for i in 0..arity {
                if (n == "ask" || n == "input" || n == "int.input" || i > 0) && self.at_stop() && !self.peek().map_or(false, |t| t.is(",")) {
                    break;
                }
                if i > 0 {
                    self.sym(",");
                }
                let a = if draw {
                    self.add()
                } else if whole && i + 1 == arity {
                    let j = std::mem::replace(&mut self.juxt, 0);
                    let a = self.expr();
                    self.juxt = j;
                    a
                } else {
                    self.unary()
                };
                if a.is_err() && arity >= 2 {
                    self.juxt -= 1;
                }
                args.push(a?);
            }
            if arity >= 2 {
                self.juxt -= 1;
            }
            self.split = was && space;
        }
        // the colour at the end of a shape: circle 200 100 20 yellow
        if !bracketed && shape_arity(&n) == Some(args.len()) {
            if self.peek().map_or(false, |x| x.is(",")) && matches!(self.t.get(self.p + 1), Some(Tok::Str(_))) | self.t.get(self.p + 1).and_then(|x| x.id()).map_or(false, |c| COLOURS.contains(&c)) {
                self.p += 1;
            }
            match self.peek() {
                Some(Tok::Id(c)) if COLOURS.contains(&c.as_str()) => {
                    args.push(Expr::Str(c.clone()));
                    self.p += 1;
                }
                Some(Tok::Str(c)) => {
                    args.push(Expr::Str(c.clone()));
                    self.p += 1;
                }
                Some(Tok::Id(c)) if args.len() > 0 => {
                    let c = c.clone();
                    let d = dg(self.ln, format!("`{}` isn't a colour I know.", c), "use one of: red, green, blue, yellow, orange, purple, pink, white, black, gray, cyan, brown").hl(&c);
                    return Err(match suggest(&c, COLOURS.iter().copied()) {
                        Some(s) => d.swap(&s),
                        None => d,
                    });
                }
                _ => {}
            }
        }
        if !bracketed && n == "window" && args.len() == 2 {
            if let Some(Tok::Str(t)) = self.peek() {
                args.push(Expr::Str(t.clone()));
                self.p += 1;
            }
        }
        let ok = match arity {
            -1 => true,
            _ if n == "ask" || n == "input" || n == "int.input" => args.len() <= 1,
            _ if n == "round" => args.len() == 1 || args.len() == 2, // round(price, 2)
            _ if n == "window" => args.len() == 2 || args.len() == 3,
            _ if shape_arity(&n).is_some() => args.len() == arity as usize || args.len() == arity as usize + 1,
            a => args.len() == a as usize,
        };
        if !ok {
            let want = if arity == 1 { "1 input".to_string() } else { format!("{} inputs", arity) };
            let fix = if let Some(l) = lib_like(&n) { format!("write it like: {}", l) } else if builtin(&n).is_some() { format!("write it like: {}", example(&n)) } else { format!("give it {}.", want) };
            return Err(dg(self.ln, format!("`{}` needs {} but got {}.", n, want, args.len()), fix).hl(&n));
        }
        // pad(7, 3): some easy words take anything, and turn it into text
        LIB.with(|l| {
            if let Some(f) = l.borrow().texty.get(&n) {
                for (a, _) in args.iter_mut().zip(f).filter(|x| *x.1) {
                    if !matches!(a, Expr::Str(_)) {
                        *a = Expr::Call("text".into(), vec![std::mem::replace(a, Expr::Num(0.0))]);
                    }
                }
            }
        });
        Ok(Expr::Call(n, args))
    }
}

// ----------------------------------------------------------------- statement parser

enum End {
    Eof,
    End(Option<String>, usize),
    Else(Option<Expr>, usize),
    Case(Option<Vec<Expr>>, Option<S>, usize), // is ... / otherwise (None)
    Fails(usize),                              // if it fails
}

struct P {
    lines: Vec<(usize, Vec<Tok>)>,
    i: usize,
    funcs: HashMap<String, usize>,
    known: HashSet<String>,
    imports: HashSet<String>,
    defs: Vec<Func>,
    depth: usize,
    loops: usize,
    in_func: bool,
    timers: Vec<St>, // `every 2 seconds`: when each one starts counting
    fixed: HashMap<String, usize>,           // name -> the line that fixes it
    things: HashMap<String, Vec<String>>,    // thing name -> its parts
}

fn never_ends(what: &str, ln: usize) -> Diag {
    dg(ln, format!("This `{}` never ends.", what), format!("add a line with  end {}  after the lines that belong to it.", what)).hl(what).stop()
}
fn wrong_end(w: &str, what: &str, l: usize, ln: usize) -> Diag {
    dg(l, format!("`end {}` doesn't match the `{}` on line {}.", w, what, ln), format!("write  end {}", what)).hl(&format!("end {}", w)).swap(&format!("end {}", what)).stop()
}
fn stray_part(e: &End) -> Diag {
    match e {
        End::Case(Some(_), _, l) => dg(*l, "`is` only works inside a `check` block.", "like:  check day   then   is 1, print(\"monday\")   then   end check").hl("is"),
        End::Case(None, _, l) => dg(*l, "`otherwise` only works inside a `check` block.", "put it after the  is  lines of a check.").hl("otherwise"),
        End::Fails(l) => dg(*l, "`if it fails` only works inside a `try` block.", "like:  try   then the lines   then   if it fails   then   end try").hl("if").stop(),
        _ => dg(0, "", ""),
    }
}
// return, or loopend outside a loop of its own, can't jump out of a try block
fn bad_jump(b: &[St], in_loop: bool) -> Option<(usize, &'static str)> {
    for st in b {
        let r = match &st.s {
            S::Return(_) => Some((st.line, "return")),
            S::Break(_) if !in_loop => Some((st.line, "loopend")),
            S::Skip(_) if !in_loop => Some((st.line, "skip")),
            S::If(arms, els) => arms.iter().find_map(|a| bad_jump(&a.2, in_loop)).or_else(|| els.as_ref().and_then(|e| bad_jump(e, in_loop))),
            S::Loop(_, body) => bad_jump(body, true),
            S::Ui(_, body) => bad_jump(body, false),
            S::Try(a, c) => bad_jump(a, in_loop).or_else(|| bad_jump(c, in_loop)),
            _ => None,
        };
        if r.is_some() {
            return r;
        }
    }
    None
}
// needs / promise go at the top of a function, always at the top of a loop
fn misplaced(b: &[St], place: u8) -> R<()> {
    let mut top = true;
    for st in b {
        let bad = |w: &str, at: &str, ex: &str| Err(dg(st.line, format!("`{}` goes at the top of {}, before the other lines.", w, at), format!("move it up, like:\n      {}", ex)).hl(w));
        match &st.s {
            S::Needs(_) if place != 0 || !top => return bad("needs", "a function", "function half n =\n        needs n > 0"),
            S::Promise(_) if place != 0 || !top => return bad("promise", "a function", "function half n =\n        promise result * 2 = n"),
            S::Always(_) if place != 1 || !top => return bad("always", "a loop", "loop n\n        always total >= 0"),
            S::Shrinks(_) if place == 2 || !top => return bad("shrinks", "a function or a loop", "loop\n        shrinks n - i"),
            S::Needs(_) | S::Promise(_) | S::Always(_) | S::Shrinks(_) => {}
            s => {
                top = false;
                match s {
                    S::If(arms, els) => {
                        for a in arms {
                            misplaced(&a.2, 2)?;
                        }
                        if let Some(e) = els {
                            misplaced(e, 2)?;
                        }
                    }
                    S::Loop(_, b) => misplaced(b, 1)?,
                    S::Ui(_, b) => misplaced(b, 2)?,
                    S::Try(a, c) => {
                        misplaced(a, 2)?;
                        misplaced(c, 2)?;
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(())
}
fn stray_else(l: usize) -> Diag {
    dg(l, "`else` needs an `if` block above it.", "add an  if  line above, or delete this line.").hl("else").stop()
}

// every 2 seconds   ->  where the number of seconds ends, and where a one-line action starts
fn every_line(t: &[Tok]) -> Option<(usize, Option<usize>)> {
    let e = t.iter().position(|x| matches!(x.id(), Some("seconds") | Some("second")))?;
    if e < 1 || (e + 1 < t.len() && !t[e + 1].is(",")) {
        return None;
    }
    Some((e, if e + 1 < t.len() { Some(e + 2) } else { None }))
}

impl P {
    // what comes after `loop`: how many times (or which list), and a line to put first in the loop
    fn loop_head(&self, t: &[Tok], ln: usize) -> R<(Option<Expr>, Option<S>)> {
        if t.len() == 1 {
            return Ok((None, None));
        }
        let word = |k: usize| t.get(k).and_then(|x| x.id());
        // loop while lives > 0    loop until done
        if let (Some(w @ ("while" | "until")), false) = (word(1), self.known.contains(word(1).unwrap_or(""))) {
            if t.len() < 3 {
                return Err(dg(ln, format!("Write a check after `loop {}`.", w), "like: loop while lives > 0").hl(w));
            }
            let c = self.expr_all(&t[2..], ln)?;
            return Ok((None, Some(S::Break(Some(if w == "while" { Expr::Not(b(c)) } else { c })))));
        }
        let Some(name) = word(1).map(String::from) else { return Ok((Some(self.expr_all(&t[1..], ln)?), None)) };
        // loop name in names
        if word(2) == Some("in") && t.len() > 3 {
            return Ok((Some(self.expr_all(&t[3..], ln)?), Some(S::Assign(name, Expr::Var("item".into())))));
        }
        if word(2) == Some("from") {
            return Err(dg(ln, "`loop` only needs how many times.", "like: loop 10   and `count` is which round it is: 1, 2, 3...").hl("from"));
        }
        Ok((Some(self.expr_all(&t[1..], ln)?), None))
    }
    fn expr_all(&self, t: &[Tok], ln: usize) -> R<Expr> {
        let mut ep = EP { t, p: 0, ln, funcs: &self.funcs, imports: &self.imports, juxt: 0, split: false, known: &self.known };
        let e = ep.expr()?;
        if ep.p < t.len() {
            let s = t[ep.p].show();
            let fix = if t[ep.p].is("(") { "check the word before the bracket is spelled right." } else { "check this part of the line for a typo or a missing word." };
            return Err(dg(ln, format!("I don't understand `{}` here.", s), fix).hl(&s));
        }
        Ok(e)
    }

    fn simple(&mut self, t: &[Tok], ln: usize) -> R<S> {
        // if score == 0, text "Nothing yet"
        if let Some(w) = self.page_word(t) {
            let after = w == "button" && t.iter().any(|x| x.is(","));
            if PAGE_BLOCKS.contains(&w.as_str()) && !after {
                return Err(dg(ln, format!("`{}` needs its own lines here, not one line after a comma.", w), format!("put it on the next line, and finish it with  end {}", w)).hl(&w));
            }
            return self.page_part(&w, t, ln);
        }
        // names[2] = "Bo"  is the same as  names 2 = "Bo"
        if t.len() > 3 && t[0].id().is_some() && t[1].is("[i") {
            let mut d = 0;
            let end = (1..t.len()).find(|k| {
                d += if t[*k].is("[") || t[*k].is("[i") { 1 } else if t[*k].is("]") { -1 } else { 0 };
                d == 0
            });
            if let Some(e) = end.filter(|e| t.get(e + 1).map_or(false, |x| ["=", "+", "-", "*", "/"].iter().any(|o| x.is(o)))) {
                let mut u = t.to_vec();
                u[1] = Tok::Sym("(");
                u[e] = Tok::Sym(")");
                return self.simple(&u, ln);
            }
        }
        match t[0].id() {
            Some("loopend") => {
                if self.loops == 0 {
                    return Err(dg(ln, "`loopend` only works inside a loop.", "move it between  loop  and  end loop, or delete it.").hl("loopend"));
                }
                if t.len() == 1 {
                    return Ok(S::Break(None));
                }
                if t[1].id() != Some("if") || t.len() < 3 {
                    return Err(dg(ln, "Write `loopend` alone, or `loopend if` and a check.", "like: loopend if age = 20").hl("loopend"));
                }
                return Ok(S::Break(Some(self.expr_all(&t[2..], ln)?)));
            }
            Some("skip") if !self.funcs.contains_key("skip") && !self.known.contains("skip") => {
                if self.loops == 0 {
                    return Err(dg(ln, "`skip` only works inside a loop.", "it goes straight on to the next round: skip if age < 18").hl("skip"));
                }
                if t.len() == 1 {
                    return Ok(S::Skip(None));
                }
                if t[1].id() != Some("if") || t.len() < 3 {
                    return Err(dg(ln, "Write `skip` alone, or `skip if` and a check.", "like: skip if name = \"\"").hl("skip"));
                }
                return Ok(S::Skip(Some(self.expr_all(&t[2..], ln)?)));
            }
            Some("return") => {
                if !self.in_func {
                    return Err(dg(ln, "`return` only works inside a function.", "move it inside a function, or delete it.").hl("return"));
                }
                if t.len() == 1 {
                    return Ok(S::Return(None));
                }
                return Ok(S::Return(Some(self.expr_all(&t[1..], ln)?)));
            }
            Some("import") => {
                let bad = || dg(ln, "Write the library's name after `import`.", "like: import math   or   import numpy as np").hl("import");
                let mut k = 1;
                let mut module = String::new();
                loop {
                    match t.get(k).and_then(|x| x.id()) {
                        Some(n) => module.push_str(n),
                        None => return Err(bad()),
                    }
                    k += 1;
                    if t.get(k).map_or(false, |x| x.is(".")) {
                        module.push('.');
                        k += 1;
                    } else {
                        break;
                    }
                }
                let first = module.split('.').next().unwrap().to_lowercase();
                let alias = match t.get(k) {
                    None => first,
                    Some(x) if x.id().map(|s| s.to_lowercase()) == Some("as".into()) => match t.get(k + 1).and_then(|x| x.id()) {
                        Some(a) if t.len() == k + 2 => a.to_lowercase(),
                        _ => return Err(dg(ln, "Write a short name after `as`.", "like: import numpy as np").hl("as")),
                    },
                    Some(x) => return Err(dg(ln, format!("I didn't expect `{}` after the library name.", x.show()), "write just  import name  or  import name as short_name").hl(&x.show())),
                };
                if KEYWORDS.contains(&alias.as_str()) || self.funcs.contains_key(&alias) {
                    return Err(dg(ln, format!("`{}` is already a Lakerek word.", alias), format!("give it another name, like: import {} as my_{}", module, alias)));
                }
                return Ok(S::Import(module, alias));
            }
            Some("use") if t.len() > 1 => {
                return Err(dg(ln, "Lakerek uses `import` for Python libraries.", "write import instead of use.").hl("use").swap("import"));
            }
            Some("else") => return Err(stray_else(ln)),
            Some("end") => return Err(dg(ln, "`end` can't go here.", "put  end  on its own line.").hl("end")),
            Some("function") => {
                return Err(dg(ln, "Functions must be made on their own, not inside loops, ifs or other functions.", "move this function to the top of your file.").hl("function").stop())
            }
            Some("if") | Some("loop") | Some("check") | Some("try") => return Err(dg(ln, "This can't go after a comma.", "put it on its own line.").hl(t[0].id().unwrap())),
            Some("thing") => return Err(dg(ln, "Things must be made on their own, at the top of your file.", "move this line to the top.").hl("thing").stop()),
            Some("is") | Some("otherwise") => return Err(stray_part(&End::Case(if t[0].id() == Some("is") { Some(vec![]) } else { None }, None, ln))),
            Some("start") => {
                if t.len() < 2 {
                    return Err(dg(ln, "Write which of your functions to start.", "like: start download \"a.txt\"").hl("start"));
                }
                return Ok(S::Start(self.expr_all(&t[1..], ln)?));
            }
            Some("wait") if t.len() == 3 && t[1].id().map_or(false, |w| w.eq_ignore_ascii_case("for")) && t[2].id().map_or(false, |w| w.eq_ignore_ascii_case("all")) => {
                return Ok(S::WaitAll);
            }
            Some("expect") => {
                if t.len() < 2 {
                    return Err(dg(ln, "Write what should be true after `expect`.", "like: expect total(list(1, 2)) = 3").hl("expect"));
                }
                return Ok(S::Expect(self.expr_all(&t[1..], ln)?));
            }
            // serve 8080 everyone
            Some("serve") if t.len() > 2 && t[t.len() - 1].id() == Some("everyone") && builtin("serve").is_some() => {
                let mut n = t.len() - 1;
                if n > 2 && t[n - 1].is(",") {
                    n -= 1;
                }
                return Ok(S::Do(Expr::Call("serve".into(), vec![self.expr_all(&t[1..n], ln)?, Expr::Str("everyone".into())])));
            }
            Some(w @ ("needs" | "promise" | "always" | "prove" | "shrinks")) if proof_on() => {
                if t.len() < 2 {
                    let (say, ex) = match w {
                        "needs" => ("what the inputs must be like", "needs n > 0"),
                        "promise" => ("what will always be true about the answer", "promise result >= 0"),
                        "always" => ("what's true at the start of every round", "always total >= 0"),
                        "shrinks" => ("the number that gets smaller every round", "shrinks n - i"),
                        _ => ("what's always true here", "prove x > 0"),
                    };
                    return Err(dg(ln, format!("Write {} after `{}`.", say, w), format!("like: {}", ex)).hl(w));
                }
                let e = self.expr_all(&t[1..], ln)?;
                return Ok(match w {
                    "needs" => S::Needs(e),
                    "promise" => S::Promise(e),
                    "always" => S::Always(e),
                    "shrinks" => S::Shrinks(e),
                    _ => S::Prove(e),
                });
            }
            Some("pause") => {
                if t.len() > 1 {
                    return Err(dg(ln, "Put `pause` on its own line.", "write just: pause").hl("pause"));
                }
                return Ok(S::Pause);
            }
            Some("fixed") => {
                let n = match (t.get(1).and_then(|x| x.id()), t.get(2)) {
                    (Some(n), Some(e)) if e.is("=") && t.len() > 3 => n.to_string(),
                    _ => return Err(dg(ln, "Write `fixed`, a name, `=` and its value.", "like: fixed speed = 5").hl("fixed")),
                };
                if reserved(&n) || self.funcs.contains_key(&n) {
                    return Err(dg(ln, format!("`{}` is a special Lakerek word, so it can't be a name.", n), format!("pick another name, like: my_{}", n)).hl(&n));
                }
                if let Some(&first) = self.fixed.get(&n) {
                    if first != ln {
                        return Err(dg(ln, format!("`{}` was already fixed on line {}.", n, first), "a fixed value can only be made once.").hl(&n));
                    }
                }
                return Ok(S::Assign(n, self.expr_all(&t[3..], ln)?));
            }
            _ => {}
        }
        // score += 5   /   hero.health -= 10   /   nums i *= 2
        if let Some(k) = (1..t.len().saturating_sub(1)).find(|k| t[k + 1].is("=") && ["+", "-", "*", "/"].iter().any(|o| t[*k].is(o))) {
            if t[0].id().map_or(false, |n| !reserved(n) && !self.funcs.contains_key(n)) {
                if k + 2 >= t.len() {
                    return Err(dg(ln, format!("Put a value after `{}=`.", t[k].show()), format!("like: {} {}= 1", t[0].show(), t[k].show())));
                }
                let mut long: Vec<Tok> = t[..k].to_vec();
                long.push(Tok::Sym("="));
                if k > 1 && !t[1].is(".") {
                    // the place in the list goes in brackets, so  nums i += 1  reads right
                    long.push(t[0].clone());
                    long.push(Tok::Sym("("));
                    long.extend(t[1..k].iter().cloned());
                    long.push(Tok::Sym(")"));
                } else {
                    long.extend(t[..k].iter().cloned());
                }
                long.push(t[k].clone());
                long.push(Tok::Sym("("));
                long.extend(t[k + 2..].iter().cloned());
                long.push(Tok::Sym(")"));
                return self.simple(&long, ln);
            }
        }
        // p.health = 90
        if t.len() >= 4 && t[1].is(".") && t[3].is("=") {
            if let (Some(n), Some(f)) = (t[0].id(), t[2].id()) {
                if t.len() == 4 {
                    return Err(dg(ln, "Put a value after `=`.", format!("like: {}.{} = 0", n, f)));
                }
                return Ok(S::SetField(n.to_string(), f.to_string(), self.expr_all(&t[4..], ln)?));
            }
        }
        if t.len() >= 2 && t[1].is("=") {
            if let Some(n) = t[0].id() {
                if !reserved(n) && self.funcs.contains_key(n) {
                    return Err(dg(ln, format!("`{}` is already the name of a function or thing, so it can't be a variable too.", n), format!("pick another name, like: my_{}", n))
                        .hl(n)
                        .swap(&format!("my_{}", n)));
                }
                if reserved(n) || self.funcs.contains_key(n) {
                    return Err(dg(ln, format!("`{}` is a special Lakerek word, so it can't be a variable name.", n), format!("pick another name, like: my_{}", n))
                        .hl(n)
                        .swap(&format!("my_{}", n)));
                }
                if t.len() == 2 {
                    return Err(dg(ln, format!("`{} =` needs a value after it.", n), format!("like: {} = 0", n)));
                }
                if let Some(&first) = self.fixed.get(n) {
                    return Err(dg(ln, format!("`{}` is fixed (line {}), so it can't change.", n, first), format!("if it needs to change, remove the word  fixed  on line {}.", first)).hl(n));
                }
                return Ok(S::Assign(n.to_string(), self.expr_all(&t[2..], ln)?));
            }
        }
        // names 2 = "Bo"
        if let Some(n) = t[0].id() {
            if let Some(eq) = t.iter().position(|x| x.is("=")) {
                if eq >= 2 && !reserved(n) && !self.funcs.contains_key(n) {
                    if eq + 1 >= t.len() {
                        return Err(dg(ln, "Put a value after `=`.", format!("like: {} 1 = \"Sam\"", n)));
                    }
                    let i = self.expr_all(&t[1..eq], ln)?;
                    return Ok(S::SetItem(n.to_string(), i, self.expr_all(&t[eq + 1..], ln)?));
                }
            }
        }
        // add "Jo" to names  /  remove "Jo" from names
        if matches!(t[0].id(), Some("add") | Some("remove")) && t.len() > 1 {
            let (word, joint) = if t[0].id() == Some("add") { ("add", "to") } else { ("remove", "from") };
            let k = t.iter().rposition(|x| x.id() == Some(joint));
            let target = k.and_then(|k| if k + 2 == t.len() { t[k + 1].id() } else { None });
            match (k, target) {
                (Some(k), Some(name)) if k > 1 => {
                    let v = self.expr_all(&t[1..k], ln)?;
                    return Ok(if word == "add" { S::Add(v, name.to_string()) } else { S::Remove(v, name.to_string()) });
                }
                // add "sword" to hero.items: lists are shared, so changing it under another name works
                (Some(k), None) if k > 1 && t.len() == k + 4 && t[k + 2].is(".") => {
                    let v = self.expr_all(&t[1..k], ln)?;
                    let o = self.expr_all(&t[k + 1..], ln)?;
                    let tmp = format!("list_{}", ln);
                    let two = vec![
                        St { line: ln, s: S::Assign(tmp.clone(), o) },
                        St { line: ln, s: if word == "add" { S::Add(v, tmp) } else { S::Remove(v, tmp) } },
                    ];
                    return Ok(S::If(vec![(ln, Expr::Bool(true), two)], None));
                }
                _ => {
                    return Err(dg(ln, format!("Write `{}`, then the thing, then `{}`, then the list's name.", word, joint), format!("like: {} \"Jo\" {} names", word, joint)).hl(word))
                }
            }
        }
        // a first word Lakerek has never seen is almost always a typo
        if let Some(w) = t[0].id() {
            let known = reserved(w) || self.funcs.contains_key(w) || self.known.contains(w) || w == "count" || w == "item";
            if !known {
                let d = dg(ln, format!("I don't know the word `{}`.", w), "").hl(w);
                if PROOF_WORDS[..5].contains(&w) {
                    return Err(Diag { fix: "it comes with the proof library: add this line at the top of the file:  import \"proof\"".into(), ..d });
                }
                if t.get(1).map_or(false, |x| x.is(".")) {
                    return Err(Diag { fix: format!("if it's a Python library, add this line at the top:  import {}", w), ..d });
                }
                let words: Vec<&str> = KEYWORDS.iter().copied().chain(all_builtins().map(|b| b.0)).chain(self.funcs.keys().map(|s| s.as_str())).chain(self.known.iter().map(|s| s.as_str()).filter(|s| !s.starts_with("lw_") && !s.starts_with("lt_"))).chain(lib_names().map(|s| -> &str { s })).chain(PAGE_BLOCKS.iter().chain(PAGE_WORDS).copied().filter(|_| page_on())).collect();
                return Err(match suggest(w, words.into_iter()) {
                    Some(s) => Diag { fix: format!("did you mean `{}`?", s), ..d }.swap(&s),
                    None => Diag { fix: format!("check the spelling. To make a variable, write:  {} = 0", w), ..d },
                });
            }
        }
        Ok(S::Do(self.expr_all(t, ln)?))
    }

    // text, button... at the start of a line, in a program with a page
    fn page_word(&self, t: &[Tok]) -> Option<String> {
        let w = t[0].id().filter(|w| page_on() && (PAGE_BLOCKS.contains(w) || PAGE_WORDS.contains(w)) && !self.funcs.contains_key(*w))?;
        let own = t.get(1).map_or(false, |x| ["=", ".", "[i", "+", "-", "*", "/"].iter().any(|s| x.is(s)));
        if own { None } else { Some(w.to_string()) }
    }
    // one line of a page:  text "Score: {score}" big    button "Add one", score += 1
    fn page_part(&mut self, w: &str, t: &[Tok], ln: usize) -> R<S> {
        let kind = PAGE_BLOCKS.iter().chain(PAGE_WORDS).find(|k| **k == w).copied().unwrap();
        let like = || format!("like: {}", page_like(w));
        let bad = |m: String| Err(dg(ln, m, like()).hl(w));
        if kind == "page" && (self.depth > 0 || self.in_func) {
            return bad("`page` goes in the main program, not inside something else.".into()).map_err(|d: Diag| d.stop());
        }
        let mut rest = &t[1..];
        // button "Add one", score += 1
        let mut after = None;
        if kind == "button" {
            let mut d = 0;
            if let Some(k) = rest.iter().position(|x| {
                d += if x.is("(") || x.is("[") || x.is("[i") { 1 } else if x.is(")") || x.is("]") { -1 } else { 0 };
                x.is(",") && d == 0
            }) {
                if k + 1 == rest.len() {
                    return Err(dg(ln, "There's nothing after the comma.", "write what the button does, like: button \"Add one\", score += 1").hl(","));
                }
                after = Some(&rest[k + 1..]);
                rest = &rest[..k];
            }
        }
        let mut look = Vec::new();
        while rest.len() > 1 {
            match rest.last().and_then(|x| x.id()) {
                // after a finished value it can't be a variable:  text name big
                Some(l) if (LOOKS.contains(&l) || COLOURS.contains(&l) || (l == "hidden" && kind == "input"))
                    && (!self.known.contains(l) || (matches!(&rest[rest.len() - 2], Tok::Str(_) | Tok::Tpl(_) | Tok::Num(_)) || rest[rest.len() - 2].is(")") || rest[rest.len() - 2].is("]")) && !matches!(kind, "slider" | "choose")) => look.push(l.to_string()),
                _ => break,
            }
            rest = &rest[..rest.len() - 1];
        }
        let mut bind = None;
        if ["input", "checkbox", "slider", "choose", "tabs"].contains(&kind) {
            match rest.first().and_then(|x| x.id()) {
                Some(n) if !reserved(n) && !self.funcs.contains_key(n) => bind = Some(n.to_string()),
                _ => return bad(format!("`{}` needs one of your variables, to put the answer in.", w)),
            }
            rest = &rest[1..];
        }
        let mut args = Vec::new();
        if !rest.is_empty() {
            let mut ep = EP { t: rest, p: 0, ln, funcs: &self.funcs, imports: &self.imports, juxt: 0, split: false, known: &self.known };
            let side = ["slider", "choose", "picture", "link", "chart", "progress", "tabs", "model", "app"].contains(&kind);
            while ep.p < rest.len() {
                if side {
                    ep.juxt = 1;
                }
                args.push(if side { ep.add()? } else { ep.expr()? });
                if !ep.sym(",") && !side {
                    break;
                }
            }
            if ep.p < rest.len() {
                let s = rest[ep.p].show();
                return Err(dg(ln, format!("I didn't expect `{}` here.", s), like()).hl(&s));
            }
        }
        let (least, most) = match kind {
            "page" | "input" | "checkbox" => (0, 1),
            "row" | "column" | "card" | "gap" | "grid" => (0, 0),
            "button" | "title" | "theme" => (1, 1),
            "tabs" => (1, 2),
            "model" => (1, 3),
            "slider" => (2, 3),
            "choose" => (1, 2),
            "picture" | "link" | "app" => (2, 2),
            "chart" => (1, 3),
            "progress" => (2, 3),
            _ => (1, usize::MAX),
        };
        if args.len() < least || args.len() > most {
            return bad(match kind {
                "picture" => "`picture` needs the picture, then words that describe it for people who can't see it.".into(),
                "link" => "`link` needs the words to show, then the address to go to.".into(),
                "chart" => "`chart` needs a list of numbers, then a list of names if you like, then a title if you like.".into(),
                "progress" => "`progress` needs how far it is, then the number that means finished.".into(),
                "slider" => "`slider` needs a variable, the smallest number and the biggest number.".into(),
                "choose" => "`choose` needs a variable, then a list to pick from.".into(),
                "tabs" => "`tabs` needs a variable, then a list of places to go.".into(),
                "model" => "`model` needs a .glb file (or a list of triangles), then words that describe it, then a colour if you like.".into(),
                "app" => "`app` needs the app's name, then a picture for its icon.".into(),
                _ if args.len() > most => format!("`{}` has too much after it.", w),
                _ => format!("`{}` needs something after it.", w),
            });
        }
        let ui = Ui { kind, args, look, bind };
        if let Some(a) = after {
            let s = self.simple(a, ln)?;
            let body = vec![St { line: ln, s }];
            if let Some((l, j)) = bad_jump(&body, false) {
                return Err(dg(l, format!("`{}` can't be used in a button.", j), "write what the button changes, like: score += 1").hl(j));
            }
            return Ok(S::Ui(ui, body));
        }
        if !PAGE_BLOCKS.contains(&kind) {
            return Ok(S::Ui(ui, Vec::new()));
        }
        let saved = std::mem::replace(&mut self.loops, 0);
        self.depth += 1;
        let (body, end) = self.block()?;
        self.depth -= 1;
        self.loops = saved;
        match end {
            End::End(None, _) => {}
            End::End(Some(e), _) if e == w => {}
            End::End(Some(e), l) => return Err(wrong_end(&e, w, l, ln)),
            End::Else(_, l) => return Err(stray_else(l)),
            e @ (End::Case(..) | End::Fails(_)) => return Err(stray_part(&e)),
            End::Eof => return Err(never_ends(w, ln)),
        }
        if let Some((l, j)) = bad_jump(&body, false) {
            return Err(dg(l, format!("`{}` can't jump out of a `{}`.", j, w), format!("move it after  end {}.", w)).hl(j));
        }
        Ok(S::Ui(ui, body))
    }

    fn block(&mut self) -> R<(Vec<St>, End)> {
        let mut out = Vec::new();
        while self.i < self.lines.len() {
            let (ln, t) = self.lines[self.i].clone();
            self.i += 1;
            if t.is_empty() {
                continue;
            }
            if let Some(w) = self.page_word(&t) {
                let s = self.page_part(&w, &t, ln)?;
                out.push(St { line: ln, s });
                continue;
            }
            match t[0].id() {
                Some("end") => {
                    let w = t.get(1).and_then(|x| x.id()).map(String::from);
                    let page_end = page_on() && w.as_deref().map_or(false, |w| PAGE_BLOCKS.contains(&w));
                    if t.len() > 2 || (t.len() == 2 && !page_end && !matches!(w.as_deref(), Some("if") | Some("loop") | Some("function") | Some("check") | Some("try") | Some("every"))) {
                        let typo = w.as_deref().and_then(|w| suggest(w, ["if", "loop", "function", "check", "try", "every"].into_iter()));
                        let d = dg(ln, "After `end`, write what you're ending.", "write  end if,  end loop,  end function,  end check  or  end try").hl("end").stop();
                        return Err(match (typo, w) {
                            (Some(s), Some(w)) => d.hl(&w).swap(&s),
                            _ => d,
                        });
                    }
                    return Ok((out, End::End(w, ln)));
                }
                Some("else") => {
                    if t.len() == 1 {
                        return Ok((out, End::Else(None, ln)));
                    }
                    if t[1].id() == Some("if") && t.len() > 2 {
                        let c = self.expr_all(&t[2..], ln)?;
                        return Ok((out, End::Else(Some(c), ln)));
                    }
                    return Err(dg(ln, "Write `else` alone, or `else if` and a check.", "like: else if age < 20").hl("else").stop());
                }
                Some("if") if t.len() == 3 && t[1].id() == Some("it") && t[2].id() == Some("fails") => {
                    return Ok((out, End::Fails(ln)));
                }
                Some("is") | Some("otherwise") => {
                    let is = t[0].id() == Some("is");
                    // split off a one-line action after the first comma outside brackets
                    let mut depth = 0i32;
                    let mut comma = None;
                    for (k, x) in t.iter().enumerate().skip(1) {
                        if x.is("(") {
                            depth += 1;
                        } else if x.is(")") {
                            depth -= 1;
                        } else if x.is(",") && depth == 0 {
                            comma = Some(k);
                            break;
                        }
                    }
                    let head = &t[1..comma.unwrap_or(t.len())];
                    let tail = match comma {
                        Some(k) if k + 1 < t.len() => Some(self.simple(&t[k + 1..], ln)?),
                        Some(_) => return Err(dg(ln, "There's nothing after the comma.", "write what to do, like: is 1, print(\"monday\")").hl(",")),
                        None => None,
                    };
                    if !is {
                        if !head.is_empty() {
                            return Err(dg(ln, "Write `otherwise` alone on its line.", "like: otherwise, print(\"something else\")").hl("otherwise").stop());
                        }
                        return Ok((out, End::Case(None, tail, ln)));
                    }
                    if head.is_empty() {
                        return Err(dg(ln, "Write what to match after `is`.", "like: is 1   or   is \"red\" or \"blue\"").hl("is").stop());
                    }
                    let mut vals = Vec::new();
                    let mut st = 0;
                    for k in 0..=head.len() {
                        if k == head.len() || head[k].id() == Some("or") {
                            if k == st {
                                return Err(dg(ln, "Something is missing next to `or`.", "like: is 1 or 2").hl("or").stop());
                            }
                            vals.push(self.expr_all(&head[st..k], ln)?);
                            st = k + 1;
                        }
                    }
                    return Ok((out, End::Case(Some(vals), tail, ln)));
                }
                Some("check") => {
                    if t.len() == 1 {
                        return Err(dg(ln, "`check` needs something to check.", "like: check day").hl("check").stop());
                    }
                    let subj = self.expr_all(&t[1..], ln)?;
                    self.depth += 1;
                    let (pre, mut end) = self.block()?;
                    if let Some(f) = pre.first() {
                        return Err(dg(f.line, "Inside `check`, start with an `is` line.", "like:  is 1, print(\"monday\")").stop());
                    }
                    let (key, keep) = match &subj {
                        Expr::Var(_) => (subj.clone(), None),
                        _ => {
                            let name = format!("check_{}", ln);
                            (Expr::Var(name.clone()), Some(St { line: ln, s: S::Assign(name, subj.clone()) }))
                        }
                    };
                    let mut arms = Vec::new();
                    let mut els: Option<Vec<St>> = None;
                    loop {
                        match end {
                            End::Case(vals, tail, l) => {
                                if els.is_some() {
                                    return Err(dg(l, "`otherwise` must be the last part of a check.", "move the  otherwise  part to the end.").hl("otherwise").stop());
                                }
                                let (mut body, e2) = self.block()?;
                                if let Some(s) = tail {
                                    body.insert(0, St { line: l, s });
                                }
                                match vals {
                                    Some(vals) => {
                                        let cond = vals.into_iter().map(|v| Expr::Bin("==", b(key.clone()), b(v))).reduce(|a, c| Expr::Bin("or", b(a), b(c))).unwrap();
                                        arms.push((l, cond, body));
                                    }
                                    None => els = Some(body),
                                }
                                end = e2;
                            }
                            End::End(None, _) => break,
                            End::End(Some(w), _) if w == "check" => break,
                            End::End(Some(w), l) => return Err(wrong_end(&w, "check", l, ln)),
                            End::Else(_, l) => return Err(stray_else(l)),
                            End::Fails(_) => return Err(stray_part(&end)),
                            End::Eof => return Err(never_ends("check", ln)),
                        }
                    }
                    self.depth -= 1;
                    if arms.is_empty() {
                        return Err(dg(ln, "This `check` has no `is` lines.", "add one, like:  is 1, print(\"monday\")").hl("check").stop());
                    }
                    if let Some(k) = keep {
                        out.push(k);
                    }
                    out.push(St { line: ln, s: S::If(arms, els) });
                }
                Some("try") => {
                    if t.len() > 1 {
                        return Err(dg(ln, "Put `try` on its own line.", "then the lines to try underneath, then  if it fails,  then  end try").hl("try").stop());
                    }
                    self.depth += 1;
                    let (body, end) = self.block()?;
                    let fail = match end {
                        End::Fails(_) => {
                            let (fb, e2) = self.block()?;
                            match e2 {
                                End::End(None, _) => {}
                                End::End(Some(w), _) if w == "try" => {}
                                End::End(Some(w), l) => return Err(wrong_end(&w, "try", l, ln)),
                                End::Else(_, l) => return Err(stray_else(l)),
                                End::Fails(l) => return Err(dg(l, format!("The `try` on line {} already has an `if it fails`.", ln), "delete this line.").hl("if").stop()),
                                End::Case(..) => return Err(stray_part(&e2)),
                                End::Eof => return Err(never_ends("try", ln)),
                            }
                            fb
                        }
                        End::End(None, _) => Vec::new(),
                        End::End(Some(w), _) if w == "try" => Vec::new(),
                        End::End(Some(w), l) => return Err(wrong_end(&w, "try", l, ln)),
                        End::Else(_, l) => return Err(stray_else(l)),
                        End::Case(..) => return Err(stray_part(&end)),
                        End::Eof => return Err(never_ends("try", ln)),
                    };
                    self.depth -= 1;
                    if let Some((l, w)) = bad_jump(&body, false) {
                        return Err(dg(l, format!("`{}` can't jump out of a `try` block.", w), "move it after  end try.").hl(w).stop());
                    }
                    out.push(St { line: ln, s: S::Try(body, fail) });
                }
                Some("thing") => {
                    if self.depth > 0 {
                        return Err(dg(ln, "Things must be made on their own, not inside loops, ifs or functions.", "move this line to the top of your file.").hl("thing").stop());
                    }
                }
                Some("if") => {
                    if t.len() == 1 {
                        return Err(dg(ln, "`if` needs a check after it.", "like: if age < 12").hl("if").instead("if age < 12".into()));
                    }
                    let rest = &t[1..];
                    let (cond, used) = {
                        let mut ep = EP { t: rest, p: 0, ln, funcs: &self.funcs, imports: &self.imports, juxt: 0, split: false, known: &self.known };
                        (ep.expr()?, ep.p)
                    };
                    if used < rest.len() {
                        if !rest[used].is(",") {
                            let s = rest[used].show();
                            return Err(dg(ln, format!("I don't understand `{}` here.", s), "for a one-line if, put a comma before what to do, like: if age < 12, print(\"kid\")").hl(&s));
                        }
                        let after = &rest[used + 1..];
                        if after.is_empty() {
                            return Err(dg(ln, "There's nothing after the comma.", "write what to do, like: if age < 12, print(\"kid\")").hl(","));
                        }
                        let s = self.simple(after, ln)?;
                        out.push(St { line: ln, s: S::If(vec![(ln, cond, vec![St { line: ln, s }])], None) });
                        continue;
                    }
                    self.depth += 1;
                    let mut arms = Vec::new();
                    let mut els = None;
                    let mut c = (ln, cond);
                    loop {
                        let (body, end) = self.block()?;
                        match end {
                            End::Else(Some(nc), l) => {
                                arms.push((c.0, c.1, body));
                                c = (l, nc);
                            }
                            End::Else(None, _) => {
                                arms.push((c.0, c.1, body));
                                let (eb, end2) = self.block()?;
                                els = Some(eb);
                                match end2 {
                                    End::End(None, _) => {}
                                    End::End(Some(w), _) if w == "if" => {}
                                    End::End(Some(w), l) => return Err(wrong_end(&w, "if", l, ln)),
                                    End::Else(_, l) => {
                                        return Err(dg(l, format!("The `if` on line {} already has an `else`.", ln), "use  else if  for more checks, or delete this else.").hl("else").stop())
                                    }
                                    e @ (End::Case(..) | End::Fails(_)) => return Err(stray_part(&e)),
                                    End::Eof => return Err(never_ends("if", ln)),
                                }
                                break;
                            }
                            End::End(None, _) => {
                                arms.push((c.0, c.1, body));
                                break;
                            }
                            End::End(Some(w), l) => {
                                if w != "if" {
                                    return Err(wrong_end(&w, "if", l, ln));
                                }
                                arms.push((c.0, c.1, body));
                                break;
                            }
                            e @ (End::Case(..) | End::Fails(_)) => return Err(stray_part(&e)),
                            End::Eof => return Err(never_ends("if", ln)),
                        }
                    }
                    self.depth -= 1;
                    out.push(St { line: ln, s: S::If(arms, els) });
                }
                Some("loop") => {
                    // loop 5, print("hi")   (a comma can also be part of what's being looped over)
                    let (mut head, mut line) = (self.loop_head(&t, ln), None);
                    if head.is_err() {
                        let mut depth = 0i32;
                        for k in 1..t.len() {
                            depth += (t[k].is("(") || t[k].is("[") || t[k].is("[i")) as i32 - (t[k].is(")") || t[k].is("]")) as i32;
                            if depth != 0 || !t[k].is(",") || k + 1 == t.len() {
                                continue;
                            }
                            if let Ok(h) = self.loop_head(&t[..k], ln) {
                                head = Ok(h);
                                self.loops += 1;
                                let s = self.simple(&t[k + 1..], ln);
                                self.loops -= 1;
                                line = Some(St { line: ln, s: s? });
                                break;
                            }
                        }
                    }
                    let (cnt, first) = head?;
                    let (body, end) = if let Some(s) = line {
                        (vec![s], End::End(None, ln))
                    } else {
                        self.depth += 1;
                        self.loops += 1;
                        let b = self.block()?;
                        self.loops -= 1;
                        self.depth -= 1;
                        b
                    };
                    match end {
                        End::End(None, _) => {}
                        End::End(Some(w), _) if w == "loop" => {}
                        End::End(Some(w), l) => return Err(wrong_end(&w, "loop", l, ln)),
                        End::Else(_, l) => return Err(stray_else(l)),
                        e @ (End::Case(..) | End::Fails(_)) => return Err(stray_part(&e)),
                        End::Eof => return Err(never_ends("loop", ln)),
                    }
                    // always / shrinks stay at the top of the loop
                    let at = body.iter().take_while(|s| matches!(s.s, S::Always(_) | S::Shrinks(_))).count();
                    let mut body = body;
                    if let Some(f) = first {
                        body.insert(at, St { line: ln, s: f });
                    }
                    out.push(St { line: ln, s: S::Loop(cnt, body) });
                }
                // every 2 seconds ... end every     (or: every 2 seconds, spawn())
                Some("every") if every_line(&t).is_some() => {
                    let (e, tail) = every_line(&t).unwrap();
                    let gap = self.expr_all(&t[1..e], ln)?;
                    let timer = format!("every__{}", ln);
                    let now = || Expr::Call("seconds".into(), vec![]);
                    self.timers.push(St { line: ln, s: S::Assign(timer.clone(), now()) });
                    let mut body = vec![St { line: ln, s: S::Assign(timer.clone(), now()) }];
                    if let Some(k) = tail {
                        if k >= t.len() {
                            return Err(dg(ln, "There's nothing after the comma.", "write what to do, like: every 2 seconds, score += 1").hl(","));
                        }
                        body.push(St { line: ln, s: self.simple(&t[k..], ln)? });
                    } else {
                        self.depth += 1;
                        let (more, end) = self.block()?;
                        self.depth -= 1;
                        match end {
                            End::End(None, _) => {}
                            End::End(Some(w), _) if w == "every" => {}
                            End::End(Some(w), l) => return Err(wrong_end(&w, "every", l, ln)),
                            End::Else(_, l) => return Err(stray_else(l)),
                            e @ (End::Case(..) | End::Fails(_)) => return Err(stray_part(&e)),
                            End::Eof => return Err(never_ends("every", ln)),
                        }
                        body.extend(more);
                    }
                    let due = Expr::Bin(">=", b(Expr::Bin("-", b(now()), b(Expr::Var(timer)))), b(gap));
                    out.push(St { line: ln, s: S::If(vec![(ln, due, body)], None) });
                }
                // swap a, b   (or two places in lists)
                Some("swap") if t.len() > 3 && !self.funcs.contains_key("swap") && !self.known.contains("swap") => {
                    let mut depth = 0i32;
                    let mid = t.iter().position(|x| {
                        depth += (x.is("(") || x.is("[") || x.is("[i")) as i32 - (x.is(")") || x.is("]")) as i32;
                        depth == 0 && (x.is(",") || x.id() == Some("and"))
                    });
                    let how = || dg(ln, "Write the two things to swap, with a comma between them.", "like: swap first, second").hl("swap");
                    let Some(m) = mid else { return Err(how()) };
                    let (x, y) = (self.expr_all(&t[1..m], ln)?, self.expr_all(&t[m + 1..], ln)?);
                    let keep = format!("swap__{}", ln);
                    let put = |to: &Expr, v: Expr| match to {
                        Expr::Var(n) => Some(S::Assign(n.clone(), v)),
                        Expr::Index(l, i) => match &**l {
                            Expr::Var(n) => Some(S::SetItem(n.clone(), (**i).clone(), v)),
                            _ => None,
                        },
                        Expr::Dot(o, f, None) => match &**o {
                            Expr::Var(n) => Some(S::SetField(n.clone(), f.clone(), v)),
                            _ => None,
                        },
                        _ => None,
                    };
                    let (Some(one), Some(two)) = (put(&x, y.clone()), put(&y, Expr::Var(keep.clone()))) else { return Err(how()) };
                    out.push(St { line: ln, s: S::Assign(keep, x) });
                    out.push(St { line: ln, s: one });
                    out.push(St { line: ln, s: two });
                }
                Some("function") => {
                    if self.depth > 0 {
                        return Err(dg(ln, "Functions must be made on their own, not inside loops, ifs or other functions.", "move this function to the top of your file.").hl("function").stop());
                    }
                    let method = t[2].is(".");
                    let name = if method { format!("{}.{}", t[1].id().unwrap(), t[3].id().unwrap().to_lowercase()) } else { t[1].id().unwrap().to_string() };
                    let mut params = if method { vec!["me".to_string()] } else { Vec::new() };
                    let mut k = if method { 4 } else { 2 };
                    while !t[k].is("=") {
                        if let Some(p) = t[k].id() {
                            if !reserved(p) && !PAGE_WORDS.contains(&p) && !PAGE_BLOCKS.contains(&p) && builtin(p).is_none() && self.funcs.contains_key(p) {
                                return Err(dg(ln, format!("`{}` is already the name of a function or thing, so it can't be an input too.", p), format!("pick another name, like: my_{}", p)).hl(p).swap(&format!("my_{}", p)).stop());
                            }
                            params.push(p.to_string());
                        }
                        k += 1;
                    }
                    let rest = &t[k + 1..];
                    let saved = (self.loops, self.in_func);
                    self.loops = 0;
                    self.in_func = true;
                    let mut f = Func { name, params, locals: Vec::new(), body: Vec::new(), one: None, line: ln };
                    if !rest.is_empty() {
                        match self.simple(rest, ln)? {
                            S::Do(e) => f.one = Some(e),
                            s => f.body.push(St { line: ln, s }),
                        }
                    } else {
                        self.depth += 1;
                        let (body, end) = self.block()?;
                        self.depth -= 1;
                        match end {
                            End::End(None, _) => {}
                            End::End(Some(w), _) if w == "function" => {}
                            End::End(Some(w), l) => return Err(wrong_end(&w, "function", l, ln)),
                            End::Else(_, l) => return Err(stray_else(l)),
                            e @ (End::Case(..) | End::Fails(_)) => return Err(stray_part(&e)),
                            End::Eof => return Err(never_ends("function", ln)),
                        }
                        f.body = body;
                        misplaced(&f.body, 0)?;
                    }
                    (self.loops, self.in_func) = saved;
                    self.defs.push(f);
                }
                _ => {
                    let s = self.simple(&t, ln)?;
                    out.push(St { line: ln, s });
                }
            }
        }
        Ok((out, End::Eof))
    }
}

// ----------------------------------------------------------------- checker + code generator

#[derive(Clone, Copy, PartialEq, Debug)]
enum E {
    Unknown,
    Num,
    Text,
    Bool,
    Thing(u8),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Ty {
    Num,
    Text,
    Bool,
    Unit,
    Py,
    List(E),
    Dict(E), // keys are always text
    Thing(u8),
}

fn elem(e: E) -> Ty {
    match e {
        E::Num => Ty::Num,
        E::Bool => Ty::Bool,
        E::Thing(i) => Ty::Thing(i),
        _ => Ty::Text,
    }
}
fn to_elem(t: Ty) -> Option<E> {
    match t {
        Ty::Num => Some(E::Num),
        Ty::Text => Some(E::Text),
        Ty::Bool => Some(E::Bool),
        Ty::Thing(i) => Some(E::Thing(i)),
        _ => None,
    }
}
// two kinds that can live in the same variable (an empty list fits any list)
fn merge(a: Ty, b: Ty) -> Option<Ty> {
    match (a, b) {
        _ if a == b => Some(a),
        (Ty::List(E::Unknown), Ty::List(_)) => Some(b),
        (Ty::List(_), Ty::List(E::Unknown)) => Some(a),
        (Ty::Dict(E::Unknown), Ty::Dict(_)) => Some(b),
        (Ty::Dict(_), Ty::Dict(E::Unknown)) => Some(a),
        _ => None,
    }
}

fn tname(t: Ty) -> String {
    let of = |e: E| match e {
        E::Num => "numbers",
        E::Text => "text",
        E::Bool => "true/false",
        E::Thing(_) => "things",
        E::Unknown => "",
    };
    match t {
        Ty::Num => "a number".into(),
        Ty::Text => "text".into(),
        Ty::Bool => "true/false".into(),
        Ty::Unit => "nothing".into(),
        Ty::Py => "a Python thing".into(),
        Ty::Thing(_) => "a thing".into(),
        Ty::List(E::Unknown) => "a list".into(),
        Ty::List(e) => format!("a list of {}", of(e)),
        Ty::Dict(E::Unknown) => "a dictionary".into(),
        Ty::Dict(e) => format!("a dictionary of {}", of(e)),
    }
}
fn ety(e: E) -> String {
    match e {
        E::Num => "f64".into(),
        E::Bool => "bool".into(),
        E::Thing(i) => format!("Th<T{}>", i),
        _ => "String".into(),
    }
}
fn rty(t: Ty) -> String {
    match t {
        Ty::Num => "f64".into(),
        Ty::Text => "String".into(),
        Ty::Bool => "bool".into(),
        Ty::Unit => "()".into(),
        Ty::Py => "Py".into(),
        Ty::Thing(i) => format!("Th<T{}>", i),
        Ty::List(e) => format!("Lst<{}>", ety(e)),
        Ty::Dict(e) => format!("Dct<{}>", ety(e)),
    }
}
fn rdefault(t: Ty) -> &'static str {
    match t {
        Ty::Num => "0.0",
        Ty::Text => "String::new()",
        Ty::Bool => "false",
        Ty::Unit => "()",
        Ty::Py => "Py(std::ptr::null_mut())",
        Ty::List(_) => "newlst(Vec::new())",
        Ty::Dict(_) => "newdct(Vec::new())",
        Ty::Thing(_) => "Th(None)",
    }
}
// Turns any name into a safe Rust identifier.
fn rid(n: &str) -> String {
    let mut s = String::new();
    for ch in n.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            s.push(ch);
        } else {
            s.push_str(&format!("_u{:x}", ch as u32));
        }
    }
    s
}

type V = Option<(Ty, String)>;

macro_rules! q {
    ($e:expr) => {
        match $e {
            Some(v) => v,
            None => return Ok(None),
        }
    };
}

struct C {
    src: Vec<String>,
    vars: HashMap<String, Ty>,
    assigned: HashSet<String>,
    fp: HashMap<String, Vec<Option<Ty>>>,
    fr: HashMap<String, Option<Ty>>,
    fnames: HashMap<String, Vec<String>>,
    changed: bool,
    fin: bool,
    params: Vec<(String, Option<Ty>)>,
    cur: Option<String>,
    counted: usize,
    items: Vec<(usize, E)>,
    uses_win: bool,
    saw_show: bool,
    ldepth: usize,
    draw_marks: Vec<String>, // what a drawing call looks like, incl. user functions that draw
    ln: usize,
    js: bool,              // making a browser page (JavaScript) instead of an exe
    py_mods: Vec<String>, // Python libraries the browser page has to load first
    things: Vec<(String, Vec<String>)>, // thing name, its parts
    tf: Vec<Vec<Option<Ty>>>,          // what kind of value each part holds
    debug: bool,
    tasks: bool, // the program uses `start`
    impure: HashMap<String, String>, // functions that can't run on many cores at once, and why
    tests: Vec<(String, String, usize)>, // test blocks: function name, title, line
    contracts: HashSet<String>, // functions that make promises
    helpers: HashSet<String>,   // one-line functions they use
    trust: bool,                // inside proven code: calls don't need checking again
    guard: Option<String>,      // proven code: stop if a whole number gets too big to be exact
    in_promise: bool,
    in_spec: bool,
}

impl C {
    fn e<T>(&self, msg: impl Into<String>, fix: impl Into<String>) -> R<T> {
        Err(dg(self.ln, msg, fix))
    }
    fn unit_err<T>(&self) -> R<T> {
        self.e("Part of this line doesn't give back a value.", "only functions that use  return  (or one-line maths functions) give back a value.")
    }
    fn num(&self, v: (Ty, String)) -> R<String> {
        match v.0 {
            Ty::Num => Ok(v.1),
            Ty::Text => Ok(format!("tonum({}{}, {})", self.r(), v.1, self.ln)),
            Ty::Py => Ok(format!("py_f({}{}, {})", self.r(), v.1, self.ln)),
            Ty::Bool => self.e("true/false can't be used as a number.", "use a number here instead."),
            Ty::List(_) => self.e("A list can't be used as a number.", "to get one thing out of it, write its number after it, like: names 1   (or length(names) for how many)"),
            Ty::Dict(_) => self.e("A dictionary can't be used as a number.", "to get one thing out of it, write its key after it, like: ages \"Sam\""),
            Ty::Thing(_) => self.e("A thing can't be used as a number.", "use one of its parts, like: p.health"),
            Ty::Unit => self.unit_err(),
        }
    }
    fn txt(&self, v: (Ty, String)) -> R<String> {
        match v.0 {
            Ty::Num => Ok(format!("numtxt({})", v.1)),
            Ty::Text => Ok(v.1),
            Ty::Bool => Ok(format!("booltxt({})", v.1)),
            Ty::Py => Ok(format!("py_s({}{})", self.r(), v.1)),
            Ty::List(E::Unknown) if !self.js && v.1.starts_with("newlst(") => Ok("String::from(\"[]\")".into()),
            Ty::List(_) => Ok(format!("ltxt({}{})", self.r(), v.1)),
            Ty::Dict(_) => Ok(format!("dtxt({}{})", self.r(), v.1)),
            Ty::Thing(_) => Ok(if self.js { format!("show1({})", v.1) } else { format!("({}).show()", v.1) }),
            Ty::Unit => self.unit_err(),
        }
    }
    fn topy(&self, v: (Ty, String)) -> R<String> {
        match v.0 {
            Ty::Num => Ok(format!("py_num({})", v.1)),
            Ty::Text => Ok(format!("py_txt({}{})", self.r(), v.1)),
            Ty::Bool => Ok(format!("py_bool({})", v.1)),
            Ty::Py => Ok(v.1),
            Ty::List(E::Thing(_)) | Ty::Dict(E::Thing(_)) | Ty::Thing(_) => self.e("Things can't be given to Python.", "give Python their parts instead, like: p.health"),
            Ty::List(_) => Ok(format!("py_lst({}{})", self.r(), v.1)),
            Ty::Dict(_) => Ok(if self.js { format!("py_lst({})", v.1) } else { format!("py_dict(&{})", v.1) }),
            Ty::Unit => self.unit_err(),
        }
    }
    fn cond(&self, v: (Ty, String), what: &str) -> R<String> {
        match v.0 {
            Ty::Bool => Ok(v.1),
            Ty::Py => Ok(format!("py_truth({}{}, {})", self.r(), v.1, self.ln)),
            _ => self.e(format!("`{}` needs a check, like  age < 12, but this is {}.", what, tname(v.0)), format!("like: {} age < 12", what)),
        }
    }
    fn rd(&self, code: String, t: Ty) -> String {
        if !self.js && matches!(t, Ty::Text | Ty::Py | Ty::List(_) | Ty::Dict(_) | Ty::Thing(_)) { format!("{}.clone()", code) } else { code }
    }
    // `&` in Rust, nothing in JavaScript
    fn r(&self) -> &'static str {
        if self.js { "" } else { "&" }
    }
    // a value going into a slot that already holds `want`
    fn fit(&self, want: Ty, v: (Ty, String), name: &str) -> R<String> {
        if v.0 == want {
            return Ok(v.1);
        }
        match (want, v.0) {
            (Ty::Py, _) => self.topy(v),
            (Ty::Num, Ty::Py) => self.num(v),
            (Ty::Text, Ty::Py) => self.txt(v),
            (Ty::Bool, Ty::Py) => Ok(format!("py_truth({}{}, {})", self.r(), v.1, self.ln)),
            _ => {
                let fix = match (want, v.0) {
                    (Ty::Num, Ty::Text) => format!("to turn the text into a number, write:  {} = number(...)", name),
                    (Ty::Text, Ty::Num) => format!("to turn the number into text, write:  {} = text(...)", name),
                    _ => format!("use a new name for this value, like:  {}2 = ...", name),
                };
                self.e(format!("`{}` holds {}, but this line tries to put {} in it. A variable keeps the same kind of value.", name, tname(want), tname(v.0)), fix)
                    .map_err(|d: Diag| d.hl(name))
            }
        }
    }

    fn ex(&mut self, e: &Expr) -> R<V> {
        Ok(match e {
            Expr::Num(v) => Some((Ty::Num, if self.js { format!("{:?}", v) } else { format!("{:?}_f64", v) })),
            Expr::Str(s) => Some((Ty::Text, if self.js { format!("{:?}", s) } else { format!("String::from({:?})", s) })),
            Expr::Bool(x) => Some((Ty::Bool, x.to_string())),
            Expr::Var(n) if n == "result" && self.in_promise => {
                let f = self.cur.clone().unwrap();
                match self.fr[&f] {
                    Some(Ty::Unit) => return Err(dg(self.ln, "This function doesn't give back anything, so there's no `result`.", "add a  return  line, or promise something about what it changes.").hl("result")),
                    t => t.map(|t| (t, "result".to_string())),
                }
            }
            Expr::Quant(all, over, check) => {
                if let Some(n) = ["count", "item"].iter().find(|n| self.assigned.contains(**n) || self.params.iter().any(|p| p.0 == **n)) {
                    return Err(dg(self.ln, format!("`{}` is one of your own variables here, so `every` and `some` can't use it.", n), format!("rename your variable, like: my_{}", n)).hl(if *all { "every" } else { "some" }));
                }
                let word = if *all { "every" } else { "some" };
                let (t, oc) = q!(self.ex(over)?);
                let (t, oc) = if let Ty::Dict(_) = t { (Ty::List(E::Text), format!("dkeys({}{})", self.r(), oc)) } else { (t, oc) };
                if t == Ty::List(E::Unknown) {
                    return Ok(if self.fin { Some((Ty::Bool, all.to_string())) } else { None });
                }
                self.counted += 1;
                let k = self.counted;
                if let Ty::List(e) = t {
                    self.items.push((k, e));
                }
                let cv = self.ex(check);
                if let Ty::List(_) = t {
                    self.items.pop();
                }
                self.counted -= 1;
                let cv = q!(cv?);
                let cc = self.cond(cv, word)?;
                let hit = if *all { format!("!({})", cc) } else { format!("({})", cc) };
                let code = match (t, self.js) {
                    (Ty::List(_), true) => format!("(await (async () => {{ const l{k} = {oc}; for (let i{k} = 0; i{k} < l{k}.length; i{k}++) {{ const it{k} = l{k}[i{k}], c{k} = i{k} + 1; if ({hit}) return {}; }} return {all}; }})())", !all),
                    (Ty::List(_), false) => format!("{{ let l{k} = {oc}; let mut ok{k} = {all}; let mut i{k} = 0usize; loop {{ let it{k} = match l{k}.borrow().get(i{k}) {{ Some(x) => x.clone(), None => break }}; i{k} += 1; let c{k} = i{k} as f64; if {hit} {{ ok{k} = {}; break; }} }} ok{k} }}", !all),
                    (_, js) => {
                        let n = self.num((t, oc))?;
                        if js {
                            format!("(await (async () => {{ const n{k} = Math.trunc({n}); for (let c{k} = 1; c{k} <= n{k}; c{k}++) {{ if ({hit}) return {}; }} return {all}; }})())", !all)
                        } else {
                            format!("{{ let mut ok{k} = {all}; for i{k} in 1..=(({n}) as i64) {{ let c{k} = i{k} as f64; if {hit} {{ ok{k} = {}; break; }} }} ok{k} }}", !all)
                        }
                    }
                };
                Some((Ty::Bool, code))
            }
            Expr::Var(n) => {
                if let Some(i) = self.params.iter().position(|p| p.0 == *n) {
                    return Ok(self.params[i].1.map(|t| (t, self.rd(format!("l_{}", rid(n)), t))));
                }
                if n == "count" && self.counted > 0 && !self.assigned.contains(n) {
                    return Ok(Some((Ty::Num, format!("c{}", self.counted))));
                }
                if n == "item" && !self.assigned.contains(n) {
                    return match self.items.last() {
                        Some(&(k, e)) => Ok(Some((elem(e), self.rd(format!("it{}", k), elem(e))))),
                        None => Err(dg(self.ln, "`item` only works inside a loop over a list.", "like:  loop names   then   print(item)   then   end loop").hl("item")),
                    };
                }
                if !self.assigned.contains(n) {
                    if n == "count" {
                        return Err(dg(self.ln, "`count` only works inside a counting loop.", "use it between  loop 5  and  end loop.").hl("count"));
                    }
                    if n == "int" {
                        return Err(dg(self.ln, "`int` on its own isn't a Lakerek word.", "to ask for a whole number, write  int.input(\"question? \")").hl("int"));
                    }
                    if SHADOW.with(|s| s.borrow().contains(n.as_str())) {
                        return Err(dg(self.ln, format!("Your program uses `{}` as a name of its own, so the built-in `{}` is switched off.", n, n), format!("give yours another name everywhere, like: my_{}", n)).hl(n));
                    }
                    let cands: Vec<&str> = self.assigned.iter().map(|s| s.as_str()).chain(self.params.iter().map(|p| p.0.as_str())).collect();
                    let d = dg(self.ln, format!("`{}` is used here, but it was never given a value.", n), "").hl(n);
                    return Err(match suggest(n, cands.into_iter()) {
                        Some(s) => Diag { fix: format!("did you mean `{}`?", s), ..d }.swap(&s),
                        None => Diag {
                            fix: format!("give it a value on a line above, like:  {} = 0   (or if you meant the word itself, put it in quotes: \"{}\")", n, n),
                            ..d
                        }
                        .swap(&format!("\"{}\"", n)),
                    });
                }
                self.vars.get(n).map(|&t| (t, self.rd(format!("g.v_{}", rid(n)), t)))
            }
            Expr::Not(a) => {
                let a = q!(self.ex(a)?);
                if a.0 != Ty::Bool && a.0 != Ty::Py {
                    return Err(dg(self.ln, "`not` only works on checks.", "like: not age < 12").hl("not"));
                }
                Some((Ty::Bool, format!("(!{})", self.cond(a, "not")?)))
            }
            Expr::Neg(a) => {
                let a = q!(self.ex(a)?);
                if a.0 == Ty::Py {
                    Some((Ty::Py, format!("py_neg({}, {})", a.1, self.ln)))
                } else {
                    Some((Ty::Num, format!("(-{})", self.num(a)?)))
                }
            }
            Expr::Bin(op, l, r) => {
                let l = self.ex(l)?;
                let r = self.ex(r)?;
                let (l, r) = match (l, r) {
                    (Some(l), Some(r)) => (l, r),
                    _ => return Ok(None),
                };
                Some(self.bin(op, l, r)?)
            }
            Expr::Call(n, args) if n == "together" => return self.together(args),
            Expr::Call(n, args) => return self.call(n, args),
            Expr::Index(o, i) => {
                let ov = self.ex(o)?;
                let iv = self.ex(i)?;
                let (ov, iv) = match (ov, iv) {
                    (Some(a), Some(b)) => (a, b),
                    _ => return Ok(None),
                };
                let ln = self.ln;
                if let Ty::Dict(e) = ov.0 {
                    if e == E::Unknown {
                        if self.fin {
                            return self.e("Nothing is ever put in this dictionary, so there's nothing to take out.", "put things in first, like: ages \"Sam\" = 16");
                        }
                        return Ok(None);
                    }
                    let k = self.txt(iv)?;
                    return Ok(Some((elem(e), format!("dget({r}{}, {r}{}, {})", ov.1, k, ln, r = self.r()))));
                }
                let idx = self.num(iv)?;
                match ov.0 {
                    Ty::List(E::Unknown) => {
                        if self.fin {
                            return self.e("Nothing is ever put in this list, so there's nothing to take out.", "add things first, like: add \"Sam\" to names");
                        }
                        None
                    }
                    Ty::List(e) => Some((elem(e), if self.js { js_get(&ov.1, &idx, ln) } else { format!("lget({}{}, {}, {})", self.r(), ov.1, idx, ln) })),
                    Ty::Text => Some((Ty::Text, format!("tget({}{}, {}, {})", self.r(), ov.1, idx, ln))),
                    t => {
                        if let (Expr::Var(a), Expr::Var(b)) = (&**o, &**i) {
                            return Err(dg(ln, format!("`{} {}` has two names next to each other, with nothing between them.", a, b), format!("put something between them, like  {a} + {b}   or, to check for either one:  x = {a} or x = {b}"))
                                .hl(&format!("{} {}", a, b)));
                        }
                        return self.e(format!("Only lists and text can be numbered like this, but this is {}.", tname(t)), "make a list first, like: names = list(\"Sam\", \"Alex\")");
                    }
                }
            }
            Expr::Dot(o, name, args) => {
                let ov = self.ex(o)?;
                if let Some((Ty::Thing(i), oc)) = &ov {
                    let key = format!("{}.{}", self.things[*i as usize].0, name.to_lowercase());
                    if self.fnames.contains_key(&key) {
                        let mut vals = vec![ov.clone()];
                        for x in args.as_deref().unwrap_or(&[]) {
                            let v = self.ex(x)?;
                            if let Some((Ty::Unit, _)) = v {
                                return self.unit_err();
                            }
                            vals.push(v);
                        }
                        let want = self.fnames[&key].len();
                        if vals.len() != want {
                            return Err(dg(self.ln, format!("`{}` needs {} input{} but got {}.", name, want - 1, if want == 2 { "" } else { "s" }, vals.len() - 1), "give it the right number of inputs.").hl(name));
                        }
                        return self.call_user(&key, vals);
                    }
                    let is_part = self.things[*i as usize].1.contains(&name.to_lowercase());
                    return self.field(*i as usize, oc.clone(), name, args.as_ref().map_or(false, |a| !a.is_empty() || !is_part));
                }
                let mut parts = Vec::new();
                let mut known = ov.is_some();
                if let Some(a) = args {
                    for x in a {
                        match self.ex(x)? {
                            Some((Ty::Unit, _)) => return self.unit_err(),
                            Some(v) => parts.push(self.topy(v)?),
                            None => known = false,
                        }
                    }
                }
                if !known {
                    return Ok(None);
                }
                let obj = self.topy(ov.unwrap())?;
                let ln = self.ln;
                if self.js {
                    let f = format!("py_get({}, {:?}, {})", obj, name, ln);
                    return Ok(Some((Ty::Py, match args {
                        None => f,
                        Some(_) => format!("py_call({}, [{}], {})", f, parts.join(", "), ln),
                    })));
                }
                let tail = match args {
                    None => "f".to_string(),
                    Some(_) => format!("py_call(&f, vec![{}], {})", parts.join(", "), ln),
                };
                Some((Ty::Py, format!("{{ let o = {}; let f = py_get(&o, {:?}, {}); {} }}", obj, name, ln, tail)))
            }
        })
    }

    // in proven code, whole numbers past 2^53 stop the program instead of losing digits
    fn exact(&self, code: String) -> String {
        match &self.guard {
            Some(g) => format!("xq_{}({}, {})", g, code, self.ln),
            None => code,
        }
    }

    fn bin(&self, op: &str, l: (Ty, String), r: (Ty, String)) -> R<(Ty, String)> {
        if l.0 == Ty::Unit || r.0 == Ty::Unit {
            return self.unit_err();
        }
        let ln = self.ln;
        if op == "has" {
            return match (l.0, r.0) {
                (Ty::List(e), t) if Some(e) == to_elem(t) => Ok((Ty::Bool, format!("lhas({}{}, {}{})", self.r(), l.1, self.r(), r.1))),
                (Ty::List(E::Unknown), _) => Ok((Ty::Bool, "false".into())),
                (Ty::List(_), t) => self.e(format!("This is {}, so it can't have {} in it.", tname(l.0), tname(t)), "check for the same kind of thing the list holds."),
                (Ty::Text, _) => Ok((Ty::Bool, format!("thas({}{}, {}{})", self.r(), l.1, self.r(), self.txt(r)?))),
                (Ty::Dict(_), _) => Ok((Ty::Bool, format!("dhas({}{}, {}{})", self.r(), l.1, self.r(), self.txt(r)?))),
                _ => self.e("`has` checks what's inside a list or some text.", "like: if names has \"Sam\"   or   if word has \"a\""),
            };
        }
        // two lists are equal when they hold the same things in the same order
        if let (Ty::List(a), Ty::List(b), "==" | "!=") = (l.0, r.0, op) {
            if a != b && a != E::Unknown && b != E::Unknown {
                return self.e(format!("These lists hold different kinds of things: {} and {}.", tname(l.0), tname(r.0)), "compare lists that hold the same kind of thing.");
            }
            if a != b {
                return Ok((Ty::Bool, if op == "==" { "false".into() } else { "true".into() }));
            }
            return Ok((Ty::Bool, if self.js { format!("{}leq({}, {})", if op == "!=" { "!" } else { "" }, l.1, r.1) } else { format!("{}same(&({}), &({}))", if op == "!=" { "!" } else { "" }, l.1, r.1) }));
        }
        if matches!(l.0, Ty::List(_)) || matches!(r.0, Ty::List(_)) {
            return self.e("Lists can't be used with this sign.", "use one thing from the list, like: names 1   or check with  has.");
        }
        if matches!(l.0, Ty::Dict(_)) || matches!(r.0, Ty::Dict(_)) {
            return self.e("Dictionaries can't be used with this sign.", "use one thing from it, like: ages \"Sam\"   or check with  has.");
        }
        if matches!(l.0, Ty::Thing(_)) || matches!(r.0, Ty::Thing(_)) {
            if l.0 == r.0 && (op == "==" || op == "!=") {
                return Ok((Ty::Bool, format!("({} {} {})", l.1, op, r.1)));
            }
            return self.e("Things can only be checked with = or !=, to see if they're the same thing.", "to compare a part, write it like: if p.health < 10");
        }
        let is_cmp = matches!(op, "==" | "!=" | "<" | ">" | "<=" | ">=");
        if (l.0 == Ty::Py || r.0 == Ty::Py) && !(op == "+" && (l.0 == Ty::Text || r.0 == Ty::Text)) {
            if op == "and" || op == "or" {
                let j = if op == "and" { "&&" } else { "||" };
                return Ok((Ty::Bool, format!("({} {} {})", self.cond(l, op)?, j, self.cond(r, op)?)));
            }
            if is_cmp {
                let k = match op { "<" => 0, "<=" => 1, "==" => 2, "!=" => 3, ">" => 4, _ => 5 };
                return Ok((Ty::Bool, format!("py_cmp({}, {}, {}, {})", k, self.topy(l)?, self.topy(r)?, ln)));
            }
            return Ok((Ty::Py, format!("py_op({:?}, {}, {}, {})", op, self.topy(l)?, self.topy(r)?, ln)));
        }
        Ok(match op {
            "+" => {
                if l.0 == Ty::Text || r.0 == Ty::Text {
                    (Ty::Text, if self.js { format!("({} + {})", self.txt(l)?, self.txt(r)?) } else { format!("cat({}, &{})", self.txt(l)?, self.txt(r)?) })
                } else {
                    (Ty::Num, self.exact(format!("({} + {})", self.num(l)?, self.num(r)?)))
                }
            }
            "-" | "*" => (Ty::Num, self.exact(format!("({} {} {})", self.num(l)?, op, self.num(r)?))),
            "/" => (Ty::Num, format!("div({}, {}, {})", self.num(l)?, self.num(r)?, ln)),
            "%" => (Ty::Num, format!("rem({}, {}, {})", self.num(l)?, self.num(r)?, ln)),
            "and" | "or" => {
                if l.0 != Ty::Bool || r.0 != Ty::Bool {
                    return Err(dg(ln, format!("`{}` joins two checks.", op), format!("like: age > 12 {} age < 20", op)).hl(op));
                }
                (Ty::Bool, format!("({} {} {})", l.1, if op == "and" { "&&" } else { "||" }, r.1))
            }
            _ => {
                if l.0 == Ty::Bool || r.0 == Ty::Bool {
                    if l.0 != r.0 || !(op == "==" || op == "!=") {
                        return self.e("true/false can only be checked with = or !=.", "like: if happy = true");
                    }
                    (Ty::Bool, format!("({} {} {})", l.1, op, r.1))
                } else if l.0 == Ty::Text && r.0 == Ty::Text {
                    (Ty::Bool, format!("({} {} {})", l.1, op, r.1))
                } else {
                    (Ty::Bool, format!("({} {} {})", self.num(l)?, op, self.num(r)?))
                }
            }
        })
    }

    fn call(&mut self, n: &str, args: &[Expr]) -> R<V> {
        let mut vals: Vec<V> = Vec::new();
        if n == "either__" {
            let c = self.ex(&args[0])?;
            let (x, y) = (self.ex(&args[1])?, self.ex(&args[2])?);
            let Some(c) = c else { return Ok(None) };
            let c = self.cond(c, "if")?;
            return match (x, y) {
                (Some(x), Some(y)) if x.0 == y.0 && x.0 != Ty::Unit => Ok(Some((x.0, if self.js { format!("({} ? {} : {})", c, x.1, y.1) } else { format!("(if {} {{ {} }} else {{ {} }})", c, x.1, y.1) }))),
                (Some(x), Some(y)) => Err(dg(self.ln, format!("This `if` gives {} one way and {} the other.", tname(x.0), tname(y.0)), "both sides need the same kind of value.").hl("if")),
                (Some(x), None) | (None, Some(x)) => Ok(Some(x)),
                _ => Ok(None),
            };
        }
        for a in args {
            let v = self.ex(a)?;
            if let Some((Ty::Unit, _)) = v {
                return Err(dg(self.ln, format!("Something inside `{}( )` doesn't give back a value.", n), "only functions that use  return  give back a value.").hl(n));
            }
            vals.push(v);
        }
        if builtin(n).is_some() {
            if vals.iter().any(|v| v.is_none()) {
                return Ok(None);
            }
            let mut a: Vec<(Ty, String)> = vals.into_iter().map(|v| v.unwrap()).collect();
            let one = |a: &mut Vec<(Ty, String)>| a.remove(0);
            let r = self.r();
            if self.js {
                if let Some(v) = self.call_js(n, &mut a)? {
                    return Ok(Some(v));
                }
            }
            return Ok(Some(match n {
                "print" => {
                    let mut s = String::from("{ let mut s = String::new();");
                    for (i, v) in a.into_iter().enumerate() {
                        if i > 0 {
                            s.push_str(" s.push(' ');");
                        }
                        s.push_str(&format!(" s.push_str(&{});", self.txt(v)?));
                    }
                    s.push_str(" say(s); }");
                    (Ty::Unit, s)
                }
                "ask" | "input" => {
                    let p = if a.is_empty() { "String::new()".to_string() } else { self.txt(one(&mut a))? };
                    (Ty::Text, if self.tasks { format!("{{ let p = {}; gil_off(); let s = ask(p); gil_on(g); s }}", p) } else { format!("ask({})", p) })
                }
                "int.input" => {
                    let p = if a.is_empty() { "String::new()".to_string() } else { self.txt(one(&mut a))? };
                    (Ty::Num, if self.tasks { format!("{{ let p = {}; gil_off(); let n = ask_int(p); gil_on(g); n }}", p) } else { format!("ask_int({})", p) })
                }
                "whole" => {
                    let x = self.num(one(&mut a))?;
                    (Ty::Bool, format!("is_whole({})", x))
                }
                "before" => {
                    if !self.in_spec {
                        return Err(dg(self.ln, "`before` only works in  promise,  always  and  prove  lines.", "to use an old value in your program, save it in a variable first.").hl("before"));
                    }
                    one(&mut a)
                }
                "min" | "max" => {
                    let x = self.num(one(&mut a))?;
                    let y = self.num(one(&mut a))?;
                    (Ty::Num, format!("{}2({}, {})", n, x, y))
                }
                "power" => {
                    let x = self.num(one(&mut a))?;
                    let y = self.num(one(&mut a))?;
                    (Ty::Num, self.exact(format!("power({}, {})", x, y)))
                }
                "ceiling" => (Ty::Num, format!("ceiling({})", self.num(one(&mut a))?)),
                "clamp" | "mix" => {
                    let (x, y, z) = (self.num(one(&mut a))?, self.num(one(&mut a))?, self.num(one(&mut a))?);
                    (Ty::Num, format!("{}3({}, {}, {})", n, x, y, z))
                }
                "angle" => {
                    let (x, y) = (self.num(one(&mut a))?, self.num(one(&mut a))?);
                    (Ty::Num, format!("angle({}, {})", x, y))
                }
                "clock" => (Ty::Num, "(seconds() * 1000.0)".into()),
                "fill" => {
                    let k = self.num(one(&mut a))?;
                    let v = one(&mut a);
                    let Some(e) = to_elem(v.0) else {
                        return self.e(format!("A list can't be filled with {}.", tname(v.0)), "like: fill(100, 0)");
                    };
                    (Ty::List(e), if self.js { format!("lfill({}, {}, {})", k, v.1, self.ln) } else { format!("lfill({}, {}, {})", k, v.1, self.ln) })
                }
                "roundbox" => {
                    for (i, v) in a.into_iter().enumerate() {
                        if i < 5 { self.num(v)?; } else { self.txt(v)?; }
                    }
                    (Ty::Unit, "()".into())
                }
                _ if game_word(n).is_some() => {
                    let (_, sig, out, how) = *game_word(n).unwrap();
                    let least = sig.chars().filter(|c| c.is_lowercase()).count();
                    if a.len() < least || a.len() > sig.len() {
                        return self.e(format!("`{}` needs {} thing{} after it.", n, if least == sig.len() { least.to_string() } else { format!("{} to {}", least, sig.len()) }, if sig.len() == 1 { "" } else { "s" }), format!("like: {}", how));
                    }
                    let mut code = Vec::new();
                    for (c, v) in sig.to_lowercase().chars().zip(a.into_iter()) {
                        code.push(match c {
                            'n' => self.num(v)?,
                            't' => self.txt(v)?,
                            _ => match v.0 {
                                Ty::List(E::Num | E::Unknown) => v.1,
                                t => return self.e(format!("`{}` needs a list of numbers here, but this is {}.", n, tname(t)), format!("like: {}", how)),
                            },
                        });
                    }
                    let (t, dummy) = match out { 'n' => (Ty::Num, "0.0_f64"), 't' => (Ty::Text, "String::new()"), 'y' => (Ty::Bool, "false"), _ => (Ty::Unit, "()") };
                    code.insert(0, self.ln.to_string());
                    (t, if self.js { format!("x_{}({})", n, code.join(", ")) } else { dummy.to_string() })
                }
                "seconds" => (Ty::Num, "seconds()".into()),
                "upper" | "lower" | "trim" => (Ty::Text, format!("t{}({r}{})", n, self.txt(one(&mut a))?)),
                "find" => {
                    let v = one(&mut a);
                    let x = one(&mut a);
                    match v.0 {
                        Ty::List(E::Unknown) => (Ty::Num, if self.js { "0".into() } else { "0.0_f64".into() }),
                        Ty::List(e) if to_elem(x.0) == Some(e) => (Ty::Num, format!("lfind({r}{}, {r}{})", v.1, x.1)),
                        Ty::Text => (Ty::Num, format!("tfind({r}{}, {r}{})", v.1, self.txt(x)?)),
                        t => return self.e(format!("`find` looks for something in a list or text, but this looks for {} in {}.", tname(x.0), tname(t)), "like: find(names, \"Sam\")   gives its place, or 0"),
                    }
                }
                "sum" | "average" | "biggest" | "smallest" => {
                    let v = one(&mut a);
                    match v.0 {
                        Ty::List(E::Num) => (Ty::Num, format!("l{}({r}{}, {})", n, v.1, self.ln)),
                        Ty::List(E::Unknown) if n == "sum" => (Ty::Num, if self.js { "0".into() } else { "0.0_f64".into() }),
                        Ty::List(E::Unknown) => (Ty::Num, if self.js { format!("l{}([], {})", n, self.ln) } else { format!("l{}(&newlst(Vec::<f64>::new()), {})", n, self.ln) }),
                        t => return self.e(format!("`{}` needs a list of numbers, but this is {}.", n, tname(t)), format!("like: {}([4, 8, 2])", n)),
                    }
                }
                "unique" | "shuffle" => {
                    let v = one(&mut a);
                    match v.0 {
                        Ty::List(E::Unknown) if n == "shuffle" => (Ty::Unit, if self.js { "0".into() } else { "()".into() }),
                        Ty::List(E::Unknown) => v,
                        Ty::List(_) => (if n == "unique" { v.0 } else { Ty::Unit }, format!("l{}({r}{})", n, v.1)),
                        t => return self.e(format!("`{}` works on a list, but this is {}.", n, tname(t)), format!("like: {}", example(n))),
                    }
                }
                "starts" | "ends" => {
                    let x = self.txt(one(&mut a))?;
                    let y = self.txt(one(&mut a))?;
                    let w = if n == "starts" { "With" } else { "sWith" };
                    (Ty::Bool, if self.js { format!("{}.{}{}({})", x, if n == "starts" { "starts" } else { "end" }, w, y) } else { format!("({}).{}_with(&*({}))", x, n, y) })
                }
                "json" => {
                    let v = one(&mut a);
                    let code = match v.0 {
                        Ty::Py => return self.e("Python values can't be turned into JSON here.", "turn it into a Lakerek value first, like: text(x)"),
                        Ty::Unit => return self.e("There's no value here to turn into JSON.", "like: json(names)"),
                        Ty::List(E::Unknown) if v.1.starts_with("newlst(") => "String::from(\"[]\")".to_string(),
                        _ if self.js => format!("tojson({})", v.1),
                        _ => format!("({}).js()", v.1),
                    };
                    (Ty::Text, code)
                }
                "dig" | "dig_all" => {
                    let x = self.txt(one(&mut a))?;
                    let y = self.txt(one(&mut a))?;
                    (if n == "dig" { Ty::Text } else { Ty::List(E::Text) }, format!("{}({r}{}, {r}{}, {})", n, x, y, self.ln))
                }
                "fetch" | "send" => {
                    let u = self.txt(one(&mut a))?;
                    let data = if n == "send" {
                        let v = one(&mut a);
                        if matches!(v.0, Ty::Py | Ty::Unit) {
                            return self.e("`send` needs something to send.", "like: send(\"https://example.com/scores\", score)");
                        }
                        Some(if v.0 == Ty::Text { format!("as_json({})", v.1) } else if self.js { format!("tojson({})", v.1) } else { format!("({}).js()", v.1) })
                    } else {
                        None
                    };
                    (Ty::Text, match (self.js, data) {
                        (true, d) => format!("(await web_get({}, {}, {}))", u, d.unwrap_or("null".into()), self.ln),
                        (false, d) => format!("{{ let u = {}; let d = {}; gil_off(); let r = web_get(&u, d, {}); gil_on(g); r }}", u, d.map_or("None".into(), |d| format!("Some({})", d)), self.ln),
                    })
                }
                "env" => (Ty::Text, format!("env_get(&{})", self.txt(one(&mut a))?)),
                "args" => (Ty::List(E::Text), "args_list()".into()),
                "files" => (Ty::List(E::Text), format!("files_in(&{}, {})", self.txt(one(&mut a))?, self.ln)),
                "exists" => (Ty::Bool, format!("file_exists({r}{})", self.txt(one(&mut a))?)),
                "command" => (Ty::Text, format!("{{ let c = {}; gil_off(); let r = run_program(&c, {}); gil_on(g); r }}", self.txt(one(&mut a))?, self.ln)),
                "serve" => {
                    if a.is_empty() || a.len() > 2 {
                        return self.e("`serve` needs a port number.", "like: serve 8080   or, so your whole network can use it:  serve 8080 everyone");
                    }
                    let p = self.num(one(&mut a))?;
                    let who = if a.is_empty() { "String::new()".to_string() } else { self.txt(one(&mut a))? };
                    (Ty::Unit, format!("{{ let p = {}; let w = {}; api_serve(g, p, &w, {}) }}", p, who, self.ln))
                }
                "share" => (Ty::Unit, format!("api_share(&{}, {})", self.txt(one(&mut a))?, self.ln)),
                "refuse" => {
                    let c = self.num(one(&mut a))?;
                    let m = self.txt(one(&mut a))?;
                    (Ty::Unit, format!("{{ let c = {}; let m = {}; refuse(c, m, {}); }}", c, m, self.ln))
                }
                "header" => (Ty::Text, format!("web_header(&{})", self.txt(one(&mut a))?)),
                "html" => (Ty::Text, format!("as_html({})", self.txt(one(&mut a))?)),
                "cookie" => (Ty::Text, format!("web_cookie(&{})", self.txt(one(&mut a))?)),
                "give_cookie" => {
                    let (c, v, d) = (self.txt(one(&mut a))?, self.txt(one(&mut a))?, self.num(one(&mut a))?);
                    (Ty::Unit, format!("{{ let c = {}; let v = {}; let d = {}; api_cookie(&c, &v, d, {}) }}", c, v, d, self.ln))
                }
                "limit" => {
                    if a.len() < 2 || a.len() > 3 {
                        return self.e("`limit` needs how many times, and in how many seconds.", "like: limit 5, 60   which is 5 times a minute for each visitor");
                    }
                    let (n, s) = (self.num(one(&mut a))?, self.num(one(&mut a))?);
                    let w = if a.is_empty() { "None".to_string() } else { format!("Some({})", self.txt(one(&mut a))?) };
                    (Ty::Unit, format!("{{ let n = {}; let s = {}; let w = {}; api_limit(g, n, s, w, {}) }}", n, s, w, self.ln))
                }
                "visit" => {
                    if a.is_empty() || a.len() > 2 {
                        return self.e("`visit` needs an address from this program.", "like: visit(\"/hello/Sam\")   or   visit(\"POST /players\", data)");
                    }
                    let u = self.txt(one(&mut a))?;
                    let d = if a.is_empty() { "None".to_string() } else { format!("Some(({}).js())", one(&mut a).1) };
                    (Ty::Text, format!("{{ let u = {}; let d = {}; api_visit(g, &u, d, {}) }}", u, d, self.ln))
                }
                "number" => (Ty::Num, self.num(one(&mut a))?),
                "text" => (Ty::Text, self.txt(one(&mut a))?),
                "random" => {
                    let x = self.num(one(&mut a))?;
                    let y = self.num(one(&mut a))?;
                    (Ty::Num, format!("rnd({}, {})", x, y))
                }
                "round" if a.len() == 2 => {
                    let x = self.num(one(&mut a))?;
                    (Ty::Num, format!("round_to({}, {})", x, self.num(one(&mut a))?))
                }
                "today" => (Ty::Text, "today_txt()".into()),
                "timenow" => (Ty::Text, "time_txt()".into()),
                "say" => (Ty::Unit, format!("speak({})", self.txt(one(&mut a))?)),
                "secret" => (Ty::Text, format!("secret({}, {})", self.num(one(&mut a))?, self.ln)),
                "hash" => (Ty::Text, format!("sha256(&{})", self.txt(one(&mut a))?)),
                "seal" => {
                    let (m, k) = (self.txt(one(&mut a))?, self.txt(one(&mut a))?);
                    (Ty::Text, format!("{{ let m = {}; let k = {}; sign_txt(&m, &k, {}) }}", m, k, self.ln))
                }
                "sealed" => {
                    let (m, k, s) = (self.txt(one(&mut a))?, self.txt(one(&mut a))?, self.txt(one(&mut a))?);
                    (Ty::Bool, format!("{{ let m = {}; let k = {}; let s = {}; signed_ok(&m, &k, &s, {}) }}", m, k, s, self.ln))
                }
                "lock" => (Ty::Text, format!("lock_pass(&{}, {})", self.txt(one(&mut a))?, self.ln)),
                "unlocks" => {
                    let (p, l) = (self.txt(one(&mut a))?, self.txt(one(&mut a))?);
                    (Ty::Bool, format!("{{ let p = {}; let l = {}; unlocks(&p, &l) }}", p, l))
                }
                "round" | "sqrt" | "abs" | "floor" => (Ty::Num, format!("({}).{}()", self.num(one(&mut a))?, n)),
                "sin" | "cos" => (Ty::Num, format!("({}).to_radians().{}()", self.num(one(&mut a))?, n)),
                "camera" | "spin" | "light" | "fog" => {
                    let mut ns = Vec::new();
                    while !a.is_empty() {
                        ns.push(self.num(one(&mut a))?);
                    }
                    (Ty::Unit, format!("w_{}({}, {})", n, ns.join(", "), self.ln))
                }
                "dictionary" => {
                    if a.len() % 2 == 1 {
                        return self.e("A dictionary needs pairs: a key, then its value.", "like: dictionary(\"Sam\", 16, \"Alex\", 15)");
                    }
                    let mut pairs = Vec::new();
                    let mut e = E::Unknown;
                    while !a.is_empty() {
                        let k = one(&mut a);
                        let v = one(&mut a);
                        if k.0 != Ty::Text {
                            return self.e(format!("Dictionary keys must be text, but this one is {}.", tname(k.0)), "put the key in quotes, like: dictionary(\"Sam\", 16)");
                        }
                        let Some(ve) = to_elem(v.0) else {
                            return self.e(format!("A dictionary can hold numbers, text, true/false or things, but not {}.", tname(v.0)), "put simple values in it.");
                        };
                        if e != E::Unknown && e != ve {
                            return self.e("A dictionary holds one kind of value, but this one mixes them.", "make the values all numbers, or all text.");
                        }
                        e = ve;
                        pairs.push((k.1, v.1));
                    }
                    let code = if self.js {
                        format!("new Map([{}])", pairs.iter().map(|(k, v)| format!("[{}, {}]", k, v)).collect::<Vec<_>>().join(", "))
                    } else {
                        format!("newdct(vec![{}])", pairs.iter().map(|(k, v)| format!("({}, {})", k, v)).collect::<Vec<_>>().join(", "))
                    };
                    (Ty::Dict(e), code)
                }
                "keys" => {
                    let v = one(&mut a);
                    match v.0 {
                        Ty::Dict(_) => (Ty::List(E::Text), format!("dkeys({r}{})", v.1)),
                        Ty::Text => (Ty::List(E::Text), format!("jkeys({r}{}, {})", v.1, self.ln)),
                        t => return self.e(format!("`keys` gives the keys of a dictionary, but this is {}.", tname(t)), "like: keys(ages)"),
                    }
                }
                "part" => {
                    let v = one(&mut a);
                    let x = self.num(one(&mut a))?;
                    let y = self.num(one(&mut a))?;
                    match v.0 {
                        Ty::List(e) => (Ty::List(e), format!("lpart({r}{}, {}, {})", v.1, x, y)),
                        Ty::Text => (Ty::Text, format!("tpart({r}{}, {}, {})", v.1, x, y)),
                        t => return self.e(format!("`part` cuts a piece out of text or a list, but this is {}.", tname(t)), "like: part(\"hello\", 2, 4)   gives  ell"),
                    }
                }
                "sort" | "reverse" => {
                    let v = one(&mut a);
                    match v.0 {
                        Ty::List(E::Thing(_)) if n == "sort" => return self.e("A list of things can't be sorted: Lakerek can't tell which thing comes first.", "sort a list of numbers or text instead."),
                        Ty::List(_) => (Ty::Unit, format!("l{}({r}{})", n, v.1)),
                        t => return self.e(format!("`{}` works on a list, but this is {}.", n, tname(t)), format!("like: {}(names)", n)),
                    }
                }
                "join" => {
                    let v = one(&mut a);
                    let sep = self.txt(one(&mut a))?;
                    match v.0 {
                        Ty::List(_) => (Ty::Text, format!("ljoin({r}{}, {r}{})", v.1, sep)),
                        t => return self.e(format!("`join` sticks the things in a list together, but this is {}.", tname(t)), "like: join(names, \", \")"),
                    }
                }
                "length" => {
                    let v = one(&mut a);
                    if let Ty::Dict(_) = v.0 {
                        (Ty::Num, format!("dlen(&{})", v.1))
                    } else if let Ty::Thing(_) = v.0 {
                        return self.e("A thing doesn't have a length.", "use one of its parts, like: length(p.name)");
                    } else if v.0 == Ty::List(E::Unknown) && v.1.starts_with("newlst(") {
                        (Ty::Num, "0.0_f64".to_string())
                    } else if matches!(v.0, Ty::List(_)) {
                        (Ty::Num, format!("llen(&({}))", v.1))
                    } else {
                        (Ty::Num, format!("(({}).chars().count() as f64)", self.txt(v)?))
                    }
                }
                "wait" => {
                    let n = self.num(one(&mut a))?;
                    (Ty::Unit, if self.tasks { format!("{{ let s = {}; gil_off(); wait(s); gil_on(g); }}", n) } else { format!("wait({})", n) })
                }
                "list" => {
                    let e = match a.first() {
                        None => E::Unknown,
                        Some(v) => match to_elem(v.0) {
                            Some(e) => e,
                            None => return self.e(format!("A list can hold numbers, text or true/false, but not {}.", tname(v.0)), "put simple values in it, like: list(1, 2, 3)"),
                        },
                    };
                    if a.iter().any(|v| to_elem(v.0) != Some(e)) {
                        return self.e("A list holds one kind of thing, but this one mixes them.", "make them all numbers, or all text, like: list(\"Sam\", \"Alex\")");
                    }
                    let codes: Vec<String> = a.into_iter().map(|v| v.1).collect();
                    (Ty::List(e), if codes.is_empty() { "newlst(Vec::new())".to_string() } else { format!("newlst(vec![{}])", codes.join(", ")) })
                }
                "pick" => {
                    let v = one(&mut a);
                    match v.0 {
                        Ty::List(E::Unknown) if !self.fin => return Ok(None),
                        Ty::List(E::Unknown) => return self.e("Nothing is ever put in this list, so there's nothing to pick.", "add things first, like: add \"Sam\" to names"),
                        Ty::List(e) => (elem(e), format!("lpick({r}{}, {})", v.1, self.ln)),
                        t => return self.e(format!("`pick` chooses from a list, but this is {}.", tname(t)), "like: pick(names)"),
                    }
                }
                "save" => {
                    let f = self.txt(one(&mut a))?;
                    let v = self.txt(one(&mut a))?;
                    (Ty::Unit, format!("fsave({r}{}, {r}{}, {})", f, v, self.ln))
                }
                "load" => (Ty::Text, format!("fload({r}{})", self.txt(one(&mut a))?)),
                "clear" => (Ty::Unit, if self.uses_win { "w_clear()".into() } else { "term_clear()".into() }),
                "beep" => (Ty::Unit, "beep()".into()),
                "sound" => {
                    let f = self.num(one(&mut a))?;
                    let d = self.num(one(&mut a))?;
                    (Ty::Unit, format!("sound({}, {})", f, d))
                }
                "red" | "green" | "yellow" | "blue" | "purple" | "cyan" => {
                    let code = match n { "red" => "91", "green" => "92", "yellow" => "93", "blue" => "94", "purple" => "95", _ => "96" };
                    (Ty::Text, format!("colour({:?}, {})", code, self.txt(one(&mut a))?))
                }
                "window" => {
                    let w = self.num(one(&mut a))?;
                    let h = self.num(one(&mut a))?;
                    let t = if a.is_empty() { if self.js { "\"Lakerek\"" } else { "String::from(\"Lakerek\")" }.to_string() } else { self.txt(one(&mut a))? };
                    (Ty::Unit, format!("w_window({}, {}, {}, {})", w, h, t, self.ln))
                }
                "color" => (Ty::Unit, format!("w_color({}, {})", self.txt(one(&mut a))?, self.ln)),
                "circle" | "box" | "line" | "write" | "cube" | "ball" | "block" | "cone" | "tube" => {
                    let need = shape_arity(n).unwrap();
                    let colour = if a.len() > need { Some(self.txt(a.pop().unwrap())?) } else { None };
                    let mut ns = Vec::new();
                    while !a.is_empty() {
                        let v = one(&mut a);
                        ns.push(if n == "write" && a.is_empty() { self.txt(v)? } else { self.num(v)? });
                    }
                    let draw = format!("w_{}({}, {})", n, ns.join(", "), self.ln);
                    (Ty::Unit, match colour {
                        Some(c) => format!("{{ w_color({}, {}); {} }}", c, self.ln, draw),
                        None => draw,
                    })
                }
                "show" => {
                    self.saw_show = true;
                    (Ty::Unit, format!("w_show({})", self.ln))
                }
                "key" | "pressed" => (Ty::Bool, format!("w_key({}, {})", self.txt(one(&mut a))?, self.ln)),
                "mousex" | "mousey" => (Ty::Num, format!("w_{}({})", n, self.ln)),
                "click" => (Ty::Bool, format!("w_click({})", self.ln)),
                "rightclick" => (Ty::Bool, format!("w_rclick({})", self.ln)),
                "now" => (Ty::Text, "now_txt()".into()),
                "append" => {
                    let f = self.txt(one(&mut a))?;
                    let t = self.txt(one(&mut a))?;
                    (Ty::Unit, format!("fappend({r}{}, {r}{}, {})", f, t, self.ln))
                }
                "readlines" => (Ty::List(E::Text), format!("freadlines({r}{})", self.txt(one(&mut a))?)),
                "split" => {
                    let x = self.txt(one(&mut a))?;
                    let y = self.txt(one(&mut a))?;
                    (Ty::List(E::Text), format!("tsplit({r}{}, {r}{})", x, y))
                }
                "replace" => {
                    let x = self.txt(one(&mut a))?;
                    let y = self.txt(one(&mut a))?;
                    let z = self.txt(one(&mut a))?;
                    (Ty::Text, format!("treplace({r}{}, {r}{}, {r}{})", x, y, z))
                }
                "safe" => (Ty::Text, format!("tsafe({r}{})", self.txt(one(&mut a))?)),
                "isnumber" => (Ty::Bool, format!("isnum({r}{})", self.txt(one(&mut a))?)),
                "listen" => (Ty::Unit, format!("web_listen({}, {})", self.num(one(&mut a))?, self.ln)),
                "visitor" => (Ty::Text, if self.tasks { format!("{{ gil_off(); let r = web_next({}); gil_on(g); r }}", self.ln) } else { format!("web_next({})", self.ln) }),
                "method" => (Ty::Text, format!("web_method({})", self.ln)),
                "posted" => (Ty::Text, format!("web_posted(&{}, {})", self.txt(one(&mut a))?, self.ln)),
                "reply" => (Ty::Unit, format!("web_reply_text({}, {})", self.txt(one(&mut a))?, self.ln)),
                "reply_file" => (Ty::Unit, format!("web_reply_file(&{}, {})", self.txt(one(&mut a))?, self.ln)),
                "notfound" => (Ty::Unit, format!("web_notfound({})", self.ln)),
                _ => unreachable!(),
            }));
        }
        self.call_user(n, vals)
    }

    // which version of a function to call: c_ checks what it needs first, p_ is a copy for proven code
    fn fname(&self, n: &str) -> String {
        let kind = if self.contracts.contains(n) { if self.trust { "f" } else { "c" } } else if self.trust && self.helpers.contains(n) { "p" } else { "f" };
        format!("{}_{}", kind, rid(n))
    }

    // a function the user made (or a new thing), with its inputs already worked out
    fn call_user(&mut self, n: &str, vals: Vec<V>) -> R<V> {
        if let Some(ti) = self.things.iter().position(|t| t.0 == n) {
            return self.make_thing(ti, vals);
        }
        let pnames = self.fnames[n].clone();
        let mut code = String::from("{ ");
        let mut js_args: Vec<String> = Vec::new();
        let mut known = true;
        for (i, v) in vals.into_iter().enumerate() {
            match v {
                None => known = false,
                Some((t, c)) => {
                    match self.fp[n][i] {
                        None => {
                            self.fp.get_mut(n).unwrap()[i] = Some(t);
                            if self.cur.as_deref() == Some(n) {
                                self.params[i].1 = Some(t);
                            }
                            self.changed = true;
                        }
                        Some(pt) if merge(pt, t).is_none() => {
                            return Err(dg(
                                self.ln,
                                format!("`{}` was given {} for `{}` before, but here it gets {}. An input always takes the same kind of value.", n, tname(pt), pnames[i], tname(t)),
                                format!("give `{}` {} here too.", n, tname(pt)),
                            )
                            .hl(n))
                        }
                        // first only an empty list, now a list of something
                        Some(pt) if merge(pt, t) != Some(pt) => {
                            let m = merge(pt, t);
                            self.fp.get_mut(n).unwrap()[i] = m;
                            if self.cur.as_deref() == Some(n) {
                                self.params[i].1 = m;
                            }
                            self.changed = true;
                        }
                        _ => {}
                    }
                    js_args.push(c.clone());
                    code.push_str(&format!("let a{} = {}; ", i, c));
                }
            }
        }
        let call_args: Vec<String> = (0..pnames.len()).map(|i| format!(", a{}", i)).collect();
        code.push_str(&format!("let _c = Cs::at({}); {}(g{}) }}", self.ln, self.fname(n), call_args.concat()));
        if self.js {
            code = if self.tasks { format!("({}{}({}))", JS_CALL, self.fname(n), js_args.join(", ")) } else { format!("($cs.push({}), $csPop({}{}({})))", self.ln, JS_CALL, self.fname(n), js_args.join(", ")) };
        }
        if !known {
            return Ok(None);
        }
        Ok(self.fr[n].map(|t| (t, code)))
    }

    // p.health  (reading a part of a thing)
    fn field(&mut self, i: usize, oc: String, name: &str, called: bool) -> R<V> {
        let name = name.to_lowercase();
        let (tn, parts) = self.things[i].clone();
        let Some(k) = parts.iter().position(|p| *p == name) else {
            if called {
                return Err(dg(self.ln, format!("`{}` has no function called `{}`.", tn, name), format!("make one, like:  function {}.{} =", tn, name)).hl(&name));
            }
            let d = dg(self.ln, format!("`{}` has no part called `{}`. Its parts are: {}", tn, name, parts.join(", ")), "").hl(&name);
            return Err(match suggest(&name, parts.iter().map(|s| s.as_str())) {
                Some(s) => Diag { fix: format!("did you mean `{}`?", s), ..d }.swap(&s),
                None => Diag { fix: format!("add it to the line  thing {} has ...", tn), ..d },
            });
        };
        if called {
            return Err(dg(self.ln, format!("`{}` is a part of a thing, not a function.", name), format!("leave out the ( ), like: p.{}", name)).hl(&name));
        }
        let _ = &tn;
        let Some(t) = self.tf[i][k] else {
            if self.fin {
                return Err(dg(self.ln, format!("I couldn't work out what `{}` holds.", name), format!("make a {} somewhere, like: p = {}(...)", tn, tn)).hl(&name));
            }
            return Ok(None);
        };
        let ln = self.ln;
        Ok(Some((t, if self.js { format!("thf({}, {}).f_{}", oc, ln, rid(&name)) } else { format!("{{ let o = {}; let v = o.get({}).f_{}.clone(); v }}", oc, ln, rid(&name)) })))
    }
    // player("Sam", 100)  (making a new thing)
    fn make_thing(&mut self, ti: usize, vals: Vec<V>) -> R<V> {
        let (tn, parts) = self.things[ti].clone();
        let mut codes = Vec::new();
        let mut known = true;
        for (k, v) in vals.into_iter().enumerate() {
            let Some((t, c)) = v else {
                known = false;
                continue;
            };
            let code = match self.tf[ti][k] {
                None => {
                    self.tf[ti][k] = Some(t);
                    self.changed = true;
                    c
                }
                Some(ft) => match merge(ft, t) {
                    Some(m) => {
                        if m != ft {
                            self.tf[ti][k] = Some(m);
                            self.changed = true;
                        }
                        c
                    }
                    None => self.fit(ft, (t, c), &format!("{}.{}", tn, parts[k]))?,
                },
            };
            codes.push(format!("f_{}: {}", rid(&parts[k]), code));
        }
        if !known {
            return Ok(None);
        }
        let code = if self.js { format!("({{ $t: {:?}, {} }})", tn, codes.join(", ")) } else { format!("mkth(T{} {{ {} }})", ti, codes.join(", ")) };
        Ok(Some((Ty::Thing(ti as u8), code)))
    }

    // built-in words that look different in a browser page; None = same as the exe version
    fn call_js(&mut self, n: &str, a: &mut Vec<(Ty, String)>) -> R<Option<(Ty, String)>> {
        let ln = self.ln;
        Ok(Some(match n {
            "print" => {
                let mut parts = Vec::new();
                for v in a.drain(..) {
                    parts.push(self.txt(v)?);
                }
                (Ty::Unit, if parts.len() == 1 { format!("say({})", parts[0]) } else { format!("say([{}].join(\" \"))", parts.join(", ")) })
            }
            "ask" | "input" => {
                let p = if a.is_empty() { "\"\"".to_string() } else { self.txt(a.remove(0))? };
                (Ty::Text, format!("(await ask({}))", p))
            }
            "int.input" => {
                let p = if a.is_empty() { "\"\"".to_string() } else { self.txt(a.remove(0))? };
                (Ty::Num, format!("(await askInt({}))", p))
            }
            "round" if a.len() == 2 => {
                let x = self.num(a.remove(0))?;
                (Ty::Num, format!("round_to({}, {})", x, self.num(a.remove(0))?))
            }
            "today" => (Ty::Text, "today_txt()".into()),
            "timenow" => (Ty::Text, "time_txt()".into()),
            "say" => (Ty::Unit, format!("speak({})", self.txt(a.remove(0))?)),
            "secret" => (Ty::Text, format!("secret({}, {})", self.num(a.remove(0))?, self.ln)),
            "hash" => (Ty::Text, format!("sha256({})", self.txt(a.remove(0))?)),
            "seal" => (Ty::Text, format!("sign_txt({}, {}, {})", self.txt(a.remove(0))?, self.txt(a.remove(0))?, self.ln)),
            "sealed" => (Ty::Bool, format!("signed_ok({}, {}, {}, {})", self.txt(a.remove(0))?, self.txt(a.remove(0))?, self.txt(a.remove(0))?, self.ln)),
            "round" => (Ty::Num, format!("rround({})", self.num(a.remove(0))?)),
            "sqrt" | "abs" | "floor" => (Ty::Num, format!("Math.{}({})", n, self.num(a.remove(0))?)),
            "sin" | "cos" => (Ty::Num, format!("Math.{}(({}) * Math.PI / 180)", n, self.num(a.remove(0))?)),
            "length" => {
                if matches!(a[0].0, Ty::Thing(_)) {
                    return Ok(None);
                }
                let v = a.remove(0);
                if matches!(v.0, Ty::Dict(_)) {
                    (Ty::Num, format!("({}).size", v.1))
                } else if matches!(v.0, Ty::List(_)) {
                    (Ty::Num, format!("({}).length", v.1))
                } else {
                    (Ty::Num, format!("tlen({})", self.txt(v)?))
                }
            }
            "wait" => (Ty::Unit, format!("(await wait({}))", self.num(a.remove(0))?)),
            "list" => {
                if a.iter().any(|v| to_elem(v.0).is_none()) || a.windows(2).any(|w| w[0].0 != w[1].0) {
                    return Ok(None); // the exe path gives the right mistake
                }
                let e = a.first().and_then(|v| to_elem(v.0)).unwrap_or(E::Unknown);
                let codes: Vec<String> = a.drain(..).map(|v| v.1).collect();
                (Ty::List(e), format!("[{}]", codes.join(", ")))
            }
            "beep" => (Ty::Unit, "(await beep())".into()),
            "sound" => {
                let f = self.num(a.remove(0))?;
                let d = self.num(a.remove(0))?;
                (Ty::Unit, format!("(await sound({}, {}))", f, d))
            }
            "circle" | "box" | "line" | "write" | "cube" | "ball" | "block" | "cone" | "tube" | "roundbox" => {
                let need = shape_arity(n).unwrap();
                let colour = if a.len() > need { Some(self.txt(a.pop().unwrap())?) } else { None };
                let mut ns = Vec::new();
                while !a.is_empty() {
                    let v = a.remove(0);
                    ns.push(if n == "write" && a.is_empty() { self.txt(v)? } else { self.num(v)? });
                }
                let draw = format!("w_{}({}, {})", n, ns.join(", "), ln);
                (Ty::Unit, match colour {
                    Some(c) => format!("(w_color({}, {}), {})", c, ln, draw),
                    None => draw,
                })
            }
            "show" => {
                self.saw_show = true;
                (Ty::Unit, format!("(await w_show({}))", ln))
            }
            _ => return Ok(None),
        }))
    }

    // together(work, items): check work can run on many cores, and make the call for one item `x`
    fn together(&mut self, a: &[Expr]) -> R<V> {
        let (Some(Expr::Str(f)), Some(list)) = (a.first().cloned(), a.get(1)) else { unreachable!() };
        if self.things.iter().any(|t| t.0 == f) || f.contains('.') {
            return Err(dg(self.ln, "`together` needs one of your functions.", "like: results = together(square, numbers)").hl("together"));
        }
        if let Some(why) = self.impure.get(&f) {
            return Err(dg(self.ln, format!("`{}` can't run on many cores at once: {}.", f, why), "give it everything it needs as inputs, and only use its own variables.").hl(&f));
        }
        if self.fnames[&f].len() != 1 {
            return Err(dg(self.ln, format!("`{}` must take exactly one input: each thing from the list.", f), format!("like: function {} n = n * n", f)).hl(&f));
        }
        let lv = self.ex(list)?;
        let Some((lt, lc)) = self.need(lv)? else { return Ok(None) };
        let e = match lt {
            Ty::List(e @ (E::Num | E::Text)) => e,
            Ty::List(E::Unknown) => return Ok(None),
            _ => return Err(dg(self.ln, "`together` works on a list of numbers or a list of text.", "like: results = together(square, list(1, 2, 3))").hl("together")),
        };
        let ety = if e == E::Num { Ty::Num } else { Ty::Text };
        let Some((rt, call)) = self.call_user(&f, vec![Some((ety, "x".to_string()))])? else { return Ok(None) };
        let re = match rt {
            Ty::Num => E::Num,
            Ty::Text => E::Text,
            Ty::Bool => E::Bool,
            _ => return Err(dg(self.ln, format!("`{}` must give back a number, text or true/false for `together`.", f), "use return to give back one value.").hl(&f)),
        };
        Ok(Some((
            Ty::List(re),
            if self.js {
                format!("(await (async () => {{ const r = []; for (const x of {}) r.push({}); return r; }})())", lc, call)
            } else {
                format!("newlst(par_map(g, ({}).borrow().clone(), |g: &mut G, x| {}))", lc, call)
            },
        )))
    }

    // what a function that makes promises checks before it runs, when it's called from code that isn't proven
    fn entry_checks(&mut self, f: &Func, np: usize) -> R<String> {
        let mut s = String::new();
        let short = f.name.split('.').last().unwrap().to_string();
        let ps: Vec<(String, Ty)> = self.params[..np].iter().map(|(n, t)| (n.clone(), t.unwrap())).collect();
        // for a `when` block it's the visitor's mistake, so they get a polite 400 and the server keeps going
        let route = f.name.starts_with("when_");
        for (n, t) in &ps {
            let v = format!("l_{}", rid(n));
            let mut one = |what: String, code: String| {
                let m = format!("`{}` needs {} to be a normal number.", short, what);
                s.push_str(&if self.js { format!("if (!({})) die(at, {:?}, \"\");\n", code, m) } else { format!("if !({}) {{ die(at, {:?}.to_string(), \"check where that number comes from.\"); }}\n", code, m) });
            };
            match t {
                Ty::Num => one(format!("`{}`", n), if self.js { format!("Number.isFinite({})", v) } else { format!("{}.is_finite()", v) }),
                Ty::List(E::Num) => one(format!("everything in `{}`", n), if self.js { format!("{}.every(Number.isFinite)", v) } else { format!("{}.borrow().iter().all(|x| x.is_finite())", v) }),
                Ty::Thing(i) => {
                    let (_, parts) = self.things[*i as usize].clone();
                    for (p, pt) in parts.iter().zip(self.tf[*i as usize].clone()) {
                        if pt == Some(Ty::Num) {
                            one(format!("`{}.{}`", n, p), if self.js { format!("Number.isFinite(thf({}, at).f_{})", v, rid(p)) } else { format!("{}.get(at).f_{}.is_finite()", v, rid(p)) });
                        }
                    }
                }
                _ => {}
            }
        }
        let vals: Vec<(String, String)> = ps.iter().filter(|(_, t)| !matches!(t, Ty::Thing(_))).filter_map(|(n, t)| {
            let v = format!("l_{}", rid(n));
            if self.js { Some((n.clone(), format!("show1({})", v))) } else { self.vshow(*t, &v).map(|c| (n.clone(), c)) }
        }).collect();
        (self.trust, self.guard) = (true, Some(rid(&f.name)));
        for st in &f.body {
            let S::Needs(e) = &st.s else { continue };
            self.ln = st.line;
            let v = self.ex(e)?;
            let Some(v) = self.need(v)? else { continue };
            let cond = self.cond(v, "needs")?;
            let text = self.src.get(st.line - 1).map(|l| split_comment(l).0.trim().trim_start_matches("needs").trim().to_string()).unwrap_or_default();
            let m = if route { format!("This needs: {}", text) } else { format!("`{}` can't be used like this. It needs: {}", short, text) };
            s.push_str(&if self.js {
                let shown: Vec<String> = vals.iter().map(|(n, c)| format!("{:?} + {}", format!("{} = ", n), c)).collect();
                format!("if (!({})) die(at, {:?} + \"   (\" + [{}].join(\", \") + \")\", \"check the values before this line, like: if ...\");\n", cond, m, shown.join(", "))
            } else {
                let holes = vals.iter().map(|(n, _)| format!("{} = {{}}", n)).collect::<Vec<_>>().join(", ");
                let shown: String = vals.iter().map(|(_, c)| format!(", {}", c)).collect();
                format!("if !({}) {{ die(at, format!(\"{{}}   ({})\", {:?}{}), \"check the values before this line, like: if ...\"); }}\n", cond, holes, m, shown)
            });
        }
        (self.trust, self.guard) = (false, None);
        if route {
            s = s.replace("die(at, ", "api_needs(at, ");
        }
        Ok(s)
    }

    // a value shown in the debugger
    fn vshow(&self, t: Ty, code: &str) -> Option<String> {
        Some(match t {
            Ty::Num => format!("numtxt({})", code),
            Ty::Text => format!("format!(\"{{:?}}\", {})", code),
            Ty::Bool => format!("booltxt({})", code),
            Ty::Py => format!("py_s(&{})", code),
            Ty::Unit => return None,
            _ => format!("({}).show()", code),
        })
    }
    // the variables of the function we're in, for the debugger
    fn locals_code(&self) -> String {
        if self.js {
            let v: Vec<String> = self.params.iter().filter(|p| p.1.is_some()).map(|(n, _)| format!("[{:?}, show1(l_{})]", n, rid(n))).collect();
            return format!("[{}]", v.join(", "));
        }
        let v: Vec<String> = self.params.iter().filter_map(|(n, t)| t.and_then(|t| self.vshow(t, &format!("l_{}", rid(n)))).map(|c| format!("({:?}, {})", n, c))).collect();
        format!("&|| vec![{}]", v.join(", "))
    }

    fn block(&mut self, b: &[St]) -> R<String> {
        let mut s = String::new();
        for st in b {
            self.ln = st.line;
            if self.debug && st.line <= LIB.with(|l| l.borrow().from) {
                s.push_str(&format!("dbg_line({}, g, {});\n", st.line, self.locals_code()));
            }
            if self.tasks && !self.js && std::ptr::eq(st, &b[0]) {
                s.push_str("gil_tick(g);\n");
            }
            s.push_str(&self.st(st)?);
            s.push('\n');
        }
        Ok(s)
    }

    fn need(&self, v: V) -> R<V> {
        if v.is_none() && self.fin {
            return self.e("I couldn't work out what kind of value this is.", "give every variable on this line a value first.");
        }
        Ok(v)
    }

    // a page line. The exe never shows pages, so there it's only checked for mistakes
    fn page_code(&mut self, u: &Ui, body: &[St]) -> R<String> {
        let ln = self.ln;
        let kind = u.kind;
        let mut vals = Vec::new();
        for a in &u.args {
            match self.ex(a)? {
                Some(v) => vals.push(v),
                None => return Ok(String::new()),
            }
        }
        let mut props = vec![format!("line: {}", ln)];
        if !u.look.is_empty() {
            props.push(format!("look: {:?}", u.look));
        }
        let mut words = String::from("\"\"");
        match kind {
            "slider" => {
                let to = self.num(vals.remove(1))?;
                let from = self.num(vals.remove(0))?;
                props.push(format!("from: {}, to: {}, whole: Number.isInteger({}) && Number.isInteger({}) && {} - {} > 1", from, to, from, to, to, from));
            }
            "theme" => props.push(format!("how: {}", self.txt(vals.remove(0))?)),
            "app" => {
                let (Some(Expr::Str(name)), Some(Expr::Str(icon))) = (u.args.first(), u.args.get(1)) else {
                    return self.e("`app` needs its name and its icon written right here, in quotes.", "like: app \"My app\" \"icon.png\"");
                };
                APP.with(|a| *a.borrow_mut() = Some((name.clone(), icon.clone())));
                props.push(format!("name: {}, icon: {}, file: $FILE", self.txt(vals.remove(0))?, self.txt(vals.remove(0))?));
            }
            "model" => {
                let v = vals.remove(0);
                match v.0 {
                    Ty::List(E::Num) => props.push(format!("pts: {}", v.1)),
                    Ty::List(E::Unknown) => return Ok(String::new()),
                    Ty::Text => props.push(format!("src: {}", v.1)),
                    t => return self.e(format!("`model` shows a .glb file or a list of triangles, but this is {}.", tname(t)), "like: model \"boat.glb\" \"A little boat\""),
                }
                if vals.len() == 2 {
                    props.push(format!("paint: {}", self.txt(vals.remove(1))?));
                } else if let Some(c) = u.look.iter().find(|l| COLOURS.contains(&l.as_str())) {
                    props.push(format!("paint: {:?}", c));
                }
            }
            "choose" | "tabs" => {
                let v = vals.remove(0);
                let Ty::List(e) = v.0 else { return self.e(format!("`{}` picks from a list, but this is {}.", kind, tname(v.0)), format!("like: {}", page_like(kind))) };
                if kind == "tabs" && !vals.is_empty() {
                    let n = vals.remove(0);
                    let Ty::List(_) = n.0 else { return self.e("The second part of `tabs` is a list of the words to show.", "like: tabs where [\"Shop\", \"Cart\"] [\"Shop\", \"Cart (2)\"]") };
                    props.push(format!("names: {}", n.1));
                }
                if e == E::Unknown {
                    return Ok(String::new());
                }
                props.push(format!("list: {}", v.1));
                let n = u.bind.clone().unwrap();
                self.set_var(&n, (elem(e), "$v".into()))?;
            }
            "progress" => {
                let (now, full) = (self.num(vals.remove(0))?, self.num(vals.remove(0))?);
                props.push(format!("now: {}, full: {}", now, full));
            }
            "chart" => {
                let v = vals.remove(0);
                let (names, nums) = match v.0 {
                    Ty::List(E::Num) => ("null".to_string(), v.1),
                    Ty::List(E::Unknown) | Ty::Dict(E::Unknown) => ("null".to_string(), "[]".to_string()),
                    Ty::Dict(E::Num) => (format!("[...{}.keys()]", v.1), format!("[...{}.values()]", v.1)),
                    t => return self.e(format!("`chart` draws a list of numbers, but this is {}.", tname(t)), "like: chart [3, 7, 5] [\"Mon\", \"Tue\", \"Wed\"]"),
                };
                let names = if matches!(vals.first(), Some((Ty::List(_), _))) { vals.remove(0).1 } else { names };
                props.push(format!("names: {}, nums: {}", names, nums));
            }
            "picture" | "link" => {
                let (a, z) = (self.txt(vals.remove(0))?, self.txt(vals.remove(0))?);
                props.push(if kind == "picture" { format!("url: {}, text: {}", a, z) } else { format!("text: {}, url: {}", a, z) });
            }
            _ => {}
        }
        if !vals.is_empty() {
            let mut ts = Vec::new();
            for v in vals {
                ts.push(self.txt(v)?);
            }
            words = if ts.len() == 1 { ts.pop().unwrap() } else { format!("[{}].join(\" \")", ts.join(", ")) };
        }
        if !matches!(kind, "picture" | "link") {
            props.push(format!("text: {}", words));
        }
        if let Some(n) = &u.bind {
            if self.params.iter().any(|p| p.0 == *n) {
                return Err(dg(ln, format!("`{}` belongs to this function, so it's forgotten when the page redraws.", n), "use a variable that gets its first value in the main program.").hl(n));
            }
            let t = match (kind, self.vars.get(n)) {
                ("slider", _) => Ty::Num,
                ("checkbox", _) => Ty::Bool,
                (_, Some(t)) => *t,
                _ => Ty::Text,
            };
            if kind == "input" && !matches!(t, Ty::Num | Ty::Text) {
                return Err(dg(ln, format!("`input` works with text or a number, but `{}` holds {}.", n, tname(t)), "use  checkbox  for true/false, or  choose  to pick from a list.").hl(n));
            }
            let set = self.set_var(n, (t, "$v".into()))?;
            props.push(format!("get: () => g.v_{}, set: async $v => {{ {} }}", rid(n), set));
        }
        let inner = if PAGE_BLOCKS.contains(&kind) { self.block(body)? } else { String::new() };
        self.ln = ln;
        if !self.js {
            return Ok(String::new());
        }
        Ok(match kind {
            "page" => format!("await $makePage({}, async () => {{\n{}}});", words, inner),
            "button" => {
                // a button made in a loop remembers what this function's variables were when it was made
                let mut own: Vec<String> = Vec::new();
                for w in inner.split(|c: char| !c.is_alphanumeric() && c != '_') {
                    if w.starts_with("l_") && !own.iter().any(|o| o == w) && self.params.iter().any(|p| format!("l_{}", rid(&p.0)) == w) {
                        own.push(w.to_string());
                    }
                }
                let own = own.join(", ");
                format!("$ui(\"button\", {{ {}, run: (({own}) => async () => {{\n{}}})({own}) }});", props.join(", "), inner)
            }
            "row" | "column" | "card" | "grid" => format!("$open({:?}, {{ {} }});\n{}$close();", kind, props.join(", "), inner),
            _ => format!("$ui({:?}, {{ {} }});", kind, props.join(", ")),
        })
    }

    fn set_var(&mut self, n: &str, v: (Ty, String)) -> R<String> {
        if v.0 == Ty::Unit {
            return Err(dg(self.ln, format!("This doesn't give back a value, so it can't be put in `{}`.", n), "only functions that use  return  give back a value.").hl(n));
        }
        if let Some(i) = self.params.iter().position(|p| p.0 == n) {
            let c = match self.params[i].1 {
                None => {
                    self.params[i].1 = Some(v.0);
                    let f = self.cur.clone().unwrap();
                    self.fp.get_mut(&f).unwrap()[i] = Some(v.0);
                    self.changed = true;
                    v.1
                }
                Some(pt) => match merge(pt, v.0) {
                    Some(m) => {
                        if m != pt {
                            self.params[i].1 = Some(m);
                            let f = self.cur.clone().unwrap();
                            self.fp.get_mut(&f).unwrap()[i] = Some(m);
                            self.changed = true;
                        }
                        v.1
                    }
                    None => self.fit(pt, v, n)?,
                },
            };
            return Ok(format!("l_{} = {};", rid(n), c));
        }
        let c = match self.vars.get(n) {
            None => {
                self.vars.insert(n.to_string(), v.0);
                self.changed = true;
                v.1
            }
            Some(&vt) => match merge(vt, v.0) {
                Some(m) => {
                    if m != vt {
                        self.vars.insert(n.to_string(), m);
                        self.changed = true;
                    }
                    v.1
                }
                None => self.fit(vt, v, n)?,
            },
        };
        Ok(format!("g.v_{} = {};", rid(n), c))
    }

    // the list called `n`, and the kind of thing it holds
    fn list_of(&mut self, n: &str) -> R<Option<(E, String)>> {
        let Some((t, code)) = self.ex(&Expr::Var(n.to_string()))? else { return Ok(None) };
        match t {
            Ty::List(e) => Ok(Some((e, code))),
            t => Err(dg(self.ln, format!("`{}` is {}, not a list.", n, tname(t)), format!("make it a list first, like:  {} = list()", n)).hl(n)),
        }
    }
    fn learn_list(&mut self, n: &str, e: E) {
        let cur = match self.params.iter().position(|p| p.0 == n) {
            Some(i) => self.params[i].1,
            None => self.vars.get(n).copied(),
        };
        let t = if matches!(cur, Some(Ty::Dict(_))) { Ty::Dict(e) } else { Ty::List(e) };
        if let Some(i) = self.params.iter().position(|p| p.0 == n) {
            self.params[i].1 = Some(t);
            let f = self.cur.clone().unwrap();
            self.fp.get_mut(&f).unwrap()[i] = Some(t);
        } else {
            self.vars.insert(n.to_string(), t);
        }
        self.changed = true;
    }
    // a value going into a list that holds `e`
    fn into_list(&mut self, n: &str, e: E, v: &(Ty, String)) -> R<()> {
        let Some(ve) = to_elem(v.0) else {
            return self.e(format!("This can hold numbers, text, true/false or things, but this is {}.", tname(v.0)), "wrap it in number( ) or text( ) first.");
        };
        if e == E::Unknown {
            self.learn_list(n, ve);
        } else if e != ve {
            return Err(dg(self.ln, format!("`{}` is {}, but this is {}.", n, tname(Ty::List(e)), tname(v.0)), format!("only put {} in `{}`.", tname(elem(e)), n)).hl(n));
        }
        Ok(())
    }

    fn st(&mut self, st: &St) -> R<String> {
        match &st.s {
            S::Assign(n, e) => {
                let v = self.ex(e)?;
                let Some(v) = self.need(v)? else { return Ok(String::new()) };
                self.set_var(n, v)
            }
            S::Import(m, a) => {
                let first = m.split('.').next().unwrap();
                if self.js && self.fin && !self.py_mods.contains(m) {
                    self.py_mods.push(m.clone());
                }
                let code = if self.js && m.contains('.') && first.to_lowercase() == *a {
                    format!("(py_import({:?}, {}), py_import({:?}, {}))", m, self.ln, first, self.ln)
                } else if m.contains('.') && first.to_lowercase() == *a {
                    format!("{{ let _ = py_import({:?}, {}); py_import({:?}, {}) }}", m, self.ln, first, self.ln)
                } else {
                    format!("py_import({:?}, {})", m, self.ln)
                };
                self.set_var(a, (Ty::Py, code))
            }
            S::Add(e, n) | S::Remove(e, n) => {
                let v = self.ex(e)?;
                let Some(v) = self.need(v)? else { return Ok(String::new()) };
                if let Some((Ty::Dict(_), dc)) = self.ex(&Expr::Var(n.clone()))? {
                    if matches!(st.s, S::Add(..)) {
                        return Err(dg(self.ln, format!("`{}` is a dictionary: things go in with a key.", n), format!("like:  {} \"Sam\" = 16", n)).hl("add"));
                    }
                    let k = self.txt(v)?;
                    return Ok(format!("dremove({r}{}, {r}{});", dc, k, r = self.r()));
                }
                let Some((le, lc)) = self.list_of(n)? else { return Ok(String::new()) };
                if matches!(st.s, S::Add(..)) {
                    self.into_list(n, le, &v)?;
                    Ok(if self.js { format!("({}).push({});", lc, v.1) } else { format!("lpush({}{}, {});", self.r(), lc, v.1) })
                } else {
                    if le == E::Unknown {
                        return Ok(String::new());
                    }
                    self.into_list(n, le, &v)?;
                    Ok(format!("lremove({r}{}, {r}{});", lc, v.1, r = self.r()))
                }
            }
            S::SetItem(n, i, e) => {
                let iv = self.ex(i)?;
                let v = self.ex(e)?;
                let (Some(iv), Some(v)) = (self.need(iv)?, self.need(v)?) else { return Ok(String::new()) };
                if let Some((Ty::Dict(de), dc)) = self.ex(&Expr::Var(n.clone()))? {
                    let k = self.txt(iv)?;
                    self.into_list(n, de, &v)?;
                    return Ok(format!("dset({}{}, {}, {});", self.r(), dc, k, v.1));
                }
                let Some((le, lc)) = self.list_of(n)? else { return Ok(String::new()) };
                self.into_list(n, le, &v)?;
                let iv = self.num(iv)?;
                if self.js && twice_ok(&lc) && twice_ok(&iv) {
                    return Ok(format!("if ({lc}[{iv} - 1] !== undefined) {lc}[{iv} - 1] = {}; else lset({lc}, {iv}, {}, {});", v.1, v.1, self.ln));
                }
                Ok(format!("lset({}{}, {}, {}, {});", self.r(), lc, iv, v.1, self.ln))
            }
            S::Do(e) => {
                let v = self.ex(e)?;
                match self.need(v)? {
                    None => Ok(String::new()),
                    Some((Ty::Unit, c)) => Ok(format!("{};", c)),
                    Some((Ty::Py, c)) if matches!(e, Expr::Dot(..)) => Ok(if self.js { format!("{};", c) } else { format!("let _ = {};", c) }),
                    // these do something even if nobody reads the answer
                    Some((_, c)) if matches!(e, Expr::Call(n, _) if ["send", "command", "fetch"].contains(&n.as_str()) && !self.fr.contains_key(n)) => Ok(if self.js { format!("{};", c) } else { format!("let _ = {};", c) }),
                    Some(_) => {
                        let line = self.src.get(self.ln - 1).map(|s| s.trim().to_string()).unwrap_or_default();
                        Err(dg(self.ln, "This line works something out but doesn't do anything with it.", "to show it on screen, put it inside print( ).")
                            .instead(format!("print({})", line)))
                    }
                }
            }
            S::If(arms, els) => {
                let mut s = String::new();
                for (i, (ln, c, body)) in arms.iter().enumerate() {
                    self.ln = *ln;
                    let cv = self.ex(c)?;
                    let cc = match self.need(cv)? {
                        Some(v) => Some(self.cond(v, "if")?),
                        None => None,
                    };
                    let bc = self.block(body)?;
                    if let Some(cc) = cc {
                        let cc = if self.js { format!("({})", cc) } else { cc };
                        s.push_str(&format!("{}if {} {{\n{}}}", if i > 0 { " else " } else { "" }, cc, bc));
                    }
                }
                if let Some(e) = els {
                    let ec = self.block(e)?;
                    s.push_str(&format!(" else {{\n{}}}", ec));
                }
                Ok(s)
            }
            S::Loop(cnt, body) => match cnt {
                None => {
                    // the main forever loop of a window program wipes + shows the picture by itself
                    let dbg = format!("{:?}", body);
                    let main = self.cur.is_none() && self.ldepth == 0 && self.uses_win && self.draw_marks.iter().any(|m| dbg.contains(m.as_str()));
                    let saved = self.saw_show;
                    self.saw_show = false;
                    self.ldepth += 1;
                    let bc = self.block(body);
                    self.ldepth -= 1;
                    let bc = bc?;
                    let auto = main && !self.saw_show;
                    self.saw_show |= saved;
                    // `skip` still has to show the picture first
                    let bc = bc.replace(SKIP, &if auto { format!("{}w_frame({}); ", if self.js { "await " } else { "" }, st.line) } else { String::new() });
                    if self.js {
                        let leaves = bc.contains("break;") || bc.contains("return");
                        return Ok(format!("while (true) {{\n{}{}{}}}", if leaves { "\u{7}" } else { "\u{6}" }, bc, if auto { format!("await w_frame({});\n", st.line) } else { String::new() }));
                    }
                    Ok(format!("loop {{\n{}{}}}", bc, if auto { format!("w_frame({});\n", st.line) } else { String::new() }))
                }
                Some(c) => {
                    let cv = self.ex(c)?;
                    let cv = self.need(cv)?;
                    // loop over a dictionary: `item` is each key
                    let cv = match cv {
                        Some((Ty::Dict(_), dc)) => Some((Ty::List(E::Text), format!("dkeys({}{})", self.r(), dc))),
                        other => other,
                    };
                    if cv.is_none() && !self.fin {
                        return Ok(String::new()); // what it loops over isn't worked out yet: try again next pass
                    }
                    if let Some((Ty::List(e), lc)) = &cv {
                        // loop over a list: `item` is each thing, `count` is its number
                        let (e, lc) = (*e, lc.clone());
                        if e == E::Unknown && self.fin {
                            return self.e("Nothing is ever put in this list, so there's nothing to loop over.", "add things first, like: add \"Sam\" to names");
                        }
                        if e == E::Unknown {
                            return Ok(String::new()); // what's in the list isn't worked out yet: try again next pass
                        }
                        self.counted += 1;
                        self.ldepth += 1;
                        let k = self.counted;
                        self.items.push((k, e));
                        let bc = self.block(body);
                        self.items.pop();
                        self.ldepth -= 1;
                        self.counted -= 1;
                        let bc = bc?.replace(SKIP, "");
                        if self.js {
                            return Ok(format!("{{ const l{k} = {lc}; for (let i{k} = 0; i{k} < l{k}.length; i{k}++) {{ const it{k} = l{k}[i{k}], c{k} = i{k} + 1; {JS_TICK}\n{bc}}} }}"));
                        }
                        return Ok(format!(
                            "{{ let l{k} = {lc}; let mut i{k} = 0usize; loop {{ let it{k} = match l{k}.borrow().get(i{k}) {{ Some(x) => x.clone(), None => break }}; i{k} += 1; let c{k} = i{k} as f64;\n{bc}}} }}"
                        ));
                    }
                    let n = match cv {
                        Some(v) => Some(self.num(v)?),
                        None => None,
                    };
                    self.counted += 1;
                    self.ldepth += 1;
                    let k = self.counted;
                    let bc = self.block(body);
                    self.ldepth -= 1;
                    self.counted -= 1;
                    let bc = bc?.replace(SKIP, "");
                    Ok(match n {
                        Some(n) if self.js => format!("{{ const n{k} = Math.trunc({n}); for (let c{k} = 1; c{k} <= n{k}; c{k}++) {{ {JS_TICK}\n{bc}}} }}"),
                        Some(n) => format!("for i{k} in 1..=(({n}) as i64) {{ let c{k} = i{k} as f64;\n{bc}}}"),
                        None => String::new(),
                    })
                }
            },
            S::Break(c) => match c {
                None => Ok("break;".into()),
                Some(c) => {
                    let v = self.ex(c)?;
                    match self.need(v)? {
                        None => Ok(String::new()),
                        Some(v) => Ok(format!("if ({}) {{ break; }}", self.cond(v, "loopend if")?)),
                    }
                }
            },
            S::Skip(c) => match c {
                None => Ok(format!("{}continue;", SKIP)),
                Some(c) => {
                    let v = self.ex(c)?;
                    match self.need(v)? {
                        None => Ok(String::new()),
                        Some(v) => Ok(format!("if ({}) {{ {}continue; }}", self.cond(v, "skip if")?, SKIP)),
                    }
                }
            },
            S::SetField(n, f, e) => {
                let v = self.ex(e)?;
                let Some(v) = self.need(v)? else { return Ok(String::new()) };
                if v.0 == Ty::Unit {
                    return self.unit_err();
                }
                let Some((t, oc)) = self.ex(&Expr::Var(n.clone()))? else { return Ok(String::new()) };
                let i = match t {
                    Ty::Thing(i) => i as usize,
                    Ty::Py => return Err(dg(self.ln, "Lakerek can't change a part of a Python thing yet.", "use a Python function to change it instead.").hl(n)),
                    t => return Err(dg(self.ln, format!("`{}` is {}, not a thing, so it has no parts.", n, tname(t)), "make a thing first, like:  thing player has name, health").hl(n)),
                };
                let f = f.to_lowercase();
                let (tn, parts) = self.things[i].clone();
                let Some(k) = parts.iter().position(|p| *p == f) else {
                    return Err(dg(self.ln, format!("`{}` has no part called `{}`. Its parts are: {}", tn, f, parts.join(", ")), format!("add it to the line  thing {} has ...", tn)).hl(&f));
                };
                let code = match self.tf[i][k] {
                    None => {
                        self.tf[i][k] = Some(v.0);
                        self.changed = true;
                        v.1
                    }
                    Some(ft) => match merge(ft, v.0) {
                        Some(m) => {
                            if m != ft {
                                self.tf[i][k] = Some(m);
                                self.changed = true;
                            }
                            v.1
                        }
                        None => self.fit(ft, v, &format!("{}.{}", n, f))?,
                    },
                };
                let ln = self.ln;
                Ok(if self.js {
                    format!("thf({}, {}).f_{} = {};", oc, ln, rid(&f), code)
                } else {
                    format!("{{ let v = {}; {}.get_mut({}).f_{} = v; }}", code, oc, ln, rid(&f))
                })
            }
            S::Try(body, fail) => {
                let bc = self.block(body)?;
                let ln = self.ln;
                let set = self.set_var("problem", (Ty::Text, if self.js { "problemText($e)".into() } else { "take_problem()".into() }))?;
                let fc = self.block(fail)?;
                self.ln = ln;
                Ok(if self.js {
                    format!("{{ const $d = $cs.length;\ntry {{\n{}}} catch ($e) {{\n$cs.length = $d;\n{}\n{}}} }}", bc, set, fc)
                } else {
                    format!(
                        "{{ TRY_DEPTH.with(|d| d.set(d.get() + 1));\nlet r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {{\n{}}}));\nTRY_DEPTH.with(|d| d.set(d.get() - 1));\nif r.is_err() {{\n{}\n{}}} }}",
                        bc, set, fc
                    )
                })
            }
            S::Expect(e) => {
                let v = self.ex(e)?;
                let Some((t, cond)) = self.need(v)? else { return Ok(String::new()) };
                if t != Ty::Bool {
                    return Err(dg(st.line, "`expect` needs something that is true or false.", "like: expect total(list(1, 2)) = 3").hl("expect"));
                }
                let text = self.src.get(st.line - 1).map(|l| l.trim().trim_start_matches("expect").trim().to_string()).unwrap_or_default();
                let mut msg = if self.js { format!("{:?}", format!("this isn't true: {}", text)) } else { format!("{:?}.to_string()", format!("this isn't true: {}", text)) };
                if let Expr::Bin("==", l, r) = e {
                    let (lv, rv) = (self.ex(l)?, self.ex(r)?);
                    if let (Some((lt, lc)), Some((rt, rc))) = (lv, rv) {
                        msg = if self.js {
                            let sh = |t: Ty, c: String| if t == Ty::Text { format!("JSON.stringify({})", c) } else { format!("show1({})", c) };
                            format!("\"got \" + {} + \", expected \" + {}", sh(lt, lc), sh(rt, rc))
                        } else {
                            match (self.vshow(lt, &lc), self.vshow(rt, &rc)) {
                                (Some(a), Some(b)) => format!("format!(\"got {{}}, expected {{}}\", {}, {})", a, b),
                                _ => msg,
                            }
                        };
                    }
                }
                Ok(if self.js { format!("if (!({})) die({}, {}, \"\");", cond, st.line, msg) } else { format!("if !({}) {{ die({}, {}, \"\"); }}", cond, st.line, msg) })
            }
            S::Needs(e) | S::Promise(e) | S::Always(e) | S::Prove(e) => {
                let word = match &st.s { S::Needs(_) => "needs", S::Promise(_) => "promise", S::Always(_) => "always", _ => "prove" };
                self.in_spec = true;
                self.in_promise = word == "promise";
                let v = self.ex(e);
                self.in_spec = false;
                self.in_promise = false;
                let Some(v) = self.need(v?)? else { return Ok(String::new()) };
                if v.0 != Ty::Bool {
                    return Err(dg(self.ln, format!("`{}` needs something that is true or false, but this is {}.", word, tname(v.0)), format!("like: {} n > 0", word)).hl(word));
                }
                // in the main program it's also checked while running, in case a decimal got rounded
                if word == "prove" && self.cur.is_none() {
                    let m = "\"This is true in exact maths, but rounding (or a value that isn't a normal number) broke it here.\"";
                    return Ok(if self.js { format!("if (!({})) die({}, {}, \"\");", v.1, self.ln, m) } else { format!("if !({}) {{ die({}, {}.to_string(), \"\"); }}", v.1, self.ln, m) });
                }
                Ok(String::new())
            }
            S::Shrinks(e) => {
                let v = self.ex(e)?;
                if let Some(v) = self.need(v)? {
                    if v.0 != Ty::Num {
                        return Err(dg(self.ln, format!("`shrinks` needs a number, but this is {}.", tname(v.0)), "like: shrinks n - i").hl("shrinks"));
                    }
                }
                Ok(String::new())
            }
            S::Ui(u, body) => self.page_code(u, body),
            S::WaitAll => Ok(if self.js { "await $waitJobs();".to_string() } else { "wait_jobs(g);".to_string() }),
            S::Start(e) => {
                let bad = || dg(st.line, "`start` runs one of your own functions in the background.", "start a function you made, like: start download \"a.txt\"").hl("start");
                let ok = match e {
                    Expr::Call(n, _) => self.fnames.contains_key(n.as_str()) && !self.things.iter().any(|t| t.0 == *n),
                    Expr::Dot(..) => true,
                    _ => false,
                };
                if !ok {
                    return Err(bad());
                }
                let v = self.ex(e)?;
                let Some((_, code)) = self.need(v)? else {
                    return Ok(String::new());
                };
                if self.js {
                    let Some(call) = code.strip_prefix("(").and_then(|c| c.strip_suffix(')')) else { return Err(bad()) };
                    return Ok(format!("$job({});", call));
                }
                // { let a0 = ...; f_x(g, a0) }  ->  work out the inputs here, run f_x in the background
                let Some(i) = code.rfind("Cs::at(").and_then(|p| code[p..].find("); ").map(|q| p + q + 3)) else { return Err(bad()) };
                let call = code[i..].trim_end().trim_end_matches('}').trim_end();
                Ok(format!("{}spawn_job(g, move |g: &mut G| {{ let _ = {}; }}); }}", &code[..i], call))
            }
            S::Pause => Ok(if self.js {
                format!("await dbg_pause({}, {});", self.ln, self.locals_code())
            } else {
                format!("dbg_pause({}, g, {});", self.ln, self.locals_code())
            }),
            S::Return(e) => {
                let f = self.cur.clone().unwrap();
                match e {
                    None => {
                        if self.fr[&f] != Some(Ty::Unit) {
                            return Err(dg(self.ln, "This function gives back a value somewhere else, so this `return` needs one too.", "like: return 0").hl("return"));
                        }
                        Ok("return;".into())
                    }
                    Some(e) => {
                        let v = self.ex(e)?;
                        let Some((t, c)) = self.need(v)? else { return Ok(String::new()) };
                        if t == Ty::Unit {
                            return self.unit_err();
                        }
                        match self.fr[&f] {
                            None => {
                                self.fr.insert(f, Some(t));
                                self.changed = true;
                            }
                            Some(rt) if rt != t => {
                                return Err(dg(self.ln, format!("This function gives back {} somewhere else, but {} here.", tname(rt), tname(t)), format!("give back {} here too.", tname(rt))).hl("return"))
                            }
                            _ => {}
                        }
                        Ok(format!("return {};", c))
                    }
                }
            }
        }
    }
}

fn has_value_return(b: &[St]) -> bool {
    b.iter().any(|st| match &st.s {
        S::Return(Some(_)) => true,
        S::If(arms, els) => arms.iter().any(|a| has_value_return(&a.2)) || els.as_ref().map_or(false, |e| has_value_return(e)),
        S::Loop(_, body) => has_value_return(body),
        S::Try(a, c) => has_value_return(a) || has_value_return(c),
        _ => false,
    })
}

fn max_line(b: &[St]) -> usize {
    b.iter()
        .map(|st| match &st.s {
            S::If(arms, els) => arms.iter().map(|a| max_line(&a.2)).chain(els.iter().map(|e| max_line(e))).max().unwrap_or(0).max(st.line),
            S::Loop(_, body) | S::Ui(_, body) => max_line(body).max(st.line),
            S::Try(a, c) => max_line(a).max(max_line(c)).max(st.line),
            _ => st.line,
        })
        .max()
        .unwrap_or(0)
}

fn find_start(b: &[St]) -> Option<usize> {
    b.iter().find_map(|st| match &st.s {
        S::Start(_) => Some(st.line),
        S::If(arms, els) => arms.iter().find_map(|a| find_start(&a.2)).or_else(|| els.as_ref().and_then(|e| find_start(e))),
        S::Loop(_, body) | S::Ui(_, body) => find_start(body),
        S::Try(a, c) => find_start(a).or_else(|| find_start(c)),
        _ => None,
    })
}

fn find_prove(b: &[St]) -> bool {
    let mut y = false;
    prove::walk_b(b, &mut |st| y |= matches!(st.s, S::Prove(_)), &mut |_, _| {});
    y
}

// A function that makes promises gets proved even if nothing calls it yet. Nothing says what kind
// of value its inputs hold then, so look at how it uses them.
fn guess_kinds(c: &mut C, defs: &[Func]) {
    let mut kinds: Vec<(String, usize, Ty)> = Vec::new();
    for f in defs.iter().filter(|f| c.contracts.contains(&f.name)) {
        for (i, p) in f.params.iter().enumerate() {
            if c.fp[&f.name][i].is_some() {
                continue;
            }
            let is = |e: &Expr| matches!(e, Expr::Var(n) if n == p);
            let text = |e: &Expr| matches!(e, Expr::Str(_));
            let (mut list, mut txt, mut yes, mut thing, mut items_txt) = (false, false, false, None, false);
            if p == "me" {
                thing = f.name.split('.').next().and_then(|t| c.things.iter().position(|x| x.0 == t));
            }
            let from_call = std::cell::Cell::new(None);
            let (cl, cy, ct) = (std::cell::Cell::new(false), std::cell::Cell::new(false), std::cell::Cell::new(false));
            prove::walk_b(
                &f.body,
                &mut |st| match &st.s {
                    S::Add(_, n) | S::Remove(_, n) | S::SetItem(n, _, _) if n == p => cl.set(true),
                    S::Loop(Some(e), b) if is(e) => {
                        let d = format!("{:?}", b);
                        if d.contains("Var(\"item\")") {
                            cl.set(true);
                        }
                    }
                    S::If(arms, _) if arms.iter().any(|a| is(&a.1)) => cy.set(true),
                    S::SetField(n, part, _) if n == p => {
                        if let Some(k) = c.things.iter().position(|t| t.1.contains(part)) {
                            from_call.set(Some(Ty::Thing(k as u8)));
                        }
                    }
                    _ => {}
                },
                &mut |e, _| match e {
                    Expr::Index(a, _) if is(a) => cl.set(true),
                    Expr::Quant(_, a, b) if is(a) && prove::show_expr(b).contains("item") => cl.set(true),
                    Expr::Call(n, a) if a.first().map_or(false, |x| is(x)) && ["length", "sort", "reverse", "part", "pick", "find", "join"].contains(&n.as_str()) => cl.set(true),
                    Expr::Bin("==" | "!=" | "+", a, b) if (is(a) && text(b)) || (is(b) && text(a)) => ct.set(true),
                    Expr::Bin("has", a, _) if is(a) => cl.set(true),
                    Expr::Bin("and" | "or", a, b) if is(a) || is(b) => cy.set(true),
                    Expr::Not(a) if is(a) => cy.set(true),
                    Expr::Bin("==" | "!=", a, b) if matches!((&**a, &**b), (Expr::Var(_) | Expr::Index(..), Expr::Str(_))) => {
                        if matches!(&**a, Expr::Var(n) if n == "item") || matches!(&**a, Expr::Index(o, _) if is(o)) {
                            items_txt = true;
                        }
                    }
                    Expr::Dot(o, part, _) if is(o) => {
                        let low = part.to_lowercase();
                        if let Some(k) = c.things.iter().position(|t| t.1.contains(&low)) {
                            thing.get_or_insert(k);
                        }
                    }
                    Expr::Call(n, a) => {
                        if let (Some(k), Some(tys)) = (a.iter().position(|x| is(x)), c.fp.get(n)) {
                            if let Some(t) = tys.get(k).copied().flatten() {
                                from_call.set(Some(t));
                            }
                        }
                    }
                    _ => {}
                },
            );
            list |= cl.get();
            yes |= cy.get();
            txt |= ct.get();
            let t = if let Some(k) = thing {
                Ty::Thing(k as u8)
            } else if let Some(t) = from_call.get() {
                t
            } else if txt {
                Ty::Text
            } else if list {
                Ty::List(if items_txt { E::Text } else { E::Num })
            } else if yes {
                Ty::Bool
            } else {
                Ty::Num
            };
            kinds.push((f.name.clone(), i, t));
        }
    }
    for (f, i, t) in kinds {
        c.fp.get_mut(&f).unwrap()[i] = Some(t);
        c.changed = true;
        if let Ty::Thing(k) = t {
            for p in c.tf[k as usize].iter_mut() {
                p.get_or_insert(Ty::Num);
            }
        }
    }
}

fn has_import(b: &[St]) -> bool {
    b.iter().any(|st| match &st.s {
        S::Import(..) => true,
        S::If(arms, els) => arms.iter().any(|a| has_import(&a.2)) || els.as_ref().map_or(false, |e| has_import(e)),
        S::Loop(_, body) | S::Ui(_, body) => has_import(body),
        S::Try(a, c) => has_import(a) || has_import(c),
        _ => false,
    })
}

fn collect_assigned(b: &[St], out: &mut HashSet<String>, params: &[String]) {
    for st in b {
        match &st.s {
            S::Assign(n, _) | S::Import(_, n) if !params.contains(n) => {
                out.insert(n.clone());
            }
            S::If(arms, els) => {
                for a in arms {
                    collect_assigned(&a.2, out, params);
                }
                if let Some(e) = els {
                    collect_assigned(e, out, params);
                }
            }
            S::Loop(_, body) => collect_assigned(body, out, params),
            S::Ui(u, body) => {
                if let Some(n) = u.bind.as_ref().filter(|n| !params.contains(n)) {
                    out.insert(n.clone());
                }
                collect_assigned(body, out, params);
            }
            S::Try(a, c) => {
                out.insert("problem".to_string());
                collect_assigned(a, out, params);
                collect_assigned(c, out, params);
            }
            _ => {}
        }
    }
}

// Turns a whole program into Rust code. Gives back (code, uses_python).
fn compile(src: &str) -> R<(String, bool)> {
    compile_to(src, false)
}

fn jdefault(t: Ty) -> &'static str {
    match t {
        Ty::Num => "0",
        Ty::Text => "\"\"",
        Ty::Bool => "false",
        Ty::Unit => "undefined",
        Ty::Py => "null",
        Ty::List(_) => "[]",
        Ty::Dict(_) => "new Map()",
        Ty::Thing(_) => "null",
    }
}

// Same as compile, but `js` makes JavaScript for a browser page instead of Rust.
fn used_word(lines: &[(usize, Vec<Tok>)], f: impl Fn(&str) -> bool) -> Option<(usize, String)> {
    lines.iter().find_map(|(ln, t)| t.iter().find_map(|x| x.id().filter(|w| f(w)).map(|w| (*ln, w.to_string()))))
}
fn compile_to(src: &str, js: bool) -> R<(String, bool)> {
    LIB.with(|l| *l.borrow_mut() = LibIn { from: usize::MAX, ..Default::default() });
    compile_in(src, js).map_err(|d| lib_mistake(d, src))
}
fn compile_in(src: &str, js: bool) -> R<(String, bool)> {
    let mut tests: Vec<(String, String, usize)> = Vec::new();
    let raw: Vec<String> = src
        .lines()
        .enumerate()
        .map(|(i, l)| {
            let t = l.trim_start();
            let ind = &l[..l.len() - t.len()];
            if let Some(r) = t.strip_prefix("test ").map(|r| r.trim()) {
                if r.len() >= 2 && r.starts_with('"') && r.ends_with('"') {
                    let n = format!("lak_test_{}", tests.len() + 1);
                    tests.push((n.clone(), r[1..r.len() - 1].to_string(), i + 1));
                    return format!("{}function {} =", ind, n);
                }
            }
            if t.trim_end().eq_ignore_ascii_case("end test") {
                return format!("{}end function", ind);
            }
            l.to_string()
        })
        .collect();
    // 1. words -> tokens
    let mut lines = Vec::new();
    for (i, l) in long_texts(&raw)?.iter().enumerate() {
        lines.push((i + 1, lex(l, i + 1)?));
    }
    PAGE_ON.with(|p| p.set(lines.iter().any(|(_, t)| t.first().and_then(|x| x.id()) == Some("page") && matches!(t.get(1), None | Some(Tok::Str(_) | Tok::Tpl(_))))));
    // when get "/hello/{name}"  -> a function, plus a route that calls it
    let mut routes: Vec<RouteDef> = Vec::new();
    let thing_names: HashSet<String> = lines.iter().filter(|(_, t)| t.first().and_then(|x| x.id()) == Some("thing")).filter_map(|(_, t)| t.get(1).and_then(|x| x.id()).map(String::from)).collect();
    for (ln, t) in lines.iter_mut() {
        if t.first().and_then(|x| x.id()) == Some("when") && t.len() > 1 && !t[1].is("=") && !t[1].is(".") {
            let (f, r) = route_line(*ln, t, *ln, &thing_names)?;
            let shape = |p: &str| p.split('/').map(|x| if x.starts_with('{') { "{}" } else { x }).collect::<Vec<_>>().join("/");
            if let Some(o) = routes.iter().find(|o| o.method == r.method && shape(&o.path) == shape(&r.path)) {
                return Err(dg(*ln, format!("Line {} already answers {} {}.", o.line, r.method.to_lowercase(), r.path), "change the address of one of them, or delete one.").hl(&r.path).stop());
            }
            routes.push(r);
            *t = f;
        } else if t.len() == 2 && t[0].id() == Some("end") && t[1].id() == Some("when") {
            t[1] = Tok::Id("function".into());
        }
    }
    // a newer built-in word that this program uses as its own name stays the program's
    let mut shadow: HashSet<String> = HashSet::new();
    for (_, t) in &lines {
        let mut own = |x: Option<&Tok>| {
            if let Some(n) = x.and_then(|x| x.id()) {
                shadow.insert(n.to_lowercase());
            }
        };
        match t.first().and_then(|x| x.id()) {
            Some("function") | Some("thing") => t[1..].iter().take_while(|x| !x.is("=")).for_each(|x| own(Some(x))),
            Some("import") => own(t.last()),
            Some("fixed") => own(t.get(1)),
            Some("loop") if t.get(2).and_then(|x| x.id()) == Some("in") => own(t.get(1)),
            _ if t.get(1).map_or(false, |x| x.is("=")) => own(t.first()),
            _ => {}
        }
    }
    SHADOW.with(|s| *s.borrow_mut() = shadow);
    add_lib(&mut lines)?;
    // 2. find every function and variable name first, so they can be used before they're written
    let mut funcs = HashMap::new();
    let mut known = HashSet::new();
    let mut imports = HashSet::new();
    let mut fixed: HashMap<String, usize> = HashMap::new();
    let mut things: Vec<(String, Vec<String>)> = Vec::new();
    for (ln, t) in &lines {
        let ln = *ln;
        match t.first().and_then(|x| x.id()) {
            Some("fixed") => {
                if let (Some(n), Some(e)) = (t.get(1).and_then(|x| x.id()), t.get(2)) {
                    if e.is("=") {
                        fixed.entry(n.to_string()).or_insert(ln);
                        known.insert(n.to_string());
                    }
                }
                continue;
            }
            Some("thing") => {
                // thing player has name, health
                let name = match t.get(1).and_then(|x| x.id()) {
                    Some(n) => n.to_string(),
                    None => return Err(dg(ln, "A thing needs a name.", "like: thing player has name, health").hl("thing").stop()),
                };
                if reserved(&name) || funcs.contains_key(&name) {
                    return Err(dg(ln, format!("`{}` can't be the name of a thing: it's already a word Lakerek uses.", name), format!("pick another name, like: my_{}", name)).hl(&name).stop());
                }
                if t.get(2).and_then(|x| x.id()) != Some("has") {
                    return Err(dg(ln, "Write `has` after the thing's name, then its parts.", format!("like: thing {} has name, health", name)).hl(&name).stop());
                }
                let mut parts: Vec<String> = Vec::new();
                for x in &t[3..] {
                    match x {
                        Tok::Sym(",") => {}
                        Tok::Id(f) if !reserved(f) && !parts.contains(f) => parts.push(f.clone()),
                        Tok::Id(f) if parts.contains(f) => return Err(dg(ln, format!("`{}` is written twice.", f), "give each part its own name.").hl(f).stop()),
                        other => {
                            let s = other.show();
                            return Err(dg(ln, format!("`{}` can't be the name of a part.", s), "use plain words, like: thing player has name, health").hl(&s).stop());
                        }
                    }
                }
                if parts.is_empty() {
                    return Err(dg(ln, "This thing has no parts.", format!("list them after has, like: thing {} has name, health", name)).hl("has").stop());
                }
                funcs.insert(name.clone(), parts.len());
                things.push((name, parts));
                continue;
            }
            Some("import") => {
                if let Some(i) = t.iter().position(|x| x.id().map(|s| s.to_lowercase()) == Some("as".into())) {
                    if let Some(a) = t.get(i + 1).and_then(|x| x.id()) {
                        known.insert(a.to_lowercase());
                        imports.insert(a.to_lowercase());
                    }
                } else if let Some(m) = t.get(1).and_then(|x| x.id()) {
                    known.insert(m.to_lowercase());
                    imports.insert(m.to_lowercase());
                }
                continue;
            }
            Some("function") => {}
            Some("loop") if t.get(2).and_then(|x| x.id()) == Some("in") => {
                if let Some(n) = t.get(1).and_then(|x| x.id()) {
                    if reserved(n) {
                        return Err(dg(ln, format!("`{}` can't be a name: it's already a word Lakerek uses.", n), format!("pick another name, like: my_{}", n)).hl(n));
                    }
                    known.insert(n.to_string());
                }
                continue;
            }
            Some(n) => {
                if t.get(1).map_or(false, |x| x.is("=")) {
                    known.insert(n.to_string());
                }
                continue;
            }
            None => continue,
        }
        let mut name = match t.get(1).and_then(|x| x.id()) {
            Some(n) => n.to_string(),
            None => return Err(dg(ln, "A function needs a name.", "like: function greet person =").hl("function").stop()),
        };
        // function player.hit amount =   (a function inside a thing; `me` is the thing)
        let method = t.get(2).map_or(false, |x| x.is("."));
        if method {
            match t.get(3).and_then(|x| x.id()) {
                Some(m) => name = format!("{}.{}", name, m.to_lowercase()),
                None => return Err(dg(ln, "Write the function's name after the dot.", "like: function player.hit amount =").hl(".").stop()),
            }
            known.insert("me".to_string());
        }
        if !method && reserved(&name) {
            return Err(dg(ln, format!("`{}` is a special Lakerek word, so it can't be a function name.", name), format!("pick another name, like: my_{}", name))
                .hl(&name)
                .swap(&format!("my_{}", name))
                .stop());
        }
        if funcs.contains_key(&name) {
            return Err(dg(ln, format!("There's already a function called `{}`.", name), "give this one a different name.").hl(&name).stop());
        }
        let mut n = if method { 1 } else { 0 };
        let mut found = false;
        for x in &t[if method { 4 } else { 2 }..] {
            if x.is("=") {
                found = true;
                break;
            }
            match x {
                Tok::Id(p) if !reserved(p) => {
                    known.insert(p.clone());
                    n += 1
                }
                Tok::Sym(",") | Tok::Sym("(") | Tok::Sym(")") => {}
                other => {
                    let s = other.show();
                    return Err(dg(ln, format!("`{}` can't be an input name.", s), "use plain words for inputs, like: function greet person =").hl(&s).stop());
                }
            }
        }
        if !found {
            let line = raw[ln - 1].trim_end().to_string();
            return Err(dg(ln, "Put `=` after the function's name and inputs.", "like: function greet person =").instead(format!("{} =", line)).stop());
        }
        funcs.insert(name, n);
    }
    // 3. tokens -> tree
    let mut p = P { lines, i: 0, funcs, known, imports, defs: Vec::new(), depth: 0, loops: 0, in_func: false, timers: Vec::new(), fixed, things: things.iter().cloned().collect() };
    let (mut top, end) = p.block()?;
    top.splice(0..0, std::mem::take(&mut p.timers));
    match end {
        End::Eof => {}
        End::End(_, l) => return Err(dg(l, "There's an `end` here, but nothing to end.", "delete this line, or add the  loop  or  if  it belongs to above.").hl("end").stop()),
        End::Else(_, l) => return Err(stray_else(l)),
        e @ (End::Case(..) | End::Fails(_)) => return Err(stray_part(&e)),
    }
    misplaced(&top, 2)?;
    let mut defs = p.defs;
    for f in &defs {
        if let Some((tn, _)) = f.name.split_once('.') {
            if !things.iter().any(|t| t.0 == tn) {
                return Err(dg(f.line, format!("There's no thing called `{}`.", tn), format!("make it first, like:  thing {} has name, health", tn)).hl(tn));
            }
        }
    }
    let p_fixed: HashSet<String> = p.fixed.keys().cloned().collect();
    let uses_py = has_import(&top) || defs.iter().any(|f| has_import(&f.body));
    let start_line = find_start(&top).or_else(|| defs.iter().find_map(|f| find_start(&f.body)));
    let tasks = start_line.is_some() || page_on(); // a click can happen while something else waits
    if let (Some(ln), true, false) = (start_line, uses_py, js) {
        return Err(dg(ln, "`start` and Python `import` can't be used in the same program yet.", "take out the Python import, or make this a browser page:  lakerek web file.lak").hl("start"));
    }
    let first_game = used_word(&p.lines, |w| (game_word(w).is_some() || w == "roundbox") && builtin(w).is_some());
    if let (Some((ln, w)), true) = (&first_game, TEST_MODE.load(std::sync::atomic::Ordering::Relaxed)) {
        return Err(dg(*ln, format!("`{}` needs a browser, so it can't be used in a test.", w), "put the parts you test in a file of their own.").hl(w));
    }
    BROWSER_ON.with(|b| b.set(first_game.is_some()));
    let uses_win = p.lines.iter().any(|(_, t)| t.iter().any(|x| x.id().map_or(false, |w| WIN_WORDS.contains(&w))));
    let uses_win = uses_win || p.lines.iter().any(|(_, t)| t.iter().any(|x| x.id().map_or(false, |w| WIN_SOFT.contains(&w) && builtin(w).is_some())));
    let uses_web = p.lines.iter().any(|(_, t)| t.iter().any(|x| x.id().map_or(false, |w| WEB_WORDS.contains(&w))));
    let used = |ws: &[&str]| p.lines.iter().find_map(|(ln, t)| t.iter().find_map(|x| x.id().filter(|w| ws.contains(w) && builtin(w).is_some()).map(|w| (*ln, w.to_string()))));
    let uses_api = !routes.is_empty() || used(API_WORDS).is_some();
    let uses_net = uses_api || used(NET_WORDS).is_some() || used(&["keys"]).is_some();
    if js {
        if let Some((ln, w)) = routes.first().map(|r| (r.line, "when".to_string())).or_else(|| used(API_WORDS)) {
            return Err(dg(ln, format!("`{}` is a web server word. A browser page can't be a server.", w), "make the server an exe instead:  lakerek build file.lak").hl(&w));
        }
        if let Some((ln, w)) = used(EXE_WORDS) {
            return Err(dg(ln, format!("A browser page isn't allowed to use `{}`, to keep people's computers safe.", w), "make an exe instead:  lakerek build file.lak").hl(&w));
        }
    }
    if js && uses_web {
        let (ln, w) = p.lines.iter().find_map(|(ln, t)| t.iter().find_map(|x| x.id().filter(|w| WEB_WORDS.contains(w)).map(|w| (*ln, w.to_string())))).unwrap();
        return Err(dg(ln, format!("`{}` is a web server word. A browser page can't be a server.", w), "make the server an exe instead:  lakerek build file.lak").hl(&w));
    }

    // 4. work out every type
    // shared variables are the ones the main program gives a value; the rest belong to their function
    let mut assigned = HashSet::new();
    collect_assigned(&top, &mut assigned, &[]);
    for f in defs.iter_mut() {
        let mut mine = HashSet::new();
        collect_assigned(&f.body, &mut mine, &f.params);
        let mut locals: Vec<String> = mine.into_iter().filter(|n| !assigned.contains(n)).collect();
        locals.sort();
        f.locals = locals;
    }
    // which functions only use their own inputs and variables, so `together` can run them on every core
    let mut impure: HashMap<String, String> = HashMap::new();
    let mut callees: HashMap<String, Vec<String>> = HashMap::new();
    for f in &defs {
        let end = max_line(&f.body).max(f.line);
        let mut why = None;
        let mut calls = Vec::new();
        for ln in f.line..=end {
            let Some((_, toks)) = p.lines.get(ln - 1) else { continue };
            for tk in toks {
                let Some(w) = tk.id().map(|w| w.to_lowercase()) else { continue };
                if f.params.contains(&w) || f.locals.contains(&w) || w == f.name {
                    continue;
                }
                if assigned.contains(&w) || p.fixed.contains_key(&w) {
                    why.get_or_insert(format!("it uses the shared variable `{}`", w));
                } else if WIN_WORDS.contains(&w.as_str()) || WEB_WORDS.contains(&w.as_str()) || ["ask", "input", "start", "pause", "problem", "import"].contains(&w.as_str()) {
                    why.get_or_insert(format!("it uses `{}`", w));
                }
                for d in &defs {
                    if d.name != f.name && (d.name == w || d.name.ends_with(&format!(".{}", w))) {
                        calls.push(d.name.clone());
                    }
                }
            }
        }
        if let Some(y) = why {
            impure.insert(f.name.clone(), y);
        }
        callees.insert(f.name.clone(), calls);
    }
    loop {
        let mut more = Vec::new();
        for (f, cs) in &callees {
            if impure.contains_key(f) {
                continue;
            }
            if let Some(c) = cs.iter().find(|c| impure.contains_key(*c)) {
                more.push((f.clone(), format!("it uses `{}`, and {}", c, impure[c])));
            }
        }
        if more.is_empty() {
            break;
        }
        impure.extend(more);
    }
    let mut c = C {
        src: raw.clone(),
        vars: HashMap::new(),
        assigned,
        fp: HashMap::new(),
        fr: HashMap::new(),
        fnames: HashMap::new(),
        changed: true,
        fin: false,
        params: Vec::new(),
        cur: None,
        counted: 0,
        items: Vec::new(),
        uses_win,
        saw_show: false,
        ldepth: 0,
        draw_marks: {
            // a function draws if it uses a shape, or calls another function that draws
            let mut marks: Vec<String> = ["circle", "box", "roundbox", "line", "write", "color", "cube", "ball", "block", "cone", "tube"].iter().map(|n| format!("Call(\"{}\"", n)).collect();
            let texts: Vec<(String, String)> = defs.iter().map(|f| (f.name.clone(), format!("{:?}{:?}", f.body, f.one))).collect();
            loop {
                let mut grew = false;
                for (n, t) in &texts {
                    let m = format!("Call(\"{}\"", n);
                    if !marks.contains(&m) && marks.iter().any(|k| t.contains(k.as_str())) {
                        marks.push(m);
                        grew = true;
                    }
                }
                if !grew {
                    break;
                }
            }
            marks
        },
        ln: 0,
        js,
        py_mods: Vec::new(),
        tf: things.iter().map(|t| vec![None; t.1.len()]).collect(),
        debug: DEBUG_MODE.load(std::sync::atomic::Ordering::Relaxed) && !js,
        tasks,
        impure,
        tests: tests.clone(),
        things: things.clone(),
        helpers: HashSet::new(),
        contracts: defs.iter().filter(|f| f.body.iter().any(|s| matches!(s.s, S::Needs(_) | S::Promise(_)))).map(|f| f.name.clone()).collect(),
        trust: false,
        guard: None,
        in_promise: false,
        in_spec: false,
    };
    if !c.contracts.is_empty() {
        // the one-line functions that proven code uses, directly or through each other
        let mut todo: Vec<String> = c.contracts.iter().cloned().collect();
        while let Some(n) = todo.pop() {
            let Some(f) = defs.iter().find(|f| f.name == n) else { continue };
            let mut see = |e: &Expr| {
                for d in defs.iter().filter(|d| d.one.is_some() && !c.contracts.contains(&d.name)) {
                    let hit = match e { Expr::Call(m, _) => *m == d.name, Expr::Dot(_, m, _) => d.name.ends_with(&format!(".{}", m.to_lowercase())), _ => false };
                    if hit && c.helpers.insert(d.name.clone()) {
                        todo.push(d.name.clone());
                    }
                }
            };
            prove::walk_b(&f.body, &mut |_| {}, &mut |e, spec| if !spec { see(e) });
            if let Some(e) = &f.one {
                prove::walk(e, &mut |e| see(e));
            }
        }
    }
    for f in &defs {
        c.fp.insert(f.name.clone(), vec![None; f.params.len() + f.locals.len()]);
        c.fnames.insert(f.name.clone(), f.params.clone());
        let ret = if f.one.is_some() || has_value_return(&f.body) { None } else { Some(Ty::Unit) };
        c.fr.insert(f.name.clone(), ret);
    }
    for r in &routes {
        for (i, k) in r.kinds.iter().enumerate() {
            c.fp.get_mut(&r.func).unwrap()[i] = k.as_ref().map(|k| match k.as_str() {
                "number" => Ty::Num,
                "text" => Ty::Text,
                "yesno" => Ty::Bool,
                "list" => Ty::List(E::Unknown),
                t => Ty::Thing(things.iter().position(|x| x.0 == t).unwrap_or(0) as u8),
            });
        }
    }
    let mut passes = 0;
    loop {
        if !c.changed && passes <= 60 {
            guess_routes(&mut c, &routes, &defs, &top);
            guess_kinds(&mut c, &defs);
        }
        c.fin = !c.changed || passes > 60;
        c.changed = false;
        c.params.clear();
        c.cur = None;
        c.trust = false;
        c.guard = None;
        c.counted = 0;
        let mut main_code = c.block(&top)?;
        // tests start with the values the main program gives its variables, but nothing else it does
        let setup = if c.fin && !js && TEST_MODE.load(std::sync::atomic::Ordering::Relaxed) {
            let quiet: Vec<St> = top
                .iter()
                .filter(|st| {
                    let mut ok = matches!(st.s, S::Assign(..) | S::Add(..) | S::SetItem(..) | S::SetField(..));
                    prove::walk_b(std::slice::from_ref(st), &mut |_| {}, &mut |e, _| if let Expr::Call(n, _) = e {
                        ok &= !["ask", "input", "int.input", "visitor", "listen", "fetch", "send", "command", "visit", "pressed", "key", "load", "readlines", "wait"].contains(&n.as_str()) && !WIN_WORDS.contains(&n.as_str());
                    });
                    ok
                })
                .cloned()
                .collect();
            c.block(&quiet)?
        } else {
            String::new()
        };
        if c.tasks {
            main_code = if js { format!("{}await $waitJobs();\n", main_code) } else { format!("tasks_begin();\n{}wait_jobs(g);\n", main_code) };
        }
        let mut fn_code = String::new();
        for f in &defs {
            let ptys = c.fp[&f.name].clone();
            if ptys[..f.params.len()].iter().any(|t| t.is_none()) {
                continue; // never used, so its input types are unknown: skip it
            }
            c.params = f.params.iter().chain(f.locals.iter()).cloned().zip(ptys).collect();
            c.cur = Some(f.name.clone());
            c.counted = 0;
            let proven = c.contracts.contains(&f.name);
            c.trust = proven;
            c.guard = if proven { Some(rid(&f.name)) } else { None };
            // a one-line helper used by proven code gets a second, guarded copy
            let copy = match &f.one {
                Some(e) if c.fin && c.helpers.contains(&f.name) => {
                    c.ln = f.line;
                    c.trust = true;
                    c.guard = Some(rid(&f.name));
                    let v = c.ex(e)?;
                    c.trust = false;
                    c.guard = None;
                    v
                }
                _ => None,
            };
            let body = if let Some(e) = &f.one {
                c.ln = f.line;
                let v = c.ex(e)?;
                match c.need(v)? {
                    None => String::new(),
                    Some((t, code)) => {
                        if c.fr[&f.name].is_none() {
                            c.fr.insert(f.name.clone(), Some(t));
                            c.changed = true;
                        }
                        if t == Ty::Unit { format!("{};", code) } else if js { format!("return {};", code) } else { code }
                    }
                }
            } else {
                c.block(&f.body)?
            };
            if c.fin {
                let rt = match c.fr[&f.name] {
                    Some(t) => t,
                    None => return Err(dg(f.line, format!("I couldn't work out what `{}` gives back.", f.name), "make sure at least one  return  gives back a value that doesn't depend on the function itself.").hl(&f.name)),
                };
                let np = f.params.len();
                let lets: String = c.params[np..]
                    .iter()
                    .map(|(n, t)| {
                        let t = t.unwrap_or(Ty::Num);
                        if js { format!("let l_{} = {};\n", rid(n), jdefault(t)) } else { format!("let mut l_{}: {} = {};\n", rid(n), rty(t), rdefault(t)) }
                    })
                    .collect();
                let body = format!("{}{}", lets, body);
                if js {
                    let ps: Vec<String> = c.params[..np].iter().map(|(n, _)| format!("l_{}", rid(n))).collect();
                    let tail = if rt == Ty::Unit || f.one.is_some() { String::new() } else { format!("\nreturn {};", jdefault(rt)) };
                    fn_code.push_str(&format!("\u{2}f_{}\u{3}({}) {{\n{}{}\n}}\n\n", rid(&f.name), ps.join(", "), body, tail));
                    if let Some((t, code)) = copy {
                        fn_code.push_str(&format!("\u{2}p_{}\u{3}({}) {{\n{}{};\n}}\n\n", rid(&f.name), ps.join(", "), if t == Ty::Unit { "" } else { "return " }, code));
                    }
                    if proven {
                        let checks = c.entry_checks(f, np)?;
                        fn_code.push_str(&format!("\u{2}c_{}\u{3}({}) {{\nconst at = $cs.length ? $cs[$cs.length - 1] : {};\n{}return \u{1}f_{}({});\n}}\n\n", rid(&f.name), ps.join(", "), f.line, checks, rid(&f.name), ps.join(", ")));
                    }
                    continue;
                }
                let ps: Vec<String> = c.params[..np].iter().map(|(n, t)| format!(", mut l_{}: {}", rid(n), rty(t.unwrap()))).collect();
                let tail = if rt == Ty::Unit || f.one.is_some() { String::new() } else { format!("\n{}", rdefault(rt)) };
                let arrow = if rt == Ty::Unit { String::new() } else { format!(" -> {}", rty(rt)) };
                fn_code.push_str(&format!("fn f_{}(g: &mut G{}){} {{\n{}{}\n}}\n\n", rid(&f.name), ps.concat(), arrow, body, tail));
                if let Some((t, code)) = copy {
                    fn_code.push_str(&format!("fn p_{}(g: &mut G{}){} {{\n{}{}\n}}\n\n", rid(&f.name), ps.concat(), arrow, code, if t == Ty::Unit { ";" } else { "" }));
                }
                if proven {
                    let checks = c.entry_checks(f, np)?;
                    let give: String = c.params[..np].iter().map(|(n, _)| format!(", l_{}", rid(n))).collect();
                    fn_code.push_str(&format!("fn c_{}(g: &mut G{}){} {{\nlet at = call_line({});\n{}f_{}(g{})\n}}\n\n", rid(&f.name), ps.concat(), arrow, f.line, checks, rid(&f.name), give));
                }
            }
        }
        if c.fin {
            fn_code.push_str("/*PROOF*/\n");
            if !c.contracts.is_empty() || find_prove(&top) {
                PROOF_IN.with(|p| {
                    *p.borrow_mut() = Some(prove::Input {
                        defs: defs.clone(),
                        top: top.clone(),
                        fp: c.fp.clone(),
                        fr: c.fr.clone(),
                        vars: c.vars.clone(),
                        things: c.things.clone(),
                        tf: c.tf.clone(),
                        fixed: p_fixed.clone(),
                        src: raw.clone(),
                        tasks,
                    })
                });
            } else {
                PROOF_IN.with(|p| *p.borrow_mut() = None);
            }
            let mut names: Vec<&String> = c.vars.keys().collect();
            names.sort();
            let fields: String = names.iter().map(|n| format!("    v_{}: {},\n", rid(n), rty(c.vars[*n]))).collect();
            let inits: String = names.iter().map(|n| format!("v_{}: {}, ", rid(n), rdefault(c.vars[*n]))).collect();
            let src_list: Vec<String> = raw.iter().map(|l| format!("{:?}", l)).collect();
            if js {
                let inits: String = names.iter().map(|n| format!("v_{}: {}, ", rid(n), jdefault(c.vars[*n]))).collect();
                let (main_code, fns) = settle_js(&main_code, &fn_code.replace("/*PROOF*/\n", ""));
                let fn_code = fns + "/*PROOF*/\n";
                let mods: Vec<String> = c.py_mods.iter().map(|m| format!("{:?}", m)).collect();
                let out = format!(
                    "const SRC = [{}];\nconst WHERE = [];\nconst PY_MODS = [{}];\nconst g = {{ {}}};\n\nasync function run() {{\n{}}}\n\n{}lakStart(run, PY_MODS);\n",
                    src_list.join(", "),
                    mods.join(", "),
                    inits,
                    main_code,
                    fn_code
                );
                return Ok((out, uses_py));
            }
            let mut out = String::from(PRELUDE);
            if uses_py {
                out.push_str(PRELUDE_PY);
            }
            if uses_win {
                out.push_str(if target_windows() { PRELUDE_WIN } else { PRELUDE_WIN_STUB });
            }
            if uses_net {
                out.push_str(PRELUDE_NET);
            }
            if uses_web || uses_api {
                out.push_str(PRELUDE_WEB);
            }
            if uses_api {
                out.push_str(PRELUDE_API);
                fn_code.push_str(&api_code(&c, &routes, &raw));
            }
            out.push_str(&format!("static SRC: &[&str] = &[{}];\nstatic WHERE: &[&str] = &[];\n\n", src_list.join(", ")));
            for (i, (tn, parts)) in c.things.iter().enumerate() {
                let tys = &c.tf[i];
                if tys.iter().any(|t| t.is_none()) {
                    continue; // never made, so it isn't needed
                }
                let fields: Vec<String> = parts.iter().zip(tys).map(|(p, t)| format!("f_{}: {}", rid(p), rty(t.unwrap()))).collect();
                let shows: Vec<String> = parts.iter().zip(tys).map(|(p, t)| if t.unwrap() == Ty::Py { format!("py_s(&self.f_{})", rid(p)) } else { format!("self.f_{}.show()", rid(p)) }).collect();
                let fmt: Vec<String> = parts.iter().map(|p| format!("{}: {{}}", p)).collect();
                out.push_str(&format!(
                    "struct T{i} {{ {} }}\nimpl Show for T{i} {{ fn show(&self) -> String {{ format!(\"{}({})\", {}) }} }}\n\n",
                    fields.join(", "),
                    tn,
                    fmt.join(", "),
                    shows.join(", ")
                ));
                if uses_net {
                    let py = |t: &Option<Ty>| *t == Some(Ty::Py);
                    let js: Vec<String> = parts.iter().zip(tys).map(|(p, t)| if py(t) { "String::from(\"null\")".to_string() } else { format!("self.f_{}.js()", rid(p)) }).collect();
                    let holes: Vec<String> = parts.iter().map(|p| format!("\\\"{}\\\":{{}}", p)).collect();
                    let takes: Vec<String> = parts.iter().zip(tys).map(|(p, t)| if py(t) { format!("f_{}: py_none()", rid(p)) } else { format!("f_{}: part_of(j, {:?})?", rid(p), p) }).collect();
                    out.push_str(&format!("impl Js for T{i} {{ fn js(&self) -> String {{ format!(\"{{{{{}}}}}\", {}) }} }}\n", holes.join(","), js.join(", ")));
                    if !tys.iter().any(py) {
                        out.push_str(&format!("impl Take for T{i} {{ fn take(j: &J) -> Result<Self, String> {{ Ok(T{i} {{ {} }}) }} fn what() -> String {{ \"a {} with {}\".into() }} }}\n", takes.join(", "), tn, parts.join(", ")));
                    }
                }
            }
            out.push_str(&format!("struct G {{\n{}}}\n\n", fields));
            out.push_str(&format!(
                "fn main() {{\n    enable_vt();\n    {}\n    let mut g = G {{ {}}};\n    run(&mut g);\n    flush_out();\n    {}\n    {}\n}}\n\n",
                if c.debug { "STEP.with(|s| s.set(true)); eprintln!(\"Debugging: Enter = run the next line, v = show variables, c = keep running, q = stop\");" } else { "" },
                inits,
                if uses_py { "py_finish();" } else { "" },
                if uses_win { "w_finish();" } else { "" }
            ));
            out.push_str(&format!("fn run(g: &mut G) {{\n{}}}\n\n", main_code));
            if TEST_MODE.load(std::sync::atomic::Ordering::Relaxed) {
                let list: Vec<String> = c.tests.iter().map(|(n, title, ln)| format!("({:?}, {}, |g: &mut G| {{ let _ = f_{}(g); }})", title, ln, rid(n))).collect();
                out.push_str(&format!("fn run_tests(g: &mut G) -> i32 {{\n    test_setup(g);\n    let t: Vec<(&'static str, usize, fn(&mut G))> = vec![{}];\n    run_test_list(g, t)\n}}\n\nfn test_setup(g: &mut G) {{\n{}}}\n\n", list.join(", "), setup));
            }
            let dumps: Vec<String> = names.iter().filter_map(|n| c.vshow(c.vars[*n], &format!("g.v_{}", rid(n))).map(|code| format!("({:?}, {})", n, code))).collect();
            out.push_str(&format!("fn dump_globals(g: &G) -> Vec<(&'static str, String)> {{\n    vec![{}]\n}}\n\n", dumps.join(", ")));
            out.push_str(&fn_code);
            let word = |t: Ty| match t {
                Ty::Thing(i) => format!("a {}", c.things[i as usize].0),
                other => tname(other),
            };
            let info = TypeInfo {
                vars: c.vars.iter().map(|(k, v)| (k.clone(), word(*v))).collect(),
                params: c.fp.iter().map(|(k, v)| (k.clone(), v[..c.fnames[k].len()].iter().map(|t| t.map(word).unwrap_or_default()).collect())).collect(),
                rets: c.fr.iter().map(|(k, v)| (k.clone(), v.map(word).unwrap_or_default())).collect(),
                parts: c.things.iter().zip(&c.tf).map(|(t, f)| (t.0.clone(), f.iter().map(|x| x.map(word).unwrap_or_default()).collect())).collect(),
            };
            TYPES.with(|t| *t.borrow_mut() = Some(info));
            return Ok((out, uses_py));
        }
        passes += 1;
    }
}

// Finds as many mistakes as possible: after each one, that line is set aside and the
// program is checked again.
// a mistake about a `when` block shouldn't talk about functions
fn say_when(d: Diag, lines: &[String]) -> Diag {
    let is_when = |l: usize| lines.get(l.wrapping_sub(1)).map_or(false, |l| l.trim_start().to_lowercase().starts_with("when "));
    let on = d.msg.rsplit("line ").next().and_then(|x| x.trim_end_matches('.').parse::<usize>().ok());
    if !(is_when(d.line) || on.map_or(false, is_when)) {
        return d;
    }
    let f = |s: String| s.replace("`function`", "`when`").replace("end function", "end when");
    Diag { msg: f(d.msg), fix: f(d.fix), hl: d.hl.map(|h| if h == "function" { "when".into() } else { h }), swap: d.swap.map(f), ..d }
}

fn check_all(src: &str) -> (Vec<Diag>, Option<(String, bool)>) {
    let mut lines: Vec<String> = src.lines().map(String::from).collect();
    let mut out: Vec<Diag> = Vec::new();
    let mut set_aside: HashSet<String> = HashSet::new();
    let mut tried_fix: HashSet<usize> = HashSet::new();
    for _ in 0..60 {
        match compile(&lines.join("\n")) {
            Ok(mut c) => {
                out.sort_by_key(|d| d.line);
                if out.is_empty() {
                    out = run_proofs(src);
                    c.0 = c.0.replacen("/*PROOF*/", &guards(false), 1);
                }
                let ok = out.is_empty();
                return (out, if ok { Some(c) } else { None });
            }
            Err(d) => {
                let d = say_when(d, &lines);
                let idx = d.line.wrapping_sub(1);
                // a variable whose line was set aside isn't really missing
                let echo = d.msg.contains("never given a value") && d.hl.as_ref().map_or(false, |h| set_aside.contains(h));
                // an unfinished `if`/`loop`: say so once, close it at the bottom, and keep checking the rest
                if d.msg.starts_with("This `") && d.msg.contains("` never ends.") {
                    if !out.iter().any(|o| o.msg.contains("` never ends.")) {
                        out.push(d.clone());
                    }
                    let what = d.msg.split('`').nth(1).unwrap_or("if").to_string();
                    lines.push(format!("end {}", what));
                    continue;
                }
                if !echo && !out.iter().any(|o| o.line == d.line && !o.msg.contains("` never ends.")) {
                    out.push(d.clone());
                }
                if idx >= lines.len() {
                    break;
                }
                let indent: String = lines[idx].chars().take_while(|c| c.is_whitespace()).collect();
                // first try our own suggested fix, so the rest of the file still makes sense
                if !tried_fix.contains(&idx) {
                    if let Some(fixed) = instead(&lines[idx], &d) {
                        tried_fix.insert(idx);
                        lines[idx] = format!("{}{}", indent, fixed);
                        continue;
                    }
                }
                if d.stop {
                    break;
                }
                let l = lines[idx].trim().to_lowercase();
                let first = l.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("").to_string();
                if let (true, Some(n)) = (first == "loop", l.split_whitespace().nth(1)) {
                    set_aside.insert(n.to_string());
                }
                if let Some((name, _)) = l.split_once('=') {
                    let name = name.trim();
                    if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                        set_aside.insert(name.to_string());
                    }
                }
                lines[idx] = match first.as_str() {
                    "if" if !l.contains(',') => format!("{}if true", indent),
                    "else" if l.starts_with("else if") => format!("{}else if true", indent),
                    "loop" if !top_comma(&l) => format!("{}loop", indent),
                    "function" | "end" | "else" => break,
                    _ => String::new(),
                };
            }
        }
    }
    out.sort_by_key(|d| d.line);
    (out, None)
}

// ----------------------------------------------------------------- import "proof"

// a program that was proven before doesn't need proving again (unless it, or Lakerek, changed)
fn proof_file(src: &str) -> Option<PathBuf> {
    let me = std::env::current_exe().ok()?;
    let m = std::fs::metadata(me).ok()?;
    let when = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    Some(std::env::temp_dir().join("lakerek-cache").join(format!("proof-{:016x}.txt", hash(&format!("{} {} {}", when, m.len(), src)))))
}
fn run_proofs(src: &str) -> Vec<Diag> {
    GRADES.with(|g| g.borrow_mut().clear());
    let Some(input) = PROOF_IN.with(|p| p.borrow_mut().take()) else { return vec![] };
    let want = REPORT.with(|r| r.borrow().is_some()); // `lakerek prove` always does the work again
    let file = proof_file(src);
    if let (Some(t), false) = (file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()), want) {
        if t.ends_with("done\n") {
            GRADES.with(|g| *g.borrow_mut() = t.lines().filter_map(|l| l.split_once('=')).map(|(n, v)| (n.to_string(), v == "true")).collect());
            return vec![];
        }
    }
    let rep = prove::prove_program(&input);
    GRADES.with(|g| *g.borrow_mut() = rep.exact.clone());
    let out = rep.mistakes.clone();
    if let (Some(f), true) = (file, out.is_empty() && rep.items.iter().all(|x| x.ok)) {
        let _ = std::fs::create_dir_all(f.parent().unwrap());
        let _ = std::fs::write(f, rep.exact.iter().map(|(n, v)| format!("{}={}\n", n, v)).collect::<String>() + "done\n");
    }
    REPORT.with(|r| *r.borrow_mut() = Some(rep));
    out
}
// xq_name(v): in a function proven for whole numbers, stop before a number gets too big to be exact
fn guards(js: bool) -> String {
    GRADES.with(|g| {
        g.borrow()
            .iter()
            .map(|(n, exact)| {
                let n = rid(n);
                match (js, exact) {
                    (true, true) => format!("const xq_{} = exact_or_stop;\n", n),
                    (true, false) => format!("const xq_{} = v => v;\n", n),
                    (false, true) => format!("#[inline(always)] fn xq_{}(v: f64, line: usize) -> f64 {{ exact_or_stop(v, line) }}\n", n),
                    (false, false) => format!("#[inline(always)] fn xq_{}(v: f64, _: usize) -> f64 {{ v }}\n", n),
                }
            })
            .collect()
    })
}
// what `lakerek prove file.lak` shows
fn show_report(rep: &prove::Report, j: &Joined, file: &str, secs: f64) {
    let color = std::io::stdout().is_terminal();
    if color {
        enable_vt();
    }
    let (red, green, bold, dim, rst) = if color { ("\x1b[31m", "\x1b[32m", "\x1b[1m", "\x1b[2m", "\x1b[0m") } else { ("", "", "", "", "") };
    println!("Proving {}\n", file);
    let mut round = false;
    for x in &rep.items {
        let (fi, l, _) = j.from.get(x.line.wrapping_sub(1)).copied().unwrap_or((0, x.line, x.line));
        let place = if fi == 0 { format!("line {}", l) } else { format!("{}, line {}", j.files[fi], l) };
        let name = if x.name.is_empty() { "the main program" } else { x.name.as_str() };
        let tag = if x.ok { format!("{green}{bold}PROVEN    {rst}") } else { format!("{red}{bold}NOT PROVEN{rst}") };
        let star = x.ok && !x.exact && !x.name.is_empty();
        let slow = if x.secs >= 1.0 { format!("  ({:.1} seconds)", x.secs) } else { String::new() };
        println!("  {} {bold}{}{rst}{}  {dim}{}{}{rst}", tag, name, if star { " *" } else { "" }, place, slow);
        round |= star;
        for n in &x.needs {
            println!("             {dim}if{rst}   {}", n);
        }
        for p in &x.promises {
            println!("             {dim}then{rst} {}", p);
        }
        for (_, f) in x.found.iter().filter(|f| !f.1.contains("0 = 0")).take(4) {
            println!("             {dim}worked out by itself: {}{rst}", f);
        }
    }
    let ok = rep.items.iter().filter(|x| x.ok).count();
    println!("\n{} of {} proven, in {:.1} seconds.", ok, rep.items.len(), secs);
    if ok > 0 {
        println!("{dim}PROVEN means: for every input that fits the `if` lines, it always finishes, never crashes,\nand every `then` line is true. Inputs from the rest of your program are checked first.{rst}");
    }
    if round {
        println!("{dim}* true in exact maths. This one uses decimals (or square roots), which computers round a tiny bit.\n  For a proof about the exact numbers your program makes, add a line like:  needs whole(n){rst}");
    }
}

// ----------------------------------------------------------------- showing mistakes

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

// where the red part is on the line (character positions)
fn find_hl(text: &str, d: &Diag) -> Option<(usize, usize)> {
    let h = d.hl.as_ref()?;
    let lower: Vec<char> = text.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect();
    let hc: Vec<char> = h.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect();
    if hc.is_empty() || hc.len() > lower.len() {
        return None;
    }
    for i in 0..=lower.len() - hc.len() {
        if lower[i..i + hc.len()] == hc[..] {
            let before_ok = i == 0 || !is_word(lower[i - 1]) || !is_word(hc[0]);
            let after_ok = i + hc.len() >= lower.len() || !is_word(lower[i + hc.len()]) || !is_word(hc[hc.len() - 1]);
            if before_ok && after_ok {
                return Some((i, i + hc.len()));
            }
        }
    }
    None
}

fn span(text: &str, d: &Diag) -> (usize, usize) {
    if let Some(s) = find_hl(text, d) {
        return s;
    }
    let chars: Vec<char> = text.chars().collect();
    let start = chars.iter().position(|c| !c.is_whitespace()).unwrap_or(0);
    let mut end = chars.len();
    let mut q: Option<char> = None;
    for (i, &c) in chars.iter().enumerate() {
        match q {
            Some(x) if c == x => q = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => q = Some(c),
            None if c == '#' => {
                end = i;
                break;
            }
            None => {}
        }
    }
    while end > start && chars[end - 1].is_whitespace() {
        end -= 1;
    }
    (start, end.max(start))
}

fn instead(text: &str, d: &Diag) -> Option<String> {
    let squash = |t: &str| t.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
    if let Some(i) = &d.instead {
        return if squash(i) == squash(text) { None } else { Some(i.trim().to_string()) };
    }
    let sw = d.swap.as_ref()?;
    let (s, e) = find_hl(text, d)?;
    let chars: Vec<char> = text.chars().collect();
    // don't turn  int.inp  into  "int".inp
    if sw.starts_with('"') && chars.get(e).map_or(false, |c| *c == '.') {
        return None;
    }
    let line: String = chars[..s].iter().collect::<String>() + sw + &chars[e..].iter().collect::<String>();
    // a suggestion that only moves spaces around isn't a fix
    if squash(&line) == squash(text) {
        return None;
    }
    Some(line.trim().to_string())
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GetStdHandle(n: u32) -> *mut std::ffi::c_void;
    fn GetConsoleMode(h: *mut std::ffi::c_void, m: *mut u32) -> i32;
    fn SetConsoleMode(h: *mut std::ffi::c_void, m: u32) -> i32;
}

#[cfg(not(windows))]
fn enable_vt() {}
#[cfg(windows)]
fn enable_vt() {
    unsafe {
        for n in [-11i32 as u32, -12i32 as u32] {
            let h = GetStdHandle(n);
            let mut m = 0u32;
            if GetConsoleMode(h, &mut m) != 0 {
                SetConsoleMode(h, m | 4);
            }
        }
    }
}

fn show(src: &str, ds: &[Diag], file: &str) {
    let color = std::io::stderr().is_terminal();
    if color {
        enable_vt();
    }
    let (red, green, bold, dim, rst) = if color { ("\x1b[31m", "\x1b[32m", "\x1b[1m", "\x1b[2m", "\x1b[0m") } else { ("", "", "", "", "") };
    let lines: Vec<&str> = src.lines().collect();
    for d in ds {
        let text = lines.get(d.line.wrapping_sub(1)).copied().unwrap_or("");
        let chars: Vec<char> = text.chars().collect();
        let (s, e) = span(text, d);
        let before: String = chars[..s].iter().collect();
        let mid: String = chars[s..e].iter().collect();
        let after: String = chars[e..].iter().collect();
        eprintln!("{red}{bold}Mistake on line {}{rst}", d.line);
        eprintln!("  {dim}{:>3} |{rst} {}{red}{bold}{}{rst}{}", d.line, before, mid, after);
        eprintln!("  {dim}    |{rst} {}{red}{bold}{}{rst}", " ".repeat(s), "^".repeat((e - s).max(1)));
        eprintln!("  {}", d.msg);
        if !d.fix.is_empty() {
            eprintln!("  {green}{bold}What to do:{rst} {}", d.fix);
        }
        if let Some(i) = instead(text, d) {
            eprintln!("  {green}{bold}Write this instead:{rst} {}", i);
        }
        eprintln!();
    }
    let n = ds.len();
    eprintln!("{red}{bold}{} mistake{} in {}{rst}", n, if n == 1 { "" } else { "s" }, file);
}

fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("{}u{:04x}", '\\', c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

// ---- what the editor needs: every function, thing and variable, with its kind and where it's made ----
struct TypeInfo {
    vars: HashMap<String, String>,
    params: HashMap<String, Vec<String>>,
    rets: HashMap<String, String>,
    parts: HashMap<String, Vec<String>>,
}
thread_local! {
    static TYPES: std::cell::RefCell<Option<TypeInfo>> = std::cell::RefCell::new(None);
}
fn outline_json(j: &Joined) -> String {
    let ti = TYPES.with(|t| t.borrow_mut().take());
    let jl = |v: &[String]| format!("[{}]", v.iter().map(|x| json_str(x)).collect::<Vec<_>>().join(","));
    let (mut funcs, mut things, mut vars) = (Vec::new(), Vec::new(), Vec::new());
    let mut seen_vars: HashSet<String> = HashSet::new();
    let mut doc: Vec<String> = Vec::new();
    let mut inside = false;
    for (i, raw) in j.src.lines().enumerate() {
        let (fi, l, _) = j.from.get(i).copied().unwrap_or((0, i + 1, i + 1));
        let t = raw.trim();
        let at = format!("\"file\":{},\"line\":{}", fi, l);
        if let Some(c) = t.strip_prefix('#') {
            doc.push(c.trim().to_string());
            continue;
        }
        let d = json_str(&doc.join("\n"));
        doc.clear();
        let low = t.to_lowercase();
        if let Some(rest) = low.strip_prefix("function ") {
            let (head, body) = rest.split_once('=').unwrap_or((rest, ""));
            let mut words = head.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.')).filter(|w| !w.is_empty());
            let name = words.next().unwrap_or("").to_string();
            let mut params: Vec<String> = words.map(String::from).collect();
            if name.contains('.') {
                params.insert(0, "me".into());
            }
            let pt = ti.as_ref().and_then(|x| x.params.get(&name).cloned()).unwrap_or_default();
            let rt = ti.as_ref().and_then(|x| x.rets.get(&name).cloned()).unwrap_or_default();
            funcs.push(format!("{{\"name\":{},\"params\":{},\"types\":{},\"returns\":{},\"doc\":{},{}}}", json_str(&name), jl(&params), jl(&pt), json_str(&rt), d, at));
            inside = body.trim().is_empty();
            continue;
        }
        if low.starts_with("end function") {
            inside = false;
            continue;
        }
        if let Some(rest) = low.strip_prefix("thing ") {
            if let Some((name, parts)) = rest.split_once(" has ") {
                let name = name.trim().to_string();
                let parts: Vec<String> = parts.split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
                let pt = ti.as_ref().and_then(|x| x.parts.get(&name).cloned()).unwrap_or_default();
                things.push(format!("{{\"name\":{},\"parts\":{},\"types\":{},\"doc\":{},{}}}", json_str(&name), jl(&parts), jl(&pt), d, at));
            }
            continue;
        }
        if inside {
            continue;
        }
        let low = low.strip_prefix("fixed ").unwrap_or(&low);
        // loop name in names
        let mut looped = low.split_whitespace().skip_while(|w| *w == "loop");
        let looped = match (low.starts_with("loop "), looped.next(), looped.next()) {
            (true, Some(n), Some("in")) => Some((n, "")),
            _ => None,
        };
        if let Some((name, _)) = looped.or_else(|| low.split_once('=')) {
            let name = name.trim();
            if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') && !reserved(name) && seen_vars.insert(name.to_string()) {
                let ty = ti.as_ref().and_then(|x| x.vars.get(name).cloned()).unwrap_or_default();
                vars.push(format!("{{\"name\":{},\"type\":{},\"doc\":{},{}}}", json_str(name), json_str(&ty), d, at));
            }
        }
    }
    let files: Vec<String> = j.paths.iter().map(|p| p.display().to_string().trim_start_matches(r"\\?\").to_string()).collect();
    let own = |n: &str| seen_vars.contains(n) || funcs.iter().any(|f: &String| f.starts_with(&format!("{{\"name\":{},", json_str(n))));
    let easy = lib_words().iter().filter(|w| !w.like.is_empty() && !own(&w.name) && builtin(&w.name).is_none()).map(|w| (w.name.as_str(), w.like.as_str()));
    let builtins: Vec<String> = all_builtins().map(|b| (b.0, b.2)).chain(easy).map(|(n, ex)| format!("[{},{}]", json_str(n), json_str(ex))).collect();
    format!(
        "{{\"files\":{},\"functions\":[{}],\"things\":[{}],\"variables\":[{}],\"builtins\":[{}]}}",
        jl(&files),
        funcs.join(","),
        things.join(","),
        vars.join(","),
        builtins.join(",")
    )
}

fn to_json(src: &str, ds: &[Diag]) -> String {
    let lines: Vec<&str> = src.lines().collect();
    let items: Vec<String> = ds
        .iter()
        .map(|d| {
            let text = lines.get(d.line.wrapping_sub(1)).copied().unwrap_or("");
            let (s, e) = span(text, d);
            // VS Code counts in UTF-16 units
            let u = |n: usize| -> usize { text.chars().take(n).map(|c| c.len_utf16()).sum() };
            format!(
                "{{\"line\":{},\"start\":{},\"end\":{},\"message\":{},\"fix\":{},\"instead\":{}}}",
                d.line,
                u(s),
                u(e.max(s + 1).min(text.chars().count().max(s + 1))),
                json_str(&d.msg),
                json_str(&d.fix),
                instead(text, d).map_or("null".to_string(), |i| json_str(&i))
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

// ----------------------------------------------------------------- command line

fn rustc() -> PathBuf {
    if Command::new("rustc").arg("--version").output().map_or(false, |o| o.status.success()) {
        return PathBuf::from("rustc");
    }
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default();
    Path::new(&home).join(".cargo").join("bin").join("rustc")
}

const PY_LIB_FINDER: &str = "import sysconfig as s, os\nv = s.get_config_var\nc = []\nfor d in [v('LIBDIR'), os.path.join(v('LIBDIR') or '', v('MULTIARCH') or ''), v('PYTHONFRAMEWORKPREFIX')]:\n    for n in [v('INSTSONAME'), v('LDLIBRARY')]:\n        if d and n: c.append(os.path.join(d, n))\nprint(next((p for p in c if os.path.exists(p) and not p.endswith('.a')), ''))";

fn python_home() -> Result<String, String> {
    if !target_windows() {
        // Mac + Linux: the full path of Python's shared library
        for cmd in ["python3", "python"] {
            if let Ok(o) = Command::new(cmd).args(["-c", PY_LIB_FINDER]).output() {
                let p = String::from_utf8_lossy(&o.stdout).trim().to_string();
                if o.status.success() && !p.is_empty() {
                    return Ok(p);
                }
            }
        }
        return Err("This program uses `import`, which needs Python 3 with its shared library (libpython3).\nWhat to do: on Linux run  sudo apt install python3 libpython3-dev  ; on a Mac install Python from python.org.".to_string());
    }
    for (cmd, pre) in [("python", vec![]), ("py", vec!["-3"])] {
        let mut c = Command::new(cmd);
        c.args(pre).args(["-c", "import sys; print(sys.base_prefix)"]);
        if let Ok(o) = c.output() {
            if o.status.success() {
                return Ok(String::from_utf8_lossy(&o.stdout).trim().to_string());
            }
        }
    }
    Err("This program uses `import`, which needs Python.\nWhat to do: install Python from python.org (tick 'Add python.exe to PATH'), then try again.".to_string())
}

// the name to pip install, when it isn't the same as the import name
fn pip_name(m: &str) -> &str {
    match m {
        "cv2" => "opencv-python",
        "PIL" => "pillow",
        "sklearn" => "scikit-learn",
        "yaml" => "pyyaml",
        "bs4" => "beautifulsoup4",
        "dateutil" => "python-dateutil",
        "docx" => "python-docx",
        "serial" => "pyserial",
        "dotenv" => "python-dotenv",
        "Crypto" => "pycryptodome",
        "skimage" => "scikit-image",
        _ => m,
    }
}

fn imported_libs(src: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in src.lines() {
        let t = l.trim();
        if let Some(rest) = t.strip_prefix("import ") {
            if let Some(m) = rest.split_whitespace().next() {
                let root = m.split('.').next().unwrap_or(m).to_string();
                if !root.is_empty() && root.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !out.contains(&root) {
                    out.push(root);
                }
            }
        }
    }
    out
}

fn python_cmd() -> Option<(&'static str, Vec<&'static str>)> {
    let list: Vec<(&'static str, Vec<&'static str>)> = if cfg!(windows) { vec![("python", vec![]), ("py", vec!["-3"])] } else { vec![("python3", vec![]), ("python", vec![])] };
    for (cmd, pre) in list {
        if Command::new(cmd).args(&pre).arg("--version").output().map_or(false, |o| o.status.success()) {
            return Some((cmd, pre));
        }
    }
    None
}

// Libraries that aren't installed yet: ask, then pip install them.
fn offer_pip(src: &str) {
    let libs = imported_libs(src);
    let Some((cmd, pre)) = python_cmd() else { return };
    if libs.is_empty() {
        return;
    }
    let check = format!(
        "import importlib.util\nfor m in {:?}:\n    if importlib.util.find_spec(m) is None: print(m)",
        libs
    );
    let Ok(o) = Command::new(cmd).args(&pre).args(["-c", &check]).output() else { return };
    let missing: Vec<String> = String::from_utf8_lossy(&o.stdout).lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    if missing.is_empty() {
        return;
    }
    let names: Vec<&str> = missing.iter().map(|m| pip_name(m)).collect();
    if !std::io::stdin().is_terminal() {
        eprintln!("Python library not installed: {}. Run:  pip install {}", missing.join(", "), names.join(" "));
        return;
    }
    print!("Your program imports {}, which isn't installed yet.\nInstall it now with:  pip install {}   (y/n) ", missing.join(", "), names.join(" "));
    let _ = std::io::Write::flush(&mut std::io::stdout());
    let mut ans = String::new();
    let _ = std::io::stdin().read_line(&mut ans);
    if !ans.trim().to_lowercase().starts_with('y') {
        return;
    }
    let _ = Command::new(cmd).args(&pre).args(["-m", "pip", "install"]).args(&names).status();
}

const PAGE_CSS: &str = include_str!("page.css");
const APP_JS: &str = include_str!("app.js");
thread_local! {
    static APP: std::cell::RefCell<Option<(String, String)>> = std::cell::RefCell::new(None); // app "name" "icon.png"
}
// how big a .png is, like 512x512
fn picture_size(p: &Path) -> String {
    match std::fs::read(p) {
        Ok(b) if b.len() > 24 && b.starts_with(b"\x89PNG") => format!("{}x{}", u32::from_be_bytes([b[16], b[17], b[18], b[19]]), u32::from_be_bytes([b[20], b[21], b[22], b[23]])),
        _ => "any".to_string(),
    }
}
// opens the finished page in the browser, like the exe opens its own window
fn open_page(p: &Path) {
    if std::env::var("LAKEREK_NO_OPEN").is_ok() {
        return;
    }
    let p = std::fs::canonicalize(p).unwrap_or(p.to_path_buf());
    let p = p.to_string_lossy().trim_start_matches(r"\\?\").to_string();
    let _ = if cfg!(windows) { Command::new("explorer").arg(&p).spawn() } else if cfg!(target_os = "macos") { Command::new("open").arg(&p).spawn() } else { Command::new("xdg-open").arg(&p).spawn() };
}
fn web_page(title: &str, js: &str) -> String {
    let t = title.replace('&', "&amp;").replace('<', "&lt;");
    // stop text inside the program from closing the <script> tag early
    let js = js.replace("</", "<\\/");
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{t}</title>\n<style>\nbody{{margin:0;background:#141414;color:#eee;font:15px/1.5 Consolas,'Cascadia Mono',monospace;display:flex;flex-direction:column;align-items:center;min-height:100vh}}\ncanvas[hidden]{{display:none!important}}\ncanvas{{display:block;margin:16px 0 0;outline:none;max-width:100vw;touch-action:none}}\n#out{{white-space:pre-wrap;word-break:break-word;width:min(900px,94vw);margin:16px 0}}\n#out input{{font:inherit;background:#222;color:#fff;border:1px solid #555;border-radius:4px;padding:2px 6px;width:min(420px,70vw)}}\n#out .err{{color:#ff6b6b;font-weight:bold}}\n#out .fix{{color:#4ade80;font-weight:bold}}\n#out .dim{{color:#888}}\n{PAGE_CSS}\n</style>\n</head>\n<body>\n<canvas id=\"lak-canvas\" hidden tabindex=\"0\"></canvas>\n<div id=\"out\"></div>\n<script>\n{RUNTIME_JS}\n</script>\n<script>\n{js}</script>\n</body>\n</html>\n"
    )
}

fn native(code: &str, rs: &Path, exe: &Path) -> Result<(), String> {
    std::fs::write(rs, code).map_err(|e| format!("Couldn't write {}: {}", rs.display(), e))?;
    let out = Command::new(rustc())
        .args(if code.contains("catch_unwind") { vec![] } else { vec!["-C", "panic=abort"] })
        .args(["--edition", "2021", "-O", "-C", "strip=symbols", "--crate-name", "lakerek_program", "-o"])
        .arg(exe)
        .arg(rs)
        .output()
        .map_err(|_| "Lakerek needs Rust installed to make programs. Get it from https://rustup.rs".to_string())?;
    if !out.status.success() {
        return Err(format!(
            "Lakerek made a mistake turning your program into machine code (this is a Lakerek bug, not yours).\n{}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(())
}

fn hash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for byte in VERSION.bytes().chain(s.bytes()) {
        h ^= byte as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

// ---- import "enemies.lak": that file's lines go where the import line was ----
struct Joined {
    src: String,
    from: Vec<(usize, usize, usize)>, // per line: which file, its line there, the main-file line it hangs off
    files: Vec<String>,
    paths: Vec<PathBuf>, // the full path of each file (the main file's may be empty)
}
fn lak_import(l: &str) -> Option<String> {
    let r = l.trim().strip_prefix("import")?.trim();
    let quoted = r.len() >= 2 && ((r.starts_with('"') && r.ends_with('"')) || (r.starts_with('\'') && r.ends_with('\'')));
    if quoted { Some(r[1..r.len() - 1].to_string()) } else { None }
}
fn join_files(path: &Path, src: &str) -> Result<Joined, Diag> {
    let mut j = Joined { src: String::new(), from: Vec::new(), files: vec![path.display().to_string()], paths: vec![PathBuf::new()] };
    let mut lines = Vec::new();
    let mut seen = vec![std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())];
    let dir = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    add_file(&dir, src, 0, None, &mut j, &mut lines, &mut seen)?;
    j.src = lines.join("\n");
    // import "proof" switches on needs, promise, always, prove...
    PROOF_ON.with(|p| p.set(j.files.iter().skip(1).any(|f| f.trim_end_matches(".lak") == "proof")));
    Ok(j)
}
fn add_file(dir: &Path, src: &str, fi: usize, main_line: Option<usize>, j: &mut Joined, lines: &mut Vec<String>, seen: &mut Vec<PathBuf>) -> Result<(), Diag> {
    for (i, l) in src.lines().enumerate() {
        let ml = main_line.unwrap_or(i + 1);
        lines.push(String::new());
        j.from.push((fi, i + 1, ml));
        let Some(name) = lak_import(l) else {
            *lines.last_mut().unwrap() = l.to_string();
            continue;
        };
        let Some(p) = find_lak(dir, &name) else {
            return Err(dg(ml, format!("I can't find a Lakerek file or package called \"{}\".", name), format!("put {}.lak next to this file, or get the package:  lakerek get <link>", name.trim_end_matches(".lak"))).hl(&name));
        };
        let text = std::fs::read_to_string(&p).map_err(|_| dg(ml, format!("I can't open \"{}\".", p.display()), "check the file isn't open in another program.").hl(&name))?;
        let c = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
        if seen.contains(&c) {
            continue; // each file is only added once
        }
        seen.push(c.clone());
        j.files.push(name.clone());
        j.paths.push(c);
        let nfi = j.files.len() - 1;
        let sub = p.parent().map(|x| x.to_path_buf()).unwrap_or_default();
        add_file(&sub, &text, nfi, Some(ml), j, lines, seen)?;
    }
    Ok(())
}
// import "name": a file next to this one, then packages/name/ here or in a folder above, then the packages that come with Lakerek
fn find_lak(dir: &Path, name: &str) -> Option<PathBuf> {
    let dir = if dir.as_os_str().is_empty() { std::env::current_dir().ok()? } else { dir.to_path_buf() };
    let dir = std::fs::canonicalize(&dir).unwrap_or(dir);
    let p = dir.join(name);
    if p.is_file() {
        return Some(p);
    }
    let base = name.trim_end_matches(".lak").to_string();
    let p = dir.join(format!("{}.lak", base));
    if p.is_file() {
        return Some(p);
    }
    let mut d = Some(dir.as_path());
    while let Some(x) = d {
        for f in [format!("{}.lak", base), "main.lak".to_string()] {
            let p = x.join("packages").join(&base).join(f);
            if p.is_file() {
                return Some(p);
            }
        }
        d = x.parent();
    }
    let p = std::env::current_exe().ok()?.parent()?.join("packages").join(format!("{}.lak", base));
    if p.is_file() { Some(p) } else { None }
}

// lakerek get <link or folder>: put a package in ./packages, and remember it in packages/list.txt
fn get_packages(from: Option<&str>) -> Result<i32, String> {
    let dir = PathBuf::from("packages");
    let list_path = dir.join("list.txt");
    let saved: Vec<String> = std::fs::read_to_string(&list_path).unwrap_or_default().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let wanted: Vec<String> = match from {
        Some(f) => vec![f.to_string()],
        None => saved.clone(),
    };
    if wanted.is_empty() {
        println!("Nothing to get. Give a link or a folder, like:\n  lakerek get https://github.com/someone/maths\n  lakerek get ../my_tools");
        return Ok(1);
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("I couldn't make the packages folder: {}", e))?;
    let mut bad = 0;
    for w in &wanted {
        // a plain name: look it up in the index
        let looked;
        let w = if !Path::new(w).exists() && !w.contains('/') && !w.contains('\\') {
            match package_index().into_iter().find(|p| p.0 == w.to_lowercase()) {
                Some((n, from, _)) if from == "built in" => {
                    println!("{} comes with Lakerek, so there's nothing to get. Just write:  import \"{}\"", n, n);
                    continue;
                }
                Some((_, from, _)) => {
                    looked = from;
                    &looked
                }
                None => {
                    println!("There's no package called \"{}\". Look for one with:  lakerek search {}", w, w);
                    bad += 1;
                    continue;
                }
            }
        } else {
            w
        };
        let name = w.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(w).trim_end_matches(".git").to_lowercase();
        let dest = dir.join(&name);
        if dest.exists() {
            if from.is_some() {
                println!("You already have \"{}\". To get it again, delete the folder packages/{} first.", name, name);
            }
            continue;
        }
        let local = Path::new(w);
        let ok = if local.is_dir() {
            copy_dir(local, &dest).map_err(|e| format!("I couldn't copy {}: {}", w, e))?;
            true
        } else if w.starts_with("http://") || w.starts_with("https://") || w.starts_with("git@") {
            match Command::new("git").args(["clone", "--depth", "1", "--quiet", w.as_str()]).arg(&dest).status() {
                Ok(s) => s.success(),
                Err(_) => return Err("Getting a package from the internet needs git.\nWhat to do: install it from git-scm.com, then try again.".to_string()),
            }
        } else {
            println!("I can't find a folder or link called \"{}\".", w);
            false
        };
        if !ok {
            bad += 1;
            continue;
        }
        let _ = std::fs::remove_dir_all(dest.join(".git"));
        if !dest.join(format!("{}.lak", name)).is_file() && !dest.join("main.lak").is_file() {
            println!("Note: packages/{} has no {}.lak or main.lak, so import \"{}\" won't find it.", name, name, name);
        }
        if !saved.contains(w) {
            let mut all = saved.clone();
            all.push(w.clone());
            let _ = std::fs::write(&list_path, all.join("\n") + "\n");
        }
        println!("Got {}. Use it with:  import \"{}\"", name, name);
    }
    Ok(if bad > 0 { 1 } else { 0 })
}
fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let p = e.path();
        if p.file_name().map_or(false, |n| n == ".git") {
            continue;
        }
        if p.is_dir() { copy_dir(&p, &to.join(e.file_name()))? } else { std::fs::copy(&p, to.join(e.file_name())).map(|_| ())? }
    }
    Ok(())
}
// the package index: <lakerek folder>/packages/index.txt, plus an online one if packages/index-url.txt has a link
// each line:  name | where to get it | what it does
fn package_index() -> Vec<(String, String, String)> {
    let dir = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("packages"))).unwrap_or_default();
    let mut text = std::fs::read_to_string(dir.join("index.txt")).unwrap_or_default();
    if let Ok(url) = std::fs::read_to_string(dir.join("index-url.txt")) {
        let url = url.trim();
        if !url.is_empty() {
            if let Ok(o) = Command::new("curl").args(["-sfL", "--max-time", "8", url]).output() {
                if o.status.success() {
                    text.push('\n');
                    text.push_str(&String::from_utf8_lossy(&o.stdout));
                }
            }
        }
    }
    let mut out: Vec<(String, String, String)> = Vec::new();
    for l in text.lines().map(|l| l.trim()).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let p: Vec<&str> = l.splitn(3, '|').map(|x| x.trim()).collect();
        if p.len() == 3 && !out.iter().any(|o| o.0 == p[0].to_lowercase()) {
            out.push((p[0].to_lowercase(), p[1].to_string(), p[2].to_string()));
        }
    }
    out
}
// lakerek search games
fn search_packages(word: &str) -> i32 {
    let w = word.to_lowercase();
    let hits: Vec<_> = package_index().into_iter().filter(|p| w.is_empty() || p.0.contains(&w) || p.2.to_lowercase().contains(&w)).collect();
    if hits.is_empty() {
        println!("No packages match \"{}\". See them all with:  lakerek search", word);
        return 1;
    }
    for (n, from, what) in &hits {
        let how = if from == "built in" { format!("import \"{}\"", n) } else { format!("lakerek get {}", n) };
        println!("  {:<12} {}\n  {:<12} \x1b[2m{}\x1b[0m", n, what, "", how);
    }
    0
}

// lakerek packages: what you can import
fn list_packages() -> i32 {
    let about = |p: &Path| std::fs::read_to_string(p).ok().and_then(|t| t.lines().next().map(|l| l.trim_start_matches('#').trim().to_string())).unwrap_or_default();
    println!("Packages in this folder (packages/):");
    let mut any = false;
    if let Ok(rd) = std::fs::read_dir("packages") {
        for e in rd.flatten().filter(|e| e.path().is_dir()) {
            let n = e.file_name().to_string_lossy().to_string();
            let f = [e.path().join(format!("{}.lak", n)), e.path().join("main.lak")].into_iter().find(|p| p.is_file());
            println!("  {:<12} {}", n, f.map(|f| about(&f)).unwrap_or_default());
            any = true;
        }
    }
    if !any {
        println!("  (none yet: get one with  lakerek get <link or folder>)");
    }
    println!("\nPackages that come with Lakerek:");
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("packages"))) {
        let mut fs: Vec<PathBuf> = std::fs::read_dir(d).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "lak")).collect()).unwrap_or_default();
        fs.sort();
        for f in fs {
            println!("  {:<12} {}", f.file_stem().unwrap().to_string_lossy(), about(&f));
        }
    }
    println!("\nUse one with:  import \"name\"");
    0
}

// mistakes in an imported file are shown on the import line, with the file's name and line
fn remap(ds: Vec<Diag>, j: &Joined) -> Vec<Diag> {
    ds.into_iter()
        .map(|mut d| {
            if let Some(&(fi, l, ml)) = j.from.get(d.line.wrapping_sub(1)) {
                if fi == 0 {
                    d.line = l;
                } else {
                    d.msg = format!("In {}, line {}: {}", j.files[fi], l, d.msg);
                    d.line = ml;
                    d.hl = None;
                    d.swap = None;
                    d.instead = None;
                }
            }
            d
        })
        .collect()
}
fn where_table(j: &Joined, js: bool) -> String {
    let w: Vec<String> = j.from.iter().map(|&(fi, l, _)| format!("{:?}", if fi == 0 { format!("line {}", l) } else { format!("line {} of {}", l, j.files[fi]) })).collect();
    if js { format!("const WHERE = [{}];", w.join(", ")) } else { format!("static WHERE: &[&str] = &[{}];", w.join(", ")) }
}

// ---- lakerek format: tidy spacing and indenting, never changing what the program does ----
// splits a line into its code and the rest (a # comment); strings stay as they are
fn fmt_code(code: &str) -> String {
    let c: Vec<char> = code.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        if matches!(ch, '"' | '\'' | '“' | '”' | '‘' | '’') {
            let close: &[char] = if matches!(ch, '"' | '“' | '”') { &['"', '“', '”'] } else { &['\'', '‘', '’'] };
            out.push(ch);
            i += 1;
            while i < c.len() && !close.contains(&c[i]) {
                out.push(c[i]);
                i += 1;
            }
            if i < c.len() {
                out.push(c[i]);
                i += 1;
            }
            continue;
        }
        if ch.is_whitespace() {
            while i < c.len() && c[i].is_whitespace() {
                i += 1;
            }
            if !out.is_empty() && !out.ends_with(' ') && !out.ends_with('(') && i < c.len() && !matches!(c[i], ',' | ')') {
                out.push(' ');
            }
            continue;
        }
        if ch == ',' {
            while out.ends_with(' ') {
                out.pop();
            }
            out.push_str(", ");
            i += 1;
            while i < c.len() && c[i].is_whitespace() {
                i += 1;
            }
            continue;
        }
        // a lone = gets a space each side (not <=, >=, != or ==)
        // score += 5 keeps its two signs together
        if ch == '=' && matches!(out.chars().last(), Some('+' | '-' | '*' | '/')) {
            let op = out.pop().unwrap();
            out = format!("{} {}= ", out.trim_end(), op);
            i += 1;
            while i < c.len() && c[i].is_whitespace() {
                i += 1;
            }
            continue;
        }
        if ch == '=' && !matches!(out.chars().last(), Some('<' | '>' | '!' | '=')) && c.get(i + 1) != Some(&'=') {
            while out.ends_with(' ') {
                out.pop();
            }
            out.push_str(" = ");
            i += 1;
            while i < c.len() && c[i].is_whitespace() {
                i += 1;
            }
            continue;
        }
        out.push(ch);
        i += 1;
    }
    out.trim_end().to_string()
}
// where the code part of a line ends (a # outside strings starts a comment)
fn split_comment(l: &str) -> (&str, &str) {
    let mut q: Option<char> = None;
    for (i, ch) in l.char_indices() {
        match q {
            Some(c) if ch == c || (c == '"' && matches!(ch, '“' | '”')) || (c == '\'' && matches!(ch, '‘' | '’')) => q = None,
            Some(_) => {}
            None if matches!(ch, '"' | '“' | '”') => q = Some('"'),
            None if matches!(ch, '\'' | '‘' | '’') => q = Some('\''),
            None if ch == '#' => return (&l[..i], &l[i..]),
            None => {}
        }
    }
    (l, "")
}
// is there a comma outside brackets and strings? (`if x, print(x)` is a one-line if)
fn top_comma(code: &str) -> bool {
    let (mut depth, mut q) = (0i32, None::<char>);
    for ch in code.chars() {
        match q {
            Some(c) if ch == c => q = None,
            Some(_) => {}
            None => match ch {
                '"' | '\'' => q = Some(ch),
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                ',' if depth == 0 => return true,
                _ => {}
            },
        }
    }
    false
}
fn format_src(src: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut depth: usize = 0;
    let mut blank = 0;
    let paged = src.lines().any(|l| { let l = l.trim().to_lowercase(); l == "page" || l.starts_with("page \"") || l.starts_with("page '") });
    let mut in_long = false;
    for (i, raw) in src.lines().enumerate() {
        let marks = raw.matches("\"\"\"").count();
        if in_long || marks == 1 {
            out.push(if in_long { raw.to_string() } else { format!("{}{}", "  ".repeat(depth), raw.trim()) });
            in_long ^= marks == 1;
            blank = 0;
            continue;
        }
        let line = raw.trim();
        if line.is_empty() {
            blank += 1;
            if blank == 1 && !out.is_empty() {
                out.push(String::new());
            }
            continue;
        }
        blank = 0;
        let (code, comment) = split_comment(line);
        let mut tidy = fmt_code(code);
        // only keep the tidied line if it means exactly the same thing
        // (a -1  is only different from  a - 1  when drawing in 3D)
        let same = |c: &str| {
            let t = lex(c, i + 1).ok()?;
            let draw = t.iter().any(|x| x.id().map_or(false, |w| WIN_SOFT.contains(&w) || w == "camera" || shape_arity(w).is_some()));
            Some(t.into_iter().map(|x| if !draw && matches!(x, Tok::Sym("-n")) { Tok::Sym("-") } else { x }).collect::<Vec<_>>())
        };
        if same(&tidy) != same(code) || lex(code, i + 1).is_err() {
            tidy = code.trim_end().to_string();
        }
        let low = tidy.to_lowercase();
        let first = low.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");
        let mid = low == "if it fails" || first == "else" || first == "is" || first == "otherwise";
        let closes = first == "end";
        let opens = match first {
            _ if mid => false,
            w if paged && PAGE_BLOCKS.contains(&w) && !["=", ".", "["].iter().any(|s| low[w.len()..].trim_start().starts_with(s)) => !(w == "button" && top_comma(&tidy)),
            "if" | "loop" => !top_comma(&tidy),
            "every" => !top_comma(&tidy) && low.contains(" second"),
            "check" | "try" => true,
            "test" => low.trim_start_matches("test").trim().starts_with('"'),
            "when" => low.contains(['"', '\'']),
            "function" => {
                let (c, _) = split_comment(&tidy);
                let mut d = 0i32;
                let mut rest = None;
                let cs: Vec<char> = c.chars().collect();
                for (k, ch) in cs.iter().enumerate() {
                    match ch {
                        '(' => d += 1,
                        ')' => d -= 1,
                        '=' if d == 0 && cs.get(k + 1) != Some(&'=') && !matches!(cs.get(k.wrapping_sub(1)), Some('<' | '>' | '!' | '=')) => {
                            rest = Some(cs[k + 1..].iter().collect::<String>());
                            break;
                        }
                        _ => {}
                    }
                }
                rest.map_or(false, |r| r.trim().is_empty())
            }
            _ => false,
        };
        if closes {
            depth = depth.saturating_sub(1);
        }
        let ind = if mid { depth.saturating_sub(1) } else { depth };
        let mut text = tidy;
        if !comment.is_empty() {
            // keep the writer's own gap before a comment (so lined-up comments stay lined up), at least 2 spaces
            let gap = (code.len() - code.trim_end().len()).max(2);
            text = if text.is_empty() { comment.to_string() } else { format!("{}{}{}", text, " ".repeat(gap), comment) };
        }
        out.push(format!("{}{}", "  ".repeat(ind), text));
        if opens {
            depth += 1;
        }
    }
    while out.last().map_or(false, |l| l.is_empty()) {
        out.pop();
    }
    out.join("\n") + "\n"
}

fn read_src(file: &str) -> Result<(PathBuf, String), String> {
    if file == "-" {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s).map_err(|e| e.to_string())?;
        return Ok((PathBuf::from("program.lak"), s));
    }
    let mut p = PathBuf::from(file);
    if !p.exists() && p.extension().is_none() {
        p.set_extension("lak");
    }
    let src = std::fs::read_to_string(&p).map_err(|_| format!("I can't find the file `{}`.", file))?;
    Ok((p, src))
}

const USAGE: &str = "Lakerek 1.1.0

  lakerek run   file.lak    check, compile and run it (words after the file go to args())
  lakerek build file.lak    make file.exe you can share
  lakerek web   file.lak    make file.html that runs in any browser
  lakerek debug file.lak    run it one line at a time
  lakerek test  file.lak    run its test blocks
  lakerek prove file.lak    prove the promises in it (import \"proof\")
  lakerek format file.lak   tidy its spacing and indenting
  lakerek check file.lak    only look for mistakes
  lakerek get <link>        get a package (or: lakerek get  to get every package in packages/list.txt)
  lakerek packages          list the packages you can import
  lakerek search <word>     find a package in the package index
  lakerek file.lak          same as run";

fn run_cmd(args: &[String]) -> Result<i32, String> {
    let json = args.iter().any(|a| a == "--json");
    let outline = args.iter().any(|a| a == "--outline");
    let args: Vec<&String> = args.iter().filter(|a| *a != "--json" && *a != "--outline").collect();
    match args.as_slice() {
        [c] if c.as_str() == "get" => return get_packages(None),
        [c] if c.as_str() == "packages" => return Ok(list_packages()),
        [c] if c.as_str() == "search" => return Ok(search_packages("")),
        [c, f] if c.as_str() == "search" => return Ok(search_packages(f)),
        [c, f] if c.as_str() == "get" => return get_packages(Some(f.as_str())),
        _ => {}
    }
    // anything after the file goes to the program itself, which reads it with args()
    let mut given: Vec<String> = vec![];
    let mut args = args;
    let file_at = if args.first().map_or(false, |a| a.ends_with(".lak")) { 0 } else { 1 };
    if args.len() > file_at + 1 && (file_at == 0 || args[0] == "run") {
        given = args.split_off(file_at + 1).into_iter().cloned().collect();
    }
    let (cmd, file) = match args.as_slice() {
        [c, f] => (c.as_str(), f.as_str()),
        [f] if !matches!(f.as_str(), "help" | "--help" | "-h" | "version" | "--version") => ("run", f.as_str()),
        _ => {
            println!("{}", USAGE);
            return Ok(0);
        }
    };
    if cmd == "format" {
        let (path, src) = read_src(file)?;
        let tidy = format_src(&src);
        if file == "-" {
            print!("{}", tidy);
        } else if tidy == src.replace("\r\n", "\n") {
            println!("{} is already tidy.", path.display());
        } else {
            std::fs::write(&path, &tidy).map_err(|e| format!("I couldn't save {}: {}", path.display(), e))?;
            println!("Tidied {}", path.display());
        }
        return Ok(0);
    }
    if !matches!(cmd, "run" | "build" | "check" | "rust" | "web" | "js" | "debug" | "test" | "prove") {
        println!("{}", USAGE);
        return Ok(1);
    }
    let (path, main_src) = read_src(file)?;
    let testing = cmd == "test";
    let cmd = if cmd == "debug" {
        DEBUG_MODE.store(true, std::sync::atomic::Ordering::Relaxed);
        "run"
    } else if testing {
        TEST_MODE.store(true, std::sync::atomic::Ordering::Relaxed);
        "run"
    } else {
        cmd
    };
    let joined = match join_files(&path, &main_src) {
        Ok(j) => j,
        Err(d) => {
            if json && outline {
                println!("{{\"mistakes\":{},\"outline\":null}}", to_json(&main_src, &[d]));
                return Ok(0);
            }
            if json {
                println!("{}", to_json(&main_src, &[d]));
                return Ok(0);
            }
            show(&main_src, &[d], &path.display().to_string());
            return Ok(1);
        }
    };
    let src = joined.src.clone();
    if cmd == "prove" {
        REPORT.with(|r| *r.borrow_mut() = Some(prove::Report::default()));
    }
    let clock = std::time::Instant::now();
    let (diags, compiled) = check_all(&src);
    let diags = remap(diags, &joined);
    if cmd == "prove" {
        let rep = REPORT.with(|r| r.borrow_mut().take()).unwrap_or_default();
        if rep.items.is_empty() && diags.is_empty() {
            println!("There's nothing to prove in {}.\nWhat to do: write  import \"proof\"  at the top, then put a  promise  line in a function. See TUTORIAL.md, lesson 13.", path.display());
            return Ok(1);
        }
        if !rep.items.is_empty() {
            show_report(&rep, &joined, &path.display().to_string(), clock.elapsed().as_secs_f64());
        }
        if !diags.is_empty() {
            println!();
            show(&main_src, &diags, &path.display().to_string());
            return Ok(1);
        }
        return Ok(0);
    }
    let many = joined.files.len() > 1;
    if cmd == "check" {
        if json && outline {
            println!("{{\"mistakes\":{},\"outline\":{}}}", to_json(&main_src, &diags), outline_json(&joined));
            return Ok(0);
        }
        if json {
            println!("{}", to_json(&main_src, &diags));
            return Ok(0);
        }
        if diags.is_empty() {
            println!("No mistakes found in {}", path.display());
            return Ok(0);
        }
        show(&main_src, &diags, &path.display().to_string());
        return Ok(1);
    }
    // a program with a `page` lives in the browser
    let paged = (page_on() || browser_on()) && !testing && (cmd == "run" || cmd == "build");
    if cmd == "web" || cmd == "js" || paged {
        if compiled.is_none() {
            show(&main_src, &diags, &path.display().to_string());
            return Ok(1);
        }
        let (mut js, uses_py) = match compile_to(&src, true) {
            Ok(c) => c,
            Err(d) => {
                show(&main_src, &remap(vec![d], &joined), &path.display().to_string());
                return Ok(1);
            }
        };
        js = js.replacen("/*PROOF*/", &guards(true), 1);
        if many {
            js = js.replacen("const WHERE = [];", &where_table(&joined, true), 1);
        }
        if cmd == "js" {
            println!("{}", js);
            return Ok(0);
        }
        let title = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Lakerek".into());
        js = js.replace("file: $FILE", &format!("file: {:?}", title));
        let mut page = web_page(&title, &js);
        let html = path.with_extension("html");
        if let Some((name, icon)) = APP.with(|a| a.borrow().clone()) {
            // what a phone or computer needs to put the page on the home screen
            page = page.replacen("</title>", &format!("</title>\n<link rel=\"icon\" href=\"{}\">", icon.replace('&', "&amp;").replace('"', "&quot;")), 1);
            let kind = if icon.ends_with(".svg") { "image/svg+xml" } else if icon.ends_with(".webp") { "image/webp" } else { "image/png" };
            let size = if icon.ends_with(".svg") { "any".to_string() } else { picture_size(&path.with_file_name(&icon)) };
            let start = if title == "index" { "./".to_string() } else { format!("{}.html", title) };
            let q = |t: &str| format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\""));
            let info = format!("{{\n  \"name\": {}, \"short_name\": {},\n  \"start_url\": {}, \"scope\": \"./\", \"display\": \"standalone\",\n  \"background_color\": \"#171513\", \"theme_color\": \"#171513\",\n  \"icons\": [{{ \"src\": {}, \"sizes\": {}, \"type\": {} }}]\n}}\n", q(&name), q(&name), q(&start), q(&icon), q(&size), q(kind));
            for (end, text) in [("webmanifest", info.as_str()), ("app.js", APP_JS)] {
                let f = path.with_extension(end);
                std::fs::write(&f, text).map_err(|e| format!("Couldn't write {}: {}", f.display(), e))?;
            }
        }
        std::fs::write(&html, page).map_err(|e| format!("Couldn't write {}: {}", html.display(), e))?;
        println!("Made {}  (open it in any browser)", html.display());
        if cmd == "run" {
            open_page(&html);
        }
        if uses_py {
            println!("It uses Python, so the page needs internet the first time it opens, to load Python.");
        }
        return Ok(0);
    }
    let (mut code, uses_py) = match compiled {
        Some(c) => c,
        None => {
            show(&main_src, &diags, &path.display().to_string());
            return Ok(1);
        }
    };
    if many {
        code = code.replacen("static WHERE: &[&str] = &[];", &where_table(&joined, false), 1);
    }
    if testing {
        code = code.replacen("    run(&mut g);\n", "    let code = run_tests(&mut g);\n    flush_out();\n    std::process::exit(code);\n", 1);
    }
    if uses_py && cmd != "rust" {
        code = code.replace("\"__LAKEREK_PY_HOME__\"", &format!("{:?}", python_home()?));
        offer_pip(&src);
    }
    match cmd {
        "run" => {
            let dir = std::env::temp_dir().join("lakerek-cache");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let h = format!("{:016x}", hash(&code));
            let exe = dir.join(format!("{}{}", h, std::env::consts::EXE_SUFFIX));
            if !exe.exists() {
                native(&code, &dir.join(format!("{}.rs", h)), &exe)?;
            }
            let st = Command::new(&exe).args(&given).status().map_err(|e| e.to_string())?;
            Ok(st.code().unwrap_or(1))
        }
        "build" => {
            let exe = path.with_extension(std::env::consts::EXE_EXTENSION);
            let rs = std::env::temp_dir().join(format!("lakerek-{:016x}.rs", hash(&code)));
            native(&code, &rs, &exe)?;
            let _ = std::fs::remove_file(&rs);
            println!("Made {}", exe.display());
            Ok(0)
        }
        _ => {
            println!("{}", code);
            Ok(0)
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run_cmd(&args) {
        Ok(c) => std::process::exit(c),
        Err(e) => {
            eprintln!("{}", e);
            std::process::exit(1)
        }
    }
}
