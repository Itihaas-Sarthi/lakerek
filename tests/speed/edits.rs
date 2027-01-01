fn made(mut s: u64, n: usize) -> Vec<u8> { (0..n).map(|_| { s = s * 16807 % 2147483647; 97 + (s % 4) as u8 }).collect() }
fn changes(a: &[u8], b: &[u8]) -> u32 {
    let n = b.len();
    let mut row: Vec<u32> = (0..=n as u32).collect();
    for (i, &x) in a.iter().enumerate() {
        let mut diag = row[0];
        let mut left = i as u32 + 1;
        row[0] = left;
        for (r, &y) in row[1..].iter_mut().zip(b) {
            let up = *r;
            left = (up + 1).min(left + 1).min(diag + (x != y) as u32);
            diag = up;
            *r = left;
        }
    }
    row[n]
}
fn main() { println!("{}", changes(&made(1, 12000), &made(77, 12000))); }
