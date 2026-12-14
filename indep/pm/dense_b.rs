// Impl for b(n), second implementation: dense in-place cyclic-window DP counting matchings that leave
// at most D (0 or 1) cells uncovered, values modulo M (additions only).
// usage: dense_b R C D M
// State: window bits as in dense_mod.rs plus one flag bit f (index W) = "one cell has been left uncovered".
// Result: res_f0 = matchings with 0 uncovered cells, res_f1 = matchings with exactly 1 uncovered cell.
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
    let dd: usize = a[3].parse().unwrap();
    let m: u64 = a[4].parse().unwrap();
    assert!(dd <= 1 && m < (1u64 << 62) && m > 1);
    let w = 2 * cc + 1;
    let half: usize = 1usize << w;
    let size: usize = half << dd;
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
        if r + 1 < rr && c + 2 < cc { xs[k] = 1usize << ((p + cc + 2) % w); k += 1; }
        if r + 1 < rr && c >= 2 { xs[k] = 1usize << ((p + cc - 2) % w); k += 1; }
        if r + 2 < rr && c >= 1 { xs[k] = 1usize << ((p + 2 * cc - 1) % w); k += 1; }
        let has_far = r + 2 < rr && c + 1 < cc;
        let nhi = 1usize << (w - 1 - bidx);
        let nlo = 1usize << bidx;
        for f in (0..=dd).rev() {
            let off = f * half;
            for hi in (0..nhi).rev() {
                let base = off + (hi << (bidx + 1));
                for lo in (0..nlo).rev() {
                    let t = base | lo; // includes flag offset
                    let old0 = v[t];
                    let old1 = v[t | b];
                    let mut acc = old1;
                    for j in 0..k {
                        let x = xs[j];
                        if t & x != 0 {
                            acc = addm(acc, v[t ^ x], m);
                        }
                    }
                    if f == 1 {
                        // skip cell p: coming from flag-0 state with same window bits
                        acc = addm(acc, v[t - half], m);
                    }
                    v[t] = acc;
                    v[t | b] = if has_far { old0 } else { 0 };
                }
            }
        }
        if p % 20 == 19 || p == n - 1 {
            eprintln!("DB {}x{} D={} p={} elapsed {:.1}s", rr, cc, dd, p + 1, t0.elapsed().as_secs_f64());
        }
    }
    let r0 = v[0];
    let r1 = if dd == 1 { v[half] } else { 0 };
    let mut nz = 0u64;
    for s in 1..size {
        if s != half && v[s] != 0 { nz += 1; }
    }
    println!("DB R={} C={} D={} M={} res_f0={} res_f1={} other_nonzero={} secs={:.1}", rr, cc, dd, m, r0, r1, nz, t0.elapsed().as_secs_f64());
}
