// a store for all of a tree's parts, as an expert would, and a core for each tree
#[derive(Clone, Copy)]
struct T { l: u32, r: u32 }
fn grow(a: &mut Vec<T>, deep: u32) -> u32 {
    let t = if deep == 0 { T { l: u32::MAX, r: u32::MAX } } else { let l = grow(a, deep - 1); let r = grow(a, deep - 1); T { l, r } };
    a.push(t);
    a.len() as u32 - 1
}
fn size(a: &[T], t: u32) -> u64 { let x = a[t as usize]; if x.l == u32::MAX { 1 } else { size(a, x.l) + size(a, x.r) + 1 } }
fn main() {
    let mut keep = Vec::with_capacity(1 << 19);
    let k = grow(&mut keep, 18);
    let n = std::sync::atomic::AtomicU32::new(0);
    let total: u64 = std::thread::scope(|s| {
        let hs: Vec<_> = (0..std::thread::available_parallelism().map_or(1, |x| x.get())).map(|_| s.spawn(|| {
            let (mut a, mut t) = (Vec::with_capacity(1 << 15), 0);
            while n.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 1000 { a.clear(); let r = grow(&mut a, 14); t += size(&a, r); }
            t
        })).collect();
        hs.into_iter().map(|h| h.join().unwrap()).sum()
    });
    println!("{} {}", total, size(&keep, k));
}
