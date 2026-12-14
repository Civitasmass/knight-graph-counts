// Impl A: dense in-place cyclic-window DP for the number of matchings of the R x C knight graph,
// value arithmetic modulo a given modulus M (< 2^62).  Only additions are used, so M need not be prime.
// usage: dense_mod R C M
// State: bit (x mod W) for x in [p, p+2C] says cell x is already covered by an earlier cell's edge;
// W = 2C+1.  After processing cell p the bit position (p mod W) is reused for cell p+2C+1.
use std::env;
use std::time::Instant;

#[inline(always)]
fn addm(a: u64, b: u64, m: u64) -> u64 {
    let s = a + b;
    if s >= m { s - m } else { s }
}

fn main() {
    let a: Vec<String> = env::args().collect();
    let rr: usize = a[1].parse().unwrap();
    let cc: usize = a[2].parse().unwrap();
    let m: u64 = a[3].parse().unwrap();
    assert!(m < (1u64 << 62) && m > 1);
    let w = 2 * cc + 1;
    let size: usize = 1usize << w;
    let t0 = Instant::now();
    let mut v: Vec<u64> = vec![0u64; size];
    v[0] = 1 % m;
    let n = rr * cc;
    for p in 0..n {
        let r = p / cc;
        let c = p % cc;
        let bidx = p % w;
        let b: usize = 1usize << bidx;
        let mut xs = [0usize; 4];
        let mut k = 0;
        // forward offsets
        if r + 1 < rr && c + 2 < cc { xs[k] = 1usize << ((p + cc + 2) % w); k += 1; }
        if r + 1 < rr && c >= 2 { xs[k] = 1usize << ((p + cc - 2) % w); k += 1; }
        if r + 2 < rr && c + 1 < cc { /* offset 2C+1 -> same bit as b, handled separately */ }
        if r + 2 < rr && c >= 1 { xs[k] = 1usize << ((p + 2 * cc - 1) % w); k += 1; }
        let has_far = r + 2 < rr && c + 1 < cc;
        let nhi = 1usize << (w - 1 - bidx);
        let nlo = 1usize << bidx;
        for hi in (0..nhi).rev() {
            let base = hi << (bidx + 1);
            for lo in (0..nlo).rev() {
                let t = base | lo;
                let old0 = v[t];
                let old1 = v[t | b];
                let mut acc = addm(old0, old1, m);
                for j in 0..k {
                    let x = xs[j];
                    if t & x != 0 {
                        acc = addm(acc, v[t ^ x], m);
                    }
                }
                v[t] = acc;
                v[t | b] = if has_far { old0 } else { 0 };
            }
        }
        if p % 20 == 19 || p == n - 1 {
            eprintln!("A {}x{} p={} elapsed {:.1}s", rr, cc, p + 1, t0.elapsed().as_secs_f64());
        }
    }
    let mut nz = 0u64;
    for s in 1..size {
        if v[s] != 0 { nz += 1; }
    }
    println!("A R={} C={} M={} result={} other_nonzero={} secs={:.1}", rr, cc, m, v[0], nz, t0.elapsed().as_secs_f64());
}
