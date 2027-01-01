#[derive(Clone, Copy)]
struct P { x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64, m: f64 }
fn energy(a: &[P; 5]) -> f64 {
    let mut e = 0.0;
    for i in 0..5 {
        let p = a[i];
        e += 0.5 * p.m * (p.vx * p.vx + p.vy * p.vy + p.vz * p.vz);
        for j in i + 1..5 { let q = a[j]; let (dx, dy, dz) = (p.x - q.x, p.y - q.y, p.z - q.z); e -= p.m * q.m / (dx * dx + dy * dy + dz * dz).sqrt(); }
    }
    e
}
#[inline(always)]
fn step(a: &mut [P; 5], dt: f64) {
    for i in 0..5 {
        let (l, r) = a.split_at_mut(i + 1);
        let p = &mut l[i];
        for q in r {
            let (dx, dy, dz) = (p.x - q.x, p.y - q.y, p.z - q.z);
            let far = dx * dx + dy * dy + dz * dz;
            let pull = dt / (far * far.sqrt());
            p.vx -= dx * q.m * pull; p.vy -= dy * q.m * pull; p.vz -= dz * q.m * pull;
            q.vx += dx * p.m * pull; q.vy += dy * p.m * pull; q.vz += dz * p.m * pull;
        }
    }
    for p in a { p.x += dt * p.vx; p.y += dt * p.vy; p.z += dt * p.vz; }
}
fn main() {
    let p = |x, y, z, vx, vy, vz, m| P { x, y, z, vx, vy, vz, m };
    let mut a = [p(0., 0., 0., 0., -0.01, 0., 39.5), p(4.8, -1.2, -0.1, 0.6, 2.8, -0.02, 0.04), p(8.3, 4.1, -0.4, -1., 1.8, 0.01, 0.01), p(12.9, -15.1, -0.2, 1., 0.9, -0.01, 0.002), p(15.4, -25.9, 0.2, 1., 0.6, -0.03, 0.002)];
    let r = |x: f64| (x * 1e9).round() / 1e9;
    println!("{}", r(energy(&a)));
    for _ in 0..3000000 { step(&mut a, 0.001); }
    println!("{}", r(energy(&a)));
}
