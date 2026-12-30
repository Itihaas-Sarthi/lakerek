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
    let text = k.2.replace("#   lakerek run examples/little_shop.lak      Change", "# Change").replace("#   lakerek run examples/treasure.lak      Arrow", "# Arrow");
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
