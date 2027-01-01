// ---- tables that are multiplied (only added when used) ----
// c[i][j] = first + a[i][1] * b[1][j] + a[i][2] * b[2][j] + ...   for a whole table at once. Every sum is added up in the same order as
// one by one, so the answers are the same to the last bit. What makes it quick: the numbers of b are put next to each other first,
// many sums are made at the same time, in blocks that stay close to the processor, and the rows are shared out over every core.

// where the number for round i, j, k is:  rows[r0 + r1 * i + r2 * j + r3 * k], at place  p0 + p1 * i + p2 * j + p3 * k
struct Sheet { rows: Vec<*mut f64>, r: [i64; 4], p: [i64; 4] }
unsafe impl Sync for Sheet {}
unsafe impl Send for Sheet {}
impl Sheet {
    #[inline(always)]
    fn at(&self, i: i64, j: i64, k: i64) -> *mut f64 {
        let (r, p) = (&self.r, &self.p);
        unsafe { (*self.rows.get_unchecked((r[0] + r[1] * i + r[2] * j + r[3] * k) as usize)).offset((p[0] + p[1] * i + p[2] * j + p[3] * k) as isize) }
    }
    fn needs(&self, k: usize) -> bool { self.r[k] != 0 || self.p[k] != 0 }
    fn swap(&mut self, a: usize, b: usize) { self.r.swap(a, b); self.p.swap(a, b); }
}
// worth it, and are all the numbers the places are worked out with whole and small?
fn worth(n: [i64; 3], told: &[f64]) -> bool {
    n.iter().all(|x| *x >= 1 && *x <= 1 << 24) && n[0] * n[1] >= 1 && (n[0] * n[1]) as f64 * n[2] as f64 >= 400.0 && told.iter().all(|x| x.fract() == 0.0 && x.abs() <= 16777216.0)
}
type Where<'a> = &'a dyn Fn(i64, i64, i64) -> i64;
// the first place, how much each loop adds to it, the lowest and the highest place
fn steps(n: [i64; 3], f: Where) -> ([i64; 4], i64, i64) {
    let z = f(0, 0, 0);
    let s = [z, f(1, 0, 0) - z, f(0, 1, 0) - z, f(0, 0, 1) - z];
    let (mut lo, mut hi) = (z, z);
    for k in 0..3 { let d = s[k + 1].saturating_mul(n[k] - 1); if d < 0 { lo = lo.saturating_add(d) } else { hi = hi.saturating_add(d) } }
    (s, lo, hi)
}
trait Sheets { fn sheet(&self, n: [i64; 3], row: Where, place: Where) -> Option<Sheet>; }
impl Sheets for Lst<f64> {
    fn sheet(&self, n: [i64; 3], _: Where, place: Where) -> Option<Sheet> {
        let (p, lo, hi) = steps(n, place);
        let v = unsafe { &mut *self.as_ptr() };
        if lo < 0 || hi >= v.len() as i64 { return None; }
        Some(Sheet { rows: vec![v.as_mut_ptr()], r: [0; 4], p })
    }
}
impl Sheets for Lst<Lst<f64>> {
    fn sheet(&self, n: [i64; 3], row: Where, place: Where) -> Option<Sheet> {
        let (p, lo, hi) = steps(n, place);
        let (mut r, first, last) = steps(n, row);
        let v = self.seen();
        if lo < 0 || first < 0 || last >= v.len() as i64 { return None; }
        let mut rows = Vec::with_capacity((last - first + 1) as usize);
        for l in &v[first as usize..=last as usize] {
            let l = unsafe { &mut *l.as_ptr() };
            if hi >= l.len() as i64 { return None; }
            rows.push(l.as_mut_ptr());
        }
        r[0] -= first;
        Some(Sheet { rows, r, p })
    }
}
fn peek<T: Clone>(l: &Lst<T>, i: i64) -> Option<T> { l.seen().get(usize::try_from(i).ok()?).cloned() }
fn list_id<T>(l: &Lst<T>) -> usize { l.as_ptr() as *const u8 as usize }
// what's put in the table when it isn't the sum itself:  c[i * n + j] = t / 2
type Then<'a> = Option<&'a (dyn Fn(i64, i64, f64) -> f64 + Sync)>;
enum Put<'a> { In(Sheet), More(&'a Lst<f64>), Rows(&'a Lst<Lst<f64>>) }

#[inline(always)]
unsafe fn block<const R: usize, const N: usize>(n: usize, a: *const f64, b: *const f64, c: *mut f64, wide: usize) {
    let mut t = [[0f64; N]; R];
    for r in 0..R { for j in 0..N { t[r][j] = *c.add(r * wide + j); } }
    for k in 0..n {
        for r in 0..R {
            let x = *a.add(k * R + r);
            for j in 0..N { t[r][j] += x * *b.add(k * N + j); }
        }
    }
    for r in 0..R { for j in 0..N { *c.add(r * wide + j) = t[r][j]; } }
}
type Block = unsafe fn(usize, *const f64, *const f64, *mut f64, usize);
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn block_wide(n: usize, a: *const f64, b: *const f64, c: *mut f64, wide: usize) { block::<4, 12>(n, a, b, c, wide) }
fn best_block() -> (usize, usize, Block) {
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("avx2") { return (4, 12, block_wide); }
    (4, 4, block::<4, 4>)
}
// job(k) for every k below many, on as many cores as it's worth
fn all_cores(many: usize, work: f64, job: &(dyn Fn(usize) + Sync)) {
    let cores = if BESIDE.with(|b| b.get()) { 1 } else { cores_here() };
    let cores = cores.min(many).min((work / 4e6) as usize + 1);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let go = || loop { let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed); if k >= many { return; } job(k) };
    if cores < 2 { return go(); }
    with_crew(cores - 1, &go);
}
// 8 sums at a time, straight from where the numbers are. For a few rows, or a table times one row
#[inline(always)]
unsafe fn thin(nk: i64, first: Option<f64>, a: &Sheet, b: &Sheet, c: &Sheet, i: i64, from: i64, to: i64, put: &impl Fn(i64, i64, f64)) {
    let one = a.needs(2); // the number of a changes with j too
    let mut j = from;
    while j < to {
        let m = (to - j).min(8);
        let mut t = [0f64; 8];
        for q in 0..m { t[q as usize] = first.unwrap_or_else(|| *c.at(i, j + q, 0)); }
        if m == 8 && !one && b.r[2] == 0 && b.p[2] == 1 {
            for k in 0..nk { let (x, y) = (*a.at(i, j, k), b.at(i, j, k)); for q in 0..8 { t[q] += x * *y.add(q); } }
        } else if m == 8 && a.r[3] == 0 && b.r[3] == 0 {
            let (sa, sb) = (a.p[3] as isize, b.p[3] as isize);
            let (mut x, mut y) = ([std::ptr::null::<f64>(); 8], [std::ptr::null::<f64>(); 8]);
            for q in 0..8 { x[q] = a.at(i, j + q as i64, 0); y[q] = b.at(i, j + q as i64, 0); }
            for k in 0..nk as isize { for q in 0..8 { t[q] += *x[q].offset(k * sa) * *y[q].offset(k * sb); } }
        } else {
            for k in 0..nk { for q in 0..m { t[q as usize] += *a.at(i, j + q, k) * *b.at(i, j + q, k); } }
        }
        for q in 0..m { put(i, j + q, t[q as usize]); }
        j += m;
    }
}
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn thin_wide(nk: i64, first: Option<f64>, a: &Sheet, b: &Sheet, c: &Sheet, i: i64, from: i64, to: i64, put: &impl Fn(i64, i64, f64)) { thin(nk, first, a, b, c, i, from, to, put) }
unsafe fn thin_best(nk: i64, first: Option<f64>, a: &Sheet, b: &Sheet, c: &Sheet, i: i64, from: i64, to: i64, put: &impl Fn(i64, i64, f64)) {
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("avx2") { return thin_wide(nk, first, a, b, c, i, from, to, put); }
    thin(nk, first, a, b, c, i, from, to, put)
}
// None: this isn't a table times a table after all, or a list is used in two ways. Nothing has been changed then
fn sums(mut n: [i64; 3], first: Option<f64>, mut a: Sheet, mut b: Sheet, put: Put, then: Then) -> Option<(f64, Option<Lst<f64>>)> {
    let mut made: Vec<Vec<f64>> = Vec::new();
    let (high, wide) = (n[0], n[1]);
    let mut c = match &put {
        Put::In(_) => Sheet { rows: vec![], r: [0; 4], p: [0; 4] },
        Put::More(_) => {
            let mut v: Vec<f64> = Vec::new();
            v.try_reserve_exact((n[0] * n[1]) as usize).ok()?;
            made.push(v);
            Sheet { rows: vec![made[0].as_mut_ptr()], r: [0; 4], p: [0, n[1], 1, 0] }
        }
        Put::Rows(_) => {
            for _ in 0..n[0] { let mut v: Vec<f64> = Vec::new(); v.try_reserve_exact(n[1] as usize).ok()?; made.push(v); }
            Sheet { rows: made.iter_mut().map(|v| v.as_mut_ptr()).collect(), r: [0, 1, 0, 0], p: [0, 0, 1, 0] }
        }
    };
    let put = match put { Put::In(s) => { c = s; None } x => Some(x) };
    // c[..] += a[..] * b[..]: the sum goes over the loop that c doesn't look at, wherever that loop is
    if first.is_none() {
        let Some(k) = (1..4).rev().find(|k| !c.needs(*k)) else { return None };
        if k != 3 { n.swap(k - 1, 2); for s in [&mut a, &mut b, &mut c] { s.swap(k, 3); } }
    }
    if c.needs(3) { return None; }
    // every sum has a place of its own, and no place is looked at too
    let size = |k: usize| c.p[k].saturating_abs();
    let own = |a: usize, b: usize| n[b - 1] == 1 && (n[a - 1] == 1 || size(a) > 0) || size(b) > 0 && (n[a - 1] == 1 || size(a) > size(b).saturating_mul(n[b - 1] - 1));
    let fine = match (c.r[1] != 0 && n[0] > 1, c.r[2] != 0 && n[1] > 1) { (false, false) => own(1, 2) || own(2, 1), (true, false) => size(2) > 0 || n[1] == 1, (false, true) => size(1) > 0 || n[0] == 1, _ => false };
    if !fine { return None; }
    let mut used = c.rows.clone();
    used.sort();
    if used.windows(2).any(|w| w[0] == w[1]) || a.rows.iter().chain(&b.rows).any(|r| used.binary_search(r).is_ok()) { return None; }
    // a looks at i and k, b looks at j and k
    let mut c2 = c;
    if a.needs(2) && !b.needs(2) { std::mem::swap(&mut a, &mut b); }
    // the last sum of all is what t holds afterwards
    let end = std::sync::atomic::AtomicU64::new(0);
    let keep = |c: &Sheet, i: i64, j: i64, turned: bool, t: f64| {
        let (x, y) = if turned { (j, i) } else { (i, j) };
        if x == high - 1 && y == wide - 1 { end.store(t.to_bits(), std::sync::atomic::Ordering::Relaxed); }
        unsafe { *c.at(i, j, 0) = match then { Some(f) => f(x, y, t), None => t }; }
    };
    if n[0] < 8 || n[1] < 8 {
        // most rounds in the second loop
        let turned = n[1] < n[0];
        if turned { n.swap(0, 1); for s in [&mut a, &mut b, &mut c2] { s.swap(1, 2); } }
        if a.needs(2) && !b.needs(2) { std::mem::swap(&mut a, &mut b); }
        let (ni, nj, nk) = (n[0], n[1], n[2]);
        let (a, b, c) = (&a, &b, &c2);
        let part = 64;
        all_cores((ni * ((nj + part - 1) / part)) as usize, ni as f64 * nj as f64 * nk as f64, &|q| {
            let (i, j) = (q as i64 % ni, q as i64 / ni * part);
            unsafe { thin_best(nk, first, a, b, c, i, j, (j + part).min(nj), &|i, j, t| keep(c, i, j, turned, t)) }
        });
    } else {
        if a.needs(2) || b.needs(1) { return None; }
        let (ni, nj, nk) = (n[0] as usize, n[1] as usize, n[2] as usize);
        let (mr, nr, block) = best_block();
        let strips = (nj + nr - 1) / nr;
        let work = ni as f64 * nj as f64 * nk as f64;
        // the numbers of b, in strips of nr next to each other
        let mut near: Vec<f64> = Vec::new();
        near.try_reserve_exact(strips * nr * nk).ok()?;
        let np = SendBox(near.as_mut_ptr());
        let (a, b, c) = (&a, &b, &c2);
        all_cores(strips, (strips * nr * nk) as f64 * 4.0, &|s| {
            let to = unsafe { np.it().add(s * nr * nk) };
            for k in 0..nk {
                for q in 0..nr {
                    let j = s * nr + q;
                    unsafe { *to.add(k * nr + q) = if j < nj { *b.at(0, j as i64, k as i64) } else { 0.0 }; }
                }
            }
        });
        const DEEP: usize = 256;
        let rows = 32;
        let wide = strips * nr;
        all_cores((ni + rows - 1) / rows, work, &|p| {
            let from = p * rows;
            let high = rows.min(ni - from);
            let mut out = vec![0f64; rows * wide];
            for r in 0..high { for j in 0..nj { out[r * wide + j] = first.unwrap_or_else(|| unsafe { *c.at((from + r) as i64, j as i64, 0) }); } }
            let mut mine = vec![0f64; (high + mr - 1) / mr * mr * DEEP];
            let mut k0 = 0;
            while k0 < nk {
                let deep = DEEP.min(nk - k0);
                for g in 0..(high + mr - 1) / mr {
                    for r in 0..mr {
                        let i = from + g * mr + r;
                        for k in 0..deep { mine[g * mr * DEEP + k * mr + r] = if g * mr + r < high { unsafe { *a.at(i as i64, 0, (k0 + k) as i64) } } else { 0.0 }; }
                    }
                }
                for s in 0..strips {
                    let bp = unsafe { np.it().add(s * nr * nk + k0 * nr) };
                    for g in 0..(high + mr - 1) / mr { unsafe { block(deep, mine.as_ptr().add(g * mr * DEEP), bp, out.as_mut_ptr().add(g * mr * wide + s * nr), wide) } }
                }
                k0 += deep;
            }
            for r in 0..high { for j in 0..nj { keep(c, (from + r) as i64, j as i64, false, out[r * wide + j]); } }
        });
    }
    let end = f64::from_bits(end.into_inner());
    let mut row = None;
    match put {
        Some(Put::More(l)) => { let mut v = made.pop()?; unsafe { v.set_len((high * wide) as usize) } l.borrow_mut().append(&mut v); }
        Some(Put::Rows(l)) => {
            let mut all = l.borrow_mut();
            for mut v in made { unsafe { v.set_len(wide as usize) } let r = newlst(v); row = Some(r.clone()); all.push(r); }
        }
        _ => {}
    }
    Some((end, row))
}
