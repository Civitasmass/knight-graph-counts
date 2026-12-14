// Impl for b(n): sparse frontier DP counting maximum matchings (max-plus semiring with multiplicity).
// usage: sparse_max R C D
//   Per window state we keep (minimum number of uncovered cells so far, number of partial matchings
//   achieving it).  Entries whose uncovered-cell count exceeds D are pruned.
//   D = 255 means no pruning (plain max-plus DP).  Final answer: global minimum of uncovered cells s,
//   maximum matching size = (R*C - s)/2, b = count.
// State: bit i (0 <= i <= 2C) = cell p+i is already covered by an earlier cell's edge.
use std::collections::HashMap;
use std::env;
use std::hash::{BuildHasherDefault, Hasher};
use std::time::Instant;

#[derive(Default)]
struct Fx(u64);
impl Hasher for Fx {
    fn finish(&self) -> u64 { self.0 }
    fn write(&mut self, _b: &[u8]) { unreachable!() }
    fn write_u32(&mut self, i: u32) {
        self.0 = (i as u64).wrapping_mul(0x9E3779B97F4A7C15);
        self.0 ^= self.0 >> 29;
    }
}
type Map = HashMap<u32, (u8, u128), BuildHasherDefault<Fx>>;

#[inline(always)]
fn put(m: &mut Map, key: u32, sk: u8, cnt: u128) {
    match m.get_mut(&key) {
        Some(e) => {
            if sk < e.0 {
                *e = (sk, cnt);
            } else if sk == e.0 {
                e.1 = e.1.checked_add(cnt).expect("u128 overflow");
            }
        }
        None => {
            m.insert(key, (sk, cnt));
        }
    }
}

fn main() {
    let a: Vec<String> = env::args().collect();
    let rr: usize = a[1].parse().unwrap();
    let cc: usize = a[2].parse().unwrap();
    let dmax: u32 = a[3].parse().unwrap();
    let w = 2 * cc + 1;
    let t0 = Instant::now();
    let mut cur: Map = Map::default();
    cur.insert(0, (0, 1));
    let n = rr * cc;
    let mut maxstates = 0usize;
    for p in 0..n {
        let r = p / cc;
        let c = p % cc;
        let mut ds = [0usize; 4];
        let mut k = 0;
        if r + 1 < rr && c + 2 < cc { ds[k] = cc + 2; k += 1; }
        if r + 1 < rr && c >= 2 { ds[k] = cc - 2; k += 1; }
        if r + 2 < rr && c + 1 < cc { ds[k] = 2 * cc + 1; k += 1; }
        if r + 2 < rr && c >= 1 { ds[k] = 2 * cc - 1; k += 1; }
        let mut nxt: Map = Map::default();
        nxt.reserve(cur.len() * 2);
        for (&s, &(sk, cnt)) in cur.iter() {
            let s = s as usize;
            if s & 1 == 1 {
                put(&mut nxt, (s >> 1) as u32, sk, cnt);
            } else {
                // leave cell p uncovered
                if (sk as u32) + 1 <= dmax {
                    put(&mut nxt, (s >> 1) as u32, sk + 1, cnt);
                }
                for j in 0..k {
                    let d = ds[j];
                    if d < w && (s >> d) & 1 == 1 { continue; }
                    let ns = (s | (1usize << d)) >> 1;
                    put(&mut nxt, ns as u32, sk, cnt);
                }
            }
        }
        cur = nxt;
        if cur.len() > maxstates { maxstates = cur.len(); }
        if p % 20 == 19 || p == n - 1 {
            eprintln!("S {}x{} D={} p={} states={} elapsed {:.1}s", rr, cc, dmax, p + 1, cur.len(), t0.elapsed().as_secs_f64());
        }
    }
    // final: only state 0 can remain
    let mut best: Option<(u8, u128)> = None;
    for (&s, &(sk, cnt)) in cur.iter() {
        assert!(s == 0, "nonzero final state");
        best = Some((sk, cnt));
    }
    match best {
        Some((sk, cnt)) => {
            let size = (n - sk as usize) / 2;
            println!("S R={} C={} D={} uncovered={} maxsize={} b={} maxstates={} secs={:.1}", rr, cc, dmax, sk, size, cnt, maxstates, t0.elapsed().as_secs_f64());
        }
        None => println!("S R={} C={} D={} NONE (deficiency exceeds D) maxstates={}", rr, cc, dmax, maxstates),
    }
}
