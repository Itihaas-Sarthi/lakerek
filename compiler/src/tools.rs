// lakerek new, lakerek watch, lakerek words
use crate::*;

// ---- lakerek words        lakerek words date ----
pub fn words(what: Option<&str>) -> i32 {
    let all: Vec<(&str, &str, &str)> = all_builtins()
        .filter(|b| !b.2.is_empty())
        .map(|b| ("Built in", b.0, b.2))
        .chain(lib_words().iter().filter(|w| !w.like.is_empty()).map(|w| (w.group, w.name.as_str(), w.like.as_str())))
        .collect();
    let Some(what) = what else {
        let mut groups: Vec<(&str, usize)> = Vec::new();
        for w in &all {
            match groups.iter_mut().find(|g| g.0 == w.0) {
                Some(g) => g.1 += 1,
                None => groups.push((w.0, 1)),
            }
        }
        println!("Lakerek knows {} words:\n", all.len());
        for (g, n) in groups {
            println!("  {:<38} {:>4}", g, n);
        }
        println!("\nTo see some, write what they're about:  lakerek words money");
        return 0;
    };
    let low = what.to_lowercase();
    // the word itself first, then names with it inside, then what they're about
    let rank = |w: &(&str, &str, &str)| {
        if w.1 == low { 0 } else if w.1.split('_').any(|p| p == low) { 1 } else if w.1.contains(&low) { 2 } else if w.0.to_lowercase().contains(&low) { 3 } else { 9 }
    };
    let mut hits: Vec<_> = all.iter().filter(|w| rank(w) < 9).collect();
    hits.sort_by_key(|w| rank(w));
    if hits.is_empty() {
        println!("I don't know any words about \"{}\".", what);
        if let Some(s) = suggest(&low, all.iter().map(|w| w.1)) {
            println!("Did you mean `{}`?", s);
        }
        return 1;
    }
    for w in &hits {
        println!("  {}", w.2);
    }
    println!("\n{} word{}. The part after -> is what it gives back.", hits.len(), if hits.len() == 1 { "" } else { "s" });
    0
}

// ---- lakerek new mygame game ----
const KINDS: &[(&str, &str, &str)] = &[
    ("program", "a program with a test", "name = ask(\"What's your name? \")\nprint(hello(name))\n\nfunction hello person = \"hi \" + person + \"!\"\n\ntest \"hello\"\n  expect hello(\"Sam\") = \"hi Sam!\"\nend test\n"),
    ("page", "a web page", "title \"My page\"\nclicks = 0\n\npage\n  text \"My page\" big bold\n  text \"You pressed it {clicks} times.\"\n  button \"Press me\"\n    clicks++\n  end button\nend page\n"),
    ("game", "a game in a window", "window 640 400 \"My game\"\nx = 300\nscore = 0\n\nloop\n  clear\n  if pressed left, x -= 5\n  if pressed right, x += 5\n  x = clamp(x, 0, 600)\n  box x 360 40 15 blue\n  write 10 10 \"score: {score}\" white\n  show\nend loop\n"),
    ("server", "a web server", "when get \"/\"\n  return html(\"<h1>It works!</h1>\")\nend when\n\nwhen get \"/hello/{name}\"\n  return \"hi \" + name\nend when\n\nserve 8080\n"),
    ("cave", "a cave game with levels you draw as text", include_str!("../../examples/treasure.lak")),
    ("jumper", "a running and jumping game with levels you draw as text", include_str!("../../examples/jumper.lak")),
    ("company", "an API for a company: invoices with kinds, a database, a log, settings and tests", include_str!("../../examples/invoices.lak")),
    ("orders", "an orders board: what's waiting, who has paid, and what came in", include_str!("../../examples/orders.lak")),
    ("shop", "a little shop with a cart", include_str!("../../examples/little_shop.lak")),
];
pub fn new(name: &str, kind: Option<&str>) -> Result<i32, String> {
    let kind = kind.unwrap_or("program");
    let Some(k) = KINDS.iter().find(|k| k.0 == kind) else {
        let all: Vec<String> = KINDS.iter().map(|k| format!("  lakerek new {} {:<8} {}", name, k.0, k.1)).collect();
        println!("I can't start a \"{}\". Pick one of these:\n{}", kind, all.join("\n"));
        return Ok(1);
    };
    if name.is_empty() || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) || name.starts_with('.') {
        return Err("Use a plain name for the folder, like:  lakerek new mygame".into());
    }
    let dir = Path::new(name);
    if dir.exists() {
        return Err(format!("There's already something called \"{}\" here, so I left it alone.\nWhat to do: pick another name.", name));
    }
    // a website's first page is index
    let file = dir.join(if kind == "shop" { "index.lak" } else { "main.lak" });
    let text = k.2.replace("#   lakerek run examples/little_shop.lak      Change", "# Change").replace("#   lakerek run examples/treasure.lak      Arrow", "# Arrow").replace("#   lakerek run examples/jumper.lak      Arrow", "# Arrow").replace("#   lakerek run examples/orders.lak      The", "# The").replace("examples/invoices.lak", "main.lak");
    std::fs::create_dir(dir).and_then(|_| std::fs::write(&file, format!("# {}: {}\n\n{}", name, k.1, text))).map_err(|e| format!("I couldn't make {}: {}", file.display(), e))?;
    println!("Made {}\n\nTry it:   lakerek run {}\nOr keep it running while you change it:   lakerek watch {}", file.display(), file.display(), file.display());
    Ok(0)
}

// ---- lakerek watch main.lak: runs it again every time you save ----
pub fn watch(args: &[&String]) -> Result<i32, String> {
    let (cmd, file) = match args {
        [f] => ("run", f.as_str()),
        [c, f] if matches!(c.as_str(), "run" | "test" | "check" | "web") => (c.as_str(), f.as_str()),
        _ => return Err("Write the file to watch, like:  lakerek watch game.lak   or   lakerek watch test game.lak".into()),
    };
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let stamp = || -> Vec<(PathBuf, Option<std::time::SystemTime>)> {
        let path = PathBuf::from(file);
        let mut all = vec![path.clone()];
        if let Ok(src) = std::fs::read_to_string(&path) {
            if let Ok(j) = join_files(&path, &src) {
                all.extend(j.paths.into_iter().skip(1));
            }
            all.extend(native::FILES.with(|f| f.borrow().iter().map(|x| x.path.clone()).collect::<Vec<_>>()));
        }
        all.into_iter().map(|p| { let t = std::fs::metadata(&p).and_then(|m| m.modified()).ok(); (p, t) }).collect()
    };
    if !Path::new(file).is_file() {
        return Err(format!("I can't find the file \"{}\".", file));
    }
    loop {
        let was = stamp();
        println!("--- {} (runs again when you save, Ctrl+C stops) ---", file);
        let mut child = Command::new(&me).args([cmd, file]).spawn().map_err(|e| e.to_string())?;
        let mut done = false;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(300));
            if !done && child.try_wait().map_or(true, |s| s.is_some()) {
                done = true;
            }
            if stamp() != was {
                break;
            }
        }
        if !done {
            // the program it started has to stop too
            if cfg!(windows) {
                let _ = Command::new("taskkill").args(["/T", "/F", "/PID", &child.id().to_string()]).output();
            } else {
                let _ = Command::new("pkill").args(["-P", &child.id().to_string()]).output();
            }
            let _ = child.kill();
        }
        let _ = child.wait();
        println!();
    }
}

// the results of the tests, the way build servers read them (JUnit)
pub fn report(got: &str, out: &Path, what: &str, code: i32) -> Result<(), String> {
    let esc = |s: &str| s.chars().filter(|c| *c >= ' ' && *c != '\u{fffe}' && *c != '\u{ffff}').collect::<String>().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let mut files: Vec<(String, Vec<Vec<&str>>)> = Vec::new();
    for l in got.lines() {
        let p: Vec<&str> = l.split('\t').collect();
        if p.len() < 5 {
            continue;
        }
        match files.iter_mut().find(|f| f.0 == p[0]) {
            Some(f) => f.1.push(p),
            None => files.push((p[0].to_string(), vec![p])),
        }
    }
    files.sort();
    let bad = files.iter().flat_map(|f| &f.1).filter(|t| t[3] != "true").count();
    // a program that didn't even compile has no results, and that isn't a pass
    let broken = code != 0 && bad == 0;
    let all: usize = files.iter().map(|f| f.1.len()).sum();
    let mut x = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites tests=\"{}\" failures=\"{}\" errors=\"{}\">\n", all + broken as usize, bad, broken as usize);
    for (f, ts) in &files {
        x.push_str(&format!("  <testsuite name=\"{}\" tests=\"{}\" failures=\"{}\" time=\"{:.4}\">\n", esc(f), ts.len(), ts.iter().filter(|t| t[3] != "true").count(), ts.iter().filter_map(|t| t[2].parse::<f64>().ok()).sum::<f64>()));
        for t in ts {
            x.push_str(&format!("    <testcase classname=\"{}\" name=\"{}\" time=\"{}\"", esc(f), esc(t[1]), t[2]));
            x.push_str(&if t[3] == "true" { "/>\n".to_string() } else { format!("><failure message=\"{}\"/></testcase>\n", esc(t[4])) });
        }
        x.push_str("  </testsuite>\n");
    }
    if broken {
        x.push_str(&format!("  <testsuite name=\"{0}\" tests=\"1\" errors=\"1\"><testcase classname=\"{0}\" name=\"it starts\"><error message=\"Some of it couldn't run. See the output.\"/></testcase></testsuite>\n", esc(what)));
    }
    std::fs::write(out, x + "</testsuites>\n").map_err(|e| format!("I couldn't write {}: {}", out.display(), e))
}

// lakerek docs shop.lak: a page with every function and thing, like Java's Javadoc
pub fn docs(path: &Path, src: &str) -> Result<i32, String> {
    let found = library::FOUND.with(|f| f.borrow().clone());
    let esc = |s: &str| no_marks(s).replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let lines: Vec<&str> = src.lines().collect();
    let note = |line: usize| -> String {
        let mut k = line.saturating_sub(1);
        let mut all = Vec::new();
        while k > 0 && lines.get(k - 1).map_or(false, |l| l.trim_start().starts_with('#')) {
            all.push(lines[k - 1].trim_start().trim_start_matches('#').trim());
            k -= 1;
        }
        all.reverse();
        all.join(" ")
    };
    fn kind(t: Ty, f: &library::Found) -> String {
        match t {
            Ty::Num => "number".into(),
            Ty::Bool => "yes/no".into(),
            Ty::Unit | Ty::No => "nothing".into(),
            Ty::List(e) => format!("list of {}", kind(elem(e), f)),
            Ty::Dict(e) => format!("dictionary of {}", kind(elem(e), f)),
            Ty::Thing(i) => { let n = plain(&f.things[i as usize].0).to_string(); if n.starts_with("row__") || n.starts_with("rec__") { "mixed list".into() } else { n } }
            _ => "text".into(),
        }
    }
    let title = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let about: Vec<&str> = lines.iter().take_while(|l| l.trim_start().starts_with('#')).map(|l| l.trim_start().trim_start_matches('#').trim()).collect();
    // the notes at the very top are about the first thing when nothing stands between them
    let top = if lines.get(about.len()).map_or(false, |l| l.trim().is_empty()) { about.join(" ") } else { String::new() };
    let mut body = String::new();
    let mut names: Vec<(String, String)> = Vec::new();
    let hidden: Vec<bool> = lines.iter().map(|l| l.trim_start().starts_with("private ")).collect();
    for (n, parts) in &found.things {
        let n = plain(n);
        let Some(at) = lines.iter().position(|l| { let l = l.trim().to_lowercase(); l.strip_prefix("thing ").map_or(false, |r| r.split([' ', ',']).next() == Some(n)) }) else { continue };
        names.push((format!("thing-{}", n), n.to_string()));
        body.push_str(&format!("<section id=\"thing-{0}\"><h2>{0} <small>thing, line {1}</small></h2><p>{2}</p><table><tr><th>Part</th><th>Holds</th></tr>{3}</table></section>\n", esc(n), at + 1, esc(&note(at + 1)), parts.iter().map(|(p, t)| format!("<tr><td>{}</td><td>{}</td></tr>", esc(p), esc(&kind(*t, &found)))).collect::<String>()));
    }
    let mut fs: Vec<(usize, String, String, String, String)> = found.shared.iter().map(|s| {
        let ins: String = s.inputs.iter().map(|(n, t, _)| format!("<tr><td>{}</td><td>{}</td><td>{}</td></tr>", esc(n), esc(&kind(*t, &found)), match sugar::ready(&s.name, n) { Some(sugar::Ready::Num(x)) => format!("{} if you leave it out", x), Some(sugar::Ready::Text(x)) => format!("&quot;{}&quot; if you leave it out", esc(&x)), Some(sugar::Ready::Bool(x)) => format!("{} if you leave it out", if x { "yes" } else { "no" }), _ => String::new() })).collect();
        (s.line, s.name.clone(), s.inputs.iter().map(|i| i.0.clone()).collect::<Vec<_>>().join(", "), if ins.is_empty() { String::new() } else { format!("<table><tr><th>Takes</th><th>Kind</th><th></th></tr>{}</table>", ins) }, kind(s.gives, &found))
    }).collect();
    for (n, l) in &found.left {
        let head = lines.get(l - 1).map_or("", |l| l.trim()).to_string();
        fs.push((*l, n.clone(), head.split('=').next().unwrap_or("").trim_start_matches("function").trim().trim_start_matches(n.as_str()).trim().to_string(), String::new(), String::new()));
    }
    fs.sort();
    for (l, n, ins, table, gives) in fs {
        if hidden.get(l - 1).copied().unwrap_or(false) {
            continue; // private
        }
        let n = plain(&n).to_string();
        names.push((format!("function-{}", n), n.clone()));
        body.push_str(&format!("<section id=\"function-{0}\"><h2>{0}({1}) <small>function, line {2}</small></h2><p>{3}</p>{4}{5}</section>\n", esc(&n), esc(&ins), l, esc(&note(l)), table, if gives.is_empty() { String::new() } else { format!("<p>Gives <b>{}</b></p>", esc(&gives)) }));
    }
    let page = format!("<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{0}</title><style>:root{{color-scheme:light dark}}body{{font:16px/1.55 system-ui,sans-serif;max-width:52rem;margin:0 auto;padding:1.5rem}}nav{{display:flex;flex-wrap:wrap;gap:.4rem 1rem;margin:1rem 0 2rem}}section{{border-top:1px solid #8885;padding:1rem 0}}h2{{font-size:1.15rem;font-family:ui-monospace,Consolas,monospace;margin:0;overflow-wrap:anywhere}}small{{font:.8rem system-ui;opacity:.65}}table{{border-collapse:collapse;margin:.6rem 0}}td,th{{text-align:left;padding:.25rem 1.2rem .25rem 0;border-bottom:1px solid #8883}}p:empty{{display:none}}a{{color:inherit}}</style></head><body><h1>{0}</h1><p>{1}</p><nav>{2}</nav>\n{3}</body></html>\n", esc(&title), esc(&top), names.iter().map(|(i, n)| format!("<a href=\"#{}\">{}</a>", esc(i), esc(n))).collect::<String>(), body);
    let out = path.with_file_name(format!("{}-docs.html", title));
    std::fs::write(&out, page).map_err(|e| format!("I couldn't write {}: {}", out.display(), e))?;
    println!("Made {}, about {} function{} and thing{}", out.display(), names.len(), if names.len() == 1 { "" } else { "s" }, if names.len() == 1 { "" } else { "s" });
    Ok(0)
}
