use std::collections::HashMap;
use std::fmt::Write;
use std::hash::{BuildHasherDefault, Hasher};
#[derive(Default)]
struct Fx(u64);
impl Hasher for Fx {
    fn write(&mut self, b: &[u8]) { for c in b.chunks(8) { let mut x = [0u8; 8]; x[..c.len()].copy_from_slice(c); self.0 = (self.0.rotate_left(5) ^ u64::from_le_bytes(x)).wrapping_mul(0x517cc1b727220a95); } }
    fn write_u8(&mut self, _: u8) {}
    fn finish(&self) -> u64 { self.0 ^ self.0 >> 32 }
}
fn main() {
    let mut money: HashMap<String, i64, BuildHasherDefault<Fx>> = HashMap::with_capacity_and_hasher(100000, Default::default());
    money.insert("none".into(), 0);
    for i in 0..50000 { money.insert(format!("account {i}"), 1000); }
    let (mut s, mut done) = (5u64, 0);
    let mut next = || { s = s * 16807 % 2147483647; s };
    let (mut a, mut b) = (String::new(), String::new());
    for _ in 0..3000000 {
        a.clear(); b.clear();
        let _ = write!(a, "account {}", next() % 50000);
        let _ = write!(b, "account {}", next() % 50000);
        let n = (next() % 300) as i64;
        if a == b { continue; }
        let f = money.get_mut(a.as_str()).unwrap();
        if *f >= n { *f -= n; *money.get_mut(b.as_str()).unwrap() += n; done += 1; }
    }
    println!("{} {} {}", done, money.values().max().unwrap(), money.values().sum::<i64>());
}
