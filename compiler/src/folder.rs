// check, test, fix, undo and format for every program in a folder
use super::*;

pub fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    all.sort();
    for p in all {
        let name = p.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string());
        if name.starts_with('.') || name == "node_modules" {
            continue;
        }
        if p.is_dir() && !p.is_symlink() {
            files(&p, out);
        } else if name.ends_with(".lak") {
            out.push(p);
        }
    }
}
fn has_tests(p: &Path) -> bool {
    std::fs::read_to_string(p).map_or(false, |s| s.lines().any(|l| l.starts_with("test ")))
}

pub fn go(cmd: &str, dir: &Path) -> Result<i32, String> {
    let mut all = Vec::new();
    files(dir, &mut all);
    let full = |p: &Path| std::fs::canonicalize(p).unwrap_or(p.to_path_buf());
    // a file that others import is looked at together with them
    let mut parts: HashSet<PathBuf> = HashSet::new();
    if matches!(cmd, "check" | "fix") {
        for p in &all {
            for l in std::fs::read_to_string(p).unwrap_or_default().lines() {
                parts.extend(lak_import(l).and_then(|n| find_lak(p.parent().unwrap_or(Path::new(".")), &n)).map(|f| full(&f)).filter(|f| *f != full(p)));
            }
        }
    }
    let mut list: Vec<PathBuf> = all.iter().filter(|p| !parts.contains(&full(p))).cloned().collect();
    if list.is_empty() {
        list = all.clone();
    }
    match cmd {
        "test" => list.retain(|p| has_tests(p)),
        "undo" => list.retain(|p| p.with_extension("before-fix.txt").is_file()),
        _ => {}
    }
    if list.is_empty() {
        println!("There's no Lakerek program to {} in {}.", cmd, dir.display());
        return Ok(1);
    }
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let run = |p: &Path| std::process::Command::new(&me).arg(cmd).arg(p).env("LAKEREK_NO_ASK", "1").stdin(std::process::Stdio::null()).output();
    // several at once, shown in order. Fixing goes one by one, because two programs can share a file
    let done = std::sync::Mutex::new(HashMap::new());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let many = if cmd == "fix" || cmd == "undo" { 1 } else { std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8) };
    let mut bad = 0;
    std::thread::scope(|s| {
        for _ in 0..many {
            s.spawn(|| loop {
                let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(p) = list.get(n) else { break };
                let r = run(p);
                done.lock().unwrap().insert(n, r);
            });
        }
        for (n, p) in list.iter().enumerate() {
            let r = loop {
                if let Some(r) = done.lock().unwrap().remove(&n) {
                    break r;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            };
            let name = p.strip_prefix(dir).unwrap_or(p).display();
            let Ok(r) = r else { println!("✗ {}  couldn't start", name); bad += 1; continue };
            let text = String::from_utf8_lossy(&r.stdout).to_string() + &String::from_utf8_lossy(&r.stderr);
            // only what's new: a program with nothing to say gets one line
            let quiet = text.starts_with("No mistakes found in") && !text.contains("Worth a look");
            let ok = r.status.success();
            bad += !ok as usize;
            println!("{} {}", if ok { "✓" } else { "✗" }, name);
            if !quiet && !(ok && matches!(cmd, "format" | "undo" | "test")) {
                for l in text.trim_matches('\n').lines().filter(|l| !l.starts_with("No mistakes found in") && !l.starts_with("To have these fixed for you:")) {
                    println!("    {}", l);
                }
                println!();
            }
        }
    });
    let n = list.len();
    let s = if n == 1 { "program" } else { "programs" };
    println!();
    match (cmd, bad) {
        ("check", 0) => println!("{} {}, and no mistakes.", n, s),
        ("check", b) => println!("{} {}, and {} with mistakes. To have them fixed for you:  lakerek fix {}", n, s, b, dir.display()),
        ("test", 0) => println!("Every test passed, in {} {}.", n, s),
        ("test", b) => println!("A test failed in {} of {} {}.", b, n, s),
        ("fix", 0) => println!("{} {}, and no mistakes are left. To take every change back:  lakerek undo {}", n, s, dir.display()),
        ("fix", b) => println!("{} {}, and mistakes are left in {}.", n, s, b),
        ("undo", _) => println!("{} {} back to before the last fix.", n - bad, s),
        _ => println!("{} {} done.", n - bad, s),
    }
    Ok((bad > 0) as i32)
}
