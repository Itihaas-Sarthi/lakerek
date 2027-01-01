use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
fn steps(mut n: u64) -> u32 { let mut s = 0; while n > 1 { if n & 1 == 0 { let z = n.trailing_zeros(); n >>= z; s += z; } else { n = (3 * n + 1) >> 1; s += 2; } } s }
fn main() {
    const N: u64 = 20000000;
    let at = AtomicU64::new(1);
    let best = std::thread::scope(|s| {
        let hs: Vec<_> = (0..std::thread::available_parallelism().map_or(1, |x| x.get())).map(|_| s.spawn(|| {
            let mut b = (0u32, 0u64);
            loop { let a = at.fetch_add(20000, Relaxed); if a > N { return b; } for n in a..(a + 20000).min(N + 1) { let s = steps(n); if s > b.0 || s == b.0 && n < b.1 { b = (s, n); } } }
        })).collect();
        hs.into_iter().map(|h| h.join().unwrap()).fold((0, 0), |a, b| if b.0 > a.0 || b.0 == a.0 && b.1 < a.1 { b } else { a })
    });
    println!("{} {}", best.1, best.0);
}
