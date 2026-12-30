// `saved` values are there again the next time the program runs
use std::path::PathBuf;
use std::process::Command;

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lakerek-saved-{}-{}", name, std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn run(d: &PathBuf, src: &str) -> String {
    std::fs::write(d.join("game.lak"), src).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_lakerek")).args(["run", "game.lak"]).current_dir(d).env("NO_COLOR", "1").output().unwrap();
    String::from_utf8_lossy(&o.stdout).trim().to_string() + &String::from_utf8_lossy(&o.stderr)
}

#[test]
fn stays() {
    let d = folder("stays");
    let src = "thing pet has name, age\nsaved best = 0\nsaved who = \"nobody\"\nsaved pets = []\nsaved stock = dictionary(\"tea\", 2)\nprint(\"{best} {who} {length(pets)} {stock['tea']}\")\nbest += 5\nwho = 'Zoë \"Z\"'\nadd pet(\"Rex\", best) to pets\nstock[\"tea\"] += 1\n";
    assert_eq!(run(&d, src), "0 nobody 0 2");
    assert_eq!(run(&d, src), "5 Zoë \"Z\" 1 3");
    // a mistake halfway still keeps what changed before it
    assert!(run(&d, &format!("{}print(pets[99].name)\n", src)).starts_with("10 Zoë \"Z\" 2 4"));
    assert_eq!(run(&d, src), "15 Zoë \"Z\" 3 5");
    // a new part, and a value that turned into something else
    let new = "thing pet has name, age, fur\nsaved best = \"none\"\nsaved pets = [pet(\"\", 0, \"\")]\nsaved who = 7\nprint(\"{best} {pets[1].name} [{pets[1].fur}] {who}\")\n";
    assert_eq!(run(&d, new), "20 Rex [] 7");
    // what didn't fit is left alone until the program changes it
    assert_eq!(run(&d, "saved pets = 5\nprint(pets)\n"), "5");
    assert_eq!(run(&d, new), "20 Rex [] 7");
    assert_eq!(run(&d, "saved pets = 5\npets += 1\nprint(pets)\n"), "6");
    assert_eq!(run(&d, "saved pets = 5\nprint(pets)\n"), "6");
    let _ = std::fs::write(d.join("game_saved.json"), "{\"best\": ");
    assert!(run(&d, src).contains("I couldn't read what was saved in game_saved.json"));
    std::fs::remove_dir_all(&d).unwrap();
}
