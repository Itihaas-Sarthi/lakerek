// ---- the debugger in an editor. Only in programs started by `lakerek debugger`, in place of the one in the terminal ----
// Every line calls dbg_line first. It stops there when the editor asked for that, and waits until the editor says go.
static DAP_BREAKS: [std::sync::atomic::AtomicBool; DAP_MAX] = { const NO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false); [NO; DAP_MAX] };
static DAP_PAUSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static DAP_CATCH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false); // stop at problems that `try` catches too
static DAP_STEP: [std::sync::atomic::AtomicUsize; 3] = [std::sync::atomic::AtomicUsize::new(0), std::sync::atomic::AtomicUsize::new(0), std::sync::atomic::AtomicUsize::new(0)]; // how (0 run, 1 in, 2 over, 3 out), how many calls deep, which thread
static DAP_OUT: std::sync::Mutex<Option<std::net::TcpStream>> = std::sync::Mutex::new(None);
static DAP_GO: std::sync::Mutex<Option<std::sync::mpsc::Receiver<String>>> = std::sync::Mutex::new(None);
static DAP_THREADS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
type DapVars = Vec<(&'static str, String)>;
thread_local! {
    static DAP_ME: usize = DAP_THREADS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    static DAP_AT: Cell<(usize, usize, usize)> = const { Cell::new((0, 0, 0)) }; // the last line, how deep, and which piece of the line
    static DAP_G: Cell<*const G> = const { Cell::new(std::ptr::null()) };
    static DAP_QUOTE: Cell<bool> = const { Cell::new(false) }; // texts inside lists get their quote marks, so the editor can tell them apart
    static DAP_KEPT: RefCell<(usize, usize, DapVars)> = const { RefCell::new((0, 0, Vec::new())) }; // this function's variables a moment ago
    static DAP_COST: Cell<(std::time::Duration, Option<std::time::Instant>)> = const { Cell::new((std::time::Duration::ZERO, None)) };
}
fn dap_say(parts: &[&str]) {
    let l: Vec<String> = parts.iter().map(|p| p.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "\\r")).collect();
    if let Some(s) = DAP_OUT.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        let _ = s.write_all(format!("{}\n", l.join("\t")).as_bytes());
    }
}
fn dap_start() {
    let Ok(v) = std::env::var("LAKEREK_DAP") else { return };
    std::env::remove_var("LAKEREK_DAP");
    let (port, word) = v.split_once(':').unwrap_or(("", ""));
    let Ok(s) = std::net::TcpStream::connect(("127.0.0.1", port.parse::<u16>().unwrap_or(0))) else { return };
    let _ = s.set_nodelay(true);
    let Ok(from) = s.try_clone() else { return };
    *DAP_OUT.lock().unwrap() = Some(s);
    let (tx, rx) = std::sync::mpsc::channel();
    *DAP_GO.lock().unwrap() = Some(rx);
    dap_say(&["hello", word, "program"]);
    let me = DAP_ME.with(|m| *m);
    std::thread::spawn(move || {
        use std::sync::atomic::Ordering::Relaxed;
        for l in std::io::BufReader::new(from).lines() {
            let Ok(l) = l else { break };
            let (what, rest) = l.split_once(' ').unwrap_or((&l, ""));
            match what {
                "breaks" => {
                    DAP_BREAKS.iter().for_each(|b| b.store(false, Relaxed));
                    rest.split(',').filter_map(|n| n.parse::<usize>().ok()).filter_map(|n| DAP_BREAKS.get(n)).for_each(|b| b.store(true, Relaxed));
                }
                "pause" => DAP_PAUSE.store(true, Relaxed),
                "catch" => DAP_CATCH.store(rest == "1", Relaxed),
                "stop" => break,
                _ => { let _ = tx.send(l); }
            }
        }
        // the editor stopped the program, or it went away
        std::process::exit(1);
    });
    dap_wait(me, 0);
}
// waits for the editor to say how to go on
fn dap_wait(me: usize, depth: usize) {
    use std::sync::atomic::Ordering::Relaxed;
    let go = DAP_GO.lock().unwrap_or_else(|e| e.into_inner());
    let Some(rx) = go.as_ref() else { return };
    let how = match rx.recv().unwrap_or_default().as_str() {
        "go in" => 1,
        "go over" => 2,
        "go out" => 3,
        "go on" => return, // the same way as before
        _ => 0,
    };
    DAP_STEP[1].store(depth, Relaxed);
    DAP_STEP[2].store(me, Relaxed);
    DAP_STEP[0].store(how, Relaxed);
}
fn dap_quoted<T>(f: impl FnOnce() -> T) -> T {
    let was = DAP_QUOTE.with(|q| q.replace(true));
    let v = f();
    DAP_QUOTE.with(|q| q.set(was));
    v
}
static DAP_TALK: std::sync::Mutex<()> = std::sync::Mutex::new(()); // one stop at a time
fn dap_stop(line: usize, depth: usize, why: &str, text: &str, own: DapVars, all: DapVars) {
    flush_out();
    let _one = DAP_TALK.lock().unwrap_or_else(|e| e.into_inner());
    let me = DAP_ME.with(|m| *m);
    for (k, vars) in [("own", own), ("all", all)] {
        for (n, v) in vars { dap_say(&[k, n, &v]); }
    }
    let calls = calls_here().all().iter().map(|l| l.to_string()).collect::<Vec<_>>().join(",");
    dap_say(&["stop", &me.to_string(), &line.to_string(), why, text, &calls]);
    dap_wait(me, depth);
}
#[track_caller]
fn dbg_line(line: usize, g: &G, locals: &dyn Fn() -> DapVars) {
    use std::sync::atomic::Ordering::Relaxed;
    let depth = calls_here().many();
    let piece = std::panic::Location::caller().line() as usize;
    let was = DAP_AT.with(|a| a.replace((line, depth, piece)));
    DAP_G.with(|p| p.set(g));
    dap_keep(line, depth, locals);
    // the second half of a line, like the print in  if x, print(y)   isn't a new place to stop
    if was.0 == line && was.1 == depth && piece > was.2 { return; }
    let deep = DAP_STEP[1].load(Relaxed);
    let step = match DAP_STEP[0].load(Relaxed) {
        0 => false,
        1 => true,
        how => DAP_STEP[2].load(Relaxed) == DAP_ME.with(|m| *m) && if how == 2 { depth <= deep } else { depth < deep },
    };
    let why = if DAP_BREAKS.get(line).map_or(false, |b| b.load(Relaxed)) { "breakpoint" } else if step { "step" } else if DAP_PAUSE.load(Relaxed) { "pause" } else { return };
    DAP_PAUSE.store(false, Relaxed);
    let (own, all) = dap_quoted(|| (locals(), dump_globals(g)));
    dap_stop(line, depth, why, if step { "step" } else { "" }, own, all);
}
// a line that says  pause
fn dbg_pause(line: usize, g: &G, locals: &dyn Fn() -> DapVars) {
    let depth = calls_here().many();
    let (own, all) = dap_quoted(|| (locals(), dump_globals(g)));
    dap_stop(line, depth, "pause", "line", own, all);
}
// this function's variables are kept for when there's a problem. It never takes more than a fifth of the program's time
fn dap_keep(line: usize, depth: usize, locals: &dyn Fn() -> DapVars) {
    let now = std::time::Instant::now();
    let (spent, began) = DAP_COST.with(|c| c.get());
    let began = began.unwrap_or(now);
    if spent * 5 > now - began { return; }
    let l = dap_quoted(|| locals());
    DAP_KEPT.with(|k| *k.borrow_mut() = (line, depth, l));
    DAP_COST.with(|c| c.set((spent + now.elapsed(), Some(began))));
}
// the program is about to stop with a problem: show where, before it ends
fn dap_problem(line: usize, msg: &str, fix: &str) {
    let caught = TRY_DEPTH.with(|d| d.get()) > 0;
    if caught && !DAP_CATCH.load(std::sync::atomic::Ordering::Relaxed) || DAP_OUT.lock().map_or(true, |o| o.is_none()) { return; }
    let depth = calls_here().many();
    let at = DAP_AT.with(|a| a.get());
    let own = DAP_KEPT.with(|k| { let k = k.borrow(); if k.0 == at.0 && k.1 == at.1 { k.2.clone() } else { Vec::new() } });
    let g = DAP_G.with(|p| p.get());
    // a list that's being changed right now can't be shown, and that's fine
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let all = if g.is_null() { Vec::new() } else { std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| dap_quoted(|| dump_globals(unsafe { &*g })))).unwrap_or_default() };
    std::panic::set_hook(hook);
    DAP_QUOTE.with(|q| q.set(false));
    let text = if fix.is_empty() { msg.to_string() } else { format!("{}\nWhat to do: {}", msg, fix) };
    dap_stop(line, depth, if caught { "caught" } else { "problem" }, &text, own, all);
}
