// Impl B: dense shift-based (push style, double buffer) exact DP, 256-bit counters.
// usage: dense_exact R C
// State bit i (0 <= i <= 2C) = cell p+i already covered.  Different code path from dense_mod.rs
// (explicit shift of the state, separate buffers, exact arithmetic).
use std::env;
use std::time::Instant;

type U = [u64; 4];

#[inline(always)]
fn add(a: &mut U, b: &U) {
    let mut carry = 0u128;
    for i in 0..4 {
        let t = a[i] as u128 + b[i] as u128 + carry;
        a[i] = t as u64;
        carry = t >> 64;
    }
    debug_assert!(carry == 0);
    if carry != 0 {
        panic!("u256 overflow");
    }
}

fn to_dec(x: &U) -> String {
    let mut limbs = *x;
    let mut parts: Vec<u64> = vec![];
    loop {
        if limbs.iter().all(|&l| l == 0) { break; }
        let mut rem = 0u128;
        for i in (0..4).rev() {
            let cur = (rem << 64) | limbs[i] as u128;
            limbs[i] = (cur / 1_000_000_000_000_000_000u128) as u64;
            rem = cur % 1_000_000_000_000_000_000u128;
        }
        parts.push(rem as u64);
    }
    if parts.is_empty() { return "0".to_string(); }
    let mut s = format!("{}", parts[parts.len() - 1]);
    for i in (0..parts.len() - 1).rev() {
        s.push_str(&format!("{:018}", parts[i]));
    }
    s
}

fn main() {
    let a: Vec<String> = env::args().collect();
    let rr: usize = a[1].parse().unwrap();
    let cc: usize = a[2].parse().unwrap();
    let w = 2 * cc + 1;
    let size: usize = 1usize << w;
    let t0 = Instant::now();
    let mut cur: Vec<U> = vec![[0; 4]; size];
    let mut nxt: Vec<U> = vec![[0; 4]; size];
    cur[0] = [1, 0, 0, 0];
    let n = rr * cc;
    let mut maxreach = 0usize;
    for p in 0..n {
        let r = p / cc;
        let c = p % cc;
        let mut ds = [0usize; 4];
        let mut k = 0;
        if r + 1 < rr && c + 2 < cc { ds[k] = cc + 2; k += 1; }
        if r + 1 < rr && c >= 2 { ds[k] = cc - 2; k += 1; }
        if r + 2 < rr && c + 1 < cc { ds[k] = 2 * cc + 1; k += 1; }
        if r + 2 < rr && c >= 1 { ds[k] = 2 * cc - 1; k += 1; }
        for e in nxt.iter_mut() { *e = [0; 4]; }
        let mut reach = 0usize;
        for s in 0..size {
            let val = cur[s];
            if val[0] | val[1] | val[2] | val[3] == 0 { continue; }
            reach += 1;
            add(&mut nxt[s >> 1], &val);
            if s & 1 == 0 {
                for j in 0..k {
                    let d = ds[j];
                    if d < w && (s >> d) & 1 == 1 { continue; }
                    let ns = (s | (1usize << d)) >> 1;
                    add(&mut nxt[ns], &val);
                }
            }
        }
        if reach > maxreach { maxreach = reach; }
        std::mem::swap(&mut cur, &mut nxt);
        if p % 20 == 19 || p == n - 1 {
            eprintln!("B {}x{} p={} reach={} maxreach={} elapsed {:.1}s", rr, cc, p + 1, reach, maxreach, t0.elapsed().as_secs_f64());
        }
    }
    let mut nz = 0u64;
    for s in 1..size {
        let val = cur[s];
        if val[0] | val[1] | val[2] | val[3] != 0 { nz += 1; }
    }
    println!("B R={} C={} a={} other_nonzero={} maxreach={} secs={:.1}", rr, cc, to_dec(&cur[0]), nz, maxreach, t0.elapsed().as_secs_f64());
}
