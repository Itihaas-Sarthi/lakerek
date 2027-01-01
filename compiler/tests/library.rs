// `lakerek library`: a Lakerek file used from C, Python and JavaScript. Each one is skipped when it isn't on this computer
use std::path::{Path, PathBuf};
use std::process::Command;

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lakerek-{}-{}", name, std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn lakerek(args: &[&str], at: &Path) -> (bool, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_lakerek")).args(args).current_dir(at).env("LAKEREK_NO_ASK", "1").output().unwrap();
    (o.status.success(), String::from_utf8_lossy(&o.stdout).replace('\r', "") + &String::from_utf8_lossy(&o.stderr))
}
fn run(cmd: &str, args: &[&str], at: &Path) -> Option<String> {
    let o = Command::new(cmd).args(args).current_dir(at).output().ok()?;
    assert!(o.status.success(), "{} {:?}: {}{}", cmd, args, String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    Some(String::from_utf8_lossy(&o.stdout).replace('\r', ""))
}
const PRICES: &str = r#"thing item has name as text, price as number, qty as number or 1
private rate = 18
# price with tax
function with_tax price as number, extra as number or 0 gives number =
  if price < 0, fail("a price can't be below 0")
  return price * (1 + rate / 100) + extra
end function
function total cart as list of item gives number = sum(cart, item.price * item.qty)
function best nums as list of number gives number = biggest(nums)
function greet who as text, loud as yes/no gives text = if loud then upper(who) else who
function first cart as list of item gives item = cart[1]
function untyped x = x + 1
print(untyped(1))
"#;

#[test]
fn other_languages_can_use_it() {
    let d = folder("library");
    std::fs::write(d.join("prices.lak"), PRICES).unwrap();
    let (ok, said) = lakerek(&["library", "prices.lak"], &d);
    assert!(ok, "{}", said);
    assert!(said.contains("Left out, because they don't say what they take: untyped"), "{}", said);
    let l = d.join("prices_library");
    let head = std::fs::read_to_string(l.join("prices.h")).unwrap();
    assert!(head.contains("// price with tax\ndouble prices_with_tax(double price, double extra);"), "{}", head);
    let types = std::fs::read_to_string(l.join("prices.d.mts")).unwrap();
    assert!(types.contains("export function with_tax(price: number, extra?: number): number;") && types.contains("export function total(cart: item[]): number;"), "{}", types);
    if cfg!(unix) && Command::new("cc").arg("--version").output().is_ok() {
        std::fs::write(l.join("t.c"), r#"#include <stdio.h>
#include "prices.h"
int main(void) {
  double n[] = {3, 9.5, 2};
  printf("%.2f %g %s\n", prices_with_tax(100, 5), prices_best(n, 3), prices_greet("bo", 1));
  prices_with_tax(-1, 0);
  printf("%s\n", prices_problem());
  printf("%g\n", prices_total("[{\"name\":\"Mug\",\"price\":350,\"qty\":2},{\"name\":\"Boat\",\"price\":90}]"));
  prices_total("{oops");
  printf("%s\n", prices_problem());
  return 0;
}"#).unwrap();
        run("cc", &["t.c", "-o", "t", "-L.", "-lprices", "-Wl,-rpath,."], &l);
        assert_eq!(run("./t", &[], &l).unwrap(), "2\n123.00 9.5 BO\na price can't be below 0\n790\n`cart` isn't JSON.\n");
    }
    let py = "import prices\nprint(prices.with_tax(100), prices.total([{'name':'Mug','price':350,'qty':2}]), prices.first([{'name':'Mug','price':1}])['name'])\ntry: prices.with_tax(-1)\nexcept prices.LakerekProblem as e: print(e)\n";
    if let Some(said) = run(if cfg!(windows) { "python" } else { "python3" }, &["-c", py], &l) {
        assert_eq!(said, "2\n118.0 700.0 Mug\na price can't be below 0\n");
    }
    std::fs::write(l.join("t.mjs"), "import { with_tax, total, first } from './prices.mjs';\nconsole.log(with_tax(100), total([{ name: 'Mug', price: 350, qty: 2 }]), first([{ name: 'Mug', price: 1 }]).qty);\nfor (const f of [() => with_tax(-1), () => with_tax('x'), () => total([{ name: 'a' }])]) try { f(); } catch (e) { console.log(e.message); }\n").unwrap();
    if let Some(said) = run("node", &["t.mjs"], &l) {
        assert_eq!(said, "2\n118 700 1\na price can't be below 0\n`price` needs to be a number, like 5, but it was \"x\".\n`cart` has a mistake: number 1 is missing \"price\", but it was {\"name\":\"a\"}.\n");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn kinds_are_checked() {
    let d = folder("kinds");
    let all = [
        ("function tax p as number gives number = p * 2\nprint(tax(\"5\"))\n", "`tax` wants a number for `p`, but here it gets text."),
        ("function tax p as number gives text =\n  return p\nend function\nprint(tax(5))\n", "This function says it gives text, but here it gives back a number."),
        ("function never p as number gives text = p * 2\n", "This function says it gives text, but it gives back a number."),
        ("function tax p as nmber = p\n", "There's no kind of value called `nmber`."),
        ("interface payable has total as number, can pay amount as number gives text\nthing coin is payable has total as number\n", "`coin` says it's `payable`, but it can't `pay` yet."),
        ("interface payable has total as number\nthing coin is payable has total as text\n", "`coin` says it's `payable`, but its `total` is text and not a number."),
        ("open_database(\":memory:\")\nwho = \"x\"\nprint(db_text(\"select name from t where name = '\" + who + \"'\"))\n", "This puts a value inside the SQL"),
        ("thing user has name as text\nfunction find who as text gives user or nothing =\n  if who = \"Sam\", return user(who)\n  return nothing\nend function\nu = find(\"a\")\nprint(u.name)\n", "`u` may be nothing here, and then it has no `name`."),
        ("thing user has name as text\nfunction find who as text gives user or nothing =\n  if who = \"Sam\", return user(who)\n  return nothing\nend function\nprint(find(\"a\").name)\n", "`find` may give nothing"),
        ("thing user has name as text\nfunction find who as text gives user or nothing =\n  if who = \"Sam\", return user(who)\n  return nothing\nend function\nu = user(\"a\")\nloop 2\n  print(u.name)\n  u = find(\"b\")\nend loop\n", "`u` may be nothing here"),
        ("thing user has name as text\nfunction find who as text gives user or nothing =\n  if who = \"Sam\", return user(who)\n  return nothing\nend function\nfunction size who as text gives text or nothing = \"a\"\n", "Only a thing can be nothing"),
        ("thing account has owner as text, private left as number or 0\na = account(\"Sam\")\na.left = 100\n", "`left` is a private part of account"),
        ("function f =\n  try\n    return 1\n  always\n    print(2)\n  end try\nend function\nprint(f())\n", "A `return` in here would skip the `always` part."),
        ("p = {name: \"Sam\", age: 3}\nprint(p.agee)\n", "There's no `agee` in this dictionary. It has: name, age"),
    ];
    for (i, (code, want)) in all.iter().enumerate() {
        let f = format!("t{}.lak", i);
        std::fs::write(d.join(&f), code).unwrap();
        let (ok, said) = lakerek(&["check", &f], &d);
        assert!(!ok && said.contains(want), "{}\ngave:\n{}", code, said);
    }
    std::fs::write(d.join("a.lak"), "private function helper x = x + 1\nfunction plus x = helper(x)\n").unwrap();
    std::fs::write(d.join("b.lak"), "import \"a.lak\"\nprint(plus(1), helper(1))\n").unwrap();
    let (ok, said) = lakerek(&["run", "b.lak"], &d);
    assert!(!ok && said.contains("`helper` is private: only a.lak can use it."), "{}", said);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn reports_and_guides() {
    let d = folder("report");
    std::fs::write(d.join("t.lak"), "# doubles it\nfunction twice n as number gives number = n * 2\ntest \"twice\"\n  expect twice(2) = 4\nend test\ntest \"bad <one>\"\n  expect twice(2) = 5\nend test\n").unwrap();
    let (ok, _) = lakerek(&["test", "t.lak", "--report", "r.xml"], &d);
    let x = std::fs::read_to_string(d.join("r.xml")).unwrap();
    assert!(!ok && x.contains("tests=\"2\" failures=\"1\"") && x.contains("name=\"bad &lt;one&gt;\"") && x.contains("got 4, expected 5"), "{}", x);
    let (ok, said) = lakerek(&["docs", "t.lak"], &d);
    let p = std::fs::read_to_string(d.join("t-docs.html")).unwrap();
    assert!(ok && p.contains("<h2>twice(n)") && p.contains("doubles it") && p.contains("Gives <b>number</b>"), "{}{}", said, p);
    let (_, said) = lakerek(&["explain", "t.lak"], &d);
    assert!(said.contains("How to do `twice`, given n: gives back n times 2."), "{}", said);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn packages_stay_the_same() {
    if Command::new("git").arg("--version").output().is_err() {
        return;
    }
    let d = folder("packs");
    let src = d.join("tools");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(src.join("tools.lak"), "# tools\nfunction twice n = n * 2\n").unwrap();
    let git = |a: &[&str]| assert!(Command::new("git").arg("-C").arg(&src).args(["-c", "user.name=a", "-c", "user.email=a@example.com", "-c", "commit.gpgsign=false"]).args(a).output().unwrap().status.success());
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "1"]);
    git(&["tag", "v1"]);
    std::fs::write(src.join("tools.lak"), "# tools\nfunction twice n = n * 20\n").unwrap();
    git(&["commit", "-qam", "2"]);
    let link = format!("file://{}{}", if cfg!(windows) { "/" } else { "" }, src.display().to_string().replace('\\', "/"));
    let (a, b) = (d.join("a"), d.join("b"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(b.join("packages")).unwrap();
    assert!(lakerek(&["get", &format!("{}@v1", link)], &a).0);
    assert!(lakerek(&["get", "check"], &a).0);
    std::fs::write(a.join("m.lak"), "import \"tools\"\nprint(twice(4))\n").unwrap();
    assert_eq!(lakerek(&["run", "m.lak"], &a).1, "8\n");
    // another computer gets the same copy
    for f in ["list.txt", "lock.txt"] {
        std::fs::copy(a.join("packages").join(f), b.join("packages").join(f)).unwrap();
    }
    assert!(lakerek(&["get"], &b).0 && lakerek(&["get", "check"], &b).0);
    // a changed copy is noticed
    std::fs::write(b.join("packages/tools/tools.lak"), "function twice n = 0\n").unwrap();
    let (ok, said) = lakerek(&["get", "check"], &b);
    assert!(!ok && said.contains("tools was changed since it was locked"), "{}", said);
    let _ = std::fs::remove_dir_all(&d);
}
