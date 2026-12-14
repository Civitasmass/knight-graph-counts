// DP A: count maximal matchings of the n x n knight graph.
//
// A matching M is maximal  <=>  the set I of M-unmatched vertices is independent.
// So a(n) = number of pairs (I independent, perfect matching of G - I).
// Cells are processed in row-major order.  Each cell in the sliding window has a 2-bit state:
//   0 = D : done (matched already) or no longer relevant
//   1 = I : in the unmatched independent set (final)
//   2 = N : must still be matched to a LATER cell
// Cell i has earlier neighbours at offsets up to 2n+1; a cell is "canonicalised" (N rejected, I -> D)
// as soon as all its neighbours have been processed (index lastnb).
// Counts are u128 with checked addition (a(9) < 10^30 << 2^128).
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::time::Instant;

#[derive(Default)]
struct Mix(u64);
impl Hasher for Mix {
    fn write(&mut self, _: &[u8]) { unimplemented!() }
    fn write_u64(&mut self, x: u64) {
        let mut z = x.wrapping_add(0x9E3779B97F4A7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        self.0 = z ^ (z >> 31);
    }
    fn finish(&self) -> u64 { self.0 }
}
type Map = HashMap<u64, u128, BuildHasherDefault<Mix>>;

fn main() {
    // usage: dp_a R [C]   (board R rows x C cols, default C = R); columns = row length
    let rr: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let cc: usize = std::env::args().nth(2).map(|s| s.parse().unwrap()).unwrap_or(rr);
    let nn = rr * cc;
    let w = 2 * cc + 2; // number of slots (cells i-w+1..i live in the window)
    assert!(2 * w <= 64);
    let mut nbs: Vec<Vec<usize>> = vec![vec![]; nn];
    for r in 0..rr as i32 {
        for c in 0..cc as i32 {
            for (dr, dc) in [(1, 2), (2, 1), (1, -2), (2, -1), (-1, 2), (-2, 1), (-1, -2), (-2, -1)] {
                let (r2, c2) = (r + dr, c + dc);
                if r2 >= 0 && r2 < rr as i32 && c2 >= 0 && c2 < cc as i32 {
                    nbs[(r as usize) * cc + c as usize].push((r2 as usize) * cc + c2 as usize);
                }
            }
        }
    }
    let earlier: Vec<Vec<usize>> = (0..nn).map(|i| nbs[i].iter().cloned().filter(|&u| u < i).collect()).collect();
    let lastnb: Vec<usize> = (0..nn).map(|j| nbs[j].iter().cloned().max().unwrap_or(j).max(j)).collect();
    let mut m0 = vec![0u64; nn];
    let mut m1 = vec![0u64; nn];
    for j in 0..nn {
        assert!(lastnb[j] <= j + w - 1);
        let sh = 2 * (j % w);
        m0[lastnb[j]] |= 1u64 << sh;
        m1[lastnb[j]] |= 2u64 << sh;
    }
    let mut forced = vec![false; nn];
    if let Ok(v) = std::env::var("FORBID") { for t in v.split(',') { if !t.is_empty() { forced[t.parse::<usize>().unwrap()] = true; } } }
    let t0 = Instant::now();
    let mut cur: Map = Map::default();
    cur.insert(0, 1);
    let mut peak = 1usize;
    for i in 0..nn {
        let sh = 2 * (i % w) as u32;
        let mut next: Map = Map::default();
        next.reserve(cur.len() * 2);
        let (a0, a1) = (m0[i], m1[i]);
        let mut add = |ns: u64, cnt: u128| {
            if ns & a1 != 0 { return; }
            let ns = ns & !a0;
            let e = next.entry(ns).or_insert(0);
            *e = e.checked_add(cnt).expect("u128 overflow");
        };
        for (&st, &cnt) in cur.iter() {
            // cell i is I (needs no earlier neighbour in state I)
            let mut ok = true;
            for &u in &earlier[i] {
                if (st >> (2 * (u % w))) & 3 == 1 { ok = false; break; }
            }
            if ok { add(st | (1u64 << sh), cnt); }
            if forced[i] { continue; } // RESTRICTED: cell must be unmatched (I)
            // cell i is N (will be matched to a later cell)
            add(st | (2u64 << sh), cnt);
            // cell i is matched to an earlier neighbour u that is in state N
            for &u in &earlier[i] {
                let su = 2 * (u % w);
                if (st >> su) & 3 == 2 {
                    add(st & !(3u64 << su), cnt);
                }
            }
        }
        cur = next;
        if cur.len() > peak { peak = cur.len(); }
        eprintln!("step {}/{} states {} t={:.1}s", i + 1, nn, cur.len(), t0.elapsed().as_secs_f64());
    }
    let total: u128 = cur.iter().map(|(&k, &v)| { assert!(k == 0); v }).sum();
    println!("board={}x{} a={} peak_states={} time={:.2}s", rr, cc, total, peak, t0.elapsed().as_secs_f64());
}
