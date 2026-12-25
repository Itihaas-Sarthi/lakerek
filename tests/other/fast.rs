pub fn collatz_steps(n: u64) -> u32 { let (mut n, mut k) = (n, 0); while n > 1 { n = if n % 2 == 0 { n / 2 } else { 3 * n + 1 }; k += 1; } k }
pub fn initials_rs(name: &str) -> String { name.split_whitespace().filter_map(|w| w.chars().next()).collect() }
pub fn scale_rs(v: &mut Vec<f64>, by: f64) { for x in v.iter_mut() { *x *= by; } }
pub fn longer_rs(words: Vec<String>, than: usize) -> Vec<String> { words.into_iter().filter(|w| w.len() > than).collect() }
pub fn is_big(x: f64) -> bool { x > 100.0 }
fn private(x: f64) -> f64 { x }
fn main() { private(1.0); }
