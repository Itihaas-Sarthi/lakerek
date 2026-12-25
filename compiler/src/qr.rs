// A small QR code maker, so a phone can open a shared program by pointing its camera at the screen.
// Text up to 134 letters (versions 1 to 6, the lightest level of error correction).

const DATA: [usize; 6] = [19, 34, 55, 80, 108, 136]; // how much each size holds
const FIX: [usize; 6] = [7, 10, 15, 20, 26, 18]; // correction bytes in each block (size 6 has two blocks)

fn tables() -> ([u8; 512], [u8; 256]) {
    let (mut exp, mut log) = ([0u8; 512], [0u8; 256]);
    let mut x = 1u16;
    for i in 0..255 {
        exp[i] = x as u8;
        log[x as usize] = i as u8;
        x <<= 1;
        if x & 0x100 != 0 {
            x ^= 0x11d;
        }
    }
    for i in 255..512 {
        exp[i] = exp[i - 255];
    }
    (exp, log)
}
fn correction(data: &[u8], n: usize) -> Vec<u8> {
    let (exp, log) = tables();
    let mul = |a: u8, b: u8| if a == 0 || b == 0 { 0 } else { exp[log[a as usize] as usize + log[b as usize] as usize] };
    let mut gen = vec![1u8];
    for i in 0..n {
        let mut next = vec![0u8; gen.len() + 1];
        for (j, g) in gen.iter().enumerate() {
            next[j] ^= *g;
            next[j + 1] ^= mul(*g, exp[i]);
        }
        gen = next;
    }
    let mut rem = vec![0u8; n];
    for d in data {
        let f = d ^ rem[0];
        rem.remove(0);
        rem.push(0);
        for (r, g) in rem.iter_mut().zip(&gen[1..]) {
            *r ^= mul(*g, f);
        }
    }
    rem
}

// true = a dark square
pub fn make(text: &str) -> Option<Vec<Vec<bool>>> {
    let b = text.as_bytes();
    let v = (0..6).find(|v| b.len() + 2 <= DATA[*v])?;
    // the text as bits: kind (4), length (8), the letters, then padding
    let mut bits: Vec<bool> = Vec::new();
    let mut put = |x: usize, n: usize| (0..n).rev().for_each(|i| bits.push(x >> i & 1 == 1));
    put(4, 4);
    put(b.len(), 8);
    b.iter().for_each(|c| put(*c as usize, 8));
    put(0, 4);
    let mut data: Vec<u8> = bits.chunks(8).map(|c| c.iter().enumerate().fold(0, |a, (i, x)| a | (*x as u8) << (7 - i))).collect();
    data.truncate(DATA[v]);
    let mut pad = [0xecu8, 0x11].iter().cycle();
    while data.len() < DATA[v] {
        data.push(*pad.next().unwrap());
    }
    let blocks = if v == 5 { 2 } else { 1 };
    let size = DATA[v] / blocks;
    let ds: Vec<&[u8]> = data.chunks(size).collect();
    let es: Vec<Vec<u8>> = ds.iter().map(|d| correction(d, FIX[v])).collect();
    let mut all = Vec::new();
    (0..size).for_each(|i| ds.iter().for_each(|d| all.push(d[i])));
    (0..FIX[v]).for_each(|i| es.iter().for_each(|e| all.push(e[i])));

    let n = 21 + v * 4;
    let mut m = vec![vec![false; n]; n];
    let mut fixed = vec![vec![false; n]; n];
    let mut set = |m: &mut Vec<Vec<bool>>, x: i32, y: i32, on: bool| {
        if x >= 0 && y >= 0 && (x as usize) < n && (y as usize) < n {
            m[y as usize][x as usize] = on;
            fixed[y as usize][x as usize] = true;
        }
    };
    let e = n as i32;
    for (cx, cy) in [(3, 3), (e - 4, 3), (3, e - 4)] {
        for dy in -4i32..=4 {
            for dx in -4i32..=4 {
                let d = dx.abs().max(dy.abs());
                set(&mut m, cx + dx, cy + dy, d != 2 && d != 4);
            }
        }
    }
    for i in 8..e - 8 {
        set(&mut m, i, 6, i % 2 == 0);
        set(&mut m, 6, i, i % 2 == 0);
    }
    if v > 0 {
        for dy in -2i32..=2 {
            for dx in -2i32..=2 {
                set(&mut m, e - 7 + dx, e - 7 + dy, dx.abs().max(dy.abs()) != 1);
            }
        }
    }
    // level L, pattern 0:  the 15 bits that say so, written twice
    let kind = 0b01_000usize;
    let mut r = kind;
    for _ in 0..10 {
        r = (r << 1) ^ ((r >> 9) * 0x537);
    }
    let f = (kind << 10 | r) ^ 0x5412;
    let bit = |i: i32| f >> i & 1 == 1;
    for i in 0..6 {
        set(&mut m, 8, i, bit(i));
        set(&mut m, 14 - (i + 9), 8, bit(i + 9));
    }
    set(&mut m, 8, 7, bit(6));
    set(&mut m, 8, 8, bit(7));
    set(&mut m, 7, 8, bit(8));
    for i in 0..8 {
        set(&mut m, e - 1 - i, 8, bit(i));
    }
    for i in 8..15 {
        set(&mut m, 8, e - 15 + i, bit(i));
    }
    set(&mut m, 8, e - 8, true);
    // the data zigzags up and down from the bottom right
    let mut k = 0;
    let mut right = n as i32 - 1;
    let mut up = true;
    while right > 0 {
        if right == 6 {
            right -= 1;
        }
        for s in 0..n {
            let y = if up { n - 1 - s } else { s };
            for x in [right as usize, right as usize - 1] {
                if !fixed[y][x] {
                    let on = all.get(k / 8).map_or(false, |c| c >> (7 - k % 8) & 1 == 1);
                    k += 1;
                    m[y][x] = on ^ ((x + y) % 2 == 0);
                }
            }
        }
        up = !up;
        right -= 2;
    }
    Some(m)
}

// black on white whatever colours the terminal uses, two rows of squares in each line of text
pub fn show(text: &str) -> String {
    let Some(m) = make(text) else { return String::new() };
    let n = m.len() as i32;
    let dark = |x: i32, y: i32| x >= 0 && y >= 0 && x < n && y < n && m[y as usize][x as usize];
    let mut out = String::new();
    let mut y = -2;
    while y < n + 2 {
        out.push_str("  \x1b[38;2;0;0;0m\x1b[48;2;255;255;255m");
        for x in -2..n + 2 {
            out.push(match (dark(x, y), dark(x, y + 1)) { (true, true) => '█', (true, false) => '▀', (false, true) => '▄', _ => ' ' });
        }
        out.push_str("\x1b[0m\n");
        y += 2;
    }
    out
}

#[cfg(test)]
mod checks {
    // QR_OUT=folder cargo test qr : writes some codes for a real QR reader to try
    #[test]
    fn sizes() {
        for n in [1usize, 17, 18, 32, 33, 53, 54, 78, 79, 106] {
            let text: String = "http://192.168.1.23:8080/k3x9qa7bcd/".chars().cycle().take(n).collect();
            let m = super::make(&text).expect("it should fit");
            assert!(m.iter().all(|r| r.len() == m.len()) && (m.len() - 17) % 4 == 0);
            if let Ok(d) = std::env::var("QR_OUT") {
                let rows: Vec<String> = m.iter().map(|r| r.iter().map(|x| if *x { '1' } else { '0' }).collect()).collect();
                std::fs::write(format!("{}/{}.txt", d, n), format!("{}\n{}", text, rows.join("\n"))).unwrap();
            }
        }
    }
}
