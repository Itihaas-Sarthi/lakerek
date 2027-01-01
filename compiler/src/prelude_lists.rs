
// ---- dictionaries: keys are text, kept in the order they were added ----
type Dct<T> = std::rc::Rc<RefCell<(Vec<(Name, T)>, Places)>>;
// A word in a dictionary. Up to 23 bytes are kept right here, beside what belongs to it, so a short word needs no memory of its own.
// The last byte says how many there are, or 255 for a longer word that's somewhere else
#[repr(C)]
union Name { here: [u8; 24], far: std::mem::ManuallyDrop<Far> }
#[repr(C)]
struct Far { word: Box<str>, end: [u8; 24 - std::mem::size_of::<Box<str>>()] }
impl Name {
    fn new(t: &str) -> Name {
        if t.len() > 23 { return Name { far: std::mem::ManuallyDrop::new(Far { word: t.into(), end: [255; 24 - std::mem::size_of::<Box<str>>()] }) }; }
        let mut here = [0u8; 24];
        here[..t.len()].copy_from_slice(t.as_bytes());
        here[23] = t.len() as u8;
        Name { here }
    }
    #[inline(always)]
    fn size(&self) -> u8 { unsafe { std::ptr::read((self as *const Name as *const u8).add(23)) } }
}
impl std::ops::Deref for Name {
    type Target = str;
    #[inline(always)]
    fn deref(&self) -> &str {
        let n = self.size();
        unsafe { if n < 24 { std::str::from_utf8_unchecked(std::slice::from_raw_parts(self as *const Name as *const u8, n as usize)) } else { &self.far.word } }
    }
}
impl Drop for Name { #[inline(always)] fn drop(&mut self) { if self.size() > 23 { unsafe { std::mem::ManuallyDrop::drop(&mut self.far) } } } }
impl Clone for Name { #[inline(always)] fn clone(&self) -> Name { if self.size() > 23 { Name::new(self) } else { Name { here: unsafe { self.here } } } } }
impl PartialEq for Name { fn eq(&self, o: &Name) -> bool { same_word(self, o) } }
impl std::fmt::Display for Name { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(self) } }
// Where each word is in the rows. A place holds 0 when it's empty, or the row's number + 1, with the high bits of the word's mix in front.
// The mix says where to start looking. A dictionary with only a few words has no places: looking at them one by one is just as quick.
// `last` is the row that was found last, because most programs look at a word and then change it:  seen[w] = (seen[w] or 0) + 1
struct Places { at: Vec<u32>, last: std::sync::atomic::AtomicUsize, mix: (u64, u64) }
const FEW: usize = 8;
// the rows say it all
impl PartialEq for Places { fn eq(&self, _: &Places) -> bool { true } }
impl Clone for Places { fn clone(&self) -> Places { Places { at: self.at.clone(), last: std::sync::atomic::AtomicUsize::new(0), mix: self.mix } } }
// how a dictionary finds its words. Every run mixes them in its own secret way, so nobody can send words that all end up in one place
fn mixer() -> (u64, u64) {
    static SECRET: std::sync::OnceLock<(u64, u64)> = std::sync::OnceLock::new();
    *SECRET.get_or_init(|| {
        use std::hash::{BuildHasher, Hasher};
        let one = || std::collections::hash_map::RandomState::new().build_hasher().finish();
        (one() | 1, one() | 1)
    })
}
#[inline(always)]
fn fold(a: u64, b: u64) -> u64 { let r = a as u128 * b as u128; r as u64 ^ (r >> 64) as u64 }
#[inline(always)]
unsafe fn eight(t: &[u8], i: usize) -> u64 { u64::from_le((t.as_ptr().add(i) as *const u64).read_unaligned()) }
#[inline(always)]
unsafe fn four(t: &[u8], i: usize) -> u64 { u32::from_le((t.as_ptr().add(i) as *const u32).read_unaligned()) as u64 }
#[inline(always)]
fn mixed(t: &str, mix: (u64, u64)) -> u32 {
    let (t, n) = (t.as_bytes(), t.len());
    let mut at = mix.0 ^ n as u64;
    unsafe {
        if n > 16 {
            let mut i = 0;
            while i + 16 < n {
                at = fold(eight(t, i) ^ at, eight(t, i + 8) ^ mix.1);
                i += 16;
            }
            at = fold(eight(t, n - 16) ^ at, eight(t, n - 8) ^ mix.1);
        } else {
            let (x, y) = if n >= 8 { (eight(t, 0), eight(t, n - 8)) } else if n >= 4 { (four(t, 0), four(t, n - 4)) } else if n > 0 { ((t[0] as u64) << 16 | (t[n / 2] as u64) << 8 | t[n - 1] as u64, 0) } else { (0, 0) };
            at = fold(x ^ at, y ^ mix.1);
        }
    }
    (fold(at, mix.0) >> 32) as u32
}
// the same text? Short ones are looked at in two big bites
#[inline(always)]
fn same_word(a: &str, b: &str) -> bool {
    let (a, b, n) = (a.as_bytes(), b.as_bytes(), a.len());
    if n != b.len() { return false; }
    unsafe {
        if n > 16 { a == b }
        else if n >= 8 { (eight(a, 0) ^ eight(b, 0)) | (eight(a, n - 8) ^ eight(b, n - 8)) == 0 }
        else if n >= 4 { (four(a, 0) ^ four(b, 0)) | (four(a, n - 4) ^ four(b, n - 4)) == 0 }
        else { n == 0 || a[0] == b[0] && a[n / 2] == b[n / 2] && a[n - 1] == b[n - 1] }
    }
}
// is this the word of a row? The 24 bytes of a name can always be read, so the size and the letters are checked in one go
#[inline(always)]
fn is_word(a: &Name, k: &str) -> bool {
    let (n, t) = (k.len(), k.as_bytes());
    if n > 16 { return same_word(a, k); }
    let b = unsafe { std::slice::from_raw_parts(a as *const Name as *const u8, 24) };
    let other = unsafe {
        if n >= 8 { (eight(b, 0) ^ eight(t, 0)) | (eight(b, n - 8) ^ eight(t, n - 8)) }
        else if n >= 4 { (four(b, 0) ^ four(t, 0)) | (four(b, n - 4) ^ four(t, n - 4)) }
        else if n > 0 { ((b[0] ^ t[0]) | (b[n / 2] ^ t[n / 2]) | (b[n - 1] ^ t[n - 1])) as u64 }
        else { 0 }
    };
    (a.size() as u64 ^ n as u64) | other == 0
}
impl Places {
    fn new() -> Places { Places { at: Vec::new(), last: std::sync::atomic::AtomicUsize::new(0), mix: mixer() } }
    #[inline(always)]
    fn last(&self) -> usize { self.last.load(std::sync::atomic::Ordering::Relaxed) }
    #[inline(always)]
    fn found(&self, row: usize) -> usize { self.last.store(row, std::sync::atomic::Ordering::Relaxed); row }
    // the row with this word, or the empty place where it'd go
    #[inline(always)]
    fn look<T>(&self, rows: &[(Name, T)], k: &str, h: u32) -> Result<usize, usize> {
        let most = self.at.len() - 1;
        let mut p = h as usize & most;
        loop {
            let e = unsafe { *self.at.get_unchecked(p) }; // most is one less than a power of 2, so p is never past the end
            if e == 0 { return Err(p); }
            if (e ^ h) & !(most as u32) == 0 {
                let i = (e & most as u32) as usize - 1;
                if is_word(&rows[i].0, k) { return Ok(i); }
            }
            p = (p + 1) & most;
        }
    }
    // room for twice as many places, so at most half of them are ever taken
    #[cold]
    #[inline(never)]
    fn more<T>(&mut self, rows: &[(Name, T)]) {
        if rows.len() >= 1 << 30 { die(0, "This dictionary is too big.".to_string(), "") }
        let size = (rows.len() * 2 + 2).next_power_of_two().max(self.at.len() * 2).max(FEW * 4);
        self.at = Vec::new();
        self.at = vec![0; size];
        let most = size - 1;
        for (i, r) in rows.iter().enumerate() {
            let h = mixed(&r.0, self.mix);
            let mut p = h as usize & most;
            while self.at[p] != 0 { p = (p + 1) & most; }
            self.at[p] = h & !(most as u32) | (i as u32 + 1);
        }
    }
}
// the row with this word
#[inline]
fn drow<T>(m: &(Vec<(Name, T)>, Places), k: &str) -> Option<usize> {
    let (rows, places) = (&m.0[..], &m.1);
    let l = places.last();
    if l < rows.len() && is_word(&rows[l].0, k) { return Some(l); }
    if places.at.is_empty() { return rows.iter().position(|r| is_word(&r.0, k)).map(|i| places.found(i)); }
    places.look(rows, k, mixed(k, places.mix)).ok().map(|i| places.found(i))
}
// a word that isn't there yet
fn dnew<T>(m: &mut (Vec<(Name, T)>, Places), k: &str, x: T) {
    let (rows, places) = (&mut m.0, &mut m.1);
    if rows.len() >= FEW || !places.at.is_empty() {
        if (rows.len() + 1) * 2 > places.at.len() { places.more(rows); }
        let h = mixed(k, places.mix);
        if let Err(p) = places.look(rows, k, h) { places.at[p] = h & !(places.at.len() as u32 - 1) | (rows.len() as u32 + 1); }
    }
    places.found(rows.len());
    rows.push((Name::new(k), x));
}
fn newdct<T>(v: Vec<(String, T)>) -> Dct<T> {
    let mut m = (Vec::with_capacity(v.len()), Places::new());
    for (k, x) in v {
        match drow(&m, &k) { Some(i) => m.0[i].1 = x, None => dnew(&mut m, &k, x) }
    }
    std::rc::Rc::new(RefCell::new(m))
}
#[inline]
fn dset<T, K: AsRef<str>>(d: &Dct<T>, k: K, x: T) {
    let m = unsafe { &mut *d.as_ptr() }; // the word and what goes in are worked out before this
    match drow(m, k.as_ref()) {
        Some(i) => { let old = std::mem::replace(&mut m.0[i].1, x); drop(old); }
        None => dnew(m, k.as_ref(), x),
    }
}
#[inline]
fn dget<T: Clone>(d: &Dct<T>, k: &str, line: usize) -> T {
    let m = d.seen();
    match drow(m, k) {
        Some(i) => m.0[i].1.clone(),
        None => no_word(k, line),
    }
}
#[cold]
#[inline(never)]
fn no_word(k: &str, line: usize) -> ! {
    die(line, format!("This dictionary has nothing called \"{}\".", k), &format!("check first, like: if ages has \"{0}\"   or say what to use then:  ages[\"{0}\"] or 0", k))
}
#[inline]
fn dget_or<T: Clone>(d: &Dct<T>, k: &str, other: T) -> T {
    let m = d.seen();
    drow(m, k).map_or(other, |i| m.0[i].1.clone())
}
fn dempty<T>(d: &Dct<T>) {
    let mut m = d.borrow_mut();
    m.0.clear();
    m.1.at.clear();
}
#[inline]
fn dhas<T>(d: &Dct<T>, k: &str) -> bool { drow(d.seen(), k).is_some() }
fn dremove<T>(d: &Dct<T>, k: &str) {
    let mut b = d.borrow_mut();
    let m = &mut *b;
    let Some(i) = drow(m, k) else { return };
    let (rows, mix) = (&m.0, m.1.mix);
    let at = &mut m.1.at;
    if !at.is_empty() {
        // empties its place, and moves the ones after it that'd no longer be found
        let most = at.len() - 1;
        let mut p = mixed(k, mix) as usize & most;
        while at[p] as usize & most != i + 1 { p = (p + 1) & most; }
        let mut q = p;
        loop {
            q = (q + 1) & most;
            if at[q] == 0 { break; }
            let home = mixed(&rows[(at[q] as usize & most) - 1].0, mix) as usize & most;
            if q.wrapping_sub(home) & most >= q.wrapping_sub(p) & most { at[p] = at[q]; p = q; }
        }
        at[p] = 0;
        // the rows after it move up one
        if i + 1 < rows.len() {
            let (gone, most) = (i as u32 + 1, most as u32);
            for e in at.iter_mut() { *e -= (*e & most > gone) as u32; }
        }
    }
    m.0.remove(i);
}
fn dkeys<T>(d: &Dct<T>) -> Lst<String> {
    newlst(d.borrow().0.iter().map(|p| p.0.to_string()).collect())
}
#[inline]
fn dlen<T>(d: &Dct<T>) -> f64 { d.seen().0.len() as f64 }
fn dtxt<T: Show>(d: &Dct<T>) -> String {
    let m = d.borrow();
    let parts: Vec<String> = m.0.iter().map(|(k, v)| format!("{}: {}", k, v.show())).collect();
    format!("{{{}}}", parts.join(", "))
}
impl<T: Show> Show for Dct<T> {
    fn show(&self) -> String { dtxt(self) }
}
impl<T: Dup> Dup for Dct<T> {
    fn dup(&self) -> Self { let m = self.borrow(); std::rc::Rc::new(RefCell::new((m.0.iter().map(|(k, x)| (k.clone(), x.dup())).collect(), m.1.clone()))) }
}

// a number as a word to look up, written in a small place. Only numbers that aren't whole or are very big become a text of their own
enum NumKey { Here([u8; 24], usize, usize), Far(String) }
impl std::ops::Deref for NumKey {
    type Target = str;
    #[inline(always)]
    fn deref(&self) -> &str { match self { NumKey::Here(b, from, size) => unsafe { std::str::from_utf8_unchecked(b.get_unchecked(*from..*from + *size)) }, NumKey::Far(t) => t } }
}
impl AsRef<str> for NumKey { #[inline(always)] fn as_ref(&self) -> &str { self } }
// Up to 8 digits are worked out beside each other and written in one go: the processor can then read them back right away
#[inline(always)]
fn eight_digits(n: u64) -> u64 {
    let two = n / 10000 | (n % 10000) << 32;
    let four = (two * 10486 >> 20) & 0x7F_0000_007F;
    let four = four | (two - four * 100) << 16;
    let all = (four * 103 >> 10) & 0x000F_000F_000F_000F;
    all | (four - all * 10) << 8
}
#[inline(always)]
fn whole_key(x: i64) -> NumKey {
    if (x as u64) < 100_000_000 {
        let all = eight_digits(x as u64);
        let none = (all | 1 << 56).trailing_zeros() as usize / 8; // zeros in front
        let mut b = [0u8; 24];
        b[..8].copy_from_slice(&((all | 0x3030_3030_3030_3030) >> (none * 8)).to_le_bytes());
        return NumKey::Here(b, 0, 8 - none);
    }
    long_key(x)
}
fn long_key(x: i64) -> NumKey {
    let (mut b, mut at, mut n) = ([0u8; 24], 24, x.unsigned_abs());
    loop {
        at -= 1;
        b[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 { break; }
    }
    if x < 0 { at -= 1; b[at] = b'-'; }
    NumKey::Here(b, at, 24 - at)
}
#[inline]
fn num_key(x: f64) -> NumKey { if x.abs() < 1e15 && x.fract() == 0.0 { whole_key(x as i64) } else { NumKey::Far(numtxt(x)) } }

// ---- putting lists in order ----
// Always the same answer as comparing them two by two and keeping equal ones in the order they were in
trait Order: PartialOrd + Sized {
    fn in_order(v: &mut Vec<Self>);
    // the places of the things, in the order they should be in. None when there's no quick way
    fn places(v: &[Self], down: bool) -> Option<Vec<u32>>;
}
// what isn't a number (0 times endless) comes after all the numbers
fn by_two<T: PartialOrd>(a: &T, b: &T) -> std::cmp::Ordering { a.partial_cmp(b).unwrap_or_else(|| a.partial_cmp(a).is_none().cmp(&b.partial_cmp(b).is_none())) }
fn bits(x: u64) -> u32 { 64 - x.leading_zeros() }
// Long lists of numbers aren't compared, but put in heaps by a few bits at a time, the lowest bits first
trait Digits: Copy + Default + Ord + Send + Sync { fn low(self, by: u32) -> usize; }
impl Digits for u32 { #[inline(always)] fn low(self, by: u32) -> usize { (self >> by) as usize } }
impl Digits for u64 { #[inline(always)] fn low(self, by: u32) -> usize { (self >> by) as usize } }
// Only the bits from `from` up to `to` matter, and the others are in order already. `b` is as long as `a`. Says if the answer ended up in `b`
fn heaps_in<K: Digits>(a: &mut [K], b: &mut [K], from: u32, to: u32) -> bool {
    let n = a.len();
    assert!(n == b.len() && n < u32::MAX as usize);
    if n < 300 || to <= from { a.sort_unstable(); return false; }
    let wide = if n < 1500 || n > 2_000_000 { 8 } else { 11 };
    let times = ((to - from + wide - 1) / wide) as usize;
    let (size, most) = (1usize << wide, (1usize << wide) - 1);
    let mut many = vec![0u32; size * times];
    for k in a.iter() { for (t, m) in many.chunks_exact_mut(size).enumerate() { m[k.low(from + t as u32 * wide) & most] += 1; } }
    let (mut a, mut b, mut moved) = (a, b, false);
    for (t, m) in many.chunks_exact_mut(size).enumerate() {
        if m.iter().any(|x| *x as usize == n) { continue; } // they all go in one heap
        let mut at = 0;
        for x in m.iter_mut() { let here = *x; *x = at; at += here; }
        for k in a.iter() {
            let x = &mut m[k.low(from + t as u32 * wide) & most];
            unsafe { *b.get_unchecked_mut(*x as usize) = *k; } // every heap was counted, so it has room
            *x += 1;
        }
        std::mem::swap(&mut a, &mut b);
        moved = !moved;
    }
    moved
}
fn heaps<K: Digits>(v: &mut Vec<K>, from: u32, to: u32) {
    let mut other: Vec<K> = vec![K::default(); v.len()];
    if v.len() < 200_000 || to < from + 12 || !heaps_every_core(v, &mut other, from, to) {
        if heaps_in(v, &mut other, from, to) { *v = other; }
    }
}
// Very long ones: every core puts a piece in 256 heaps by the highest bits, and then the heaps are put in order beside each other
fn heaps_every_core<K: Digits>(v: &mut [K], other: &mut [K], from: u32, to: u32) -> bool {
    use std::sync::atomic::{AtomicUsize, Ordering::*};
    let cores = cores_here().min(16);
    if cores < 2 || BESIDE.with(|b| b.get()) { return false; }
    let (n, top) = (v.len(), to.max(from + 8) - 8);
    let size = n / cores + 1;
    let heap = |k: K| k.low(top) & 255;
    struct Raw<K>(*mut K);
    unsafe impl<K> Sync for Raw<K> {}
    impl<K> Raw<K> { fn at(&self, i: usize) -> *mut K { unsafe { self.0.add(i) } } }
    let (a, b) = (Raw(v.as_mut_ptr()), Raw(other.as_mut_ptr()));
    let piece = |c: usize| unsafe { std::slice::from_raw_parts(a.at((c * size).min(n)) as *const K, size.min(n - (c * size).min(n))) };
    // how many of each heap are in each piece, and later where they go
    let mut many = vec![[0usize; 256]; cores];
    let spots = Raw(many.as_mut_ptr());
    let mut ends = [0usize; 257];
    let borders = Raw(ends.as_mut_ptr());
    let (one, two, three) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
    let (counted, ready, moved) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
    let until = |x: &AtomicUsize, n: usize| while x.load(Acquire) < n { std::thread::yield_now(); };
    // every number below is taken by one core only, so no two of them write in the same place
    let lead = AtomicUsize::new(0);
    let work = || {
        loop {
            let c = one.fetch_add(1, Relaxed);
            if c >= cores { break; }
            let m = unsafe { &mut *spots.at(c) };
            for k in piece(c) { m[heap(*k)] += 1; }
            counted.fetch_add(1, Release);
        }
        if lead.fetch_add(1, Relaxed) == 0 {
            until(&counted, cores);
            let mut at = 0;
            for h in 0..256 {
                unsafe { *borders.at(h) = at; }
                for c in 0..cores { let m = unsafe { &mut (*spots.at(c))[h] }; let here = *m; *m = at; at += here; }
            }
            unsafe { *borders.at(256) = at; }
            ready.store(1, Release);
        }
        until(&ready, 1);
        loop {
            let c = two.fetch_add(1, Relaxed);
            if c >= cores { break; }
            let m = unsafe { &mut *spots.at(c) };
            for k in piece(c) { let x = &mut m[heap(*k)]; unsafe { *b.at(*x) = *k; } *x += 1; }
            moved.fetch_add(1, Release);
        }
        until(&moved, cores);
        loop {
            let h = three.fetch_add(1, Relaxed);
            if h >= 256 { break; }
            let (s, z) = unsafe { (*borders.at(h), *borders.at(h + 1)) };
            if s == z { continue; }
            let (x, y) = unsafe { (std::slice::from_raw_parts_mut(b.at(s), z - s), std::slice::from_raw_parts_mut(a.at(s), z - s)) };
            if !heaps_in(x, y, from, top) { y.copy_from_slice(x); }
        }
    };
    with_crew(cores - 1, &work);
    true
}
// is that quicker than comparing n of them?
fn heaps_help(n: usize, bits: u32) -> bool { let t = (bits as usize + 10) / 11; n > 300 && n < u32::MAX as usize && t * (3000 + n * 2) < n * n.ilog2() as usize * 2 }
// a number as bits that come in the same order as the numbers
#[inline(always)]
fn to_key(x: f64) -> u64 { let b = x.to_bits(); b ^ (((b as i64 >> 63) as u64) | 1 << 63) }
#[inline(always)]
fn from_key(k: u64) -> f64 { f64::from_bits(k ^ ((k >> 63).wrapping_sub(1) | 1 << 63)) }
// what kind of numbers are these? (one that isn't a number, or a zero with a minus; steps down; the smallest; the biggest; only whole ones)
fn look_over(v: &[f64]) -> (bool, usize, f64, f64, bool) {
    const M: f64 = 6755399441055744.0; // adding this takes the part after the dot away
    let (mut odd, mut steps, mut low, mut high, mut whole) = (false, 0, f64::INFINITY, f64::NEG_INFINITY, true);
    for (i, p) in v.chunks(1024).enumerate() {
        odd |= p.iter().fold(false, |o, x| o | (*x != *x) | (x.to_bits() == 1 << 63));
        steps += v[(i * 1024).max(1) - 1..i * 1024 + p.len()].windows(2).fold(0u64, |d, w| d + (w[1] < w[0]) as u64) as usize;
        for x in p { low = if *x < low { *x } else { low }; high = if *x > high { *x } else { high }; }
        whole = whole && p.iter().fold(true, |ok, x| ok & ((*x + M) - M == *x));
    }
    (odd, steps, low, high, whole && low > -1e15 && high < 1e15)
}
const UP: f64 = 4503599627370496.0; // 2^52: a small whole number added to it is in the lowest bits
#[inline(always)]
fn low_part(x: f64, low: f64) -> u32 { (x - low + UP).to_bits() as u32 }
impl Order for f64 {
    fn in_order(v: &mut Vec<f64>) {
        let n = v.len();
        if n < 2 { return; }
        let (odd, steps, low, high, whole) = look_over(v);
        // then only comparing gives the same order as always
        if odd { v.sort_by(by_two); return; }
        if steps == 0 { return; }
        if steps < n / 64 || n - 1 - steps < n / 64 { v.sort_by(by_two); return; }
        if whole && high - low < 4294967296.0 && heaps_help(n, bits((high - low) as u64)) {
            let mut k: Vec<u32> = v.iter().map(|x| low_part(*x, low)).collect();
            heaps(&mut k, 0, bits((high - low) as u64));
            v.iter_mut().zip(k).for_each(|(x, k)| *x = k as f64 + low);
            return;
        }
        if n > 300 {
            let least = to_key(low);
            let all = v.iter().fold(0, |a, x| a | (to_key(*x) - least));
            let (from, to) = (all.trailing_zeros(), bits(all));
            if heaps_help(n, to - from) {
                let mut k: Vec<u64> = v.iter().map(|x| to_key(*x) - least).collect();
                heaps(&mut k, from, to);
                v.iter_mut().zip(k).for_each(|(x, k)| *x = from_key(k + least));
                return;
            }
        }
        v.sort_unstable_by(by_two);
    }
    fn places(v: &[f64], down: bool) -> Option<Vec<u32>> {
        let n = v.len();
        if n >= u32::MAX as usize || v.iter().fold(false, |o, x| o | (*x != *x)) { return None; }
        let (_, _, low, high, whole) = look_over(v);
        let (to, mut k): (u32, Vec<u64>) = if whole && high - low < 4294967296.0 {
            let span = (high - low) as u32;
            (32 + bits(span as u64), v.iter().enumerate().map(|(i, x)| { let k = low_part(*x, low); ((if down { span - k } else { k }) as u64) << 32 | i as u64 }).collect())
        } else {
            let key = |x: f64| { let k = to_key(x + 0.0); if down { !k } else { k } }; // + 0.0 makes -0 the same as 0
            let least = v.iter().fold(u64::MAX, |l, x| l.min(key(*x)));
            let all = v.iter().fold(0, |a, x| a | (key(*x) - least));
            let by = all.trailing_zeros().min(63);
            if bits(all >> by) > 32 {
                let mut k: Vec<(u64, u32)> = v.iter().enumerate().map(|(i, x)| (key(*x), i as u32)).collect();
                if k.windows(2).any(|w| w[0].0 > w[1].0) { k.sort_unstable(); }
                return Some(k.into_iter().map(|k| k.1).collect());
            }
            (32 + bits(all >> by), v.iter().enumerate().map(|(i, x)| ((key(*x) - least) >> by) << 32 | i as u64).collect())
        };
        if k.windows(2).any(|w| w[0] > w[1]) { if heaps_help(n, to - 32) { heaps(&mut k, 32, to) } else { k.sort_unstable() } }
        Some(k.into_iter().map(|k| k as u32).collect())
    }
}
// Text: 8 letters at a time as one big number, after the letters they all start with
fn bite(t: &str, at: usize) -> u64 {
    let t = &t.as_bytes()[at.min(t.len())..];
    if t.len() >= 8 { u64::from_be_bytes(t[..8].try_into().unwrap()) } else { let mut b = [0u8; 8]; b[..t.len()].copy_from_slice(t); u64::from_be_bytes(b) }
}
fn words_in_order(v: &[String], k: &mut [(u64, u32)], at: usize, down: bool) {
    for p in k.iter_mut() { let b = bite(&v[p.1 as usize], at); p.0 = if down { !b } else { b }; }
    if k.windows(2).any(|w| w[0] > w[1]) { k.sort_unstable(); }
    // the ones that are still the same are put in order by what comes after
    let mut i = 0;
    while i < k.len() {
        let mut z = i + 1;
        while z < k.len() && k[z].0 == k[i].0 { z += 1; }
        if z - i > 1 {
            let same = &mut k[i..z];
            let long = v[same[0].1 as usize].len();
            let level = same.iter().all(|p| v[p.1 as usize].len() == long);
            if !level || long > at + 8 {
                let short = same.iter().any(|p| v[p.1 as usize].len() <= at + 8);
                if same.len() > 16 && !short && at < 4000 { words_in_order(v, same, at + 8, down) }
                else { same.sort_unstable_by(|a, b| { let o = v[a.1 as usize].as_bytes()[at.min(v[a.1 as usize].len())..].cmp(&v[b.1 as usize].as_bytes()[at.min(v[b.1 as usize].len())..]); (if down { o.reverse() } else { o }).then(a.1.cmp(&b.1)) }) }
            }
        }
        i = z;
    }
}
impl Order for String {
    fn in_order(v: &mut Vec<String>) {
        let n = v.len();
        if n < 32 || n >= u32::MAX as usize { v.sort_unstable(); return; }
        // nearly in order already: then comparing them is quicker. A few places tell
        let steps = v.windows(2).take(256).filter(|w| w[1] < w[0]).count();
        if steps < 8 || steps > n.min(257) - 9 { v.sort(); return; }
        let order = String::places(v, false).unwrap();
        move_around(v, &order);
    }
    fn places(v: &[String], down: bool) -> Option<Vec<u32>> {
        if v.len() >= u32::MAX as usize { return None; }
        let Some(first) = v.first() else { return Some(Vec::new()) };
        let mut start = first.len();
        for t in v { if start == 0 { break; } start = first.as_bytes()[..start].iter().zip(t.as_bytes()).take_while(|(a, b)| a == b).count(); }
        let mut k: Vec<(u64, u32)> = (0..v.len() as u32).map(|i| (0, i)).collect();
        words_in_order(v, &mut k, start, down);
        Some(k.into_iter().map(|k| k.1).collect())
    }
}
impl Order for bool {
    fn in_order(v: &mut Vec<bool>) { let no = v.iter().filter(|x| !**x).count(); for (i, x) in v.iter_mut().enumerate() { *x = i >= no; } }
    fn places(v: &[bool], down: bool) -> Option<Vec<u32>> {
        if v.len() >= u32::MAX as usize { return None; }
        let with = |x: bool| v.iter().enumerate().filter(move |p| *p.1 == x).map(|p| p.0 as u32);
        Some(with(down).chain(with(!down)).collect())
    }
}
// puts things in this order. Every place is in `order` exactly once
fn move_around<T>(v: &mut Vec<T>, order: &[u32]) {
    assert!(order.len() == v.len());
    let mut new: Vec<T> = Vec::with_capacity(v.len());
    unsafe {
        v.set_len(0); // they've moved to the new list
        for (i, p) in order.iter().enumerate() { new.as_mut_ptr().add(i).write(v.as_ptr().add(*p as usize).read()); }
        new.set_len(order.len());
    }
    *v = new;
}
fn lsort<T: Order>(l: &Lst<T>) { T::in_order(&mut l.borrow_mut()) }
fn lsort_by<T: Clone, K: Order>(l: &Lst<T>, keys: Lst<K>, down: bool) {
    let k = keys.borrow();
    if k.len() == l.borrow().len() {
        if let Some(order) = K::places(&k, down) { move_around(&mut l.borrow_mut(), &order); return; }
    }
    let mut order: Vec<usize> = (0..k.len()).collect();
    order.sort_by(|a, b| { let o = by_two(&k[*a], &k[*b]); if down { o.reverse() } else { o } });
    let old = l.borrow().clone();
    *l.borrow_mut() = order.into_iter().filter_map(|i| old.get(i).cloned()).collect();
}

// ---- room for what's coming ----
// not more than a million at once: a loop may stop early
fn room_for(n: i64) -> usize { n.clamp(0, 1 << 20) as usize }
fn more_room<T>(l: &Lst<T>, n: i64) { if n > 8 { l.borrow_mut().reserve(room_for(n)); } }

// ---- a row that's made from the one above it (see rows in lists.rs) ----
#[inline(always)]
fn same_letter(a: &str, b: &str) -> bool { if a.len() == 1 && b.len() == 1 { a.as_bytes()[0] == b.as_bytes()[0] } else { a == b } }
// was: the place and the number that were added last
#[inline(always)]
fn lget_last(was: &(i64, f64), l: &Lst<f64>, i: i64, line: usize) -> f64 { if i == was.0 { was.1 } else { lget_whole(l, i, line) } }
#[inline(always)]
fn one_if(c: bool) -> i64 { c as i64 }
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn as_part(n: i64) -> f64 { unsafe { use std::arch::x86_64::*; _mm_cvtsd_f64(_mm_cvtsi64_sd(_mm_setzero_pd(), n)) } }
#[cfg(not(target_arch = "x86_64"))]
#[inline(always)]
fn as_part(n: i64) -> f64 { n as f64 }
// the same answers as min2 and max2, also for 0 beside -0 and for things that aren't a number
#[inline(always)]
fn min_quick(a: f64, b: f64) -> f64 {
    if a != a || b != b { return odd_ones(a, b, false); }
    #[cfg(target_arch = "x86_64")]
    unsafe { use std::arch::x86_64::*; return _mm_cvtsd_f64(_mm_min_sd(_mm_set_sd(b), _mm_set_sd(a))); }
    #[cfg(not(target_arch = "x86_64"))]
    if b < a { b } else { a }
}
#[inline(always)]
fn max_quick(a: f64, b: f64) -> f64 {
    if a != a || b != b { return odd_ones(a, b, true); }
    #[cfg(target_arch = "x86_64")]
    unsafe { use std::arch::x86_64::*; return _mm_cvtsd_f64(_mm_max_sd(_mm_set_sd(b), _mm_set_sd(a))); }
    #[cfg(not(target_arch = "x86_64"))]
    if b > a { b } else { a }
}
#[cold]
#[inline(never)]
fn odd_ones(a: f64, b: f64, most: bool) -> f64 { if most { max2(a, b) } else { min2(a, b) } }

// ---- looking through a whole list ----
// Whole numbers can be added in any order while nothing gets past 2^53, so then four are added at a time. With decimals it's one by one
fn lsum(l: &Lst<f64>, _line: usize) -> f64 {
    const M: f64 = 6755399441055744.0; // adding this takes the part after the dot away
    let v = l.borrow();
    let (mut sum, mut left) = (0.0, 9007199254740992.0);
    for (i, p) in v.chunks(1024).enumerate() {
        let (fours, rest) = p.split_at(p.len() & !3);
        let (mut more, mut most, mut parts) = sum_fours(fours);
        for x in rest { more += x; most = most.max(x.abs()); parts |= ((x + M) - M).to_bits() ^ x.to_bits(); }
        left -= most * p.len() as f64;
        if !(most < 1e12 && left > 0.0 && parts == 0) { return v[i * 1024..].iter().fold(sum, |a, b| a + b); }
        sum += more;
    }
    sum
}
// the sum of these, the furthest from 0, and anything but 0 when one isn't whole
#[cfg(target_arch = "x86_64")]
#[inline]
fn sum_fours(v: &[f64]) -> (f64, f64, u64) {
    use std::arch::x86_64::*;
    unsafe {
        let (m, sign, none) = (_mm_set1_pd(6755399441055744.0), _mm_set1_pd(-0.0), _mm_setzero_pd());
        let (mut s, mut big, mut odd) = ([none; 2], [none; 2], none);
        for q in v.chunks_exact(4) {
            for k in 0..2 {
                let x = _mm_loadu_pd(q.as_ptr().add(k * 2));
                s[k] = _mm_add_pd(s[k], x);
                big[k] = _mm_max_pd(_mm_andnot_pd(sign, x), big[k]);
                odd = _mm_or_pd(odd, _mm_xor_pd(_mm_sub_pd(_mm_add_pd(x, m), m), x));
            }
        }
        let two = |x: __m128d| (_mm_cvtsd_f64(x), _mm_cvtsd_f64(_mm_unpackhi_pd(x, x)));
        let (s, b, o) = (two(_mm_add_pd(s[0], s[1])), two(_mm_max_pd(big[0], big[1])), two(odd));
        (s.0 + s.1, b.0.max(b.1), o.0.to_bits() | o.1.to_bits())
    }
}
#[cfg(not(target_arch = "x86_64"))]
#[inline]
fn sum_fours(v: &[f64]) -> (f64, f64, u64) {
    const M: f64 = 6755399441055744.0;
    let (mut four, mut big, mut parts) = ([0.0f64; 4], [0.0f64; 4], [0u64; 4]);
    for q in v.chunks_exact(4) {
        for k in 0..4 {
            let x = q[k];
            four[k] += x;
            big[k] = if x.abs() > big[k] { x.abs() } else { big[k] };
            parts[k] |= ((x + M) - M).to_bits() ^ x.to_bits();
        }
    }
    (four[0] + four[1] + (four[2] + four[3]), big[0].max(big[1]).max(big[2].max(big[3])), parts[0] | parts[1] | parts[2] | parts[3])
}
// the biggest (or smallest) of these, and if one of them isn't a number
#[cfg(target_arch = "x86_64")]
#[inline]
fn best_fours(v: &[f64], first: f64, most: bool) -> (f64, bool) {
    use std::arch::x86_64::*;
    unsafe {
        let (mut best, mut odd) = ([_mm_set1_pd(first); 4], _mm_setzero_pd());
        for q in v.chunks_exact(8) {
            for k in 0..4 {
                let x = _mm_loadu_pd(q.as_ptr().add(k * 2));
                best[k] = if most { _mm_max_pd(x, best[k]) } else { _mm_min_pd(x, best[k]) };
                odd = _mm_or_pd(odd, _mm_cmpunord_pd(x, x));
            }
        }
        let mut o = first;
        for b in best { for x in [_mm_cvtsd_f64(b), _mm_cvtsd_f64(_mm_unpackhi_pd(b, b))] { if if most { x > o } else { x < o } { o = x } } }
        (o, _mm_movemask_pd(odd) != 0)
    }
}
#[cfg(not(target_arch = "x86_64"))]
#[inline]
fn best_fours(v: &[f64], first: f64, most: bool) -> (f64, bool) {
    let (mut best, mut odd) = ([first; 8], false);
    for q in v.chunks_exact(8) {
        for k in 0..8 { let x = q[k]; best[k] = if if most { x > best[k] } else { x < best[k] } { x } else { best[k] }; odd |= x != x; }
    }
    let mut o = first;
    for x in best { if if most { x > o } else { x < o } { o = x } }
    (o, odd)
}
// a few at a time, and one by one when there's something that isn't a number
fn best_of(v: &[f64], most: bool, two: fn(f64, f64) -> f64) -> Option<f64> {
    let first = *v.first()?;
    let (eights, rest) = v.split_at(v.len() & !7);
    let (mut best, mut odd) = best_fours(eights, first, most);
    odd |= first != first;
    for x in rest { odd |= x != x; if if most { *x > best } else { *x < best } { best = *x } }
    if odd { return v.iter().copied().reduce(two); }
    if best == 0.0 { return place_in(v, &0.0).map(|i| v[i]); } // 0 and -0 are the same size, and then it's the first one
    Some(best)
}
fn lbiggest(l: &Lst<f64>, line: usize) -> f64 { best_of(&l.borrow(), true, max2).unwrap_or_else(|| no_numbers("biggest", line)) }
fn lsmallest(l: &Lst<f64>, line: usize) -> f64 { best_of(&l.borrow(), false, min2).unwrap_or_else(|| no_numbers("smallest", line)) }
// the same list, when its things are of this kind
fn as_kind<T: 'static, K: 'static>(v: &[T]) -> Option<&[K]> {
    if std::any::TypeId::of::<T>() == std::any::TypeId::of::<K>() { Some(unsafe { std::slice::from_raw_parts(v.as_ptr() as *const K, v.len()) }) } else { None }
}
// the place of the first one that's the same
fn place_in<T: PartialEq + 'static>(v: &[T], x: &T) -> Option<usize> {
    let one = std::slice::from_ref(x);
    if let (Some(v), Some(x)) = (as_kind::<T, f64>(v), as_kind::<T, f64>(one)) {
        let x = x[0];
        for (i, p) in v.chunks(32).enumerate() {
            if p.iter().fold(false, |f, y| f | (*y == x)) { return p.iter().position(|y| *y == x).map(|k| i * 32 + k); }
        }
        return None;
    }
    if let (Some(v), Some(x)) = (as_kind::<T, String>(v), as_kind::<T, String>(one)) { return v.iter().position(|y| same_word(y, &x[0])); }
    v.iter().position(|y| y == x)
}
fn lfind<T: PartialEq + 'static>(l: &Lst<T>, x: &T) -> f64 { place_in(&l.borrow(), x).map_or(-1.0, |p| p as f64) }
fn lhas<T: PartialEq + 'static>(l: &Lst<T>, x: &T) -> bool { place_in(&l.borrow(), x).is_some() }
fn lremove<T: PartialEq + 'static>(l: &Lst<T>, x: &T) {
    let mut v = l.borrow_mut();
    if let Some(p) = place_in(&v, x) { v.remove(p); }
}
fn lunique<T: PartialEq + Clone + 'static>(l: &Lst<T>) -> Lst<T> {
    let v = l.borrow();
    if v.len() > 16 {
        // the ones seen before are in a dictionary, or for numbers in a table with their bits
        if let Some(w) = as_kind::<T, String>(&v) {
            let mut seen = (Vec::new(), Places::new());
            return newlst(w.iter().enumerate().filter(|(_, k)| { let new = drow(&seen, k).is_none(); if new { dnew(&mut seen, k, ()); } new }).map(|(i, _)| v[i].clone()).collect());
        }
        if let Some(w) = as_kind::<T, f64>(&v) {
            const NO: u64 = u64::MAX; // that's not a number, and those are never the same as another one
            let mix = mixer();
            let (mut at, mut many) = (vec![NO; 64], 0);
            return newlst(w.iter().enumerate().filter(|(_, x)| {
                if **x != **x { return true; }
                let b = (**x + 0.0).to_bits();
                if many * 2 >= at.len() {
                    let was = std::mem::take(&mut at);
                    at = vec![NO; was.len() * 4];
                    for b in was.into_iter().filter(|b| *b != NO) { let mut p = fold(b ^ mix.0, mix.1) as usize & (at.len() - 1); while at[p] != NO { p = (p + 1) & (at.len() - 1); } at[p] = b; }
                }
                let mut p = fold(b ^ mix.0, mix.1) as usize & (at.len() - 1);
                while at[p] != NO { if at[p] == b { return false; } p = (p + 1) & (at.len() - 1); }
                at[p] = b;
                many += 1;
                true
            }).map(|(i, _)| v[i].clone()).collect());
        }
    }
    let mut out: Vec<T> = Vec::new();
    for x in v.iter() { if !out.contains(x) { out.push(x.clone()); } }
    newlst(out)
}
