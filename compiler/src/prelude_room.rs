// ---- room for small things ----
// Windows is slow at handing out memory, most of all when many threads ask at once, and a program makes and lets go of millions
// of small texts and things. So the program's own thread and each one of the crew have a shelf: the small pieces (up to 32 KB) a
// thread lets go of go on its shelf, and it uses them again. Every other thread still asks Windows.
// Two more things for big ones: a text or a list that grows past a million bytes moves to a place with a lot of free addresses
// after it, so it can go on growing without being copied every time. And a few big blocks that were let go of are kept for the
// next list of that size, because new ones from Windows are slow to touch for the first time.
#[cfg(all(windows, target_arch = "x86_64"))]
mod room {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::UnsafeCell;
    use std::ptr::null_mut;
    use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, AtomicU8, AtomicUsize, Ordering::*};
    const MOST: usize = 32 << 10;
    const KINDS: usize = 57;
    const STEP: usize = 1 << 20;
    const STEPS: usize = 64 << 10; // 64 GB. Only addresses: memory is asked for one step at a time
    const SHELVES: usize = 128;
    extern "system" {
        fn VirtualAlloc(at: *mut u8, size: usize, how: u32, may: u32) -> *mut u8;
        fn VirtualFree(at: *mut u8, size: usize, how: u32) -> i32;
        fn TlsAlloc() -> u32;
        fn TlsSetValue(k: u32, v: *mut u8) -> i32;
        fn GetProcessHeap() -> *mut u8;
        fn HeapSize(heap: *mut u8, how: u32, p: *const u8) -> usize;
    }

    // ---- sizes ----
    // 16, 32, 48, ... 512, and after that four for every doubling: 640, 768, 896, 1024, 1280, ...
    #[inline(always)]
    fn kind(size: usize) -> usize {
        if size <= 512 { return (size + 15) >> 4; }
        let top = 63 - (size - 1).leading_zeros() as usize;
        33 + (top - 9) * 4 + ((size - 1) >> (top - 2) & 3)
    }
    fn size_of_kind(k: usize) -> usize { if k <= 32 { k.max(1) * 16 } else { (5 + (k - 33) % 4) << (7 + (k - 33) / 4) } }

    // ---- shelves ----
    struct Piece { next: *mut Piece, kind: usize }
    #[repr(align(128))]
    struct Back(AtomicPtr<Piece>);
    #[repr(align(128))]
    struct Shelf {
        free: [*mut Piece; KINDS],
        nr: usize,
        // the step it's cutting new pieces from
        at: usize,
        ready: usize,
        // pieces that came back and aren't sorted yet
        rest: *mut Piece,
        // pieces of somebody else, to be brought back together
        away: *mut Piece,
        away_last: *mut Piece,
        away_many: usize,
        away_to: usize,
        // its own pieces that other threads let go of
        back: Back,
    }
    struct Spot(UnsafeCell<Shelf>);
    unsafe impl Sync for Spot {}
    static ALL: [Spot; SHELVES] = [const { Spot(UnsafeCell::new(Shelf {
        free: [null_mut(); KINDS], nr: 0, at: 0, ready: 0, rest: null_mut(), away: null_mut(), away_last: null_mut(), away_many: 0, away_to: 0, back: Back(AtomicPtr::new(null_mut())),
    })) }; SHELVES];
    // which shelves are somebody's. Nr. 0 isn't used
    static TAKEN_SHELVES: [AtomicU64; SHELVES / 64] = [AtomicU64::new(1), AtomicU64::new(0)];
    static BASE: AtomicUsize = AtomicUsize::new(0);
    static LEN: AtomicUsize = AtomicUsize::new(0);
    static NEXT_STEP: AtomicUsize = AtomicUsize::new(0);
    // whose step is it?
    static OWNERS: [AtomicU8; STEPS] = [const { AtomicU8::new(0) }; STEPS];
    // where each thread keeps the address of its shelf: one of the 64 places for that in the thread's own block
    static PLACE: AtomicUsize = AtomicUsize::new(0);
    static SLOT: AtomicUsize = AtomicUsize::new(0);
    #[inline(always)]
    fn shelf() -> *mut Shelf {
        let place = PLACE.load(Relaxed);
        if place == 0 { return null_mut(); }
        let at: *mut Shelf;
        unsafe { std::arch::asm!("mov {}, gs:[{}]", out(reg) at, in(reg) place, options(pure, readonly, nostack, preserves_flags)); }
        at
    }
    #[inline(always)]
    fn ours(p: *mut u8) -> bool { (p as usize).wrapping_sub(BASE.load(Relaxed)) < LEN.load(Relaxed) }
    #[inline(always)]
    fn owner(p: *mut u8) -> usize { unsafe { OWNERS.get_unchecked((p as usize - BASE.load(Relaxed)) / STEP).load(Relaxed) as usize } }
    unsafe fn bring(to: usize, first: *mut Piece, last: *mut Piece) {
        let back = &(*ALL[to].0.get()).back.0;
        let mut was = back.load(Relaxed);
        loop {
            (*last).next = was;
            match back.compare_exchange_weak(was, first, Release, Relaxed) { Ok(_) => return, Err(now) => was = now }
        }
    }
    unsafe fn bring_all(s: *mut Shelf) {
        if (*s).away_many > 0 { bring((*s).away_to, (*s).away, (*s).away_last); }
        (*s).away_many = 0;
    }
    // a piece that belongs to another shelf goes back there, a few at a time
    #[inline(never)]
    unsafe fn give_back(s: *mut Shelf, p: *mut Piece, k: usize) {
        (*p).kind = k;
        let to = owner(p as *mut u8);
        if s.is_null() { return bring(to, p, p); }
        let s = &mut *s;
        if s.away_many > 0 && s.away_to != to || s.away_many >= 64 { bring_all(s); }
        if s.away_many == 0 { s.away_last = p; s.away_to = to; } else { (*p).next = s.away; }
        s.away = p;
        s.away_many += 1;
    }
    #[cold]
    #[inline(never)]
    unsafe fn more(s: *mut Shelf, k: usize) -> *mut u8 {
        let s = &mut *s;
        if s.rest.is_null() && !s.back.0.load(Relaxed).is_null() { s.rest = s.back.0.swap(null_mut(), Acquire); }
        // what came back is sorted a few at a time, so it's still at hand when it's used
        let mut n = 0;
        while !s.rest.is_null() && n < 4096 && (n < 32 || s.free[k].is_null()) {
            let p = s.rest;
            s.rest = (*p).next;
            (*p).next = s.free[(*p).kind];
            s.free[(*p).kind] = p;
            n += 1;
        }
        let p = s.free[k];
        if !p.is_null() {
            s.free[k] = (*p).next;
            return p as *mut u8;
        }
        let size = size_of_kind(k);
        if s.at + size > s.ready {
            let n = if NEXT_STEP.load(Relaxed) < STEPS { NEXT_STEP.fetch_add(1, Relaxed) } else { STEPS };
            let from = BASE.load(Relaxed) + n * STEP;
            if n >= STEPS || VirtualAlloc(from as *mut u8, STEP, 0x1000, 4).is_null() { return System.alloc(Layout::from_size_align_unchecked(size, 16)); }
            OWNERS[n].store(s.nr as u8, Relaxed);
            if from != s.ready { s.at = from; }
            s.ready = from + STEP;
        }
        let p = s.at as *mut u8;
        s.at += size;
        p
    }
    // A thread that has this has a shelf, and when it ends the next one gets it, with everything on it
    pub struct Seat(usize);
    impl Drop for Seat {
        fn drop(&mut self) {
            if self.0 == 0 { return; }
            unsafe {
                bring_all(ALL[self.0].0.get());
                TlsSetValue(SLOT.load(Relaxed) as u32, null_mut());
            }
            TAKEN_SHELVES[self.0 / 64].fetch_and(!(1 << self.0 % 64), Release);
        }
    }
    pub fn join() -> Seat {
        if LEN.load(Relaxed) == 0 || !shelf().is_null() { return Seat(0); }
        for (i, t) in TAKEN_SHELVES.iter().enumerate() {
            let mut was = t.load(Relaxed);
            while was != u64::MAX {
                let k = (!was).trailing_zeros() as usize;
                match t.compare_exchange_weak(was, was | 1 << k, Acquire, Relaxed) {
                    Ok(_) => {
                        let nr = i * 64 + k;
                        let s = ALL[nr].0.get();
                        unsafe {
                            (*s).nr = nr;
                            TlsSetValue(SLOT.load(Relaxed) as u32, s as *mut u8);
                        }
                        return Seat(nr);
                    }
                    Err(now) => was = now,
                }
            }
        }
        Seat(0)
    }
    // the program's own thread gets the first shelf
    pub fn open() {
        unsafe {
            if LEN.load(Relaxed) > 0 { return; }
            let slot = TlsAlloc() as usize;
            if slot >= 64 { return; }
            let p = VirtualAlloc(null_mut(), STEPS * STEP, 0x2000, 4) as usize;
            if p == 0 { return; }
            SLOT.store(slot, Relaxed);
            BASE.store(p, Relaxed);
            LEN.store(STEPS * STEP, Relaxed);
            PLACE.store(0x1480 + 8 * slot, Relaxed);
        }
        std::mem::forget(join());
    }

    // ---- big blocks that are kept for the next one of that size ----
    const BIG: usize = 256 << 10;
    const KEEP: usize = 8;
    const KEEP_ALL: usize = 256 << 20;
    #[derive(Clone, Copy)]
    struct Kept { at: usize, size: usize, when: u64 }
    struct Keep { all: [Kept; KEEP], now: u64 }
    struct KeepBox(UnsafeCell<Keep>);
    unsafe impl Sync for KeepBox {}
    static KEPT: KeepBox = KeepBox(UnsafeCell::new(Keep { all: [Kept { at: 0, size: 0, when: 0 }; KEEP], now: 0 }));
    static KEPT_MANY: AtomicUsize = AtomicUsize::new(0);
    static LOCK: AtomicBool = AtomicBool::new(false);
    // nobody waits long for it: without it, the block just comes from Windows, or goes back there
    unsafe fn with_kept<R>(f: impl FnOnce(&mut Keep) -> R) -> Option<R> {
        let mut n = 0;
        while LOCK.compare_exchange_weak(false, true, Acquire, Relaxed).is_err() {
            n += 1;
            if n > 2000 { return None; }
            std::hint::spin_loop();
        }
        let k = &mut *KEPT.0.get();
        let r = f(k);
        KEPT_MANY.store(k.all.iter().filter(|b| b.at != 0).count(), Relaxed);
        LOCK.store(false, Release);
        Some(r)
    }
    // one with this much room, or up to a quarter more. Nothing is cleared
    pub unsafe fn kept(size: usize) -> *mut u8 {
        if KEPT_MANY.load(Relaxed) == 0 { return null_mut(); }
        with_kept(|k| {
            let best = k.all.iter_mut().filter(|b| b.at != 0 && b.size >= size && b.size <= size + size / 4).min_by_key(|b| b.size);
            best.map_or(null_mut(), |b| std::mem::replace(&mut b.at, 0) as *mut u8)
        }).unwrap_or(null_mut())
    }
    #[cold]
    #[inline(never)]
    unsafe fn big_free(p: *mut u8, l: Layout) {
        if long(p) { return long_free(p); }
        let size = if l.align() <= 16 { HeapSize(GetProcessHeap(), 0, p) } else { 0 };
        let mut gone = [0usize; KEEP + 1];
        gone[KEEP] = p as usize;
        if size >= BIG && size < usize::MAX && size <= KEEP_ALL / 2 {
            with_kept(|k| {
                // the ones that wait the longest make room
                loop {
                    let all: usize = k.all.iter().filter(|b| b.at != 0).map(|b| b.size).sum();
                    let free = k.all.iter().position(|b| b.at == 0);
                    if let (true, Some(i)) = (all + size <= KEEP_ALL, free) {
                        k.now += 1;
                        k.all[i] = Kept { at: p as usize, size, when: k.now };
                        gone[KEEP] = 0;
                        return;
                    }
                    let Some(i) = (0..KEEP).filter(|i| k.all[*i].at != 0).min_by_key(|i| k.all[*i].when) else { return };
                    gone[i] = std::mem::replace(&mut k.all[i].at, 0);
                }
            });
        }
        for g in gone { if g != 0 { System.dealloc(g as *mut u8, if g == p as usize { l } else { Layout::from_size_align_unchecked(BIG, 16) }); } }
    }

    // the long ones: 64 places of 16 GB of addresses each. Which are taken, and how much of each is really there
    const LONG: usize = 1 << 20;
    const EACH: usize = 16 << 30;
    static LONGS: AtomicUsize = AtomicUsize::new(0);
    static TAKEN: AtomicU64 = AtomicU64::new(0);
    static REAL: [AtomicUsize; 64] = [const { AtomicUsize::new(0) }; 64];
    #[inline(always)]
    fn long(p: *mut u8) -> bool { LONGS.load(Relaxed) != 0 && (p as usize).wrapping_sub(LONGS.load(Relaxed)) < 64 * EACH }
    // makes this many bytes of a long one real
    unsafe fn real(at: *mut u8, size: usize) -> bool {
        let k = (at as usize - LONGS.load(Relaxed)) / EACH;
        let was = REAL[k].load(Relaxed);
        if size <= was { return true; }
        let to = (size + 0xFFFF) & !0xFFFF;
        if to > EACH || VirtualAlloc(at.add(was), to - was, 0x1000, 4).is_null() { return false; }
        REAL[k].store(to, Relaxed);
        true
    }
    // free places whose memory is still there, for the next one that grows
    static WARM: AtomicU64 = AtomicU64::new(0);
    static WARM_ALL: AtomicUsize = AtomicUsize::new(0);
    unsafe fn long_new(size: usize) -> *mut u8 {
        let none = null_mut();
        if LONGS.load(Relaxed) == 0 {
            if LEN.load(Relaxed) == 0 { return none; }
            let p = VirtualAlloc(none, 64 * EACH, 0x2000, 4);
            if p.is_null() { return none; }
            // another thread was first?
            if LONGS.compare_exchange(0, p as usize, AcqRel, Relaxed).is_err() { VirtualFree(p, 0, 0x8000); }
        }
        let mut was = TAKEN.load(Relaxed);
        loop {
            let warm = !was & WARM.load(Relaxed);
            let k = if warm != 0 { warm } else { !was }.trailing_zeros() as usize;
            if k == 64 { return none; }
            match TAKEN.compare_exchange_weak(was, was | 1 << k, Acquire, Relaxed) {
                Ok(_) => {
                    if WARM.load(Relaxed) >> k & 1 == 1 {
                        WARM.fetch_and(!(1 << k), Relaxed);
                        WARM_ALL.fetch_sub(REAL[k].load(Relaxed), Relaxed);
                    }
                    let p = (LONGS.load(Relaxed) + k * EACH) as *mut u8;
                    if real(p, size) { return p; }
                    long_free(p);
                    return none;
                }
                Err(now) => was = now,
            }
        }
    }
    #[cold]
    #[inline(never)]
    unsafe fn long_free(p: *mut u8) {
        let k = (p as usize - LONGS.load(Relaxed)) / EACH;
        let size = REAL[k].load(Relaxed);
        if size > 0 && size <= KEEP_ALL / 4 && WARM_ALL.fetch_add(size, Relaxed) + size <= KEEP_ALL / 2 {
            WARM.fetch_or(1 << k, Relaxed);
        } else {
            if size > 0 && size <= KEEP_ALL / 4 { WARM_ALL.fetch_sub(size, Relaxed); }
            if size > 0 { VirtualFree(p, size, 0x4000); }
            REAL[k].store(0, Relaxed);
        }
        TAKEN.fetch_and(!(1 << k), Release);
    }
    #[cold]
    #[inline(never)]
    unsafe fn grow(p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        if long(p) {
            if size >= l.size() { if real(p, size) { return p; } } else if size >= LONG { return p; }
            let new = System.alloc(Layout::from_size_align_unchecked(size, l.align()));
            if !new.is_null() {
                std::ptr::copy_nonoverlapping(p, new, l.size().min(size));
                long_free(p);
            }
            return new;
        }
        if size >= LONG && size > l.size() && l.size() >= LONG / 4 && l.align() <= 4096 {
            let new = long_new(size);
            if !new.is_null() {
                std::ptr::copy_nonoverlapping(p, new, l.size());
                System.dealloc(p, l);
                return new;
            }
        }
        System.realloc(p, l, size)
    }

    pub struct Room;
    unsafe impl GlobalAlloc for Room {
        #[inline]
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            if l.size() <= MOST && l.align() <= 16 {
                let s = shelf();
                if !s.is_null() {
                    let k = kind(l.size());
                    let p = *(*s).free.get_unchecked(k);
                    if p.is_null() { return more(s, k); }
                    *(*s).free.get_unchecked_mut(k) = (*p).next;
                    return p as *mut u8;
                }
            } else if l.size() >= BIG && l.align() <= 16 {
                let p = kept(l.size());
                if !p.is_null() { return p; }
            }
            System.alloc(l)
        }
        #[inline]
        unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
            // what's new from Windows is clear already
            let p = if l.size() <= MOST { self.alloc(l) } else if l.size() >= BIG && l.align() <= 16 { kept(l.size()) } else { null_mut() };
            if p.is_null() { return System.alloc_zeroed(l); }
            std::ptr::write_bytes(p, 0, l.size());
            p
        }
        #[inline]
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            if !ours(p) { return if l.size() >= BIG { big_free(p, l) } else { System.dealloc(p, l) }; }
            let (s, k, p) = (shelf(), kind(l.size()), p as *mut Piece);
            if !s.is_null() && (*s).nr == owner(p as *mut u8) {
                (*p).next = *(*s).free.get_unchecked(k);
                *(*s).free.get_unchecked_mut(k) = p;
            } else { give_back(s, p, k) }
        }
        #[inline]
        unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
            if !ours(p) { return if size.max(l.size()) >= LONG { grow(p, l, size) } else { System.realloc(p, l, size) }; }
            if size <= MOST && kind(size) == kind(l.size()) { return p; }
            let new = self.alloc(Layout::from_size_align_unchecked(size, l.align()));
            if !new.is_null() {
                std::ptr::copy_nonoverlapping(p, new, l.size().min(size));
                self.dealloc(p, l);
            }
            new
        }
    }
}
#[cfg(all(windows, target_arch = "x86_64"))]
#[global_allocator]
static ROOM: room::Room = room::Room;
#[cfg(all(windows, target_arch = "x86_64"))]
fn room_open() { room::open() }
// a shelf for this thread, as long as it keeps what this gives
#[cfg(all(windows, target_arch = "x86_64"))]
fn room_join() -> room::Seat { room::join() }
// a big block that was used before, or nothing
#[cfg(all(windows, target_arch = "x86_64"))]
fn room_kept(size: usize) -> *mut u8 { unsafe { room::kept(size) } }
#[cfg(not(all(windows, target_arch = "x86_64")))]
fn room_open() {}
#[cfg(not(all(windows, target_arch = "x86_64")))]
fn room_join() {}
#[cfg(not(all(windows, target_arch = "x86_64")))]
fn room_kept(_: usize) -> *mut u8 { std::ptr::null_mut() }

// A list with the same thing in every place. Plain ones that are long go in a block that was used before when there is one, and
// the crew fills it
fn filled<T: Clone>(v: T, n: usize) -> Vec<T> {
    let size = n * std::mem::size_of::<T>();
    if size >= 1 << 20 && !std::mem::needs_drop::<T>() && std::mem::align_of::<T>() <= 16 && CREW.get().is_some() {
        let p = room_kept(size) as *mut T;
        if !p.is_null() {
            let many = size.div_ceil(1 << 18);
            let each = n.div_ceil(many);
            let next = std::sync::atomic::AtomicUsize::new(0);
            let v = &v;
            with_crew((many / 2).min(7), &|| loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if k >= many { return; }
                for i in k * each..((k + 1) * each).min(n) { unsafe { p.add(i).write(v.clone()) } }
            });
            return unsafe { Vec::from_raw_parts(p, n, n) };
        }
    }
    vec![v; n]
}
