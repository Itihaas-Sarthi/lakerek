// lakerek editor:  help for every editor that speaks the "language server" way (VS Code, Cursor, Neovim, Zed, Helix, JetBrains...).
// It shows mistakes while you type, says what a word is, suggests words, jumps to where things are made, renames and tidies.
// The checking itself is `lakerek check`, run in a process of its own with the text in the editor (saved or not).
use crate::editor_words::WORDS;
use crate::rpc::{self, obj, J};
use crate::{builtin, closers, find_lak, lak_import, native, page_like, read_code, text_end, KEYWORDS, PAGE_BLOCKS, PAGE_WORDS};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

// ---- the pieces of a line: words, texts, notes and numbers. Places are counted in UTF-16, like editors do ----
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Word,
    Text,
    Note,
    Number,
}
#[derive(Clone, Debug)]
struct Piece {
    kind: Kind,
    line: usize,
    from: usize,
    to: usize,
    low: String,        // the word in small letters
    of: Option<String>, // hero in  hero.health   ("?" when it isn't a plain word)
    next: char,         // what comes right after it, spaces left out
}

fn pieces(text: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut long = false; // inside """ ... """
    for (line, l) in text.split('\n').enumerate() {
        let c: Vec<char> = l.trim_end_matches('\r').chars().collect();
        let mut wide = vec![0];
        for x in &c {
            wide.push(wide[wide.len() - 1] + x.len_utf16());
        }
        let mut s = Scan { c: &c, wide: &wide, line, out: &mut out };
        let quotes = |from: usize| (from..c.len().saturating_sub(2)).find(|i| c[*i..*i + 3] == ['"'; 3]);
        let mut i = 0;
        if long {
            match quotes(0) {
                Some(p) => {
                    s.add(Kind::Text, 0, p + 3);
                    i = p + 3;
                    long = false;
                }
                None => {
                    s.add(Kind::Text, 0, c.len());
                    continue;
                }
            }
        }
        while i < c.len() {
            if c[i] == '#' {
                s.add(Kind::Note, i, c.len());
                break;
            }
            if quotes(i) == Some(i) {
                match quotes(i + 3) {
                    Some(p) => {
                        s.add(Kind::Text, i, p + 3);
                        i = p + 3;
                        continue;
                    }
                    None => {
                        s.add(Kind::Text, i, c.len());
                        long = true;
                        break;
                    }
                }
            }
            i = s.one(i, c.len());
        }
    }
    out
}
struct Scan<'a> {
    c: &'a [char],
    wide: &'a [usize],
    line: usize,
    out: &'a mut Vec<Piece>,
}
impl Scan<'_> {
    fn add(&mut self, kind: Kind, from: usize, to: usize) {
        if to <= from {
            return;
        }
        let (mut low, mut of) = (String::new(), None);
        if kind == Kind::Word {
            low = self.c[from..to].iter().collect::<String>().to_lowercase();
            if from > 0 && self.c[from - 1] == '.' {
                let before = self.out.last().filter(|p| p.kind == Kind::Word && p.line == self.line && p.to + 1 == self.wide[from]);
                of = Some(before.map_or("?".to_string(), |p| p.low.clone()));
            }
        }
        let next = self.c[to..].iter().copied().find(|x| !x.is_whitespace()).unwrap_or(' ');
        self.out.push(Piece { kind, line: self.line, from: self.wide[from], to: self.wide[to], low, of, next });
    }
    // reads the piece that starts at i, and says where to go on
    fn one(&mut self, i: usize, end: usize) -> usize {
        let c = self.c;
        let ch = c[i];
        if ch.is_ascii_digit() {
            let mut k = i + 1;
            while k < end && (c[k].is_alphanumeric() || c[k] == '_' || (c[k] == '.' && c.get(k + 1).map_or(false, |x| x.is_ascii_digit()))) {
                k += 1;
            }
            self.add(Kind::Number, i, k);
            return k;
        }
        if ch.is_alphabetic() || ch == '_' {
            let mut k = i + 1;
            while k < end && (c[k].is_alphanumeric() || c[k] == '_') {
                k += 1;
            }
            // int.input is one word
            let word: String = c[i..(k + 6).min(end)].iter().collect::<String>().to_lowercase();
            if word == "int.input" && !c.get(k + 6).map_or(false, |x| x.is_alphanumeric()) {
                k += 6;
            }
            self.add(Kind::Word, i, k);
            return k;
        }
        // isn't
        if matches!(ch, '\'' | '’') && i > 0 && c[i - 1] == 'n' && c.get(i + 1) == Some(&'t') && !c.get(i + 2).map_or(false, |x| x.is_alphanumeric()) {
            return i + 2;
        }
        if matches!(ch, '"' | '\'' | '“' | '”' | '‘' | '’') {
            let close = closers(ch, &c[i + 1..end]);
            let stop = text_end(&c[..end], i + 1, close).min(end);
            let mut from = i;
            if matches!(ch, '"' | '“' | '”') {
                let mut k = i + 1;
                while k < stop {
                    // {name}  has a word in it, and  {"a": 1}  is only text
                    if c[k] == '{' && !matches!(c.get(k + 1), Some('"' | '\'' | '}') | None) {
                        if let Some(z) = (k + 1..stop).find(|z| c[*z] == '}') {
                            self.add(Kind::Text, from, k + 1);
                            let mut p = k + 1;
                            while p < z && c[p] != ':' {
                                p = self.one(p, z);
                            }
                            from = z;
                            k = z;
                        }
                    }
                    k += 1;
                }
            }
            self.add(Kind::Text, from, (stop + 1).min(end));
            return stop + 1;
        }
        i + 1
    }
}

// ---- functions, tests and answers: where each one starts and stops, and its inputs ----
#[derive(Clone, Debug)]
struct Block {
    from: usize,
    to: usize,
    kind: &'static str,
    name: String,
    inputs: Vec<String>,
}
fn start_of(l: &str) -> Option<(&'static str, String)> {
    let low = l.trim().to_lowercase();
    let t = low.strip_prefix("private ").unwrap_or(&low);
    let t = t.strip_prefix("remember ").unwrap_or(t);
    let kind = ["function", "test", "when", "page"].into_iter().find(|k| t.strip_prefix(k).map_or(false, |r| r.starts_with(' ') || r.is_empty() && *k == "page"))?;
    if kind != "function" && kind != "page" && !t.contains(['"', '\'']) {
        return None;
    }
    Some((kind, t[kind.len()..].trim().to_string()))
}
fn head(rest: &str) -> (String, Vec<String>) {
    let rest = crate::kinds::bare(&format!("function {}", rest));
    let rest = rest.strip_prefix("function ").unwrap_or(&rest);
    let head = rest.split('=').next().unwrap_or("");
    let bare = head.split(',').map(|p| p.split(" or ").next().unwrap_or("")).collect::<Vec<_>>().join(" ");
    let mut w = bare.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.')).filter(|w| !w.is_empty()).map(String::from);
    (w.next().unwrap_or_default(), w.collect())
}
fn blocks(text: &str) -> Vec<Block> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out: Vec<Block> = Vec::new();
    let mut open: Option<Block> = None;
    for (i, l) in lines.iter().enumerate() {
        if let Some((kind, rest)) = start_of(l) {
            if let Some(mut b) = open.take() {
                b.to = i.saturating_sub(1);
                out.push(b);
            }
            let (code, _) = crate::split_comment(&rest);
            let (name, inputs) = if kind == "function" { head(code) } else { (code.trim().to_string(), vec![]) };
            let b = Block { from: i, to: i, kind, name, inputs };
            // function double n = n * 2
            if kind == "function" && code.split_once('=').map_or(false, |x| !x.1.trim().is_empty()) {
                out.push(b);
            } else {
                open = Some(b);
            }
            continue;
        }
        let low = l.trim().to_lowercase();
        if let Some(b) = open.as_mut() {
            b.to = i;
            if low.strip_prefix("end").map_or(false, |r| r.trim().starts_with(b.kind)) {
                out.extend(open.take());
            }
        }
    }
    out.extend(open);
    out
}

// ---- what `lakerek check --json --outline` says about a program ----
#[derive(Clone, Default, Debug)]
struct Made {
    name: String,
    inputs: Vec<String>, // or the parts of a thing
    kinds: Vec<String>,
    gives: String, // or the kind of value a variable holds
    note: String,
    file: usize,
    line: usize,
}
#[derive(Clone, Default)]
struct Outline {
    files: Vec<PathBuf>,
    functions: Vec<Made>,
    things: Vec<Made>,
    values: Vec<Made>,
    words: Vec<(String, String)>, // built-in words, and how to write each one
}
#[derive(Clone, Debug)]
struct Mistake {
    line: usize,
    from: usize,
    to: usize,
    message: String,
    fix: String,
    instead: String,
    note: bool,
}
fn read_check(out: &str) -> Option<(Vec<Mistake>, Option<Outline>)> {
    let j = rpc::read_json(out.trim())?;
    let mut all = Vec::new();
    for (key, note) in [("mistakes", false), ("notes", true)] {
        all.extend(j.at(key).list().iter().map(|m| Mistake {
            line: m.at("line").num().max(1) - 1,
            from: m.at("start").num(),
            to: m.at("end").num(),
            message: m.at("message").text().into(),
            fix: m.at("fix").text().into(),
            instead: m.at("instead").text().into(),
            note,
        }));
    }
    let o = j.at("outline");
    if o.none() {
        return Some((all, None));
    }
    let texts = |j: &J| j.list().iter().map(|x| x.text().to_string()).collect::<Vec<_>>();
    let made = |j: &J, inputs: &str, gives: &str| {
        j.list()
            .iter()
            .map(|x| Made {
                name: x.at("name").text().into(),
                inputs: texts(x.at(inputs)),
                kinds: texts(x.at("types")),
                gives: x.at(gives).text().into(),
                note: x.at("doc").text().into(),
                file: x.at("file").num(),
                line: x.at("line").num().max(1) - 1,
            })
            .collect::<Vec<_>>()
    };
    Some((
        all,
        Some(Outline {
            files: texts(o.at("files")).into_iter().map(PathBuf::from).collect(),
            functions: made(o.at("functions"), "params", "returns"),
            things: made(o.at("things"), "parts", ""),
            values: made(o.at("variables"), "", "type"),
            words: o.at("builtins").list().iter().map(|b| (b.list().first().map_or("", |x| x.text()).to_string(), b.list().get(1).map_or("", |x| x.text()).to_string())).collect(),
        }),
    ))
}
// a program with a mistake in it has no kinds worked out: keep the ones from before
fn keep_kinds(new: &mut Outline, old: &Outline) {
    for (n, o) in [(&mut new.functions, &old.functions), (&mut new.things, &old.things), (&mut new.values, &old.values)] {
        for x in n.iter_mut() {
            if let Some(was) = o.iter().find(|y| y.name == x.name && y.inputs == x.inputs) {
                if x.kinds.is_empty() {
                    x.kinds = was.kinds.clone();
                }
                if x.gives.is_empty() {
                    x.gives = was.gives.clone();
                }
            }
        }
    }
}

struct Doc {
    path: PathBuf,
    text: String,
    version: J,
    outline: Outline,
    known: bool, // has it ever been checked?
    fresh: bool, // is the outline about the text as it is now?
    mistakes: Vec<Mistake>,
    due: Option<Instant>, // when to check it
    busy: bool,           // a check is running
    turn: u64,            // goes up with every change
    fixed: Option<(u64, String)>, // what `lakerek fix` makes of it, and for which turn
}
impl Doc {
    fn dir(&self) -> PathBuf {
        self.path.parent().map(|p| p.to_path_buf()).unwrap_or_default()
    }
    fn lines(&self) -> Vec<&str> {
        self.text.split('\n').map(|l| l.trim_end_matches('\r')).collect()
    }
}

enum News {
    Said(J),
    Gone,
    Checked(String, u64, Option<String>),
    Fixed(String, u64, Option<String>, J, J),
}

// what a word in the program is
#[derive(Clone, Debug)]
enum What {
    Function(usize),
    Thing(usize),
    Value(usize),
    Part(usize, String),
    Own(String, usize, usize), // a function's own input or variable, and the lines it lives in
    Word(String, String),      // built in, and how to write it
    Key(usize),
}

struct Server {
    docs: HashMap<String, Doc>,
    roots: Vec<PathBuf>,
    tx: mpsc::Sender<News>,
    rx: mpsc::Receiver<News>,
    later: VecDeque<News>,
    wait: Duration, // how long after the last key press to check
    snippets: bool,
    asked_to_stop: bool,
}

pub fn serve() -> i32 {
    let (tx, rx) = mpsc::channel();
    let t = tx.clone();
    std::thread::spawn(move || {
        let mut i = std::io::BufReader::new(std::io::stdin());
        while let Some(j) = rpc::read(&mut i) {
            if t.send(News::Said(j)).is_err() {
                return;
            }
        }
        let _ = t.send(News::Gone);
    });
    let mut s = Server { docs: HashMap::new(), roots: vec![], tx, rx, later: VecDeque::new(), wait: Duration::from_millis(300), snippets: false, asked_to_stop: false };
    loop {
        if let Some(n) = s.later.pop_front() {
            if let Some(code) = s.news(n) {
                return code;
            }
            continue;
        }
        let next = s.docs.values().filter(|d| !d.busy).filter_map(|d| d.due).min();
        let got = match next {
            None => s.rx.recv().ok(),
            Some(t) => match s.rx.recv_timeout(t.saturating_duration_since(Instant::now())) {
                Ok(n) => Some(n),
                Err(_) => {
                    let now = Instant::now();
                    let due: Vec<String> = s.docs.iter().filter(|d| !d.1.busy && d.1.due.map_or(false, |t| t <= now)).map(|d| d.0.clone()).collect();
                    due.iter().for_each(|u| s.start_check(u));
                    continue;
                }
            },
        };
        match got {
            Some(n) => {
                if let Some(code) = s.news(n) {
                    return code;
                }
            }
            None => return 0,
        }
    }
}

fn place(line: usize, at: usize) -> J {
    obj! {"line": line, "character": at}
}
fn range(line: usize, from: usize, to: usize) -> J {
    obj! {"start": place(line, from), "end": place(line, to)}
}
fn wide(s: &str) -> usize {
    s.encode_utf16().count()
}
fn page_words() -> impl Iterator<Item = &'static str> {
    PAGE_BLOCKS.iter().chain(PAGE_WORDS).copied()
}
// one edit that only touches the lines that change, so the cursor stays where it is
fn small_edit(old: &str, new: &str) -> Vec<J> {
    if old == new {
        return vec![];
    }
    let (a, b): (Vec<&str>, Vec<&str>) = (old.split('\n').collect(), new.split('\n').collect());
    let top = a.iter().zip(&b).take_while(|x| x.0 == x.1).count();
    let left = a.len().min(b.len()) - top;
    let end = a.iter().rev().zip(b.iter().rev()).take(left).take_while(|x| x.0 == x.1).count();
    let (za, zb) = (a.len() - end, b.len() - end);
    let mut text = b[top..zb].join("\n");
    // whole lines are swapped, unless the change goes to the very end
    let (from, to) = if end > 0 {
        if zb > top {
            text.push('\n');
        }
        (place(top, 0), place(za, 0))
    } else if top > 0 && (zb == top || za == top) {
        text = if zb == top { String::new() } else { format!("\n{}", text) };
        (place(top - 1, wide(a[top - 1])), place(a.len() - 1, wide(a[a.len() - 1])))
    } else {
        (place(top, 0), place(a.len() - 1, wide(a[a.len() - 1])))
    };
    vec![obj! {"range": obj!{"start": from, "end": to}, "newText": text}]
}

impl Server {
    fn news(&mut self, n: News) -> Option<i32> {
        match n {
            News::Gone => return Some(if self.asked_to_stop { 0 } else { 1 }),
            News::Checked(uri, turn, out) => self.checked(&uri, turn, out),
            News::Fixed(uri, turn, text, id, params) => {
                if let Some(d) = self.docs.get_mut(&uri) {
                    let text = text.unwrap_or_else(|| d.text.clone());
                    d.fixed = Some((turn, text));
                }
                let r = self.actions(&uri, &params).unwrap_or_default();
                rpc::send(&obj! {"jsonrpc": "2.0", "id": id, "result": r});
            }
            News::Said(j) => {
                let (m, id, p) = (j.at("method").text().to_string(), j.at("id").clone(), j.at("params").clone());
                if m == "exit" {
                    return Some(if self.asked_to_stop { 0 } else { 1 });
                }
                if m.is_empty() {
                    return None; // an answer to something we said
                }
                if id.none() {
                    self.told(&m, &p);
                    return None;
                }
                let r = match self.asked(&m, &p, &id) {
                    Some(Ok(r)) => obj! {"jsonrpc": "2.0", "id": id, "result": r},
                    Some(Err((code, e))) => obj! {"jsonrpc": "2.0", "id": id, "error": obj!{"code": code, "message": e}},
                    None => return None, // it's answered later
                };
                rpc::send(&r);
            }
        }
        None
    }

    // ---- things the editor tells us ----
    fn told(&mut self, m: &str, p: &J) {
        let uri = p.at("textDocument.uri").text().to_string();
        match m {
            "textDocument/didOpen" => {
                let d = Doc {
                    path: rpc::to_path(&uri),
                    text: p.at("textDocument.text").text().into(),
                    version: p.at("textDocument.version").clone(),
                    outline: Outline::default(),
                    known: false,
                    fresh: false,
                    mistakes: vec![],
                    due: None,
                    busy: false,
                    turn: 0,
                    fixed: None,
                };
                self.docs.insert(uri.clone(), d);
                self.start_check(&uri);
            }
            "textDocument/didChange" => {
                let wait = self.wait;
                let Some(d) = self.docs.get_mut(&uri) else { return };
                for c in p.at("contentChanges").list() {
                    if c.at("range").none() {
                        d.text = c.at("text").text().into();
                    } else {
                        let (a, b) = (offset(&d.text, c.at("range.start")), offset(&d.text, c.at("range.end")));
                        d.text.replace_range(a..b.max(a), c.at("text").text());
                    }
                }
                d.version = p.at("textDocument.version").clone();
                d.turn += 1;
                d.fresh = false;
                d.due = Some(Instant::now() + wait);
            }
            "textDocument/didClose" => {
                self.docs.remove(&uri);
                rpc::send(&obj! {"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": obj!{"uri": uri, "diagnostics": vec![]}});
            }
            "textDocument/didSave" | "workspace/didChangeWatchedFiles" => {
                // programs that import the saved file are checked again
                let saved: Vec<String> = if uri.is_empty() { p.at("changes").list().iter().map(|c| rpc::same_file(&rpc::to_path(c.at("uri").text()))).collect() } else { vec![rpc::same_file(&rpc::to_path(&uri))] };
                for d in self.docs.values_mut() {
                    if d.outline.files.iter().skip(1).any(|f| saved.contains(&rpc::same_file(f))) || !d.known {
                        d.fresh = false;
                        d.due = Some(Instant::now());
                    }
                }
            }
            _ => {}
        }
    }

    // ---- checking ----
    fn start_check(&mut self, uri: &str) {
        let tx = self.tx.clone();
        let Some(d) = self.docs.get_mut(uri) else { return };
        d.due = None;
        d.busy = true;
        let (uri, turn, text, dir) = (uri.to_string(), d.turn, d.text.clone(), d.dir());
        std::thread::spawn(move || {
            let out = rpc::ask(&["check", "--json", "--outline", "-"], &text, &dir, 30);
            let _ = tx.send(News::Checked(uri, turn, out));
        });
    }
    fn checked(&mut self, uri: &str, turn: u64, out: Option<String>) {
        let Some(d) = self.docs.get_mut(uri) else { return };
        d.busy = false;
        if turn != d.turn {
            return; // it changed while we were looking, so it's checked again soon
        }
        let Some((mistakes, outline)) = out.and_then(|o| read_check(&o)) else { return };
        if let Some(mut o) = outline {
            keep_kinds(&mut o, &d.outline);
            d.outline = o;
        }
        (d.known, d.fresh) = (true, true);
        d.mistakes = mistakes;
        let all: Vec<J> = d
            .mistakes
            .iter()
            .map(|m| {
                let mut say = format!("{}{}", if m.note { "Worth a look: " } else { "" }, m.message);
                if !m.fix.is_empty() {
                    say.push_str(&format!("\nWhat to do: {}", m.fix));
                }
                if !m.instead.is_empty() {
                    say.push_str(&format!("\nWrite this instead: {}", m.instead));
                }
                obj! {
                    "range": range(m.line, m.from, m.to), "severity": if m.note { 2 } else { 1 }, "source": "lakerek", "message": say,
                    "data": obj!{"message": &m.message, "fix": &m.fix, "instead": if m.instead.is_empty() { J::Null } else { J::from(&m.instead) }, "note": m.note},
                }
            })
            .collect();
        rpc::send(&obj! {"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": obj!{"uri": uri, "version": d.version.clone(), "diagnostics": all}});
    }
    // before answering about names: is what we know about the text as it is now? If not, wait a moment for a check
    fn catch_up(&mut self, uri: &str) {
        let until = Instant::now() + Duration::from_millis(2500);
        while let Some(d) = self.docs.get(uri).filter(|d| !d.fresh) {
            if !d.busy {
                self.start_check(uri);
            }
            match self.rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(News::Checked(u, t, out)) => self.checked(&u, t, out),
                Ok(n) => self.later.push_back(n),
                Err(_) => return,
            }
            if let Some(d) = self.docs.get(uri) {
                if !d.fresh && !d.busy && d.known {
                    return; // the check itself didn't work, so go on with what we have
                }
            }
        }
    }

    // ---- questions ----
    fn asked(&mut self, m: &str, p: &J, id: &J) -> Option<Result<J, (i32, String)>> {
        let uri = p.at("textDocument.uri").text().to_string();
        let (line, at) = (p.at("position.line").num(), p.at("position.character").num());
        if matches!(m, "textDocument/definition" | "textDocument/references" | "textDocument/rename" | "textDocument/prepareRename" | "textDocument/hover" | "textDocument/documentSymbol" | "textDocument/documentHighlight" | "textDocument/semanticTokens/full" | "textDocument/codeAction")
            || (m == "textDocument/completion" || m == "textDocument/signatureHelp") && self.docs.get(&uri).map_or(false, |d| !d.known)
        {
            self.catch_up(&uri);
        }
        Some(match m {
            "initialize" => {
                self.roots = p.at("workspaceFolders").list().iter().map(|f| rpc::to_path(f.at("uri").text())).collect();
                if self.roots.is_empty() && !p.at("rootUri").text().is_empty() {
                    self.roots.push(rpc::to_path(p.at("rootUri").text()));
                }
                if !p.at("initializationOptions.wait").none() {
                    self.wait = Duration::from_millis(p.at("initializationOptions.wait").num() as u64);
                }
                self.snippets = p.at("capabilities.textDocument.completion.completionItem.snippetSupport").yes();
                Ok(obj! {
                    "serverInfo": obj!{"name": "lakerek", "version": crate::VERSION},
                    "capabilities": obj!{
                        "textDocumentSync": obj!{"openClose": true, "change": 1, "save": true},
                        "completionProvider": obj!{"triggerCharacters": vec![J::from("."), J::from("\"")]},
                        "signatureHelpProvider": obj!{"triggerCharacters": vec![J::from("("), J::from(",")]},
                        "hoverProvider": true, "definitionProvider": true, "referencesProvider": true, "documentHighlightProvider": true,
                        "documentSymbolProvider": true, "workspaceSymbolProvider": true, "documentFormattingProvider": true,
                        "renameProvider": obj!{"prepareProvider": true},
                        "codeActionProvider": obj!{"codeActionKinds": vec![J::from("quickfix"), J::from("source.fixAll")]},
                        "semanticTokensProvider": obj!{"legend": obj!{"tokenTypes": LEGEND.iter().map(|x| J::from(*x)).collect::<Vec<_>>(), "tokenModifiers": vec![J::from("defaultLibrary")]}, "full": true},
                    },
                })
            }
            "shutdown" => {
                self.asked_to_stop = true;
                Ok(J::Null)
            }
            "textDocument/hover" => Ok(self.hover(&uri, line, at).unwrap_or(J::Null)),
            "textDocument/completion" => Ok(self.complete(&uri, line, at).unwrap_or(J::Null)),
            "textDocument/signatureHelp" => Ok(self.inputs(&uri, line, at).unwrap_or(J::Null)),
            "textDocument/definition" => Ok(self.definition(&uri, line, at).unwrap_or(J::Null)),
            "textDocument/references" => Ok(self.uses(&uri, line, at).unwrap_or_default().into_iter().map(|(u, w)| obj! {"uri": u, "range": range(w.line, w.from, w.to)}).collect::<Vec<_>>().into()),
            "textDocument/documentHighlight" => Ok(self.uses(&uri, line, at).unwrap_or_default().into_iter().filter(|x| x.0 == uri).map(|(_, w)| obj! {"range": range(w.line, w.from, w.to)}).collect::<Vec<_>>().into()),
            "textDocument/prepareRename" => self.can_rename(&uri, line, at).map(|w| range(w.line, w.from, w.to)).map_err(|e| (-32803, e)),
            "textDocument/rename" => self.rename(&uri, line, at, p.at("newName").text().trim()).map_err(|e| (-32803, e)),
            "textDocument/documentSymbol" => Ok(self.symbols(&uri).unwrap_or_default().into()),
            "workspace/symbol" => Ok(self.all_symbols(p.at("query").text()).into()),
            "textDocument/formatting" => {
                let d = self.docs.get(&uri)?;
                let new = rpc::ask(&["format", "-"], &d.text, &d.dir(), 10).filter(|n| !n.trim().is_empty() || d.text.trim().is_empty());
                let win = d.text.contains("\r\n");
                Ok(new.map(|n| small_edit(&d.text, &if win { n.replace("\r\n", "\n").replace('\n', "\r\n") } else { n })).unwrap_or_default().into())
            }
            "textDocument/semanticTokens/full" => Ok(self.colours(&uri).unwrap_or(J::Null)),
            "textDocument/codeAction" => {
                let d = self.docs.get(&uri)?;
                let (a, z) = (p.at("range.start.line").num(), p.at("range.end.line").num());
                let all = p.at("context.only").list().iter().any(|k| k.text().starts_with("source"));
                let any = d.mistakes.iter().any(|m| !m.note && (all || m.line >= a && m.line <= z));
                if any && d.fixed.as_ref().map_or(true, |f| f.0 != d.turn) {
                    let (tx, uri, turn, text, dir, id, p) = (self.tx.clone(), uri.clone(), d.turn, d.text.clone(), d.dir(), id.clone(), p.clone());
                    std::thread::spawn(move || {
                        let out = rpc::ask(&["fix", "-"], &text, &dir, 20);
                        let _ = tx.send(News::Fixed(uri, turn, out, id, p));
                    });
                    return None;
                }
                Ok(self.actions(&uri, p).unwrap_or_default().into())
            }
            _ => Err((-32601, format!("Lakerek doesn't know how to do {} yet.", m))),
        })
    }

    // ---- the text of any file: what's in the editor if it's open, or what's on the disk ----
    fn text_of(&self, p: &Path) -> Option<(String, String)> {
        let key = rpc::same_file(p);
        if let Some((u, d)) = self.docs.iter().find(|d| rpc::same_file(&d.1.path) == key) {
            return Some((u.clone(), d.text.clone()));
        }
        read_code(p).map(|t| (rpc::to_uri(p), t))
    }
    fn file(&self, d: &Doc, n: usize) -> PathBuf {
        if n == 0 { d.path.clone() } else { d.outline.files.get(n).cloned().unwrap_or_default() }
    }

    // ---- what is the word here? ----
    fn word(&self, uri: &str, line: usize, at: usize) -> Option<(&Doc, Piece)> {
        let d = self.docs.get(uri)?;
        let w = pieces(&d.text).into_iter().filter(|w| w.kind == Kind::Word && w.line == line && w.from <= at && at <= w.to).last()?;
        Some((d, w))
    }
    fn what(&self, d: &Doc, w: &Piece, bs: &[Block]) -> Option<What> {
        let o = &d.outline;
        let lines = d.lines();
        let here = lines.get(w.line).copied().unwrap_or("").trim_start().to_lowercase();
        if let Some(of) = &w.of {
            let t = thing_of(o, bs, w.line, of).or_else(|| only_owner(o, &w.low))?;
            if let Some(f) = method(o, t, &w.low) {
                return Some(What::Function(f));
            }
            return o.things[t].inputs.contains(&w.low).then(|| What::Part(t, w.low.clone()));
        }
        // the parts on the line that makes a thing
        if let Some(rest) = here.strip_prefix("private ").unwrap_or(&here).strip_prefix("thing ") {
            let name = rest.split_whitespace().next().unwrap_or("");
            if let Some(t) = o.things.iter().position(|t| t.name == name && t.line == w.line && t.file == 0) {
                if w.low != name && o.things[t].inputs.contains(&w.low) {
                    return Some(What::Part(t, w.low.clone()));
                }
            }
        }
        let inside = bs.iter().find(|b| b.kind != "page" && b.from <= w.line && w.line <= b.to);
        if let Some(b) = inside.filter(|b| b.inputs.contains(&w.low)) {
            return Some(What::Own(w.low.clone(), b.from, b.to));
        }
        // boxy(wide = 5): the name of an input of the function that's called
        if w.next == '=' {
            if let Some(f) = by_name(o, &lines, w) {
                return bs.iter().find(|b| b.kind == "function" && b.name == f).map(|b| What::Own(w.low.clone(), b.from, b.to));
            }
        }
        if let Some(i) = o.functions.iter().position(|f| f.name == w.low) {
            return Some(What::Function(i));
        }
        if let Some(i) = o.things.iter().position(|f| f.name == w.low) {
            return Some(What::Thing(i));
        }
        if let Some(i) = o.values.iter().position(|f| f.name == w.low) {
            return Some(What::Value(i));
        }
        if let Some(b) = inside.filter(|b| made_inside(&lines, b).contains(&w.low)) {
            return Some(What::Own(w.low.clone(), b.from, b.to));
        }
        // the name after  "or else" ... two-word help first, then built-in words
        if let Some(b) = o.words.iter().find(|b| b.0 == w.low) {
            return Some(What::Word(b.0.clone(), b.1.clone()));
        }
        if let Some(k) = WORDS.iter().position(|k| k.0 == w.low) {
            return Some(What::Key(k));
        }
        if let Some(b) = crate::one_builtin(&w.low) {
            return Some(What::Word(w.low.clone(), b.2.to_string()));
        }
        page_words().find(|p| *p == w.low).map(|p| What::Word(p.to_string(), page_like(p).to_string()))
    }

    // ---- hover ----
    fn hover(&self, uri: &str, line: usize, at: usize) -> Option<J> {
        let (d, w) = self.word(uri, line, at)?;
        let bs = blocks(&d.text);
        let o = &d.outline;
        let code = |c: String| format!("```lakerek\n{}\n```\n", c);
        let said = match self.what(d, &w, &bs)? {
            What::Function(i) => function_help(&o.functions[i]),
            What::Thing(i) => thing_help(&o.things[i]),
            What::Value(i) => {
                let v = &o.values[i];
                format!("{}{}", code(if v.gives.is_empty() { v.name.clone() } else { format!("{}: {}", v.name, v.gives) }), notes(&v.note))
            }
            What::Part(t, p) => {
                let t = &o.things[t];
                let kind = t.inputs.iter().position(|x| *x == p).and_then(|i| t.kinds.get(i)).filter(|k| !k.is_empty());
                format!("{}A part of every `{}`.", code(kind.map_or(p.clone(), |k| format!("{}: {}", p, k))), t.name)
            }
            What::Own(n, a, _) => {
                let b = bs.iter().find(|b| b.from == a)?;
                let f = o.functions.iter().find(|f| f.name == b.name);
                let kind = f.and_then(|f| f.inputs.iter().position(|x| *x == n).and_then(|i| f.kinds.get(i))).filter(|k| !k.is_empty());
                let input = b.inputs.contains(&n);
                let owner = if b.kind == "function" { format!("`{}`", b.name) } else { format!("this `{}`", b.kind) };
                format!("{}{} {}.", code(kind.map_or(n.clone(), |k| format!("{}: {}", n, k))), if input { "What goes into" } else { "Only used inside" }, owner)
            }
            What::Word(n, like) => {
                let more = WORDS.iter().find(|k| k.0 == n).map_or(String::new(), |k| format!("\n{}", k.1));
                format!("Built into Lakerek, like:\n{}{}", code(like), more)
            }
            What::Key(k) => WORDS[k].1.to_string(),
        };
        Some(obj! {"contents": obj!{"kind": "markdown", "value": said}, "range": range(w.line, w.from, w.to)})
    }

    // ---- suggestions ----
    fn complete(&self, uri: &str, line: usize, at: usize) -> Option<J> {
        let d = self.docs.get(uri)?;
        let o = &d.outline;
        let bs = blocks(&d.text);
        let lines = d.lines();
        let l = lines.get(line)?;
        let before = &l[..offset(l, &place(0, at))];
        let mut out: Vec<J> = Vec::new();
        // import "...
        if let Some(from) = before.trim_start().strip_prefix("import ").and_then(|r| r.trim_start().strip_prefix(['"', '\''])) {
            if from.contains(['"', '\'']) {
                return None;
            }
            let mine = rpc::same_file(&d.path);
            for (dir, what) in [(d.dir(), "a file next to this one"), (d.dir().join("packages"), "a package"), (std::env::current_exe().ok()?.parent()?.join("packages"), "a package that comes with Lakerek")] {
                let mut names: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|f| f.path().extension().map_or(false, |e| e == "lak") && rpc::same_file(&f.path()) != mine).filter_map(|f| f.path().file_stem().map(|s| s.to_string_lossy().to_string())).collect();
                names.sort();
                out.extend(names.into_iter().map(|n| obj! {"label": n, "kind": 17, "detail": what}));
            }
            return Some(out.into());
        }
        // nothing inside texts and notes
        let ps = pieces(&d.text);
        if ps.iter().any(|p| p.line == line && (p.kind == Kind::Note && p.from < at || p.kind == Kind::Text && p.from < at && at < p.to || p.kind == Kind::Number && p.from < at && at <= p.to)) || ps.iter().any(|p| p.line == line && p.kind == Kind::Text && p.to == at && at == wide(l) && !l.ends_with(['"', '\''])) {
            return None;
        }
        // hero.
        let typed = before.trim_end_matches(|c: char| c.is_alphanumeric() || c == '_');
        if let Some(b) = typed.strip_suffix('.') {
            let of: String = b.chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<Vec<_>>().into_iter().rev().collect::<String>().to_lowercase();
            if of.is_empty() || of.starts_with(|c: char| c.is_ascii_digit()) {
                return None;
            }
            let ts: Vec<usize> = match thing_of(o, &bs, line, &of) {
                Some(t) => vec![t],
                None if of == "item" || o.values.iter().any(|v| v.name == of && v.gives.is_empty()) => (0..o.things.len()).collect(),
                None => vec![],
            };
            let mut seen = HashSet::new();
            for t in ts {
                let t = &o.things[t];
                for (i, p) in t.inputs.iter().enumerate() {
                    if seen.insert(p.clone()) {
                        let kind = t.kinds.get(i).filter(|k| !k.is_empty()).cloned().unwrap_or(format!("a part of {}", t.name));
                        out.push(obj! {"label": p, "kind": 5, "detail": kind});
                    }
                }
                for f in o.functions.iter().filter(|f| f.name.strip_prefix(t.name.as_str()).map_or(false, |r| r.starts_with('.'))) {
                    let n = f.name.split('.').nth(1).unwrap_or("");
                    if seen.insert(n.to_string()) {
                        out.push(obj! {"label": n, "kind": 2, "detail": call_of(f), "documentation": obj!{"kind": "markdown", "value": function_help(f)}});
                    }
                }
            }
            return Some(out.into());
        }
        let mut own = HashSet::new();
        // a function's own names first
        if let Some(b) = bs.iter().find(|b| b.kind != "page" && b.from <= line && line <= b.to) {
            for n in b.inputs.iter().cloned().chain(made_inside(&lines, b)) {
                if !o.values.iter().any(|v| v.name == n) && own.insert(n.clone()) {
                    let f = o.functions.iter().find(|f| f.name == b.name);
                    let kind = f.and_then(|f| f.inputs.iter().position(|x| *x == n).and_then(|i| f.kinds.get(i))).filter(|k| !k.is_empty()).cloned().unwrap_or("only in here".into());
                    out.push(obj! {"label": n.clone(), "kind": 6, "detail": kind, "sortText": format!("0{}", n)});
                }
            }
        }
        for f in o.functions.iter().filter(|f| !f.name.contains('.')) {
            own.insert(f.name.clone());
            out.push(obj! {"label": &f.name, "kind": 3, "detail": call_of(f), "sortText": format!("0{}", f.name), "documentation": obj!{"kind": "markdown", "value": function_help(f)}});
        }
        for t in &o.things {
            own.insert(t.name.clone());
            out.push(obj! {"label": &t.name, "kind": 7, "detail": format!("thing {} has {}", t.name, t.inputs.join(", ")), "sortText": format!("0{}", t.name), "documentation": obj!{"kind": "markdown", "value": thing_help(t)}});
        }
        for v in &o.values {
            own.insert(v.name.clone());
            out.push(obj! {"label": &v.name, "kind": 6, "detail": &v.gives, "sortText": format!("0{}", v.name), "documentation": notes(&v.note)});
        }
        let first = typed.trim().is_empty(); // the first word on the line
        for (k, help, fill) in WORDS {
            if own.contains(*k) {
                continue;
            }
            let mut label = k.to_string();
            let mut fill = *fill;
            // `from` only makes a whole loop at the start of a line. After  loop i  it's just the word
            if *k == "from" {
                if first { label = "loop from".into() } else { fill = "" }
            }
            let mut it = vec![("label".to_string(), J::from(&label)), ("kind".into(), if fill.is_empty() { 14 } else { 15 }.into()), ("documentation".into(), obj! {"kind": "markdown", "value": *help})];
            if !fill.is_empty() && self.snippets && (first || !matches!(*k, "if" | "loop" | "every" | "check" | "test" | "page" | "when")) {
                it.extend([("insertText".to_string(), J::from(fill)), ("insertTextFormat".into(), 2.into())]);
            }
            out.push(J::Obj(it));
        }
        let mut seen: HashSet<&str> = WORDS.iter().map(|w| w.0).collect();
        for (n, like) in &o.words {
            if !own.contains(n) && seen.insert(n) {
                out.push(obj! {"label": n, "kind": 3, "detail": like, "documentation": obj!{"kind": "markdown", "value": format!("Built into Lakerek, like:\n```lakerek\n{}\n```", like)}});
            }
        }
        if bs.iter().any(|b| b.kind == "page") {
            for n in page_words().filter(|n| !own.contains(*n)) {
                if seen.insert(n) {
                    out.push(obj! {"label": n, "kind": 14, "detail": page_like(n)});
                }
            }
        }
        Some(out.into())
    }

    // ---- what goes into the function you're writing ----
    fn inputs(&self, uri: &str, line: usize, at: usize) -> Option<J> {
        let d = self.docs.get(uri)?;
        let o = &d.outline;
        let bs = blocks(&d.text);
        let ps: Vec<Piece> = pieces(&d.text).into_iter().filter(|p| p.line == line).collect();
        let lines = d.lines();
        let l = lines.get(line)?;
        let (name, of, now) = match open_call(l, at, &ps) {
            Some((w, n)) => (w.low.clone(), w.of.clone(), n),
            // greet "Sam", 2     the way without brackets
            None => {
                let w = ps.first().filter(|w| w.kind == Kind::Word && w.to < at && !matches!(w.next, '=' | '(' | '.'))?;
                let commas = commas_before(l, at, &ps, w.to);
                (w.low.clone(), None, commas)
            }
        };
        let f = match &of {
            Some(of) => thing_of(o, &bs, line, of).and_then(|t| method(o, t, &name)).map(|i| &o.functions[i]),
            None => o.functions.iter().find(|f| f.name == name),
        };
        if let Some(f) = f {
            let skip = f.name.contains('.') as usize;
            let ins: Vec<J> = f.inputs.iter().enumerate().skip(skip).map(|(i, n)| obj! {"label": n, "documentation": f.kinds.get(i).cloned().unwrap_or_default()}).collect();
            let label = format!("{}({})", f.name, f.inputs[skip.min(f.inputs.len())..].join(", "));
            let last = ins.len().saturating_sub(1);
            return Some(obj! {"signatures": vec![obj!{"label": label, "documentation": obj!{"kind": "markdown", "value": function_help(f)}, "parameters": ins}], "activeSignature": 0, "activeParameter": now.min(last)});
        }
        if let Some(t) = o.things.iter().find(|t| t.name == name && of.is_none()) {
            let ins: Vec<J> = t.inputs.iter().enumerate().map(|(i, n)| obj! {"label": n, "documentation": t.kinds.get(i).cloned().unwrap_or_default()}).collect();
            return Some(obj! {"signatures": vec![obj!{"label": format!("{}({})", t.name, t.inputs.join(", ")), "documentation": notes(&t.note), "parameters": ins}], "activeSignature": 0, "activeParameter": now});
        }
        if of.is_some() {
            return None;
        }
        // a built-in word: its example shows what goes where
        let like = o.words.iter().find(|w| w.0 == name).map(|w| w.1.clone()).or_else(|| crate::one_builtin(&name).map(|b| b.2.to_string())).filter(|x| !x.is_empty())?;
        let ins: Vec<J> = example_inputs(&like).into_iter().map(|(a, b)| obj! {"label": vec![J::from(a), J::from(b)]}).collect();
        let last = ins.len().saturating_sub(1);
        Some(obj! {"signatures": vec![obj!{"label": like, "documentation": "An example of how to write it.", "parameters": ins}], "activeSignature": 0, "activeParameter": now.min(last)})
    }

    // ---- jump to where it's made ----
    fn definition(&self, uri: &str, line: usize, at: usize) -> Option<J> {
        let d = self.docs.get(uri)?;
        // import "enemies":  opens that file
        let lines = d.lines();
        if let Some(name) = lines.get(line).and_then(|l| lak_import(l)) {
            let p = if native::lang_of(&name).is_some() { Some(d.dir().join(&name)).filter(|p| p.is_file()) } else { find_lak(&d.dir(), &name) }?;
            return Some(obj! {"uri": self.text_of(&p).map_or_else(|| rpc::to_uri(&p), |x| x.0), "range": range(0, 0, 0)});
        }
        let (d, w) = self.word(uri, line, at)?;
        let bs = blocks(&d.text);
        let o = &d.outline;
        let (m, name) = match self.what(d, &w, &bs)? {
            What::Function(i) => (&o.functions[i], o.functions[i].name.rsplit('.').next().unwrap_or("").to_string()),
            What::Thing(i) => (&o.things[i], o.things[i].name.clone()),
            What::Value(i) => (&o.values[i], o.values[i].name.clone()),
            What::Part(t, p) => (&o.things[t], p),
            What::Own(n, a, b) => {
                let w = pieces(&d.text).into_iter().find(|w| w.kind == Kind::Word && w.low == n && w.of.is_none() && w.line >= a && w.line <= b)?;
                return Some(obj! {"uri": uri, "range": range(w.line, w.from, w.to)});
            }
            _ => return None,
        };
        let (u, text) = self.text_of(&self.file(d, m.file))?;
        let w = pieces(&text).into_iter().find(|w| w.kind == Kind::Word && w.line == m.line && w.low == name);
        Some(obj! {"uri": u, "range": w.map_or(range(m.line, 0, 0), |w| range(w.line, w.from, w.to))})
    }

    // ---- every place it's used ----
    // all the .lak files in the open folder
    fn all_files(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut todo: Vec<(PathBuf, usize)> = self.roots.iter().map(|r| (r.clone(), 0)).collect();
        while let Some((dir, deep)) = todo.pop() {
            for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let p = f.path();
                let n = f.file_name().to_string_lossy().to_string();
                if f.file_type().map_or(false, |t| t.is_dir()) {
                    if deep < 8 && !n.starts_with('.') && !matches!(n.as_str(), "node_modules" | "target" | "archive") {
                        todo.push((p, deep + 1));
                    }
                } else if n.ends_with(".lak") {
                    out.push(p);
                }
            }
            if out.len() > 3000 {
                break;
            }
        }
        out
    }
    // the files that share names with this one: programs it's part of, and everything they import
    fn family(&self, of: &Path, d: &Doc) -> Vec<(String, String)> {
        let mut files: HashMap<String, (PathBuf, String, String)> = HashMap::new(); // key -> path, uri, text
        let mut todo: Vec<PathBuf> = self.all_files();
        todo.extend(self.docs.values().map(|d| d.path.clone()));
        todo.extend((0..d.outline.files.len()).map(|i| self.file(d, i)));
        todo.push(of.to_path_buf());
        let mut links: HashMap<String, Vec<String>> = HashMap::new();
        while let Some(p) = todo.pop() {
            let key = rpc::same_file(&p);
            if files.contains_key(&key) {
                continue;
            }
            let Some((u, t)) = self.text_of(&p) else { continue };
            let dir = p.parent().map(|x| x.to_path_buf()).unwrap_or_default();
            let used: Vec<PathBuf> = t.lines().filter_map(lak_import).filter(|n| native::lang_of(n).is_none()).filter_map(|n| find_lak(&dir, &n)).collect();
            links.insert(key.clone(), used.iter().map(|p| rpc::same_file(p)).collect());
            todo.extend(used);
            files.insert(key, (p, u, t));
        }
        let reach = |from: &String| {
            let mut seen = vec![from.clone()];
            let mut i = 0;
            while i < seen.len() {
                for n in links.get(&seen[i]).cloned().unwrap_or_default() {
                    if !seen.contains(&n) {
                        seen.push(n);
                    }
                }
                i += 1;
            }
            seen
        };
        let me = rpc::same_file(of);
        let mut all: Vec<String> = links.keys().map(reach).filter(|r| r.contains(&me)).flatten().collect();
        all.sort();
        all.dedup();
        all.iter().filter_map(|k| files.get(k)).filter(|f| !from_a_package(&f.0)).map(|f| (f.1.clone(), f.2.clone())).collect()
    }
    fn uses(&self, uri: &str, line: usize, at: usize) -> Option<Vec<(String, Piece)>> {
        let (d, w) = self.word(uri, line, at)?;
        let bs = blocks(&d.text);
        let o = &d.outline;
        let free = |w: &Piece, name: &str| w.kind == Kind::Word && w.low == name && w.of.is_none();
        let (made, part) = match self.what(d, &w, &bs)? {
            What::Own(n, a, b) => {
                let f = bs.iter().find(|x| x.from == a)?;
                let mut out: Vec<(String, Piece)> = pieces(&d.text).into_iter().filter(|w| free(w, &n) && w.line >= a && w.line <= b).map(|w| (uri.to_string(), w)).collect();
                // boxy(wide = 5)   uses the input's name outside the function
                if f.kind == "function" && f.inputs.contains(&n) {
                    for (u, t) in self.family(&d.path, d) {
                        let ls: Vec<&str> = t.split('\n').collect();
                        out.extend(pieces(&t).into_iter().filter(|w| free(w, &n) && w.next == '=' && called(&ls, w).as_deref() == Some(&f.name)).filter(|w| u != uri || w.line < a || w.line > b).map(|w| (u.clone(), w)));
                    }
                }
                return Some(out);
            }
            What::Function(i) => (&o.functions[i], o.functions[i].name.split_once('.').map(|x| (x.0.to_string(), x.1.to_string()))),
            What::Thing(i) => (&o.things[i], None),
            What::Value(i) => (&o.values[i], None),
            What::Part(t, p) => (&o.things[t], Some((o.things[t].name.clone(), p))),
            // a built-in word: where this file uses it
            What::Word(n, _) => return Some(pieces(&d.text).into_iter().filter(|w| free(w, &n)).map(|w| (uri.to_string(), w)).collect()),
            What::Key(_) => return None,
        };
        let home = self.file(d, made.file);
        let private = self.text_of(&home).map_or(false, |t| t.1.split('\n').nth(made.line).map_or(false, |l| l.trim_start().starts_with("private ")));
        let home_key = rpc::same_file(&home);
        let files: Vec<(String, String)> = self.family(&home, d).into_iter().filter(|f| !private || rpc::same_file(&rpc::to_path(&f.0)) == home_key).collect();
        let mut out = Vec::new();
        let Some((owner, part)) = part else {
            for (u, t) in files {
                let bs = blocks(&t);
                let ls: Vec<&str> = t.split('\n').collect();
                out.extend(pieces(&t).into_iter().filter(|w| free(w, &made.name) && (w.next != '=' || by_name(o, &ls, w).is_none()) && !bs.iter().any(|b| b.from <= w.line && w.line <= b.to && b.inputs.contains(&w.low))).map(|w| (u.clone(), w)));
            }
            return Some(out);
        };
        // a part (or function) of a thing: only on that kind of thing, and on the ones built on it
        let mut parent: HashMap<String, String> = HashMap::new();
        for (_, t) in &files {
            for l in t.lines() {
                let low = l.trim().to_lowercase();
                let Some(r) = low.strip_prefix("private ").unwrap_or(&low).strip_prefix("thing ") else { continue };
                if let Some((n, p)) = r.split(" has ").next().and_then(|r| r.split_once(" is a")) {
                    parent.insert(n.trim().into(), p.trim_start_matches('n').trim().split([' ', ',']).next().unwrap_or("").into());
                }
            }
        }
        let has = |t: &str| o.things.iter().any(|k| k.name == t && k.inputs.contains(&part)) || o.functions.iter().any(|f| f.name == format!("{}.{}", t, part));
        let mut top = owner.clone();
        while let Some(p) = parent.get(&top).filter(|p| has(p)) {
            top = p.clone();
        }
        let under = |t: &str| {
            let mut t = t.to_string();
            for _ in 0..50 {
                if t == top {
                    return true;
                }
                match parent.get(&t) {
                    Some(p) => t = p.clone(),
                    None => break,
                }
            }
            false
        };
        let others = o.things.iter().any(|k| !under(&k.name) && has(&k.name));
        for (u, t) in files {
            let bs = blocks(&t);
            let lines: Vec<&str> = t.split('\n').collect();
            for w in pieces(&t).into_iter().filter(|w| w.kind == Kind::Word && w.low == part) {
                let yes = match &w.of {
                    None => {
                        let low = lines[w.line].trim().to_lowercase();
                        let r = low.strip_prefix("private ").unwrap_or(&low);
                        r.strip_prefix("thing ").and_then(|r| r.split(' ').next()).map_or(false, |n| under(n) && n != part)
                    }
                    Some(of) => match thing_of(o, &bs, w.line, of) {
                        Some(k) => under(&o.things[k].name),
                        // can't tell what it holds: only sure when no other thing has a part with this name
                        None => !others && !lines[w.line].trim_start().starts_with("import"),
                    },
                };
                if yes {
                    out.push((u.clone(), w));
                }
            }
        }
        Some(out)
    }

    // ---- rename ----
    fn can_rename(&self, uri: &str, line: usize, at: usize) -> Result<Piece, String> {
        let Some((d, w)) = self.word(uri, line, at) else { return Err("Put the cursor on a name to rename it. Text and notes stay as they are.".into()) };
        let no = |f: &Made| Err(format!("`{}` comes from a package, so rename it there.", f.name));
        let o = &d.outline;
        match self.what(d, &w, &blocks(&d.text)) {
            None => Err(format!("I can't tell what `{}` is yet. Fix the mistakes on its line first.", w.low)),
            Some(What::Word(..) | What::Key(_)) => Err(format!("`{}` is a Lakerek word, so it can't be renamed.", w.low)),
            Some(What::Function(i)) if from_a_package(&self.file(d, o.functions[i].file)) => no(&o.functions[i]),
            Some(What::Thing(i)) if from_a_package(&self.file(d, o.things[i].file)) => no(&o.things[i]),
            Some(What::Part(i, _)) if from_a_package(&self.file(d, o.things[i].file)) => no(&o.things[i]),
            Some(What::Value(i)) if from_a_package(&self.file(d, o.values[i].file)) => no(&o.values[i]),
            _ => Ok(w),
        }
    }
    fn rename(&self, uri: &str, line: usize, at: usize, new: &str) -> Result<J, String> {
        let w = self.can_rename(uri, line, at)?;
        let d = &self.docs[uri];
        let o = &d.outline;
        let low = new.to_lowercase();
        if !new.starts_with(|c: char| c.is_alphabetic() || c == '_') || !new.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return Err("A name is letters, digits and _ only, and starts with a letter.".into());
        }
        if KEYWORDS.contains(&low.as_str()) || builtin(&low).is_some() || o.words.iter().any(|b| b.0 == low) {
            return Err(format!("`{}` is a Lakerek word, so it can't be a name.", new));
        }
        let bs = blocks(&d.text);
        let what = self.what(d, &w, &bs);
        let used = match &what {
            Some(What::Part(t, _)) => o.things[*t].inputs.contains(&low) || method(o, *t, &low).is_some(),
            Some(What::Function(f)) if o.functions[*f].name.contains('.') => {
                let t = o.functions[*f].name.split('.').next().unwrap_or("");
                o.things.iter().position(|x| x.name == t).map_or(false, |t| o.things[t].inputs.contains(&low) || method(o, t, &low).is_some())
            }
            Some(What::Own(_, a, _)) => {
                let lines = d.lines();
                bs.iter().find(|b| b.from == *a).map_or(false, |b| b.inputs.contains(&low) || made_inside(&lines, b).contains(&low)) || o.functions.iter().chain(&o.things).chain(&o.values).any(|x| x.name == low)
            }
            _ => o.functions.iter().chain(&o.things).chain(&o.values).any(|x| x.name == low) || bs.iter().any(|b| b.inputs.contains(&low) || made_inside(&d.lines(), b).contains(&low)),
        };
        if used && low != w.low {
            return Err(format!("`{}` is already used. Pick another name.", new));
        }
        let mut files: Vec<(String, Vec<J>)> = Vec::new();
        for (u, w) in self.uses(uri, line, at).unwrap_or_default() {
            let e = obj! {"range": range(w.line, w.from, w.to), "newText": new};
            match files.iter_mut().find(|f| f.0 == u) {
                Some(f) => f.1.push(e),
                None => files.push((u, vec![e])),
            }
        }
        Ok(obj! {"changes": J::Obj(files.into_iter().map(|(u, e)| (u, J::List(e))).collect())})
    }

    // ---- the list of what's in a file, and in the whole folder ----
    fn symbols(&self, uri: &str) -> Option<Vec<J>> {
        let d = self.docs.get(uri)?;
        let bs = blocks(&d.text);
        let lines = d.lines();
        let ps = pieces(&d.text);
        let o = &d.outline;
        let one = |name: &str, detail: &str, kind: i32, a: usize, z: usize, find: &str| {
            let end = wide(lines.get(z).unwrap_or(&""));
            let at = ps.iter().find(|w| w.kind == Kind::Word && w.line == a && w.low == find).map_or(range(a, 0, wide(lines.get(a).unwrap_or(&""))), |w| range(a, w.from, w.to));
            obj! {"name": name, "detail": detail, "kind": kind, "range": obj!{"start": place(a, 0), "end": place(z, end)}, "selectionRange": at}
        };
        let here = |m: &&Made| m.file == 0 && m.line < lines.len();
        let mut out: Vec<(usize, J)> = Vec::new();
        for t in o.things.iter().filter(here) {
            out.push((t.line, one(&t.name, &t.inputs.join(", "), 5, t.line, t.line, &t.name)));
        }
        for f in o.functions.iter().filter(here) {
            let z = bs.iter().find(|b| b.from == f.line).map_or(f.line, |b| b.to);
            let skip = (f.name.contains('.') as usize).min(f.inputs.len());
            out.push((f.line, one(&f.name, &f.inputs[skip..].join(", "), if f.name.contains('.') { 6 } else { 12 }, f.line, z, f.name.rsplit('.').next().unwrap_or(""))));
        }
        for v in o.values.iter().filter(here) {
            out.push((v.line, one(&v.name, &v.gives, 13, v.line, v.line, &v.name)));
        }
        for b in bs.iter().filter(|b| b.kind != "function") {
            out.push((b.from, one(format!("{} {}", b.kind, b.name).trim(), "", 24, b.from, b.to, b.kind)));
        }
        out.sort_by_key(|x| x.0);
        Some(out.into_iter().map(|x| x.1).collect())
    }
    fn all_symbols(&self, query: &str) -> Vec<J> {
        let q: Vec<char> = query.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
        let fits = |n: &str| {
            let mut c = n.chars();
            q.iter().all(|x| c.any(|y| y == *x))
        };
        let mut files = self.all_files();
        files.extend(self.docs.values().map(|d| d.path.clone()));
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for p in files.into_iter().filter(|p| seen.insert(rpc::same_file(p))) {
            let Some((u, t)) = self.text_of(&p) else { continue };
            for (i, l) in t.split('\n').enumerate() {
                let low = l.trim().to_lowercase();
                let r = low.strip_prefix("private ").unwrap_or(&low);
                let (name, kind) = if let Some((k, rest)) = start_of(l) {
                    if k == "function" { let n = head(&rest).0; let k = if n.contains('.') { 6 } else { 12 }; (n, k) } else { (format!("{} {}", k, rest).trim().to_string(), 24) }
                } else if let Some(r) = r.strip_prefix("thing ") {
                    (r.split_whitespace().next().unwrap_or("").to_string(), 5)
                } else if let Some(r) = r.strip_prefix("choices ") {
                    (r.split_whitespace().next().unwrap_or("").to_string(), 10)
                } else {
                    continue;
                };
                if !name.is_empty() && fits(&name) {
                    out.push(obj! {"name": name, "kind": kind, "location": obj!{"uri": &u, "range": range(i, 0, wide(l.trim_end_matches('\r')))}, "containerName": p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()});
                }
            }
            if out.len() > 500 {
                break;
            }
        }
        out
    }

    // ---- fix it for me ----
    fn actions(&self, uri: &str, p: &J) -> Option<Vec<J>> {
        let d = self.docs.get(uri)?;
        let (a, z) = (p.at("range.start.line").num(), p.at("range.end.line").num());
        let only: Vec<&str> = p.at("context.only").list().iter().map(|k| k.text()).collect();
        let source = only.iter().any(|k| k.starts_with("source"));
        let quick = only.is_empty() || only.iter().any(|k| *k == "quickfix");
        let lines = d.lines();
        let edit = |e: Vec<J>| obj! {"changes": J::Obj(vec![(uri.to_string(), J::List(e))])};
        let fixed = d.fixed.as_ref().filter(|f| f.0 == d.turn && f.1.replace('\r', "") != d.text.replace('\r', "")).map(|f| f.1.as_str());
        let new: Vec<&str> = fixed.map_or(vec![], |f| f.split('\n').map(|l| l.trim_end_matches('\r')).collect());
        let mut out: Vec<J> = Vec::new();
        let mut done: Vec<String> = Vec::new(); // what each edit makes of the whole file, so nothing is offered twice
        for m in d.mistakes.iter().filter(|m| quick && m.line >= a && m.line <= z) {
            let Some(l) = lines.get(m.line) else { continue };
            // the line `check` gives, or else the one `fix` makes when it only changes lines and adds none
            let now = if !m.instead.is_empty() {
                format!("{}{}", &l[..l.len() - l.trim_start().len()], m.instead.trim_start())
            } else if !m.note && new.len() == lines.len() && new[m.line] != *l {
                new[m.line].to_string()
            } else {
                continue;
            };
            let mut all: Vec<&str> = lines.clone();
            all[m.line] = &now;
            let whole = all.join("\n");
            if done.contains(&whole) {
                continue;
            }
            done.push(whole);
            let e = obj! {"range": range(m.line, 0, wide(l)), "newText": &now};
            let about = obj! {"range": range(m.line, m.from, m.to), "message": &m.message, "source": "lakerek"};
            out.push(obj! {"title": format!("Fix it for me: {}", now.trim()), "kind": "quickfix", "isPreferred": true, "diagnostics": vec![about], "edit": edit(vec![e])});
        }
        let wrong = d.mistakes.iter().filter(|m| !m.note).count();
        if let Some(f) = fixed.filter(|_| wrong > 0) {
            if !done.contains(&new.join("\n")) || source {
                let title = if wrong > 1 { format!("Fix all {} mistakes for me", wrong) } else { "Fix this mistake for me".into() };
                let e = edit(small_edit(&d.text, f));
                if quick && d.mistakes.iter().any(|m| !m.note && m.line >= a && m.line <= z) {
                    out.push(obj! {"title": title.clone(), "kind": "quickfix", "edit": e.clone()});
                }
                if source {
                    out.push(obj! {"title": title, "kind": "source.fixAll", "edit": e});
                }
            }
        }
        Some(out)
    }

    // ---- colours, for editors that don't have Lakerek's own colour file ----
    fn colours(&self, uri: &str) -> Option<J> {
        let d = self.docs.get(uri)?;
        let bs = blocks(&d.text);
        let mut known: HashMap<(String, usize), Option<usize>> = HashMap::new();
        let (mut line, mut at) = (0, 0);
        let mut out: Vec<J> = Vec::new();
        for p in pieces(&d.text) {
            let mut own = 0;
            let kind = match p.kind {
                Kind::Text => 6,
                Kind::Number => 7,
                Kind::Note => 8,
                Kind::Word => {
                    // the same word in the same function is the same thing
                    let b = bs.iter().position(|b| b.from <= p.line && p.line <= b.to).map_or(0, |b| b + 1);
                    let plain = p.of.is_none() && p.next != '=';
                    let got = if plain { known.get(&(p.low.clone(), b)).copied() } else { None };
                    let k = got.unwrap_or_else(|| match self.what(d, &p, &bs) {
                        Some(What::Function(_)) => Some(1),
                        Some(What::Value(_)) => Some(2),
                        Some(What::Own(n, a, _)) => Some(if bs.iter().any(|b| b.from == a && b.inputs.contains(&n)) { 3 } else { 2 }),
                        Some(What::Thing(_)) => Some(4),
                        Some(What::Part(..)) => Some(5),
                        Some(What::Key(_)) => Some(0),
                        Some(What::Word(..)) => Some(if KEYWORDS.contains(&p.low.as_str()) { 0 } else { 9 }),
                        None => KEYWORDS.contains(&p.low.as_str()).then_some(0),
                    });
                    if plain {
                        known.insert((p.low.clone(), b), k);
                    }
                    match k {
                        Some(9) => {
                            own = 1;
                            1
                        }
                        Some(k) => k,
                        None => continue,
                    }
                }
            };
            if p.line != line {
                at = 0;
            }
            out.extend([p.line - line, p.from - at, p.to - p.from, kind, own].map(J::from));
            (line, at) = (p.line, p.from);
        }
        Some(obj! {"data": out})
    }
}
const LEGEND: &[&str] = &["keyword", "function", "variable", "parameter", "class", "property", "string", "number", "comment"];

// where a place in the text is, counted in bytes
fn offset(text: &str, at: &J) -> usize {
    let mut from = 0;
    for _ in 0..at.at("line").num() {
        match text[from..].find('\n') {
            Some(n) => from += n + 1,
            None => return text.len(),
        }
    }
    let mut left = at.at("character").num();
    for (i, c) in text[from..].char_indices() {
        if left == 0 || c == '\n' {
            return from + i;
        }
        left = left.saturating_sub(c.len_utf16());
    }
    text.len()
}
fn from_a_package(p: &Path) -> bool {
    p.components().any(|c| c.as_os_str().eq_ignore_ascii_case("packages"))
}
fn notes(n: &str) -> String {
    n.replace('\n', "  \n")
}
fn call_of(f: &Made) -> String {
    let skip = (f.name.contains('.') as usize).min(f.inputs.len());
    format!("{} {}", f.name, f.inputs[skip..].join(", ")).trim().to_string()
}
fn function_help(f: &Made) -> String {
    let mut s = format!("```lakerek\nfunction {}\n```\n", call_of(f));
    let ins: Vec<String> = f.inputs.iter().zip(&f.kinds).filter(|(n, k)| *n != "me" && !k.is_empty()).map(|(n, k)| format!("`{}` is {}", n, k)).collect();
    if !ins.is_empty() {
        s.push_str(&format!("{}\n\n", ins.join(", ")));
    }
    if !f.gives.is_empty() && f.gives != "nothing" {
        s.push_str(&format!("Gives back {}\n\n", f.gives));
    }
    s + &notes(&f.note)
}
fn thing_help(t: &Made) -> String {
    let mut s = format!("```lakerek\nthing {} has {}\n```\n", t.name, t.inputs.join(", "));
    let ps: Vec<String> = t.inputs.iter().zip(&t.kinds).filter(|x| !x.1.is_empty()).map(|(n, k)| format!("`{}` is {}", n, k)).collect();
    if !ps.is_empty() {
        s.push_str(&format!("{}\n\n", ps.join(", ")));
    }
    s + &notes(&t.note)
}
fn method(o: &Outline, t: usize, name: &str) -> Option<usize> {
    let full = format!("{}.{}", o.things[t].name, name);
    o.functions.iter().position(|f| f.name == full)
}
// which thing a name holds: hero -> player (it's "a player");  me -> the thing of the function we're in
fn thing_of(o: &Outline, bs: &[Block], line: usize, name: &str) -> Option<usize> {
    let b = bs.iter().find(|b| b.from <= line && line <= b.to);
    let kind = |k: &str| o.things.iter().position(|t| k.strip_prefix("a ").or(k.strip_prefix("an ")) == Some(&t.name));
    if name == "me" {
        let n = b?.name.split_once('.')?.0;
        return o.things.iter().position(|t| t.name == n);
    }
    if let Some(b) = b.filter(|b| b.inputs.iter().any(|x| x == name)) {
        let f = o.functions.iter().find(|f| f.name == b.name)?;
        return f.inputs.iter().position(|x| x == name).and_then(|i| f.kinds.get(i)).and_then(|k| kind(k));
    }
    if let Some(v) = o.values.iter().find(|v| v.name == name) {
        return kind(&v.gives);
    }
    o.things.iter().position(|t| t.name == name) // function player.hit
}
// the only thing with a part or function of this name
fn only_owner(o: &Outline, part: &str) -> Option<usize> {
    let mut all = (0..o.things.len()).filter(|t| o.things[*t].inputs.iter().any(|p| p == part) || method(o, *t, part).is_some());
    all.next().filter(|_| all.next().is_none())
}
// names a function makes for itself:  total = 0     loop name in names
fn made_inside(lines: &[&str], b: &Block) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let fine = |n: &str| !n.is_empty() && !n.starts_with(|c: char| c.is_ascii_digit()) && n.chars().all(|c| c.is_alphanumeric() || c == '_') && !KEYWORDS.contains(&n);
    for l in lines.iter().take(b.to + 1).skip(b.from + 1) {
        let low = l.trim().to_lowercase();
        let looped = low.strip_prefix("loop ").and_then(|r| { let mut w = r.split_whitespace(); let n = w.next()?; matches!(w.next(), Some("in" | "from")).then(|| n.to_string()) });
        let left = low.split_once('=').map_or("", |x| x.0).trim_end().trim_end_matches(['+', '-', '*', '/']).to_string();
        let names: Vec<String> = looped.map_or_else(|| left.split(',').map(|n| n.trim().trim_start_matches("fixed ").to_string()).collect(), |n| vec![n]);
        if names.iter().all(|n| fine(n)) {
            for n in names {
                if !out.contains(&n) {
                    out.push(n);
                }
            }
        }
    }
    out
}
// the ( ) this place is in, if it's still open:  the word before it, and how many commas come after it
fn open_call<'a>(l: &str, at: usize, ps: &'a [Piece]) -> Option<(&'a Piece, usize)> {
    let mut open: Vec<(usize, usize, bool)> = Vec::new(); // where, commas, is it a ( with a word before it?
    let mut u = 0;
    for c in l.chars() {
        if u >= at {
            break;
        }
        if !ps.iter().any(|p| p.kind != Kind::Word && p.from <= u && u < p.to) {
            match c {
                '(' => open.push((u, 0, ps.iter().any(|p| p.kind == Kind::Word && p.to == u))),
                '[' => open.push((u, 0, false)),
                ')' | ']' => {
                    open.pop();
                }
                ',' => {
                    if let Some(x) = open.last_mut() {
                        x.1 += 1;
                    }
                }
                _ => {}
            }
        }
        u += c.len_utf16();
    }
    let (from, commas, _) = open.into_iter().rev().find(|x| x.2)?;
    ps.iter().find(|p| p.kind == Kind::Word && p.to == from).map(|p| (p, commas))
}
fn commas_before(l: &str, at: usize, ps: &[Piece], from: usize) -> usize {
    let (mut u, mut n, mut deep) = (0, 0, 0);
    for c in l.chars() {
        if u >= at {
            break;
        }
        if u >= from && !ps.iter().any(|p| p.kind != Kind::Word && p.from <= u && u < p.to) {
            match c {
                '(' | '[' => deep += 1,
                ')' | ']' => deep -= 1,
                ',' if deep == 0 => n += 1,
                _ => {}
            }
        }
        u += c.len_utf16();
    }
    n
}
// boxy in  boxy(wide = 5)
fn called(lines: &[&str], w: &Piece) -> Option<String> {
    let l = lines.get(w.line)?;
    let ps: Vec<Piece> = pieces(l);
    open_call(l, w.from, &ps).map(|x| x.0.low.clone())
}
// the function whose input this names, in  boxy(wide = 5)
fn by_name(o: &Outline, lines: &[&str], w: &Piece) -> Option<String> {
    called(lines, w).filter(|f| o.functions.iter().any(|x| x.name == *f && x.inputs.contains(&w.low)))
}
// clamp(5, 1, 3) -> 3    where each input is in the example, counted in UTF-16
fn example_inputs(like: &str) -> Vec<(usize, usize)> {
    let c: Vec<char> = like.chars().collect();
    let Some(a) = c.iter().position(|x| *x == '(') else { return vec![] };
    let (mut deep, mut q, mut from, mut out) = (0, None, a + 1, Vec::new());
    for i in a..c.len() {
        match (q, c[i]) {
            (Some(x), y) if x == y => q = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => q = Some(c[i]),
            (None, '(' | '[') => deep += 1,
            (None, ')' | ']') => {
                deep -= 1;
                if deep == 0 {
                    if i > from {
                        out.push((from, i));
                    }
                    break;
                }
            }
            (None, ',') if deep == 1 => {
                out.push((from, i));
                from = i + 1;
            }
            _ => {}
        }
    }
    let u = |n: usize| c[..n].iter().map(|x| x.len_utf16()).sum::<usize>();
    out.into_iter().map(|(a, b)| (a + c[a..b].iter().take_while(|x| x.is_whitespace()).count(), b)).map(|(a, b)| (u(a), u(b))).collect()
}
// the name of the function (or test) a line is in, for the debugger
pub fn block_name(text: &str, line: usize) -> Option<String> {
    let b = blocks(text).into_iter().find(|b| b.kind != "page" && b.from <= line && line <= b.to)?;
    Some(if b.kind == "function" { b.name } else { format!("{} {}", b.kind, b.name) })
}
