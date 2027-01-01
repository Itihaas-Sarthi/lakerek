// ---- 16 rounds at the same time (only added when used) ----
// For a loop whose rounds only work out decimals until they're done. Each round has its own place in these, and one that's done waits
// for the others without changing. Every number is worked out just like one by one, so the answers are the same to the last bit.
#[derive(Clone, Copy)]
struct Many<T: Copy>([T; 16]);
#[inline(always)]
fn many<T: Copy>(x: T) -> Many<T> { Many([x; 16]) }
trait Zero: Copy { const Z: Self; }
impl Zero for f64 { const Z: f64 = 0.0; }
impl Zero for i64 { const Z: i64 = 0; }
#[inline(always)]
fn one<A: Copy, B: Zero>(a: Many<A>, f: impl Fn(A) -> B) -> Many<B> { let mut o = [B::Z; 16]; for k in 0..16 { o[k] = f(a.0[k]) } Many(o) }
#[inline(always)]
fn two<A: Copy, B: Zero>(a: Many<A>, b: Many<A>, f: impl Fn(A, A) -> B) -> Many<B> { let mut o = [B::Z; 16]; for k in 0..16 { o[k] = f(a.0[k], b.0[k]) } Many(o) }
// yes is -1 and no is 0, so that every bit says it
#[inline(always)]
fn pick<A: Copy>(on: Many<i64>, a: Many<A>, b: Many<A>) -> Many<A> { let mut o = b.0; for k in 0..16 { o[k] = if on.0[k] != 0 { a.0[k] } else { b.0[k] } } Many(o) }
#[inline(always)]
fn no_one(on: Many<i64>) -> bool { let mut any = 0; for k in 0..16 { any |= on.0[k] } any == 0 }
#[cfg(target_arch = "x86_64")]
fn wide_ok() -> bool { is_x86_feature_detected!("avx2") }
