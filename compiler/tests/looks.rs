// "Worth a look": what's allowed, but probably isn't what was meant
use std::process::{Command, Stdio};
use std::io::Write;

fn notes(src: &str) -> Vec<(usize, String)> {
    let mut c = Command::new(env!("CARGO_BIN_EXE_lakerek")).args(["check", "--json", "--outline", "-"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(src.as_bytes()).unwrap();
    let out = String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap();
    assert!(out.starts_with("{\"mistakes\":[],"), "{}\n{}", src, out.chars().take(400).collect::<String>());
    let part = &out[out.find("\"notes\":").unwrap()..out.find("\"outline\":").unwrap()];
    part.split("{\"line\":").skip(1).map(|p| (p[..p.find(',').unwrap()].parse().unwrap(), p[p.find("\"message\":\"").unwrap() + 11..].to_string())).collect()
}

#[test]
fn says_it() {
    for (src, line, words) in [
        ("done = 0\nloop 3\n  odne = done + 1\nend loop\nprint(done)", 3, "nothing uses it"),
        ("x = 1\nloop while x < 5\n  print(\"hi\")\nend loop", 2, "may never end"),
        ("x = 1\nloop until x = 5\n  print(\"hi\")\nend loop", 2, "may never end"),
        ("x = 1\nif x > 5 and x < 3, print(1)", 2, "never be true"),
        ("x = 1\nif x != 5 or x != 3, print(1)", 2, "always true"),
        ("x = \"a\"\nif x = \"b\" and x = \"c\", print(1)", 2, "never be true"),
        ("x = 1\nif x > 3\n  print(1)\nelse if x > 3\n  print(2)\nend if", 4, "same as line 2"),
        ("function f(a) =\n  return a\n  print(1)\nend function\nprint(f(1))", 3, "never runs"),
        ("x = 4\nx = x\nprint(x)", 2, "already has"),
        ("x = 4\nif x = x, print(1)", 2, "with itself"),
        ("score = 5\nprint(\"b {upper(score} {score}\")", 2, "shown just like that"),
        ("thing cake has name or \"\", price or 5\ncakes = read_things(cake, '[{\"name\": \"Tea\" \"price\": 40}]')\nprint(cakes)", 2, "JSON in this text"),
        ("print(4 / 0)", 1, "divides by 0"),
        ("function f(a) =\n  print(a)\nend function\nprint(1)", 1, "Nothing uses the function"),
    ] {
        let n = notes(src);
        assert!(n.len() == 1 && n[0].0 == line && n[0].1.contains(words), "{}\n{:?}", src, n);
    }
}

// typos inside Python libraries, and numbers compared with words
#[test]
fn finds_them() {
    for (src, words) in [("import random\nprint(random.randnit(1, 6))", "has no `randnit`"), ("import numy as np\nprint(np.arange(3))", "no Python library called `numy`"), ("x = 5\nif x = \"a\", print(1)", "compares a number with the text"), ("import math\nprint(math.sqtr(4))", "has no `sqtr`")] {
        let mut c = Command::new(env!("CARGO_BIN_EXE_lakerek")).args(["check", "--json", "-"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        c.stdin.take().unwrap().write_all(src.as_bytes()).unwrap();
        let out = String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap();
        assert!(out.contains(words), "{}\n{}", src, out);
    }
}

#[test]
fn stays_quiet() {
    for src in [
        "lives = 3\nfunction hit() =\n  lives -= 1\nend function\nloop while lives > 0\n  hit()\nend loop",
        "words = [\"a\"]\nloop while length(words) < 3\n  add \"b\" to words\nend loop",
        "x = 1\nloop while x < 5\n  loopend if random(1, 6) = 6\nend loop",
        "x = 1\nif x > 3 and x < 5, print(1)\nif x < 3 or x > 5, print(2)\nif x = 1 or x = 2, print(3)",
        "dotx = 1\ndoty = 2\nprint(dotx)",
        "thing cake has name or \"\", price or 5\ncakes = read_things(cake, '[{\"name\": \"Tea \\\"x\\\"\", \"price\": -4.5e3}, {}, {\"name\": null, \"tags\": []}]')\nprint(cakes)",
        "function f(a) = a * 2",
    ] {
        assert_eq!(notes(src), vec![], "{}", src);
    }
}
