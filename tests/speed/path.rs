fn main() {
    let (w, h) = (5000usize, 5000usize);
    let wide = w + 2; // a wall all around, so the sides need no check
    let mut steps = vec![u32::MAX; wide * (h + 2)]; // 0 is a wall
    let mut s = 99u64;
    for x in 0..wide { steps[x] = 0; steps[(h + 1) * wide + x] = 0; }
    for y in 1..=h { steps[y * wide] = 0; steps[y * wide + w + 1] = 0; for x in 1..=w { s = s * 16807 % 2147483647; if s % 10 < 3 { steps[y * wide + x] = 0; } } }
    steps[wide + 1] = 1;
    let mut q: Vec<u32> = Vec::with_capacity(w * h);
    q.push(wide as u32 + 1);
    let mut i = 0;
    while i < q.len() {
        let p = q[i] as usize; i += 1;
        let d = steps[p] + 1;
        for t in [p + 1, p - 1, p + wide, p - wide] { if steps[t] == u32::MAX { steps[t] = d; q.push(t as u32); } }
    }
    println!("{} {}", q.len(), steps[q[q.len() - 1] as usize] - 1);
}
