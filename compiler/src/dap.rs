// lakerek debugger:  stops a program at the lines you pick, in every editor that speaks the "debug adapter" way.
// The editor talks to this. This starts `lakerek debug` on the program and talks to both of them on 127.0.0.1.
use crate::rpc::{self, obj, J};
use crate::Joined;
use std::collections::{BTreeSet, VecDeque};
use std::io::{BufRead, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

// ---------------------------------------------------------------- inside `lakerek debug`

static LINK: std::sync::Mutex<Option<TcpStream>> = std::sync::Mutex::new(None);
static WORD: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

// was this Lakerek started by the debugger? Then tell it we're here
pub fn hello() {
    let Ok(v) = std::env::var("LAKEREK_DAP") else { return };
    std::env::remove_var("LAKEREK_DAP");
    let (port, word) = v.split_once(':').unwrap_or(("", ""));
    let Ok(s) = TcpStream::connect(("127.0.0.1", port.parse::<u16>().unwrap_or(0))) else { return };
    if let Ok(from) = s.try_clone() {
        // the editor went away, or wants us to stop
        std::thread::spawn(move || {
            let mut l = String::new();
            let _ = std::io::BufReader::new(from).read_line(&mut l);
            stop_all(std::process::id());
            std::process::exit(1);
        });
    }
    *LINK.lock().unwrap() = Some(s);
    *WORD.lock().unwrap() = v.clone();
    tell(&["hello", word, "lakerek"]);
}
// stops Lakerek and the program it started
fn stop_all(id: u32) {
    let id = id.to_string();
    let mut k = Command::new(if cfg!(windows) { "taskkill" } else { "kill" });
    if cfg!(windows) { k.args(["/T", "/F", "/PID", &id]) } else { k.args(["-9", &format!("-{}", id)]) };
    rpc::quiet(&mut k);
    let _ = k.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
}
fn on() -> bool {
    LINK.lock().map_or(false, |l| l.is_some())
}
fn tell(parts: &[&str]) {
    if let Some(s) = LINK.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        let l: Vec<String> = parts.iter().map(|p| p.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "\\r")).collect();
        let _ = s.write_all(format!("{}\n", l.join("\t")).as_bytes());
    }
}
pub fn bye(code: i32) -> i32 {
    tell(&["bye", &code.to_string()]);
    code
}
// a program with a page runs in the browser, so there are no lines to stop at here
pub fn page() {
    tell(&["page"]);
}
// puts the editor's debugger in the program, in place of the one in the terminal, and says which lines can be stopped at
pub fn dress(code: String, j: &Joined, path: &Path) -> String {
    if !on() || !crate::DEBUG_MODE.load(std::sync::atomic::Ordering::Relaxed) {
        return code;
    }
    let full = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()).display().to_string().trim_start_matches(r"\\?\").to_string();
    for (i, p) in j.paths.iter().enumerate() {
        tell(&["file", &full(if i == 0 { path } else { p })]);
    }
    let mut runs: BTreeSet<usize> = BTreeSet::new();
    for (i, _) in code.match_indices("dbg_line(") {
        let n: String = code[i + 9..].chars().take_while(|c| c.is_ascii_digit()).collect();
        runs.extend(n.parse::<usize>());
    }
    let table: Vec<String> = j.from.iter().enumerate().map(|(i, (f, l, _))| format!("{}:{}:{}", f, l, runs.contains(&(i + 1)) as u8)).collect();
    tell(&["lines", &table.join(",")]);
    std::env::set_var("LAKEREK_DAP", WORD.lock().unwrap().as_str()); // for the program itself
    code.replacen("fn dbg_line(", "fn terminal_line(", 1)
        .replacen("fn dbg_pause(", "fn terminal_pause(", 1)
        .replacen("STEP.with(|s| s.set(true)); eprintln!(\"Debugging:", "dap_start(); let _ = (\"Debugging:", 1)
        .replacen("fn die(line: usize, msg: String, fix: &str) -> ! {", "fn die(line: usize, msg: String, fix: &str) -> ! {\n    dap_problem(line, &msg, fix);", 1)
        .replacen("impl Show for String {\n    fn show(&self) -> String { self.clone() }", "impl Show for String {\n    fn show(&self) -> String { if DAP_QUOTE.with(|q| q.get()) { format!(\"{:?}\", self) } else { self.clone() } }", 1)
        + &format!("\nconst DAP_MAX: usize = {};\n{}", j.from.len() + 2, include_str!("prelude_debug.rs"))
}

// ---------------------------------------------------------------- `lakerek debugger`

enum News {
    Said(J),
    Gone,
    Here(String, TcpStream),          // the program, or Lakerek itself, is on the line
    Told(String, Vec<String>),        // and says something
    Left(String),
    Out(&'static str, String),        // what the program prints
    Ended(bool),                      // the process is over (true: and there's nothing left to wait for)
}

// a value, read back from how the program shows it
#[derive(Clone, Debug)]
enum Value {
    Number(f64),
    Text(String),
    Yes(bool),
    Nothing,
    Many(String, char, Vec<(String, Value)>), // how it looks, [ or { or (, and what's inside
    Other(String),
}
struct Break {
    joined: usize,
    id: usize,
    when: String,  // only stop when this is true
    count: String, // only stop the 5th time
    log: String,   // don't stop, only say this
    hits: usize,
}
struct Stop {
    thread: usize,
    frames: Vec<usize>, // the line now, then the lines that called it. All in one count, over every file
    text: String,
}
#[derive(Default)]
struct Debugger {
    seq: usize,
    start: Option<J>, // the launch request, until the program is there
    ready: bool,      // did the editor say its breakpoints are in?
    begun: bool,
    entry: bool,
    paged: bool,
    in_terminal: bool,
    plain: bool, // run without debugging
    child: Option<Child>,
    keys: Option<ChildStdin>,
    lakerek: Option<TcpStream>,
    program: Option<TcpStream>,
    files: Vec<PathBuf>,
    lines: Vec<(usize, usize, bool)>, // for every line: its file, its line there, and can we stop at it
    asked: Vec<(PathBuf, Vec<J>)>,    // breakpoints, the way the editor wants them
    breaks: Vec<Break>,
    ids: usize,
    own: Vec<(String, Value)>,
    all: Vec<(String, Value)>,
    stop: Option<Stop>,
    inside: Vec<Vec<(String, Value)>>, // what the arrows in the variables list open
    threads: BTreeSet<usize>,
    code: i32,
    left: bool,  // Lakerek hung up
    ended: bool, // its process is over
    over: bool,  // and the editor knows
    terminal: bool, // can the editor run it in its own terminal?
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
    let mut d = Debugger::default();
    let mut later: VecDeque<News> = VecDeque::new();
    loop {
        let Some(n) = later.pop_front().or_else(|| rx.recv().ok()) else { return 0 };
        match n {
            News::Gone => {
                d.kill();
                return 0;
            }
            News::Said(j) => {
                if d.said(&j, &tx) {
                    return 0;
                }
            }
            News::Out(kind, text) => d.event("output", obj! {"category": kind, "output": text}),
            News::Here(who, s) => {
                let _ = s.set_nodelay(true);
                if who == "program" {
                    d.program = Some(s);
                    d.started();
                } else {
                    d.lakerek = Some(s);
                }
            }
            News::Told(who, l) => {
                if l[0] == "stop" {
                    // what it printed before it stopped comes first
                    std::thread::sleep(Duration::from_millis(15));
                    while let Ok(n) = rx.try_recv() {
                        match n {
                            News::Out(kind, text) => d.event("output", obj! {"category": kind, "output": text}),
                            n => later.push_back(n),
                        }
                    }
                }
                d.told(&who, &l);
            }
            News::Left(who) => {
                if who == "program" {
                    d.program = None;
                    d.stop = None;
                } else {
                    d.left = true;
                    if d.in_terminal || d.ended {
                        d.finish();
                    }
                }
            }
            News::Ended(sure) => {
                d.ended = true;
                if sure || d.left {
                    d.finish();
                } else {
                    // its last words may still be on the way
                    let tx = tx.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(500));
                        let _ = tx.send(News::Ended(true));
                    });
                }
            }
        }
    }
}

fn unmark(s: &str) -> String {
    let mut out = String::new();
    let mut c = s.chars();
    while let Some(x) = c.next() {
        out.push(match x {
            '\\' => match c.next() {
                Some('n') => '\n',
                Some('t') => '\t',
                Some('r') => '\r',
                Some(o) => o,
                None => '\\',
            },
            x => x,
        });
    }
    out
}
// sends on what comes out of a pipe, never cutting a letter in half
fn pass_on(mut from: impl Read + Send + 'static, kind: &'static str, tx: mpsc::Sender<News>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let (mut b, mut left) = ([0u8; 8192], Vec::new());
        while let Ok(n) = from.read(&mut b) {
            if n == 0 {
                break;
            }
            left.extend_from_slice(&b[..n]);
            let good = match std::str::from_utf8(&left) {
                Ok(_) => left.len(),
                Err(e) if e.error_len().is_none() => e.valid_up_to(),
                Err(_) => left.len(),
            };
            let rest = left.split_off(good);
            if !left.is_empty() && tx.send(News::Out(kind, String::from_utf8_lossy(&left).to_string())).is_err() {
                return;
            }
            left = rest;
        }
    })
}

impl Debugger {
    fn send(&mut self, mut j: Vec<(String, J)>) {
        self.seq += 1;
        j.insert(0, ("seq".into(), self.seq.into()));
        rpc::send(&J::Obj(j));
    }
    fn event(&mut self, name: &str, body: J) {
        self.send(vec![("type".into(), "event".into()), ("event".into(), name.into()), ("body".into(), body)]);
    }
    fn answer(&mut self, to: &J, r: Result<J, String>) {
        let mut j = vec![("type".to_string(), J::from("response")), ("request_seq".into(), to.at("seq").clone()), ("command".into(), to.at("command").clone()), ("success".into(), r.is_ok().into())];
        match r {
            Ok(b) => j.push(("body".into(), b)),
            Err(e) => {
                j.push(("message".into(), J::from(&e)));
                j.push(("body".into(), obj! {"error": obj!{"id": 1, "format": e.replace('{', "(").replace('}', ")"), "showUser": true}}));
            }
        }
        self.send(j);
    }
    fn note(&mut self, text: &str) {
        self.event("output", obj! {"category": "console", "output": format!("{}\n", text)});
    }
    fn tell(&mut self, l: &str) {
        if let Some(s) = self.program.as_mut() {
            let _ = s.write_all(format!("{}\n", l).as_bytes());
        }
    }
    fn kill(&mut self) {
        self.tell("stop");
        if let Some(c) = self.child.as_mut() {
            if !matches!(c.try_wait(), Ok(Some(_))) {
                stop_all(c.id());
                let _ = c.kill();
            }
        } else if let Some(s) = self.lakerek.as_mut() {
            let _ = s.write_all(b"stop\n");
        }
    }

    // ---- what the editor asks ----
    fn said(&mut self, j: &J, tx: &mpsc::Sender<News>) -> bool {
        if j.at("type").text() == "response" {
            if j.at("command").text() == "runInTerminal" && j.at("success") == &J::Bool(false) {
                self.fail(format!("I couldn't open a terminal: {}", j.at("message").text()));
            }
            return false;
        }
        let a = j.at("arguments").clone();
        let nothing = || Ok(J::Null);
        let r = match j.at("command").text() {
            "initialize" => {
                self.terminal = a.at("supportsRunInTerminalRequest").yes();
                Ok(obj! {
                    "supportsConfigurationDoneRequest": true, "supportsConditionalBreakpoints": true, "supportsHitConditionalBreakpoints": true, "supportsLogPoints": true,
                    "supportsEvaluateForHovers": true, "supportsTerminateRequest": true, "supportsExceptionInfoRequest": true,
                    "exceptionBreakpointFilters": vec![
                        obj!{"filter": "problems", "label": "Problems that stop the program", "default": true},
                        obj!{"filter": "caught", "label": "Problems that `try` catches", "default": false},
                    ],
                })
            }
            "launch" => {
                self.start = Some(j.clone());
                if let Err(e) = self.launch(&a, tx) {
                    self.fail(e);
                }
                return false;
            }
            "attach" => Err("Lakerek can only debug a program it starts itself. Use \"request\": \"launch\".".into()),
            "setBreakpoints" => {
                let p = PathBuf::from(a.at("source.path").text());
                let key = rpc::same_file(&p);
                self.asked.retain(|x| rpc::same_file(&x.0) != key);
                self.asked.push((p, a.at("breakpoints").list().to_vec()));
                let all = self.set_breaks();
                Ok(obj! {"breakpoints": all.into_iter().filter(|x| x.0 == key).map(|x| x.1).collect::<Vec<_>>()})
            }
            "setExceptionBreakpoints" => {
                let caught = a.at("filters").list().iter().any(|f| f.text() == "caught");
                self.tell(if caught { "catch 1" } else { "catch 0" });
                nothing()
            }
            "configurationDone" => {
                self.ready = true;
                self.answer(j, nothing());
                self.go_first();
                return false;
            }
            "threads" => {
                self.threads.insert(1);
                let all: Vec<J> = self.threads.iter().map(|t| obj! {"id": *t, "name": if *t == 1 { "The program".to_string() } else { format!("Started function {}", t - 1) }}).collect();
                Ok(obj! {"threads": all})
            }
            "stackTrace" => {
                let (from, most) = (a.at("startFrame").num(), a.at("levels").num());
                let all = self.frames(a.at("threadId").num());
                let n = all.len();
                let some: Vec<J> = all.into_iter().skip(from).take(if most == 0 { 200 } else { most }).collect();
                Ok(obj! {"stackFrames": some, "totalFrames": n})
            }
            "scopes" => {
                let mut out = Vec::new();
                if a.at("frameId").num() <= 1 && !self.own.is_empty() {
                    let inside = self.stop.as_ref().and_then(|s| s.frames.first().copied()).and_then(|l| self.block(l)).is_some();
                    let v = self.own.clone();
                    out.push(obj! {"name": if inside { "In this function" } else { "In this loop" }, "presentationHint": "locals", "variablesReference": self.hold(v), "expensive": false});
                }
                let v = self.all.clone();
                out.push(obj! {"name": "Shared", "presentationHint": "globals", "variablesReference": self.hold(v), "expensive": false});
                Ok(obj! {"scopes": out})
            }
            "variables" => {
                let v = self.inside.get(a.at("variablesReference").num().wrapping_sub(1)).cloned().unwrap_or_default();
                let more = v.len().saturating_sub(1000);
                let mut out: Vec<J> = v.into_iter().take(1000).map(|(n, v)| self.shown(&n, &v)).collect();
                if more > 0 {
                    out.push(obj! {"name": "...", "value": format!("and {} more", more), "variablesReference": 0});
                }
                Ok(obj! {"variables": out})
            }
            "evaluate" => self.evaluate(&a),
            "exceptionInfo" => {
                let t = self.stop.as_ref().map(|s| s.text.clone()).unwrap_or_default();
                Ok(obj! {"exceptionId": "Problem", "description": t, "breakMode": "unhandled"})
            }
            "continue" => {
                self.go("run");
                Ok(obj! {"allThreadsContinued": true})
            }
            "next" => { self.go("over"); nothing() }
            "stepIn" => { self.go("in"); nothing() }
            "stepOut" => { self.go("out"); nothing() }
            "pause" => { self.tell("pause"); nothing() }
            "terminate" => {
                self.answer(j, nothing());
                self.kill();
                return false;
            }
            "disconnect" => {
                self.kill();
                self.answer(j, nothing());
                return true;
            }
            "source" => Err("I can't show that file.".into()),
            c => Err(format!("Lakerek doesn't know how to do {} yet.", c)),
        };
        self.answer(j, r);
        false
    }

    fn launch(&mut self, a: &J, tx: &mpsc::Sender<News>) -> Result<(), String> {
        let file = PathBuf::from(a.at("program").text());
        if !file.is_file() {
            return Err(if a.at("program").text().is_empty() { "Say which program to run, like:  \"program\": \"game.lak\"".into() } else { format!("I can't find the file {}.", file.display()) });
        }
        self.entry = a.at("stopOnEntry").yes();
        self.plain = a.at("noDebug").yes();
        let kind = a.at("console").text();
        self.in_terminal = self.terminal && matches!(kind, "integratedTerminal" | "externalTerminal");
        let me = std::env::current_exe().map_err(|e| e.to_string())?;
        let l = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("I couldn't open a line to the program: {}", e))?;
        let port = l.local_addr().map_err(|e| e.to_string())?.port();
        // a word only our own program knows, so nothing else on this computer can join in
        let word = {
            use std::hash::{BuildHasher, Hasher};
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u32(std::process::id());
            format!("{:016x}", h.finish())
        };
        let (t, w) = (tx.clone(), word.clone());
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let (t, w) = (t.clone(), w.clone());
                std::thread::spawn(move || {
                    let Ok(out) = s.try_clone() else { return };
                    let mut from = std::io::BufReader::new(s).lines().map_while(Result::ok);
                    let first = from.next().unwrap_or_default();
                    let Some(who) = first.strip_prefix(&format!("hello\t{}\t", w)).map(String::from) else { return };
                    let _ = t.send(News::Here(who.clone(), out));
                    for l in from {
                        let _ = t.send(News::Told(who.clone(), l.split('\t').map(unmark).collect()));
                    }
                    let _ = t.send(News::Left(who));
                });
            }
        });
        // `run` is quicker, but a terminal's program can only be stopped with the debugger in it
        let how = if self.plain && !self.in_terminal { "run" } else { "debug" };
        let mut args = vec![how.to_string(), file.display().to_string()];
        args.extend(a.at("args").list().iter().map(|x| x.text().to_string()));
        let dir = Some(PathBuf::from(a.at("cwd").text())).filter(|d| d.is_dir()).or_else(|| file.parent().map(|p| p.to_path_buf())).unwrap_or_default();
        let mut more: Vec<(String, String)> = if let J::Obj(v) = a.at("env") { v.iter().map(|(k, v)| (k.clone(), v.text().to_string())).collect() } else { vec![] };
        more.push(("LAKEREK_DAP".into(), format!("{}:{}", port, word)));
        if self.in_terminal {
            let mut all = vec![J::from(me.display().to_string())];
            all.extend(args.iter().map(J::from));
            let what = obj! {"kind": if kind == "externalTerminal" { "external" } else { "integrated" }, "title": "Lakerek", "cwd": dir.display().to_string(), "args": all, "env": J::Obj(more.into_iter().map(|(k, v)| (k, J::Str(v))).collect())};
            self.send(vec![("type".into(), "request".into()), ("command".into(), "runInTerminal".into()), ("arguments".into(), what)]);
            return Ok(());
        }
        let mut c = Command::new(me);
        c.args(&args).current_dir(&dir).envs(more).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        rpc::quiet(&mut c);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            c.process_group(0);
        }
        let mut p = c.spawn().map_err(|e| format!("I couldn't start the program: {}", e))?;
        self.keys = p.stdin.take();
        let outs: Vec<_> = [p.stdout.take().map(|o| pass_on(o, "stdout", tx.clone())), p.stderr.take().map(|o| pass_on(o, "stderr", tx.clone()))].into_iter().flatten().collect();
        self.child = Some(p);
        let t = tx.clone();
        std::thread::spawn(move || {
            outs.into_iter().for_each(|o| drop(o.join()));
            let _ = t.send(News::Ended(false));
        });
        if self.plain {
            self.started();
        }
        Ok(())
    }
    // the program is there (or it doesn't need us): the editor can send its breakpoints
    fn started(&mut self) {
        if let Some(s) = self.start.take() {
            self.answer(&s, Ok(J::Null));
            self.event("initialized", J::Obj(vec![]));
        }
        self.go_first();
    }
    fn go_first(&mut self) {
        if self.begun || !self.ready || self.program.is_none() {
            return;
        }
        self.begun = true;
        self.set_breaks();
        let entry = self.entry && !self.plain;
        self.tell(if entry { "go in" } else { "go run" });
    }
    fn fail(&mut self, why: String) {
        if let Some(s) = self.start.take() {
            self.answer(&s, Err(why));
        }
        self.over = true;
        self.event("terminated", J::Obj(vec![]));
    }
    fn finish(&mut self) {
        if let Some(c) = self.child.as_mut() {
            if let Ok(s) = c.wait() {
                self.code = s.code().unwrap_or(1);
            }
        }
        if self.over {
            return;
        }
        if let Some(s) = &self.start {
            // it never got as far as running
            let name = PathBuf::from(s.at("arguments.program").text()).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let place = if self.in_terminal { "terminal" } else { "debug console" };
            return self.fail(format!("{} can't run yet. Look in the {} to see why.", name, place));
        }
        self.over = true;
        let code = self.code;
        self.event("exited", obj! {"exitCode": code});
        self.event("terminated", J::Obj(vec![]));
    }
    fn go(&mut self, how: &str) {
        if self.stop.take().is_some() {
            self.inside.clear();
            self.own.clear();
            self.all.clear();
            self.tell(&format!("go {}", how));
        }
    }

    // ---- breakpoints ----
    fn set_breaks(&mut self) -> Vec<(String, J)> {
        let old: Vec<(usize, usize)> = self.breaks.drain(..).map(|b| (b.joined, b.hits)).collect();
        let mut out = Vec::new();
        for (p, list) in self.asked.clone() {
            let key = rpc::same_file(&p);
            let text: Vec<String> = crate::read_code(&p).unwrap_or_default().lines().map(String::from).collect();
            let file = self.files.iter().position(|f| rpc::same_file(f) == key);
            for b in list {
                self.ids += 1;
                let line = b.at("line").num();
                let mut say = |good: bool, line: usize, why: &str| out.push((key.clone(), if why.is_empty() { obj! {"id": self.ids, "verified": good, "line": line} } else { obj! {"id": self.ids, "verified": good, "line": line, "message": why} }));
                if self.lines.is_empty() {
                    say(self.paged, line, if self.paged { "" } else { "The program isn't running yet." });
                    continue;
                }
                let Some(file) = file else {
                    say(false, line, "This program doesn't use this file.");
                    continue;
                };
                // a note, an empty line or an `end if` never runs, so the stop goes to the next line that does
                let mut at = line;
                while text.get(at.wrapping_sub(1)).map_or(false, |l| idle(l)) {
                    at += 1;
                }
                let Some(joined) = self.lines.iter().position(|l| l.0 == file && l.1 == at && l.2) else {
                    say(false, line, if at > text.len() { "Nothing runs after this line." } else if text[at - 1].trim().to_lowercase().starts_with("end ") { "Nothing happens on this line." } else { "This line never runs, because nothing uses it." });
                    continue;
                };
                say(true, at, "");
                let joined = joined + 1;
                let hits = old.iter().find(|x| x.0 == joined).map_or(0, |x| x.1);
                self.breaks.push(Break { joined, id: self.ids, when: b.at("condition").text().into(), count: b.at("hitCondition").text().into(), log: b.at("logMessage").text().into(), hits });
            }
        }
        let all = if self.plain { String::new() } else { self.breaks.iter().map(|b| b.joined.to_string()).collect::<Vec<_>>().join(",") };
        self.tell(&format!("breaks {}", all));
        out
    }

    // ---- what the program says ----
    fn told(&mut self, who: &str, l: &[String]) {
        let part = |i: usize| l.get(i).cloned().unwrap_or_default();
        match (who, l[0].as_str()) {
            ("lakerek", "file") => self.files.push(PathBuf::from(part(1))),
            ("lakerek", "lines") => {
                self.lines = part(1).split(',').map(|x| { let mut p = x.split(':').map(|n| n.parse().unwrap_or(0)); (p.next().unwrap_or(0), p.next().unwrap_or(0), p.next() == Some(1usize)) }).collect();
            }
            ("lakerek", "page") => {
                self.paged = true;
                if !self.plain {
                    self.note("This program makes a page, and pages run in the browser. So it runs without stopping at your breakpoints. Put `pause` on a line to stop there.");
                }
                self.started();
            }
            ("lakerek", "bye") => self.code = part(1).parse().unwrap_or(0),
            ("program", "own") => self.own.push((crate::no_marks(&part(1)), value(&part(2)))),
            ("program", "all") => self.all.push((crate::no_marks(&part(1)), value(&part(2)))),
            ("program", "stop") => {
                let (thread, line) = (part(1).parse().unwrap_or(1), part(2).parse().unwrap_or(0));
                let mut frames: Vec<usize> = part(5).split(',').filter_map(|n| n.parse().ok()).collect();
                frames.push(line);
                // inside one of Lakerek's own words, the line to show is the one that used it
                frames.retain(|l| *l > 0 && *l <= self.lines.len());
                frames.reverse();
                self.threads.insert(thread);
                let (mut why, text) = (part(3), part(4));
                self.stop = Some(Stop { thread, frames, text: text.clone() });
                let mut hit = Vec::new();
                if why == "breakpoint" {
                    match self.really(line) {
                        Some(ids) => hit = ids,
                        None if text == "step" => why = "step".into(),
                        None => {
                            (self.stop, self.own, self.all) = (None, vec![], vec![]);
                            return self.tell("go on");
                        }
                    }
                }
                let first = std::mem::take(&mut self.entry);
                let mut e = vec![
                    ("reason".to_string(), J::from(match why.as_str() { "problem" | "caught" => "exception", "step" if first => "entry", w => w })),
                    ("threadId".into(), thread.into()),
                    ("allThreadsStopped".into(), true.into()),
                ];
                match why.as_str() {
                    "problem" | "caught" => e.extend([("description".to_string(), J::from("Stopped at a problem")), ("text".into(), text.into())]),
                    "pause" => e.push(("description".into(), if text == "line" { "Stopped at `pause`" } else { "Paused" }.into())),
                    "breakpoint" => e.push(("hitBreakpointIds".into(), J::List(hit.into_iter().map(J::from).collect()))),
                    _ => {}
                }
                self.inside.clear();
                self.event("stopped", J::Obj(e));
            }
            _ => {}
        }
    }
    // is it really time to stop at this breakpoint? (its condition, its count, and is it only there to say something?)
    fn really(&mut self, line: usize) -> Option<Vec<usize>> {
        let mut ids = Vec::new();
        for i in 0..self.breaks.len() {
            let b = &self.breaks[i];
            if b.joined != line {
                continue;
            }
            let (when, count, log, id) = (b.when.clone(), b.count.clone(), b.log.clone(), b.id);
            if !when.trim().is_empty() {
                match self.work_out(&when) {
                    Ok(Value::Yes(false)) => continue,
                    Ok(Value::Yes(true)) => {}
                    Ok(_) => self.note(&format!("The breakpoint's condition `{}` isn't true or false, so I stopped.", when)),
                    Err(e) => self.note(&format!("I couldn't work out the breakpoint's condition `{}`: {}", when, e)),
                }
            }
            self.breaks[i].hits += 1;
            let n = self.breaks[i].hits;
            let c = count.trim();
            let num = c.trim_start_matches(['>', '=', '%', '<', ' ']).parse::<usize>().unwrap_or(0);
            let yes = match c.trim_end_matches(|x: char| x.is_ascii_digit()).trim() {
                _ if num == 0 => true,
                ">" => n > num,
                ">=" => n >= num,
                "%" => n % num == 0,
                "<" => n < num,
                "<=" => n <= num,
                _ => n == num,
            };
            if !yes {
                continue;
            }
            if !log.is_empty() {
                let mut say = String::new();
                let mut rest = log.as_str();
                while let Some((a, b)) = rest.split_once('{') {
                    say.push_str(a);
                    let Some((e, b)) = b.split_once('}') else { rest = ""; break };
                    say.push_str(&match self.work_out(e) { Ok(Value::Text(t)) => t, Ok(v) => look(&v), Err(e) => format!("({})", e) });
                    rest = b;
                }
                say.push_str(rest);
                self.note(&say);
                continue;
            }
            ids.push(id);
        }
        if ids.is_empty() { None } else { Some(ids) }
    }

    // ---- where it is ----
    // the function a line is in
    fn block(&self, joined: usize) -> Option<String> {
        let &(f, line, _) = self.lines.get(joined.wrapping_sub(1))?;
        let text = crate::read_code(self.files.get(f)?)?;
        crate::lsp::block_name(&text, line.wrapping_sub(1))
    }
    fn frames(&self, thread: usize) -> Vec<J> {
        let Some(s) = self.stop.as_ref().filter(|s| s.thread == thread) else { return vec![] };
        let mut out = Vec::new();
        for (i, l) in s.frames.iter().enumerate() {
            let &(f, line, _) = &self.lines[l - 1];
            let p = &self.files[f.min(self.files.len() - 1)];
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            out.push(obj! {"id": i + 1, "name": self.block(*l).unwrap_or("The program".into()), "line": line, "column": 1, "source": obj!{"name": name, "path": p.display().to_string()}});
        }
        out
    }

    // ---- what the variables hold ----
    fn hold(&mut self, v: Vec<(String, Value)>) -> usize {
        self.inside.push(v);
        self.inside.len()
    }
    fn shown(&mut self, name: &str, v: &Value) -> J {
        let inside = if let Value::Many(_, _, k) = v { if k.is_empty() { 0 } else { self.hold(k.clone()) } } else { 0 };
        obj! {"name": name, "value": look(v), "type": kind(v), "variablesReference": inside}
    }
    fn evaluate(&mut self, a: &J) -> Result<J, String> {
        let e = a.at("expression").text().to_string();
        let typed = matches!(a.at("context").text(), "repl" | "");
        if self.stop.is_none() {
            if !typed {
                return Err("The program is running.".into());
            }
            if let Some(k) = self.keys.as_mut() {
                // the program is waiting for an answer: this is it
                k.write_all(format!("{}\n", e).as_bytes()).and_then(|_| k.flush()).map_err(|_| "The program isn't there any more.".to_string())?;
                return Ok(obj! {"result": "", "variablesReference": 0});
            }
            return Err("The program is running. Type answers in the terminal it runs in.".into());
        }
        let v = self.work_out(&e)?;
        let j = self.shown("", &v);
        Ok(obj! {"result": j.at("value").clone(), "type": j.at("type").clone(), "variablesReference": j.at("variablesReference").clone()})
    }
    fn work_out(&self, e: &str) -> Result<Value, String> {
        let c: Vec<char> = e.trim().chars().collect();
        let mut s = Sum { c: &c, i: 0, look: &|n| self.own.iter().chain(&self.all).find(|x| x.0 == n).map(|x| x.1.clone()) };
        let v = s.either()?;
        s.gap();
        if s.i < c.len() {
            return Err(format!("I can only work out names and sums here, like  score > 10  or  hero.health + 1. I don't understand `{}`.", c[s.i..].iter().collect::<String>()));
        }
        Ok(v)
    }
}
// lines where nothing happens
fn idle(l: &str) -> bool {
    let t = l.trim().to_lowercase();
    let w = t.split(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or("");
    t.is_empty() || t.starts_with('#') || w == "otherwise" || w == "end" && !["function", "test", "when"].iter().any(|k| t.ends_with(k)) || t == "else" || t == "try" || t == "if it fails" || w == "is" && !t.contains(',') || matches!(w, "function" | "thing" | "remember" | "import" | "choices") && !t.split_once('=').map_or(false, |x| !x.1.trim().is_empty() && w != "choices" && w != "thing")
}

fn kind(v: &Value) -> String {
    match v {
        Value::Number(_) => "a number".into(),
        Value::Text(_) => "text".into(),
        Value::Yes(_) => "true or false".into(),
        Value::Nothing => "nothing".into(),
        Value::Many(_, '[', k) => format!("a list of {}", k.len()),
        Value::Many(_, '{', _) => "a dictionary".into(),
        Value::Many(s, _, _) => format!("a {}", s.split('(').next().unwrap_or("thing")),
        Value::Other(_) => String::new(),
    }
}
fn look(v: &Value) -> String {
    let s = match v {
        Value::Number(n) => format!("{}", n),
        Value::Text(t) => format!("\"{}\"", t.replace('\n', "\\n")),
        Value::Yes(b) => b.to_string(),
        Value::Nothing => "nothing".into(),
        Value::Many(s, _, _) | Value::Other(s) => s.clone(),
    };
    if s.chars().count() > 2000 { s.chars().take(2000).collect::<String>() + "..." } else { s }
}
// ["Bo", "Al"]     player(name: "Sam", health: 10)     {Sam: 5}
fn value(s: &str) -> Value {
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    match read_value(&c, &mut i, 0) {
        Some(v) if i == c.len() => v,
        _ => Value::Other(s.to_string()),
    }
}
fn read_value(c: &[char], i: &mut usize, deep: usize) -> Option<Value> {
    let from = *i;
    if deep > 100 {
        return None;
    }
    if *c.get(from)? == '"' {
        *i += 1;
        let mut t = String::new();
        loop {
            let x = *c.get(*i)?;
            *i += 1;
            match x {
                '"' => return Some(Value::Text(t)),
                '\\' => {
                    let e = *c.get(*i)?;
                    *i += 1;
                    match e {
                        'n' => t.push('\n'),
                        't' => t.push('\t'),
                        'r' => t.push('\r'),
                        '0' => t.push('\0'),
                        'u' => {
                            let z = (*i..c.len()).find(|k| c[*k] == '}')?;
                            t.push(u32::from_str_radix(&c[*i + 1..z].iter().collect::<String>(), 16).ok().and_then(char::from_u32).unwrap_or('?'));
                            *i = z + 1;
                        }
                        e => t.push(e),
                    }
                }
                x => t.push(x),
            }
        }
    }
    let mut k = from;
    while c.get(k).map_or(false, |x| x.is_alphanumeric() || matches!(x, '_' | '.' | '-' | '+')) {
        k += 1;
    }
    let word: String = c[from..k].iter().collect();
    if let Some(open) = c.get(k).copied().filter(|x| (*x == '(' && k > from) || (matches!(x, '[' | '{') && k == from)) {
        let end = match open { '(' => ')', '[' => ']', _ => '}' };
        *i = k + 1;
        let mut kids = Vec::new();
        loop {
            if *c.get(*i)? == end {
                *i += 1;
                break;
            }
            if !kids.is_empty() {
                if c.get(*i..*i + 2)? != [',', ' '] {
                    return None;
                }
                *i += 2;
            }
            let name = if open == '[' {
                format!("[{}]", kids.len() + 1)
            } else {
                let z = (*i..c.len().saturating_sub(1)).find(|z| c[*z] == ':' && c[*z + 1] == ' ')?;
                let n = c[*i..z].iter().collect::<String>();
                *i = z + 2;
                n.trim_matches('"').to_string()
            };
            kids.push((name, read_value(c, i, deep + 1)?));
        }
        return Some(Value::Many(c[from..*i].iter().collect(), open, kids));
    }
    *i = k;
    match word.as_str() {
        "" => None,
        "true" | "yes" => Some(Value::Yes(true)),
        "false" | "no" => Some(Value::Yes(false)),
        "nothing" => Some(Value::Nothing),
        w => Some(w.parse().map_or_else(|_| Value::Other(w.to_string()), Value::Number)),
    }
}

// ---- small sums:  score > 10 and name = "Sam"     hero.health + 1     names[2] ----
struct Sum<'a> {
    c: &'a [char],
    i: usize,
    look: &'a dyn Fn(&str) -> Option<Value>,
}
impl Sum<'_> {
    fn gap(&mut self) {
        while self.c.get(self.i).map_or(false, |x| x.is_whitespace()) {
            self.i += 1;
        }
    }
    fn word(&mut self, w: &str) -> bool {
        self.gap();
        let n = w.chars().count();
        let same = self.c.get(self.i..self.i + n).map_or(false, |x| x.iter().collect::<String>().eq_ignore_ascii_case(w));
        let ends = !w.ends_with(|x: char| x.is_alphanumeric()) || !self.c.get(self.i + n).map_or(false, |x| x.is_alphanumeric() || *x == '_');
        if same && ends {
            self.i += n;
        }
        same && ends
    }
    fn yes(v: Value) -> Result<bool, String> {
        if let Value::Yes(b) = v { Ok(b) } else { Err(format!("`{}` isn't true or false.", look(&v))) }
    }
    fn either(&mut self) -> Result<Value, String> {
        let mut v = self.both()?;
        while self.word("or") {
            let b = self.both()?;
            v = Value::Yes(Self::yes(v)? | Self::yes(b)?);
        }
        Ok(v)
    }
    fn both(&mut self) -> Result<Value, String> {
        let mut v = self.compare()?;
        while self.word("and") {
            let b = self.compare()?;
            v = Value::Yes(Self::yes(v)? & Self::yes(b)?);
        }
        Ok(v)
    }
    fn compare(&mut self) -> Result<Value, String> {
        if self.word("not") {
            let v = self.compare()?;
            return Ok(Value::Yes(!Self::yes(v)?));
        }
        let a = self.add()?;
        let Some(how) = ["<=", ">=", "!=", "==", "is not", "is", "=", "<", ">"].into_iter().find(|w| self.word(w)) else { return Ok(a) };
        let b = self.add()?;
        let same = match (&a, &b) {
            (Value::Number(x), Value::Number(y)) => x == y,
            (Value::Text(x), Value::Text(y)) => x == y,
            (Value::Yes(x), Value::Yes(y)) => x == y,
            (Value::Nothing, Value::Nothing) => true,
            _ => look(&a) == look(&b),
        };
        let order = match (&a, &b) {
            (Value::Number(x), Value::Number(y)) => x.partial_cmp(y),
            (Value::Text(x), Value::Text(y)) => Some(x.cmp(y)),
            _ if how.starts_with(['<', '>']) => return Err(format!("I can't say which is bigger, `{}` or `{}`.", look(&a), look(&b))),
            _ => None,
        };
        use std::cmp::Ordering::*;
        Ok(Value::Yes(match how {
            "=" | "==" | "is" => same,
            "!=" | "is not" => !same,
            "<" => order == Some(Less),
            ">" => order == Some(Greater),
            "<=" => matches!(order, Some(Less | Equal)),
            _ => matches!(order, Some(Greater | Equal)),
        }))
    }
    fn add(&mut self) -> Result<Value, String> {
        let mut a = self.times()?;
        loop {
            let plus = if self.word("+") { true } else if self.word("-") { false } else { return Ok(a) };
            let b = self.times()?;
            a = match (a, b) {
                (Value::Number(x), Value::Number(y)) => Value::Number(if plus { x + y } else { x - y }),
                (Value::Text(x), Value::Text(y)) if plus => Value::Text(x + &y),
                (a, b) => return Err(format!("I can't work out `{}` and `{}` together.", look(&a), look(&b))),
            };
        }
    }
    fn times(&mut self) -> Result<Value, String> {
        let mut a = self.one()?;
        loop {
            let how = if self.word("*") { '*' } else if self.word("/") { '/' } else if self.word("%") { '%' } else { return Ok(a) };
            a = match (a, self.one()?) {
                (Value::Number(x), Value::Number(y)) => Value::Number(match how { '*' => x * y, '/' => x / y, _ => x % y }),
                (a, b) => return Err(format!("I can't work out `{}` and `{}` together.", look(&a), look(&b))),
            };
        }
    }
    fn one(&mut self) -> Result<Value, String> {
        self.gap();
        let Some(&ch) = self.c.get(self.i) else { return Err("something is missing at the end.".into()) };
        let from = self.i;
        let mut v = if ch == '(' {
            self.i += 1;
            let v = self.either()?;
            if !self.word(")") {
                return Err("a `(` is never closed.".into());
            }
            v
        } else if ch == '-' {
            self.i += 1;
            match self.one()? {
                Value::Number(n) => Value::Number(-n),
                v => return Err(format!("`{}` isn't a number.", look(&v))),
            }
        } else if ch == '"' || ch == '\'' {
            let z = (from + 1..self.c.len()).find(|k| self.c[*k] == ch).ok_or("some text never ends.")?;
            self.i = z + 1;
            Value::Text(self.c[from + 1..z].iter().collect())
        } else if ch.is_ascii_digit() {
            while self.c.get(self.i).map_or(false, |x| x.is_ascii_digit() || *x == '_' || *x == '.' && self.c.get(self.i + 1).map_or(false, |y| y.is_ascii_digit())) {
                self.i += 1;
            }
            Value::Number(self.c[from..self.i].iter().filter(|x| **x != '_').collect::<String>().parse().map_err(|_| "that isn't a number I can read.")?)
        } else if ch.is_alphabetic() || ch == '_' {
            let w = self.name();
            match (self.look)(&w) {
                Some(v) => v,
                None => match w.as_str() {
                    "true" | "yes" => Value::Yes(true),
                    "false" | "no" => Value::Yes(false),
                    "nothing" => Value::Nothing,
                    "length" if self.word("(") => {
                        let v = self.either()?;
                        self.word(")");
                        match v {
                            Value::Text(t) => Value::Number(t.chars().count() as f64),
                            Value::Many(_, _, k) => Value::Number(k.len() as f64),
                            v => return Err(format!("`{}` has no length.", look(&v))),
                        }
                    }
                    _ => return Err(format!("There's no `{}` here.", w)),
                },
            }
        } else {
            return Err(format!("I don't understand `{}` here.", ch));
        };
        // hero.health     names[2]     ages["Sam"]
        loop {
            let key = if self.c.get(self.i) == Some(&'.') {
                self.i += 1;
                self.name()
            } else if self.c.get(self.i) == Some(&'[') {
                self.i += 1;
                let k = self.either()?;
                if !self.word("]") {
                    return Err("a `[` is never closed.".into());
                }
                match k {
                    Value::Text(t) => t,
                    k => format!("[{}]", look(&k)),
                }
            } else {
                return Ok(v);
            };
            v = match v {
                Value::Many(s, _, kids) => match kids.into_iter().find(|k| k.0 == key || k.0.to_lowercase() == key) {
                    Some(k) => k.1,
                    None => return Err(format!("There's no {} in `{}`.", key, s)),
                },
                v => return Err(format!("`{}` has nothing inside it.", look(&v))),
            };
        }
    }
    fn name(&mut self) -> String {
        let from = self.i;
        while self.c.get(self.i).map_or(false, |x| x.is_alphanumeric() || *x == '_') {
            self.i += 1;
        }
        self.c[from..self.i].iter().collect::<String>().to_lowercase()
    }
}
