
// ---- saved best = 0: a variable that's still there the next time, in a file beside the program ----
struct KeptAll {
    all: Vec<(String, String)>, // everything in the file: name, JSON
    on: Vec<(String, Option<String>)>, // the ones this program has started using, and for one that didn't fit: what it started as
    broken: bool,               // the file can't be written, and it's been said
}
static KEPT: std::sync::Mutex<Option<KeptAll>> = std::sync::Mutex::new(None);
thread_local! {
    static KEEP_G: Cell<*const G> = Cell::new(std::ptr::null());
    static KEEP_WHEN: Cell<Option<std::time::Instant>> = Cell::new(None);
}
fn kept_file() -> Result<Vec<(String, String)>, String> {
    let s = std::fs::read(KEEP_FILE).map(|b| String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string()).unwrap_or_default();
    if s.trim().is_empty() {
        return Ok(Vec::new());
    }
    match jparse(&s) {
        Some(J::Obj(v)) => Ok(v.into_iter().map(|(k, j)| (k, j.text())).collect()),
        _ => Err(format!("I couldn't read what was saved in {}: it was changed by hand, or only part of it is there.", KEEP_FILE)),
    }
}
// what it was when the program last ran, if there is one and it still fits
fn kept<T: Take + Js>(name: &str, place: &mut T, line: usize) {
    let mut k = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if k.is_none() {
        match kept_file() {
            Ok(all) => *k = Some(KeptAll { all, on: Vec::new(), broken: false }),
            Err(m) => {
                drop(k);
                die(line, m, "fix the file, or delete it to start fresh.")
            }
        }
    }
    let k = k.as_mut().unwrap();
    k.on.push((name.to_string(), None));
    let Some(j) = k.all.iter().find(|x| x.0 == name).and_then(|x| jparse(&x.1)) else { return };
    TAKE_SOFT.with(|s| s.set(true));
    match T::take(&j) {
        Ok(v) => *place = v,
        // it stays in the file until this program changes its own
        Err(_) => k.on.last_mut().unwrap().1 = Some(place.js()),
    }
    TAKE_SOFT.with(|s| s.set(false));
}
fn keep(g: &G) {
    let mut k = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let Some(k) = k.as_mut() else { return };
    let mut new: Vec<(String, String)> = Vec::new();
    for (n, at) in KEEPS {
        if let Some(on) = k.on.iter_mut().find(|x| x.0 == *n) {
            let now = at(g);
            if on.1.as_ref() == Some(&now) {
                continue;
            }
            on.1 = None;
            if !k.all.iter().any(|x| x.0 == *n && x.1 == now) {
                new.push((n.to_string(), now));
            }
        }
    }
    if new.is_empty() {
        return;
    }
    // another copy of the program may have saved something of its own meanwhile
    if let Ok(all) = kept_file() {
        k.all = all;
    }
    for (n, v) in new {
        match k.all.iter_mut().find(|x| x.0 == n) {
            Some(x) => x.1 = v,
            None => k.all.push((n, v)),
        }
    }
    let s = format!("{{\n{}\n}}\n", k.all.iter().map(|(n, v)| format!("  {}: {}", jquote(n), v)).collect::<Vec<_>>().join(",\n"));
    if write_file(KEEP_FILE, s.as_bytes()).is_err() && !k.broken {
        k.broken = true;
        flush_out();
        eprintln!("(I couldn't save to {}, so the saved variables start over next time. The folder may be read-only.)", KEEP_FILE);
    }
    KEEP_WHEN.with(|w| w.set(Some(std::time::Instant::now())));
}
// inside a fast loop: once a second is enough
fn keep_soon(g: &G) {
    if KEEP_WHEN.with(|w| w.get()).map_or(true, |t| t.elapsed().as_millis() >= 1000) {
        KEEP_WHEN.with(|w| w.set(Some(std::time::Instant::now())));
        keep(g)
    }
}
fn keep_wait(g: &G, secs: f64) -> f64 {
    if secs >= 0.5 { keep(g) } else { keep_soon(g) }
    secs
}
// the program is about to stop somewhere in the middle
fn keep_start(g: &G) {
    KEEP_G.with(|k| k.set(g));
    LAST_WORDS.with(|l| l.set(Some(|| {
        let g = KEEP_G.with(|k| k.get());
        std::panic::set_hook(Box::new(|_| {}));
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| keep(unsafe { &*g })));
    })));
}
