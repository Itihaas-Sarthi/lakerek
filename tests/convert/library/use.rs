// Calls the library that Lakerek made, from Rust
mod shop_prices;
use shop_prices as shop;

fn main() -> Result<(), String> {
    assert_eq!(shop::add_tax(100.0, 0.18)?, 118.0);
    assert_eq!(shop::how_many()?, 1.0);
    assert!(shop::is_cheap(20.0)?);
    assert!(!shop::is_cheap(200.0)?);
    assert_eq!(shop::greet("Zoë 🙂")?, "Namaste Zoë 🙂, नमस्ते!");
    assert_eq!(shop::average(&[1.0, 2.0, 6.0])?, 3.0);
    assert_eq!(shop::words_in("one two")?, r#"["one","two"]"#);
    assert_eq!(shop::count_words(r#"["a b", "b"]"#)?, r#"{"a":1,"b":2}"#);
    let bill = shop::sale(r#"[{"name": "Mug", "price": 200, "tags": ["kitchen"], "sold": false}]"#, 50.0)?;
    assert!(bill.contains(r#""total":150"#), "{}", bill);
    assert_eq!(shop::withdraw(10.0, 20.0).unwrap_err(), "There's only 10 left");
    assert_eq!(shop::withdraw(10.0, 4.0)?, 6.0);
    assert!(shop::count_words("[1, 2").unwrap_err().contains("isn't JSON"));
    shop::hello()?;
    let all: Vec<_> = (0..8).map(|n| std::thread::spawn(move || (0..500).all(|_| {
        shop::greet(&format!("n{}", n)) == Ok(format!("Namaste n{}, नमस्ते!", n)) && shop::withdraw(n as f64, 100.0) == Err(format!("There's only {} left", n))
    }))).collect();
    assert!(all.into_iter().all(|t| t.join().unwrap_or(false)), "many threads");
    println!("ok");
    Ok(())
}
