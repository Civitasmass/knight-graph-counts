// Impl B-mod: the shift-based push-style double-buffer DP of dense_exact.rs, but with u64 residues
// modulo M (so that n=13 fits in memory: 2 buffers of 2^27 u64 = 2.1 GB).  Used to cross-check the
// in-place cyclic implementation (dense_mod.rs) at n=13 residue by residue.
// usage: dense_shiftmod R C M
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
    let mut cur: Vec<u64> = vec![0; size];
    let mut nxt: Vec<u64> = vec![0; size];
    cur[0] = 1 % m;
    let n = rr * cc;
    for p in 0..n {
        let r = p / cc;
        let c = p % cc;
        let mut ds = [0usize; 4];
        let mut k = 0;
        if r + 1 < rr && c + 2 < cc { ds[k] = cc + 2; k += 1; }
        if r + 1 < rr && c >= 2 { ds[k] = cc - 2; k += 1; }
        if r + 2 < rr && c + 1 < cc { ds[k] = 2 * cc + 1; k += 1; }
        if r + 2 < rr && c >= 1 { ds[k] = 2 * cc - 1; k += 1; }
        for e in nxt.iter_mut() { *e = 0; }
        for s in 0..size {
            let val = cur[s];
            if val == 0 { continue; }
            let t = s >> 1;
            nxt[t] = addm(nxt[t], val, m);
            if s & 1 == 0 {
                for j in 0..k {
                    let d = ds[j];
                    if d < w && (s >> d) & 1 == 1 { continue; }
                    let ns = (s | (1usize << d)) >> 1;
                    nxt[ns] = addm(nxt[ns], val, m);
                }
            }
        }
        std::mem::swap(&mut cur, &mut nxt);
        if p % 20 == 19 || p == n - 1 {
            eprintln!("BM {}x{} p={} elapsed {:.1}s", rr, cc, p + 1, t0.elapsed().as_secs_f64());
        }
    }
    let mut nz = 0u64;
    for s in 1..size { if cur[s] != 0 { nz += 1; } }
    println!("BM R={} C={} M={} result={} other_nonzero={} secs={:.1}", rr, cc, m, cur[0], nz, t0.elapsed().as_secs_f64());
}
