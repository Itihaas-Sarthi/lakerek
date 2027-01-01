use std::sync::Barrier;
fn main() {
    let (w, h) = (1000usize, 1000usize);
    let mut seed = 42u64;
    // one column more on each side, a copy of the other side
    let wide = w + 2;
    let mut a = vec![0u8; wide * h];
    for y in 0..h { for x in 0..w { seed = seed * 16807 % 2147483647; if seed % 3 == 0 { a[y * wide + x + 1] = 1; } } }
    let mut b = a.clone();
    let wrap = |r: &mut [u8]| { r[0] = r[w]; r[w + 1] = r[1]; };
    for r in a.chunks_mut(wide) { wrap(r); }
    let t = std::thread::available_parallelism().map_or(1, |x| x.get()).min(8);
    let band = h.div_ceil(t);
    struct Two(*mut u8, *mut u8);
    unsafe impl Sync for Two {}
    let two = Two(a.as_mut_ptr(), b.as_mut_ptr());
    let gate = Barrier::new(t);
    let (two, gate) = (&two, &gate);
    std::thread::scope(|s| for k in 0..t { s.spawn(move || {
        let (mut from, mut to) = (two.0, two.1);
        for _ in 0..200 {
            for y in k * band..((k + 1) * band).min(h) { unsafe {
                let row = |y: usize| std::slice::from_raw_parts(from.add(y * wide), wide);
                let (u, m, d) = (row((y + h - 1) % h), row(y), row((y + 1) % h));
                let o = std::slice::from_raw_parts_mut(to.add(y * wide), wide);
                for x in 1..=w { let n = u[x - 1] + u[x] + u[x + 1] + m[x - 1] + m[x + 1] + d[x - 1] + d[x] + d[x + 1]; o[x] = ((n | m[x]) == 3) as u8; }
                o[0] = o[w]; o[w + 1] = o[1];
            } }
            gate.wait();
            std::mem::swap(&mut from, &mut to);
        }
    }); });
    println!("{}", (0..h).map(|y| a[y * wide + 1..y * wide + 1 + w].iter().map(|x| *x as u64).sum::<u64>()).sum::<u64>());
}
