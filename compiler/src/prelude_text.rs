
// ---- quicker text ----
// numbers straight onto the end of a text, without making a small text first
static TWO_DIGITS: [u8; 200] = { let mut t = [0u8; 200]; let mut i = 0; while i < 100 { t[i * 2] = b'0' + (i / 10) as u8; t[i * 2 + 1] = b'0' + (i % 10) as u8; i += 1; } t };
#[inline(always)]
unsafe fn digits_back(mut p: *mut u8, mut n: u64) {
    while n >= 100 {
        let d = (n % 100) as usize * 2;
        n /= 100;
        p = p.sub(2);
        std::ptr::copy_nonoverlapping(TWO_DIGITS.as_ptr().add(d), p, 2);
    }
    if n >= 10 { std::ptr::copy_nonoverlapping(TWO_DIGITS.as_ptr().add(n as usize * 2), p.sub(2), 2) } else { *p.sub(1) = b'0' + n as u8 }
}
#[inline]
fn put_whole(to: &mut String, x: i64) {
    let n = x.unsigned_abs();
    let size = if n < 10 { 1 } else { n.ilog10() as usize + 1 } + (x < 0) as usize;
    let b = unsafe { to.as_mut_vec() };
    b.reserve(size);
    unsafe {
        let start = b.as_mut_ptr().add(b.len());
        digits_back(start.add(size), n);
        if x < 0 { *start = b'-'; }
        b.set_len(b.len() + size);
    }
}
// the same letters as numtxt
#[inline]
fn put_num(to: &mut String, x: f64) {
    let n = x as i64;
    if n as f64 == x && n.unsigned_abs() < 1_000_000_000_000_000 { put_whole(to, n) } else { put_part(to, x) }
}
// 19.5 and 0.25: when a number with up to three places after the point is exactly this one, no other text that short can be
fn put_part(to: &mut String, x: f64) {
    let a = x.abs();
    if a < 1e11 {
        for (by, places) in [(10u64, 1usize), (100, 2), (1000, 3)] {
            let n = (a * by as f64 + 0.5) as i64 as u64;
            if n as f64 / by as f64 == a {
                if x < 0.0 { to.push('-'); }
                put_whole(to, (n / by) as i64);
                let t = [b'.', b'0' + (n % by / 100) as u8, b'0' + (n % 100 / 10) as u8, b'0' + (n % 10) as u8];
                let t = match places { 1 => [t[0], t[3], 0, 0], 2 => [t[0], t[2], t[3], 0], _ => t };
                to.push_str(unsafe { std::str::from_utf8_unchecked(&t[..places + 1]) });
                return;
            }
        }
    }
    to.push_str(&after_point(x));
}
fn numtxt(x: f64) -> String { let mut s = String::new(); put_num(&mut s, x); s }
fn whole_text(x: i64) -> String { let mut s = String::new(); put_whole(&mut s, x); s }

// for reading a text in place
#[inline(always)]
fn txt(s: &str) -> &str { s }
// one letter is only one byte most of the time
#[inline(always)]
fn put_text(to: &mut String, s: &str) { if s.len() == 1 { unsafe { to.as_mut_vec() }.push(s.as_bytes()[0]) } else { to.push_str(s) } }
#[inline(always)]
fn trim_in(s: &str) -> &str { s.trim() }
// one place of a list, looked at without taking a copy
#[inline(always)]
fn lsee<T>(l: &Lst<T>, i: f64, line: usize) -> &T { let v = l.seen(); &v[spot(i, v.len(), line, "list")] }
#[inline(always)]
fn lsee_at<T>(l: &Lst<T>, i: f64, line: usize) -> &T { let v = l.seen(); &v[spot_at(i, v.len(), line)] }
#[inline(always)]
fn lsee_whole<T>(l: &Lst<T>, i: i64, line: usize) -> &T { let v = l.seen(); &v[spot_whole(i, v.len(), line)] }
fn lhas_text(l: &Lst<String>, x: &str) -> bool { l.seen().iter().any(|y| y == x) }
fn lfind_text(l: &Lst<String>, x: &str) -> f64 { l.seen().iter().position(|y| y == x).map_or(-1.0, |p| p as f64) }
// a text gets new words in the room it already has
#[inline]
fn set_text(to: &mut String, s: &str) {
    if to.capacity() > 65536 && s.len() < to.capacity() / 4 { *to = String::new(); }
    to.clear();
    to.push_str(s);
}

// which of the next 64 bytes are this sign
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn signs_in(p: *const u8, sign: u8) -> u64 {
    use std::arch::x86_64::*;
    let want = _mm_set1_epi8(sign as i8);
    let one = |k: usize| _mm_movemask_epi8(_mm_cmpeq_epi8(_mm_loadu_si128(p.add(k * 16) as *const __m128i), want)) as u32 as u64;
    one(0) | one(1) << 16 | one(2) << 32 | one(3) << 48
}
#[cfg(not(target_arch = "x86_64"))]
#[inline(always)]
unsafe fn signs_in(p: *const u8, sign: u8) -> u64 {
    const LOW: u64 = 0x7F7F_7F7F_7F7F_7F7F;
    let mut out = 0;
    for k in 0..8 {
        let x = u64::from_le_bytes(*(p.add(k * 8) as *const [u8; 8])) ^ sign as u64 * 0x0101_0101_0101_0101;
        let same = !((x & LOW) + LOW | x | LOW); // the top bit of every byte that is the sign
        out |= (same >> 7).wrapping_mul(0x0102_0408_1020_4080) >> 56 << (k * 8);
    }
    out
}
// the same near the end of a text, where there are fewer than 64 bytes left
#[cfg(target_arch = "x86_64")]
#[inline]
fn signs_at(t: &[u8], at: usize, sign: u8) -> u64 {
    use std::arch::x86_64::*;
    if at + 64 <= t.len() { return unsafe { signs_in(t.as_ptr().add(at), sign) }; }
    unsafe {
        let want = _mm_set1_epi8(sign as i8);
        let one = |x: __m128i| _mm_movemask_epi8(_mm_cmpeq_epi8(x, want)) as u32 as u64;
        let (mut k, mut out) = (at, 0);
        while k + 16 <= t.len() {
            out |= one(_mm_loadu_si128(t.as_ptr().add(k) as *const __m128i)) << (k - at);
            k += 16;
        }
        if k < t.len() {
            let left = t.len() - k;
            // the last 16 bytes, and then only the part that wasn't looked at yet
            out |= if t.len() >= 16 { one(_mm_loadu_si128(t.as_ptr().add(t.len() - 16) as *const __m128i)) >> (16 - left) } else {
                let (x, y) = few_bytes(&t[k..]);
                one(_mm_set_epi64x(y as i64, x as i64)) & (1u64 << left) - 1
            } << (k - at);
        }
        out
    }
}
#[cfg(not(target_arch = "x86_64"))]
#[inline]
fn signs_at(t: &[u8], at: usize, sign: u8) -> u64 {
    if at + 64 <= t.len() { return unsafe { signs_in(t.as_ptr().add(at), sign) }; }
    let mut last = [0u8; 64];
    let n = t.len().saturating_sub(at);
    if n == 0 { return 0; }
    unsafe { std::ptr::copy_nonoverlapping(t.as_ptr().add(at), last.as_mut_ptr(), n); }
    unsafe { signs_in(last.as_ptr(), sign) & (1u64 << n) - 1 }
}

// the pieces of a text between one plain sign, like a comma or a new line. They're looked at in place, not copied
struct Cuts<'a> { t: &'a [u8], from: usize, at: usize, hits: u64, sign: u8, over: bool }
#[inline]
fn cuts(t: &str, sign: u8) -> Cuts<'_> { Cuts { t: t.as_bytes(), from: 0, at: 0, hits: 0, sign, over: false } }
impl<'a> Iterator for Cuts<'a> {
    type Item = &'a str;
    #[inline]
    fn next(&mut self) -> Option<&'a str> {
        loop {
            if self.hits != 0 {
                let k = self.at - 64 + self.hits.trailing_zeros() as usize;
                self.hits &= self.hits - 1;
                let p = unsafe { std::str::from_utf8_unchecked(self.t.get_unchecked(self.from..k)) };
                self.from = k + 1;
                return Some(p);
            }
            if self.at < self.t.len() {
                self.hits = signs_at(self.t, self.at, self.sign);
                self.at += 64;
                continue;
            }
            if self.over { return None; }
            self.over = true;
            return Some(unsafe { std::str::from_utf8_unchecked(&self.t[self.from..]) });
        }
    }
}
// every place a longer piece of text is found, one after another: first where its first and last byte fit, then the rest
struct TextPlaces<'a> { t: &'a str, find: &'a str, at: usize, hits: u64, free: usize, missed: usize, slow: bool }
fn places<'a>(t: &'a str, find: &'a str) -> TextPlaces<'a> { TextPlaces { t, find, at: 0, hits: 0, free: 0, missed: 0, slow: find.is_empty() } }
impl<'a> Iterator for TextPlaces<'a> {
    type Item = usize;
    #[inline]
    fn next(&mut self) -> Option<usize> {
        let (t, f) = (self.t.as_bytes(), self.find.as_bytes());
        if !self.slow {
            loop {
                while self.hits != 0 {
                    let k = self.at - 64 + self.hits.trailing_zeros() as usize;
                    self.hits &= self.hits - 1;
                    if k < self.free { continue; }
                    if f.len() <= 2 || unsafe { t.get_unchecked(k + 1..k + f.len() - 1) == f.get_unchecked(1..f.len() - 1) } {
                        self.free = k + f.len();
                        return Some(k);
                    }
                    self.missed += 1;
                }
                if self.at + f.len() > t.len() { return None; }
                if self.missed > 200 && self.missed * 4 > self.at { self.slow = true; break; } // a text made to be hard, like aaaaaaaab
                self.hits = signs_at(t, self.at, f[0]) & signs_at(t, self.at + f.len() - 1, f[f.len() - 1]);
                self.at += 64;
            }
            self.free = self.free.max(self.at);
        }
        let mut from = self.free;
        while from < t.len() && !self.t.is_char_boundary(from) { from += 1; }
        let k = self.t.get(from..)?.find(self.find)? + from;
        self.free = k + f.len().max(1);
        Some(k)
    }
}
// the pieces between a longer piece of text
struct CutsBy<'a> { at: TextPlaces<'a>, from: usize, over: bool }
fn cuts_by<'a>(t: &'a str, by: &'a str) -> CutsBy<'a> { CutsBy { at: places(t, by), from: 0, over: false } }
impl<'a> Iterator for CutsBy<'a> {
    type Item = &'a str;
    #[inline]
    fn next(&mut self) -> Option<&'a str> {
        if self.over { return None; }
        let k = self.at.next();
        let p = &self.at.t[self.from..k.unwrap_or(self.at.t.len())];
        match k { Some(k) => self.from = k + self.at.find.len(), None => self.over = true }
        Some(p)
    }
}
// the letters of a text, one by one
struct Letters<'a> { t: &'a str, at: usize }
#[inline]
fn letters(t: &str) -> Letters<'_> { Letters { t, at: 0 } }
impl<'a> Iterator for Letters<'a> {
    type Item = &'a str;
    #[inline]
    fn next(&mut self) -> Option<&'a str> {
        let b = *self.t.as_bytes().get(self.at)?;
        let from = self.at;
        self.at += if b < 0x80 { 1 } else if b < 0xE0 { 2 } else if b < 0xF0 { 3 } else { 4 };
        Some(unsafe { self.t.get_unchecked(from..self.at) })
    }
}
// split, when what it splits by is only known while it runs
enum Pieces<'a> { Sign(Cuts<'a>), By(CutsBy<'a>), Letters(Letters<'a>) }
fn pieces<'a>(t: &'a str, by: &'a str) -> Pieces<'a> {
    match by.len() { 0 => Pieces::Letters(letters(t)), 1 => Pieces::Sign(cuts(t, by.as_bytes()[0])), _ => Pieces::By(cuts_by(t, by)) }
}
impl<'a> Iterator for Pieces<'a> {
    type Item = &'a str;
    #[inline]
    fn next(&mut self) -> Option<&'a str> { match self { Pieces::Sign(p) => p.next(), Pieces::By(p) => p.next(), Pieces::Letters(p) => p.next() } }
}
fn tsplit(s: &str, sep: &str) -> Lst<String> {
    // a long one: count first, so the list gets all its room at once
    let n = if s.len() < 2000 || sep.len() > 1 { 0 } else if sep.is_empty() { letters_in(s.as_bytes()) } else { (0..s.len()).step_by(64).map(|k| signs_at(s.as_bytes(), k, sep.as_bytes()[0]).count_ones() as usize).sum::<usize>() + 1 };
    let mut v = Vec::with_capacity(n);
    v.extend(pieces(s, sep).map(String::from));
    newlst(v)
}
// The pieces of a line in a list that's only looked at, like  parts = split(line, ",")  with parts[0] and parts[2] after it.
// The line is copied once, with where its pieces are, and the next line goes in the same room
struct Parts { t: String, at: Vec<(usize, usize)> }
impl Parts {
    fn new() -> Parts { Parts { t: String::new(), at: Vec::new() } }
    fn fill(&mut self, s: &str, sep: &str) {
        set_text(&mut self.t, s);
        self.at.clear();
        for p in pieces(s, sep) {
            let from = p.as_ptr() as usize - s.as_ptr() as usize;
            self.at.push((from, from + p.len()));
        }
    }
    #[inline(always)]
    fn size(&self) -> i64 { self.at.len() as i64 }
    #[inline(always)]
    fn one(&self, k: usize) -> &str { let (a, z) = self.at[k]; unsafe { self.t.get_unchecked(a..z) } }
    #[inline(always)]
    fn see(&self, i: f64, line: usize) -> &str { self.one(spot(i, self.at.len(), line, "list")) }
    #[inline(always)]
    fn see_whole(&self, i: i64, line: usize) -> &str { self.one(spot_whole(i, self.at.len(), line)) }
}
// does it have this piece in it?
#[inline]
fn thas(a: &str, b: &str) -> bool {
    match b.as_bytes() {
        [] => true,
        [x] if a.len() <= 16 => a.as_bytes().iter().fold(false, |y, c| y | (c == x)),
        [x] => a.as_bytes().contains(x),
        _ => places(a, b).next().is_some(),
    }
}
// BIG or small letters. Plain ones go eight at a time, and Rust does the rest
#[inline(always)]
fn eight_changed(x: u64, low: bool) -> u64 {
    const ONE: u64 = 0x0101_0101_0101_0101;
    let (from, to) = if low { (b'A', b'Z') } else { (b'a', b'z') };
    let hit = (x + ONE * (0x80 - from) as u64 ^ x + ONE * (0x7F - to) as u64) & ONE * 0x80;
    x ^ hit >> 2
}
fn put_changed(to: &mut String, s: &str, low: bool) {
    let b = s.as_bytes();
    let n = b.len();
    let was = to.len();
    let v = unsafe { to.as_mut_vec() };
    v.reserve(n + 15 & !15);
    let mut wide = 0;
    unsafe {
        let p = v.as_mut_ptr().add(was);
        let mut k = 0;
        while k + 16 <= n {
            let (x, y) = (u64::from_le_bytes(*(b.as_ptr().add(k) as *const [u8; 8])), u64::from_le_bytes(*(b.as_ptr().add(k + 8) as *const [u8; 8])));
            wide |= x | y;
            if wide & 0x8080_8080_8080_8080 != 0 { break; }
            *(p.add(k) as *mut [u8; 8]) = eight_changed(x, low).to_le_bytes();
            *(p.add(k + 8) as *mut [u8; 8]) = eight_changed(y, low).to_le_bytes();
            k += 16;
        }
        let (x, y) = if k + 16 > n { few_bytes(&b[k..]) } else { (0, 0) };
        wide |= x | y;
        if wide & 0x8080_8080_8080_8080 == 0 {
            if k < n {
                *(p.add(k) as *mut [u8; 8]) = eight_changed(x, low).to_le_bytes();
                *(p.add(k + 8) as *mut [u8; 8]) = eight_changed(y, low).to_le_bytes();
            }
            v.set_len(was + n);
            return;
        }
    }
    to.push_str(&if low { s.to_lowercase() } else { s.to_uppercase() });
}
fn tlower(s: &str) -> String { let mut t = String::new(); put_changed(&mut t, s, true); t }
fn tupper(s: &str) -> String { let mut t = String::new(); put_changed(&mut t, s, false); t }
fn set_lower(to: &mut String, s: &str) { set_text(to, ""); put_changed(to, s, true) }
fn set_upper(to: &mut String, s: &str) { set_text(to, ""); put_changed(to, s, false) }
// the lines of a file that have something on them
struct FullLines<'a>(Cuts<'a>);
#[inline]
fn full_lines(t: &str) -> FullLines<'_> { FullLines(cuts(t, b'\n')) }
impl<'a> Iterator for FullLines<'a> {
    type Item = &'a str;
    #[inline]
    fn next(&mut self) -> Option<&'a str> {
        loop {
            let mut l = self.0.next()?;
            if !self.0.over { l = l.strip_suffix('\r').unwrap_or(l); }
            if l.as_bytes().first().map_or(false, |b| (33..127).contains(b)) || !l.trim().is_empty() { return Some(l); }
        }
    }
}
fn freadlines(p: &str) -> Lst<String> {
    let s = read_words(p);
    newlst(full_lines(&s).map(String::from).collect())
}
fn treplace(s: &str, a: &str, b: &str) -> String {
    if a.is_empty() { return s.to_string(); }
    let mut out = String::with_capacity(s.len());
    let mut from = 0;
    let mut put = |k: usize| { out.push_str(unsafe { s.get_unchecked(from..k) }); out.push_str(b); from = k + a.len(); };
    for k in places(s, a) { put(k); }
    out.push_str(&s[from..]);
    out
}
fn ljoin<T: Show>(l: &Lst<T>, sep: &str) -> String {
    let v = l.borrow();
    let mut out = String::new();
    for (i, x) in v.iter().enumerate() {
        if i > 0 { out.push_str(sep); }
        x.put(&mut out);
        // when a few are done, it's clear how much room they all need
        if i == 15 && v.len() > 16 { out.reserve(out.len() / 16 * (v.len() - 16)); }
    }
    out
}
fn ltxt<T: Show>(l: &Lst<T>) -> String {
    let mut out = String::from("[");
    for (i, x) in l.borrow().iter().enumerate() {
        if i > 0 { out.push_str(", "); }
        out.push_str(&x.show());
    }
    out.push(']');
    out
}

// up to 16 bytes as two numbers, with zeros after them
#[inline(always)]
fn few_bytes(b: &[u8]) -> (u64, u64) {
    let n = b.len();
    unsafe {
        let p = b.as_ptr();
        let eight = |k: usize| u64::from_le_bytes(*(p.add(k) as *const [u8; 8]));
        let four = |k: usize| u32::from_le_bytes(*(p.add(k) as *const [u8; 4])) as u64;
        if n >= 8 { return (eight(0), if n > 8 { eight(n - 8) >> ((16 - n) * 8) } else { 0 }); }
        if n >= 4 { return (four(0) | four(n - 4) << ((n - 4) * 8), 0); }
        if n == 0 { return (0, 0); }
        (*p as u64 | (*p.add(n / 2) as u64) << (n / 2 * 8) | (*p.add(n - 1) as u64) << ((n - 1) * 8), 0)
    }
}
// how many letters there are: every byte that isn't the rest of a letter
fn tlen(s: &str) -> f64 { letters_in(s.as_bytes()) as f64 }
fn tlen_whole(s: &str) -> i64 { letters_in(s.as_bytes()) as i64 }
#[inline]
fn letters_in(b: &[u8]) -> usize {
    let n = b.len();
    if n > 16 { return many_letters(b); }
    // the bytes that go on with a letter start with 10
    let rest = |x: u64| ((x >> 7 & !(x >> 6)) & 0x0101_0101_0101_0101).count_ones() as usize;
    let (x, y) = few_bytes(b);
    n - rest(x) - rest(y)
}
#[cfg(target_arch = "x86_64")]
fn many_letters(b: &[u8]) -> usize {
    use std::arch::x86_64::*;
    let mut out = 0;
    let mut at = 0;
    unsafe {
        let (edge, none) = (_mm_set1_epi8(-65), _mm_setzero_si128());
        let sum = |x: __m128i| { let s = _mm_sad_epu8(x, none); _mm_cvtsi128_si64(s) as usize + _mm_cvtsi128_si64(_mm_srli_si128(s, 8)) as usize };
        let starts = |k: usize| _mm_cmpgt_epi8(_mm_loadu_si128(b.as_ptr().add(k) as *const __m128i), edge);
        while at + 64 <= b.len() {
            let (mut x, mut y) = (none, none);
            let to = at + ((b.len() - at) / 64).min(127) * 64;
            while at < to {
                x = _mm_sub_epi8(_mm_sub_epi8(x, starts(at)), starts(at + 16));
                y = _mm_sub_epi8(_mm_sub_epi8(y, starts(at + 32)), starts(at + 48));
                at += 64;
            }
            out += sum(x) + sum(y);
        }
        while at + 16 <= b.len() {
            out += (_mm_movemask_epi8(starts(at)) as u32).count_ones() as usize;
            at += 16;
        }
        if at < b.len() { out += letters_in(&b[at..]); }
    }
    out
}
#[cfg(not(target_arch = "x86_64"))]
fn many_letters(b: &[u8]) -> usize { unsafe { std::str::from_utf8_unchecked(b) }.chars().count() }

// one letter, looked at in place
fn letter_in(s: &str, i: f64, line: usize) -> &str {
    if i >= 0.0 && i.fract() == 0.0 {
        if let Some(p) = letter_at(s, i as usize) { if p < s.len() { return one_letter(s, p); } }
    }
    spot(i, s.chars().count(), line, "text");
    ""
}
#[inline(always)]
fn one_letter(s: &str, p: usize) -> &str {
    let b = s.as_bytes()[p];
    let n = if b < 0x80 { 1 } else if b < 0xE0 { 2 } else if b < 0xF0 { 3 } else { 4 };
    unsafe { s.get_unchecked(p..p + n) }
}
fn tget(s: &str, i: f64, line: usize) -> String { letter_in(s, i, line).to_string() }
fn part_in(s: &str, a: f64, b: f64) -> &str {
    // most of the time only the letters up to b matter, so there's no need to count them all
    let n = if b >= 0.0 && b < s.len() as f64 && letter_at(s, b as usize).is_some() { b.floor() as usize } else { letters_in(s.as_bytes()) };
    let (x, y) = crange(n, a, b);
    match (letter_at(s, x), letter_at(s, y)) {
        (Some(p), Some(q)) if p < q => &s[p..q],
        _ => "",
    }
}
fn tpart(s: &str, a: f64, b: f64) -> String { part_in(s, a, b).to_string() }

// What's known about a text that stays the same in a loop, so  t[i]  and  length(t)  don't look through all of it every time
struct Spots { plain: Cell<usize>, wide: Cell<bool>, all: Cell<usize>, letter: Cell<usize>, byte: Cell<usize> }
impl Spots {
    #[inline(always)]
    fn new() -> Spots { Spots { plain: Cell::new(0), wide: Cell::new(false), all: Cell::new(usize::MAX), letter: Cell::new(0), byte: Cell::new(0) } }
    // where a letter starts. The first `plain` bytes are all plain letters, of one byte each
    #[inline(always)]
    fn at(&self, s: &str, k: usize) -> Option<usize> { if k < self.plain.get() { Some(k) } else { self.far(s, k) } }
    #[inline(never)]
    fn far(&self, s: &str, k: usize) -> Option<usize> {
        let b = s.as_bytes();
        let p = self.plain.get();
        if !self.wide.get() && p < b.len() {
            let to = k.saturating_add(1).max(p * 2).max(p + 64).min(b.len());
            let mut at = p;
            while at < to {
                let end = (at + 64).min(to);
                if !b[at..end].is_ascii() {
                    at += b[at..end].iter().position(|c| *c >= 0x80).unwrap_or(0);
                    self.wide.set(true);
                    self.letter.set(at);
                    self.byte.set(at);
                    break;
                }
                at = end;
            }
            self.plain.set(at);
            if k < at { return Some(k); }
        }
        let p = self.plain.get();
        if p == b.len() { return if k == p { Some(p) } else { None }; }
        // from the last letter that was asked for, or from the first wide one when that's closer
        let (mut letter, mut byte) = (self.letter.get(), self.byte.get());
        if k < letter && letter - k > k - p { letter = p; byte = p; }
        let goes_on = |i: usize| (b[i] as i8) < -64;
        while letter > k {
            byte -= 1;
            while goes_on(byte) { byte -= 1; }
            letter -= 1;
        }
        while letter < k && byte < b.len() {
            let end = (byte + 128).min(b.len());
            let n = b[byte..end].iter().filter(|c| (**c as i8) >= -64).count();
            if letter + n <= k {
                letter += n;
                byte = end; // this can be in the middle of a letter
                while byte < b.len() && goes_on(byte) { byte += 1; }
                continue;
            }
            while letter < k {
                byte += 1;
                while byte < b.len() && goes_on(byte) { byte += 1; }
                letter += 1;
            }
        }
        self.letter.set(letter);
        self.byte.set(byte);
        if letter == k { Some(byte) } else { None }
    }
    #[inline(always)]
    fn size(&self, s: &str) -> usize { if self.all.get() == usize::MAX { self.all.set(letters_in(s.as_bytes())); } self.all.get() }
    #[inline(always)]
    fn len(&self, s: &str) -> f64 { self.size(s) as i64 as f64 }
    #[inline(always)]
    fn letter<'a>(&self, s: &'a str, i: f64, line: usize) -> &'a str {
        let k = i as i64 as usize;
        if k < self.plain.get() && k as i64 as f64 == i { return unsafe { s.get_unchecked(k..k + 1) }; }
        self.far_letter(s, i, line)
    }
    #[inline(always)]
    fn letter_whole<'a>(&self, s: &'a str, i: i64, line: usize) -> &'a str {
        let k = i as usize;
        if k < self.plain.get() { return unsafe { s.get_unchecked(k..k + 1) }; }
        self.far_letter(s, i as f64, line)
    }
    #[inline(never)]
    fn far_letter<'a>(&self, s: &'a str, i: f64, line: usize) -> &'a str {
        if i >= 0.0 && i.fract() == 0.0 {
            if let Some(p) = self.at(s, i as usize) { if p < s.len() { return one_letter(s, p); } }
        }
        spot(i, self.size(s), line, "text");
        ""
    }
    fn part<'a>(&self, s: &'a str, a: f64, b: f64) -> &'a str {
        let n = if b >= 0.0 && b < s.len() as f64 && self.at(s, b as usize).is_some() { b.floor() as usize } else { self.size(s) };
        let (x, y) = crange(n, a, b);
        match (self.at(s, x), self.at(s, y)) {
            (Some(p), Some(q)) if p < q => &s[p..q],
            _ => "",
        }
    }
}

// a number in a text. Most are only digits, maybe with a point: those are exact below 2^53, and so is one division by 10, 100, ...
#[inline]
fn plain_number(s: &str) -> Option<f64> {
    let b = s.as_bytes();
    let down = b.first() == Some(&b'-');
    let b = if down { &b[1..] } else { b };
    if b.is_empty() || b.len() > 16 { return None; }
    let (mut n, mut point, mut k) = (0u64, usize::MAX, 0);
    while k < b.len() {
        let d = b[k].wrapping_sub(b'0');
        if d < 10 { n = n * 10 + d as u64; } else if b[k] == b'.' && point == usize::MAX && b.len() > 1 { point = k; } else { return None; }
        k += 1;
    }
    if n >= 1 << 53 || n == 0 && down { return None; }
    let x = if point == usize::MAX { n as f64 } else { n as f64 / [1.0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15][b.len() - 1 - point] };
    Some(if down { -x } else { x })
}
fn tonum(s: &str, line: usize) -> f64 { plain_number(s).unwrap_or_else(|| odd_number(s, line)) }

// printing: one piece with its new line. What's waiting is shown at least every 30 thousandths of a second while lines keep coming
#[cfg(windows)]
fn ticks() -> u64 {
    extern "system" { fn GetTickCount64() -> u64; }
    unsafe { GetTickCount64() }
}
#[cfg(not(windows))]
fn ticks() -> u64 {
    static FROM: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    FROM.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64
}
fn say(mut s: String) {
    s.push('\n');
    OUT.with(|o| {
        let mut o = o.borrow_mut();
        let _ = o.0.write_all(s.as_bytes());
        let now = ticks();
        if now.wrapping_sub(o.1) >= 30 {
            let _ = o.0.flush();
            o.1 = ticks();
        }
    });
}
