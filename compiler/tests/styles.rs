// how a page looks, in Lakerek, and CSS turned into it
use std::path::PathBuf;
use std::process::Command;

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lakerek_styles_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn run(args: &[&str], at: &PathBuf) -> (bool, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_lakerek")).args(args).current_dir(at).env("LAKEREK_NO_OPEN", "1").output().unwrap();
    (o.status.success(), String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr))
}
// what a browser gets from these looks
fn css(src: &str) -> String {
    let d = folder("css");
    std::fs::write(d.join("nice.lak"), src).unwrap();
    std::fs::write(d.join("index.lak"), "style \"nice.lak\"\n\npage \"x\"\n  text \"hi\"\nend page\n").unwrap();
    let (ok, said) = run(&["web", "index.lak"], &d);
    assert!(ok, "{}", said);
    let html = std::fs::read_to_string(d.join("index.html")).unwrap();
    let head = html.split("</style>").next().unwrap();
    let at = head.find("/*OWN*/").unwrap() + 7;
    head[at..].trim().to_string()
}

#[test]
fn becomes_css() {
    for (src, want) in [
        ("look \".card\"\n  background #111\n  padding 12 20\n  round 8\n  text color {ink}\nend look\n", ".card{background:#111;padding:12px 20px;border-radius:8px;color:var(--ink)}"),
        ("# names first\nink = #222    # dark\nlook \"p\", text color {ink or red}\n", ":root{--ink:#222}\np{color:var(--ink, red)}"),
        ("look \".a, .b\"\n  look \"b\", layer 2\n  look \"&:hover\", opacity .5\nend look\n", ".a b, .b b{z-index:2}\n.a:hover, .b:hover{opacity:.5}"),
        ("look \".a\"\n  margin 0\n  when screen up to 600\n    margin 4\n  end when\nend look\n", ".a{margin:0}\n@media (max-width: 600px){\n.a{margin:4px}\n}"),
        ("when screen 600 to 900 and less motion\n  look \"a\", animation none important\nend when\n", "@media (min-width: 600px) and (max-width: 900px) and (prefers-reduced-motion: reduce){\na{animation:none !important}\n}"),
        ("movement spin\n  at 0, rotate 0\n  at 50, 100\n    opacity 1\n    rotate 90deg\nend movement\n", "@keyframes spin{0%{rotate:0}50%,100%{opacity:1;rotate:90deg}}"),
        ("look \"a\"\n  line height 1.5\n  flex 1\n  border 1 solid rgba(0, 0, 0, .5)\n  webkit font smoothing antialiased\n  transition opacity .2s ease, color .2s\nend look\n", "a{line-height:1.5;flex:1;border:1px solid rgba(0, 0, 0, .5);-webkit-font-smoothing:antialiased;transition:opacity .2s ease, color .2s}"),
    ] {
        assert_eq!(css(src), want, "{}", src);
    }
}

#[test]
fn says_what_is_wrong() {
    let d = folder("wrong");
    for (src, line, words) in [
        ("look \"a\"\n  backgruond red\nend look\n", 2, "did you mean  background"),
        ("look \"a\"\n  color red\n", 1, "never ends"),
        ("look \"a\"\n  color\nend look\n", 2, "needs a value"),
        ("when raining\n  look \"a\", color red\nend when\nlook \"b\", color red\n", 1, "I don't know when"),
        ("look \"a\", color red\nend look\n", 2, "nothing open"),
        ("movement x\n  at 300\n  opacity 1\nend movement\n", 2, "0 (the start) to 100"),
        ("look \"a\", color red\npadding 4\n", 2, "isn't inside a look"),
    ] {
        std::fs::write(d.join("a.lak"), format!("look \"z\", color red\n{}", src)).unwrap();
        let (ok, said) = run(&["check", "a.lak"], &d);
        assert!(!ok && said.contains(words) && said.contains(&format!("line {}", line + 1)), "{}\n{}", src, said);
    }
}

#[test]
fn puts_right() {
    let d = folder("fix");
    std::fs::write(d.join("a.lak"), "look \"a\"\n  backgruond red\n  txt size 4\n  box shaodw none\nend look\n").unwrap();
    let (ok, said) = run(&["fix", "a.lak"], &d);
    assert!(ok, "{}", said);
    assert_eq!(std::fs::read_to_string(d.join("a.lak")).unwrap(), "look \"a\"\n  background red\n  text size 4\n  box shadow none\nend look\n");
    // and in a page
    std::fs::write(d.join("p.lak"), "look \"a\"\n  backgruond red\nend look\npage \"x\"\n  text \"hi\"\nend page\n").unwrap();
    run(&["fix", "p.lak"], &d);
    assert!(std::fs::read_to_string(d.join("p.lak")).unwrap().starts_with("look \"a\"\n  background red\n"));
}

#[test]
fn css_turned_into_lakerek() {
    let d = folder("turn");
    std::fs::write(d.join("a.css"), "/* the card */\n.card, a[href=\"x\"] { padding: 12px 1em; color: var(--ink, #fff) !important; }\n@media (max-width: 600px) { .card { z-index: 3 } }\n@keyframes up { from { opacity: 0 } to { opacity: 1; top: 0 } }\n.empty {}\n@font-face { font-family: 'X'; src: url(x.woff2) }\n").unwrap();
    let (ok, said) = run(&["convert", "a.css"], &d);
    assert!(ok, "{}", said);
    let made = std::fs::read_to_string(d.join("a.lak")).unwrap();
    assert_eq!(made, "# the card\nlook '.card, a[href=\"x\"]'\n  padding 12 1em\n  text color {ink or #fff} important\nend look\n\nwhen screen up to 600\n  look \".card\", layer 3\nend when\n\nmovement up\n  at 0, opacity 0\n  at 100\n    opacity 1\n    top 0\nend movement\n\ntypeface\n  font family 'X'\n  src url(x.woff2)\nend typeface\n");
    // it's tidy already, and has no mistakes
    assert!(run(&["format", "a.lak"], &d).1.contains("already tidy"));
    assert!(run(&["check", "a.lak"], &d).0);
}

#[test]
fn looks_in_the_page_itself() {
    let d = folder("page");
    let src = "names = [\"Sam\"]\n\nlook \".big\"\n  text size 40\nend look\n\npage \"x\"\n  loop names, tag \".big\" \"{item}\"\nend page\n";
    std::fs::write(d.join("index.lak"), src).unwrap();
    assert!(run(&["web", "index.lak"], &d).0);
    assert!(std::fs::read_to_string(d.join("index.html")).unwrap().contains(".big{font-size:40px}"));
    assert!(run(&["format", "index.lak"], &d).1.contains("already tidy"));
    // the line of a mistake in the program after it is still right
    std::fs::write(d.join("index.lak"), src.replace("loop names", "loop nmaes")).unwrap();
    assert!(run(&["check", "index.lak"], &d).1.contains("line 8"));
    // a whole website
    std::fs::write(d.join("index.lak"), src).unwrap();
    std::fs::create_dir_all(d.join("site/css")).unwrap();
    std::fs::write(d.join("site/css/a.lak"), "look \"p\", margin 3\n").unwrap();
    std::fs::write(d.join("site/index.lak"), format!("style \"css/a.lak\"\n{}", src)).unwrap();
    let (_, said) = run(&["web", "site"], &d);
    assert_eq!(std::fs::read_to_string(d.join("site/ready/css/a.css")).expect(&said), "p{margin:3px}\n");
    assert!(std::fs::read_to_string(d.join("site/ready/index.html")).unwrap().contains("href=\"/css/a.css?v="));
}
