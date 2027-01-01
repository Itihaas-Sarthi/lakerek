// broken programs, and what `lakerek fix` should make of them
use std::io::Write;
use std::process::{Command, Stdio};

fn fixed(broken: &str) -> String {
    let mut c = Command::new(env!("CARGO_BIN_EXE_lakerek")).args(["fix", "-"]).env("LAKEREK_FIX_SECONDS", "90").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(broken.as_bytes()).unwrap();
    String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap()
}

#[test]
fn puts_right() {
    let all = [
        // letters
        ("score = 5\nprint(scoer)\n", "score = 5\nprint(score)\n"),
        ("scroe = 0\nscore += 1\nprint(score)\n", "score = 0\nscore += 1\nprint(score)\n"),
        ("lopo 3\n  print(\"hi\")\nend loop\n", "loop 3\n  print(\"hi\")\nend loop\n"),
        ("functino hello = print(\"hi\")\nhello\n", "function hello = print(\"hi\")\nhello\n"),
        ("thing dog has nname, age\nd = dog(\"Rex\", 3)\nprint(d.name)\n", "thing dog has name, age\nd = dog(\"Rex\", 3)\nprint(d.name)\n"),
        ("import randoom\nprint(random.randint(1, 6))\n", "import random\nprint(random.randint(1, 6))\n"),
        // quote marks
        ("print(hello there\")\n", "print(\"hello there\")\n"),
        ("print(\"hello there)\n", "print(\"hello there\")\n"),
        ("age = 4\nprint(\"you are, age)\n", "age = 4\nprint(\"you are\", age)\n"),
        ("print(\"\"hello\")\n", "print(\"hello\")\n"),
        ("print(Lift off!\")\n", "print(\"Lift off!\")\n"),
        // brackets and commas
        ("print(max(3, 4)\n", "print(max(3, 4))\n"),
        ("names = [\"Sam\", \"Jo\"\nprint(names)\n", "names = [\"Sam\", \"Jo\"]\nprint(names)\n"),
        ("print max(3 4)\n", "print max(3, 4)\n"),
        ("cave = [\n  \"##\"\n  \"#.\"\n]\nprint(cave)\n", "cave = [\n  \"##\",\n  \"#.\"\n]\nprint(cave)\n"),
        // ends
        ("loop 3\n  print(\"hi\")\nendloop\n", "loop 3\n  print(\"hi\")\nend loop\n"),
        ("x = 5\nif x > 3\n  print(\"big\")\nprint(\"done\")\n", "x = 5\nif x > 3\n  print(\"big\")\nend if\nprint(\"done\")\n"),
        ("loop 3\n  print(\"hi\")\nend loop\nend loop\n", "loop 3\n  print(\"hi\")\nend loop\n"),
        ("try\n  print(number(\"a\"))\nif it faiils\n  print(\"no\")\nend try\n", "try\n  print(number(\"a\"))\nif it fails\n  print(\"no\")\nend try\n"),
        // words
        ("x = 5\nif x > 3 and < 10, print(\"mid\")\n", "x = 5\nif x > 3 and x < 10, print(\"mid\")\n"),
        ("print(total)\ntotal = 5\n", "total = 5\nprint(total)\n"),
        ("names = []\nadd \"Sam\" names\nprint(names)\n", "names = []\nadd \"Sam\" to names\nprint(names)\n"),
        // three at once
        ("scoer = 0\nloop 3\n  score += 5\nend lop\nprint(\"you got, score)\n", "score = 0\nloop 3\n  score += 5\nend loop\nprint(\"you got\", score)\n"),
        // a line with the right letters stays as it is
        ("print(\"hi\")\n", "print(\"hi\")\n"),
    ];
    let wrong: Vec<String> = all.iter().filter_map(|(b, want)| { let got = fixed(b); if got == *want { None } else { Some(format!("{}\n  became\n{}\n  not\n{}", b, got, want)) } }).collect();
    assert!(wrong.is_empty(), "{} of {} went wrong:\n\n{}", wrong.len(), all.len(), wrong.join("\n---\n"));
}

// two answers that are just as good: it's left alone, not guessed
#[test]
fn leaves_a_toss_up() {
    let p = "dotx = 5\ndoty = 6\nprint(dotx, doty)\nprint(dot)\n";
    assert_eq!(fixed(p), p);
}

// lakerek check folder, fix folder and undo folder
#[test]
fn a_whole_folder() {
    let d = std::env::temp_dir().join(format!("lakerek-folder-{}", std::process::id()));
    std::fs::create_dir_all(d.join("more")).unwrap();
    std::fs::write(d.join("part.lak"), "function hi() = prnt(\"hi\")\n").unwrap();
    std::fs::write(d.join("main.lak"), "import \"part.lak\"\nhi()\n").unwrap();
    std::fs::write(d.join("more/two.lak"), "x = 5\nprint(xx)\n").unwrap();
    let go = |what: &str| { let o = Command::new(env!("CARGO_BIN_EXE_lakerek")).args([what, d.to_str().unwrap()]).output().unwrap(); (o.status.success(), String::from_utf8(o.stdout).unwrap()) };
    let (ok, t) = go("check");
    assert!(!ok && t.contains("2 programs, and 2 with mistakes"), "{}", t);
    let (ok, t) = go("fix");
    assert!(ok && t.contains("no mistakes are left"), "{}", t);
    assert_eq!(std::fs::read_to_string(d.join("part.lak")).unwrap(), "function hi() = print(\"hi\")\n");
    assert!(go("check").0);
    go("undo");
    assert_eq!(std::fs::read_to_string(d.join("more/two.lak")).unwrap(), "x = 5\nprint(xx)\n");
    std::fs::remove_dir_all(&d).unwrap();
}

// a real beginner's program: eight blocks with no end, and names next to each other
#[test]
fn a_real_one() {
    let now = fixed(include_str!("../../examples/new_stuff.lak")).replace("\r\n", "\n");
    // checks that can't both be true become  else if,  and  print(bill = "250")  sets the bill and shows it
    assert!(now.contains("  else if order== burger + pizza\n    bill = 500\n    print(bill)\n") && now.contains("  else if order == burger + pizza + fries\n") && now.matches("else if").count() == 6 && now.matches("end if").count() == 2, "{}", now);
    // nothing to the right shows where the loop stops, but its name does. And a program that forgot its page
    assert_eq!(fixed("total = 0\nloop price in [1,2,3]\ntotal = total + price\nprint(total)\n"), "total = 0\nloop price in [1,2,3]\ntotal = total + price\nend loop\nprint(total)\n");
    assert_eq!(fixed("n = 0\nbutton \"Add\", n += 1\n"), "n = 0\npage \"My page\"\nbutton \"Add\", n += 1\nend page\n");
    assert_eq!(fixed("list = [1, 2]\nprint(list[0])\nprint(length(list))\n"), "list = [1, 2]\nprint(list[0])\nprint(length(list))\n");
    assert_eq!(fixed("print(\"a\")print(\"b\")\n"), "print(\"a\")\nprint(\"b\")\n");
}

// typed in a hurry: a misspelled word on nearly every line
#[test]
fn typed_in_a_hurry() {
    assert_eq!(fixed("socre = 0\nlop 5 tmies\n  scroe = score + 1\nend lopo\npritn(scoer)\n"), "score = 0\nloop 5 times\n  score = score + 1\nend loop\nprint(score)\n");
    assert_eq!(
        fixed("widnow 400 400 \"game\"\nx = 200\nloop\n  cler\n  crcle x 200 20 rde\n  if presed lfet, x = x - 5\n  if pressed rihgt x = x + 5\nend loop\n"),
        "window 400 400 \"game\"\nx = 200\nloop\n  clear\n  circle x 200 20 red\n  if pressed left, x = x - 5\n  if pressed right, x = x + 5\nend loop\n"
    );
}

// what people write in games and pages when they know another language
#[test]
fn games_and_pages() {
    for (broken, right) in [
        ("window 400 400 \"g\"\nx = 5\nloop\n  if key == \"left\", x -= 5\n  if pressed spacebar, x = 0\n  write \"Score: \" x 10 10\nend loop\n", "window 400 400 \"g\"\nx = 5\nloop\n  if pressed left, x -= 5\n  if pressed space, x = 0\n  write 10 10 \"Score: {x}\"\nend loop\n"),
        ("page \"Shop\"\n  <h1>Hello</h1>\n  <br>\n  text \"hi\"\nend page\n", "page \"Shop\"\n  title \"Hello\"\n  gap\n  text \"hi\"\nend page\n"),
        ("cart = []\npage \"Shop\"\n  button \"Add\", cart.push(\"tea\")\nend page\n", "cart = []\npage \"Shop\"\n  button \"Add\", add \"tea\" to cart\nend page\n"),
        ("price = 10\nprice = price * 1,18\nprint(price - 20%)\nprint(5 x 3)\n", "price = 10\nprice = price * 1.18\nprint(price - 20%)\nprint(5 * 3)\n"),
        ("thing pet\n  name\n  age\nend thing\np = pet(\"Rex\", 3)\nprint(p.name)\n", "thing pet has name, age\np = pet(\"Rex\", 3)\nprint(p.name)\n"),
        ("print(\"a\", 5, end=\"\")\n", "print(\"a\", 5)\n"),
        ("x = 5\nif x > 3, print(\"big\")\nelse print(\"small\")\n", "x = 5\nif x > 3, print(\"big\")\nelse print(\"small\")\n"),
        ("x = [1, 2, 3]\nprint(x[1:2])\nprint(x[1:])\n", "x = [1, 2, 3]\nprint(part(x, 1, 2))\nprint(part(x, 1, length(x)))\n"),
        ("x = [n * 2 for n in range(5)]\nprint(x)\n", "x = each(5, count * 2)\nprint(x)\n"),
        ("x = list(range(2, 6))\nprint(x)\n", "x = numbers_between(2, 5)\nprint(x)\n"),
        ("t = 6\nif t > 5 and\n   t < 10\n  print(\"a\")\nend if\n", "t = 6\nif t > 5 and t < 10\n  print(\"a\")\nend if\n"),
        // an input that's missing is for the person to give
        ("thing pet has name, age\np = pet(\"Rex\")\nprint(p.name)\n", "thing pet has name, age\np = pet(\"Rex\")\nprint(p.name)\n"),
        // a name that's missing isn't words that need quote marks
        ("print(\"Price: \" + price)\n", "print(\"Price: \" + price)\n"),
    ] {
        assert_eq!(fixed(broken), right);
    }
}

// words inside text stay as they are, also when a quote mark is missing and it's hard to see where the text is
#[test]
fn leaves_text_alone() {
    for (broken, right) in [
        ("prnt(\"Booting inventory system...)\n", "print(\"Booting inventory system...\")\n"),
        ("prnt(\"No items purchased yet.)\nprnt(\"the reuslt is hree)\n", "print(\"No items purchased yet.\")\nprint(\"the reuslt is hree\")\n"),
        ("prnt(No items purchased yet.\")\n", "print(\"No items purchased yet.\")\n"),
        ("print('no itmes yet)\n", "print('no itmes yet')\n"),
        ("score = 3\nprint(\"socre is {score}, color of teh day)\n", "score = 3\nprint(\"socre is {score}, color of teh day\")\n"),
        ("x = 5\nif x > 3\n  prnt(\"total number of itmes: + x)\nend if\n", "x = 5\nif x > 3\n  print(\"total number of itmes:\" + x)\nend if\n"),
        ("say = 4\nprint(\"say, nothng to add) # a note\nprnt(say)\n", "say = 4\nprint(\"say, nothng to add\") # a note\nprint(say)\n"),
    ] {
        assert_eq!(fixed(broken), right);
    }
}

// a whole shop program with ten mistakes, some of them hiding others
#[test]
fn a_broken_shop() {
    let src = include_str!("broken_shop.lak").replace("\r\n", "\n");
    let now = fixed(&src);
    // every word that's in a text is still there
    let words = |s: &str| -> Vec<String> { s.lines().map(|l| l.split('"').enumerate().filter(|(i, _)| i % 2 == 1).map(|x| x.1).collect::<Vec<_>>().join(" ")).flat_map(|t| t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| w.to_string()).collect::<Vec<_>>()).collect() };
    assert_eq!(words(&src), words(&now), "{}", now);
    assert!(now.contains("print(\"No items purchased yet.\")\n") && now.contains("print(\"Booting inventory system...\")\n") && now.contains("loop length(catalog)\n") && now.contains("  return nothing\n"), "{}", now);
    let file = std::env::temp_dir().join(format!("lakerek-shop-{}.lak", std::process::id()));
    std::fs::write(&file, &src).unwrap();
    let run = |what: &str| String::from_utf8(Command::new(env!("CARGO_BIN_EXE_lakerek")).arg(what).arg(&file).env("LAKEREK_FIX_SECONDS", "90").stdin(Stdio::null()).output().unwrap().stdout).unwrap();
    let said = run("fix");
    assert!(said.contains("No mistakes are left."), "{}", said);
    assert!(run("check").starts_with("No mistakes found"));
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(file.with_extension("before-fix.txt"));
}

// null, None and nothing
#[test]
fn nothing_there() {
    let dog = "thing dog has name\nfunction find n =\n  if n = \"Rex\", return dog(n)\n  return nothing\nend function\n";
    for (broken, right) in [
        (format!("{}if find(\"a\") = null, print(\"no\")\n", dog.replace("nothing", "null")), format!("{}if find(\"a\") = nothing, print(\"no\")\n", dog)),
        (format!("{}d = find(\"a\")\nif not d, print(\"no\")\n", dog), format!("{}d = find(\"a\")\nif d is nothing, print(\"no\")\n", dog)),
        (format!("{}d = find(\"a\")\nif d, print(d.name)\n", dog), format!("{}d = find(\"a\")\nif d is not nothing, print(d.name)\n", dog)),
        ("def greet(name):\n  print(\"hi \" + name)\n  return None\ngreet(\"Sam\")\n".into(), "function greet name =\n  print(\"hi \" + name)\n  return\nend function\ngreet(\"Sam\")\n".into()),
        // a number always holds something, and which number means `not there` is for the person to say
        ("x = 5\nif x is nothing, print(\"no\")\n".into(), "x = 5\nif x is nothing, print(\"no\")\n".into()),
        // one mistake isn't swapped for another
        ("x = 5\nif x, print(\"yes\")\n".into(), "x = 5\nif x, print(\"yes\")\n".into()),
    ] {
        assert_eq!(fixed(&broken), right);
    }
}

// functions from other languages keep what they say about their kinds
#[test]
fn typed_functions() {
    let all = [
        ("function tax(price: number, rate: number = 18): number {\n  return price * rate / 100\n}\nprint(tax(100))\n", "function tax price as number, rate as number or 18 gives number =\n  return price * rate / 100\nend function\nprint(tax(100))\n"),
        ("public static double half(double x) {\n  return x / 2;\n}\nprint(half(3))\n", "function half x as number gives number =\n  return x / 2\nend function\nprint(half(3))\n"),
        ("def greet(name: str, times: int = 2) -> str:\n    return name * times\nprint(greet(\"a\"))\n", "function greet name as text, times as number or 2 gives text =\n    return name * times\nend function\nprint(greet(\"a\"))\n"),
        ("String join(List<String> all) {\n  return all[0];\n}\nprint(join([\"a\"]))\n", "function join all as list of text gives text =\n  return all[0]\nend function\nprint(join([\"a\"]))\n"),
    ];
    for (broken, right) in all {
        assert_eq!(fixed(broken), right, "\nbroken:\n{}", broken);
    }
}
#[test]
fn python_and_js_habits() {
    let all = [
        ("nums = [1, 2]\nprint(sum(n * 2 for n in nums))\n", "nums = [1, 2]\nprint(sum(each(nums, item * 2)))\n"),
        ("nums = [1, 2]\nprint(any(n > 1 for n in nums))\n", "nums = [1, 2]\nprint(any(nums, item > 1))\n"),
        ("names = [\"b\", \"a\"]\nprint(sorted(names, reverse=True))\n", "names = [\"b\", \"a\"]\nprint(flipped(sorted(names)))\n"),
        ("people = [{\"name\": \"Al\", \"age\": 4}]\npeople.sort((a, b) => b.age - a.age)\nprint(people)\n", "people = [{\"name\": \"Al\", \"age\": 4}]\nsort people by item.age down\nprint(people)\n"),
        ("a = 5\nif a > 4: b = \"x\"\nelif a > 2: b = \"y\"\nelse: b = \"z\"\nprint(b)\n", "a = 5\nif a > 4, b = \"x\"\nelse if a > 2, b = \"y\"\nelse b = \"z\"\nprint(b)\n"),
    ];
    for (broken, right) in all {
        assert_eq!(fixed(broken), right, "\nbroken:\n{}", broken);
    }
}

#[test]
fn logs_and_settings() {
    for (broken, right) in [
        ("n = 3\nstd::cout << \"hi \" << n + 1 << std::endl;\n", "n = 3\nprint(\"hi \" + (n + 1))\n"),
        ("n = 3\nprintf(\"%d of %.2f%%\\n\", n, n);\n", "n = 3\nprint(\"{n} of {n:.2f}%\")\n"),
        ("n = 3\nfprintf(stderr, \"bad %d\\n\", n);\n", "n = 3\nlog_problem(\"bad {n}\")\n"),
        ("console.error(\"bad\");\n", "log_problem(\"bad\")\n"),
        ("logging.info(\"started\")\n", "log(\"started\")\n"),
        ("const port = process.env.PORT || \"80\";\nprint(port)\n", "fixed port = setting(\"PORT\", \"80\")\nprint(port)\n"),
        ("port = os.getenv(\"PORT\")\nprint(port)\n", "port = setting(\"PORT\", \"\")\nprint(port)\n"),
        ("page shop_name\nend paeg\n", "page \"shop_name\"\nend page\n"),
        ("thing pet hasname, energy or 10\n", "thing pet has name, energy or 10\n"),
    ] {
        assert_eq!(fixed(broken), right, "\nbroken:\n{}", broken);
    }
}
