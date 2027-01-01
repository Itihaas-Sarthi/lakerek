use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
#[derive(Default)]
struct Fx(u64);
impl Hasher for Fx {
    fn write(&mut self, b: &[u8]) { for c in b.chunks(8) { let mut x = [0u8; 8]; x[..c.len()].copy_from_slice(c); self.0 = (self.0.rotate_left(5) ^ u64::from_le_bytes(x)).wrapping_mul(0x517cc1b727220a95); } }
    fn write_u8(&mut self, _: u8) {}
    fn finish(&self) -> u64 { self.0 ^ self.0 >> 32 }
}
fn main() {
    let mut s = 7u64;
    let mut next = || { s = s * 16807 % 2147483647; s };
    let names: Vec<String> = (0..5000).map(|i| (0..3 + i % 6).map(|_| (97 + (next() % 26) as u8) as char).collect()).collect();
    let mut story = String::with_capacity(20_000_000);
    for i in 0..2000000 { story.push_str(&names[(next() % 5000) as usize]); story.push(if i % 12 == 11 { '\n' } else { ' ' }); }
    let mut seen: HashMap<&str, u32, BuildHasherDefault<Fx>> = HashMap::with_capacity_and_hasher(8192, Default::default());
    seen.insert("", 0);
    for w in story.as_bytes().split(|c| *c <= b' ') { if !w.is_empty() { *seen.entry(unsafe { std::str::from_utf8_unchecked(w) }).or_insert(0) += 1; } }
    let best = seen.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))).unwrap();
    println!("{} {} {} {}", story.len(), seen.len(), best.0, best.1);
}
