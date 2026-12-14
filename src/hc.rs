// hc.rs -- count Hamiltonian cycles in the knight graph of an H x W board with some cells removed.
//
// Method: frontier dynamic programming over the cells in row-major order.  When cell p is processed we
// decide which of its (at most 4) earlier knight-neighbours it is joined to; the remaining edges of p
// (it needs exactly 2 in total) must come from later cells.  The state keeps, for the last 2W+1 cells,
//   0      = needs no more edges (saturated, or the cell does not exist)
//   1      = has no edge yet and needs 2
//   L >= 2 = end of a path fragment, needs 1 more edge; the other end carries the same label L
// A state is dropped as soon as some cell needs more edges than it has unprocessed neighbours left.
// A cycle may only be closed by the very last cell, so every counted cycle visits every cell.
//
// Modes:
//   hc dp H W [r,c ...]        frontier DP count (cells r,c removed)
//   hc bf H W [r,c ...]        brute-force DFS count (small boards only)
//   hc lc N                    brute force by definition: number of longest cycles of the N x N knight graph
//   hc selftest ROUNDS SEED    random small boards, dp against bf

use std::collections::HashMap;
use std::env;
use std::hash::{BuildHasherDefault, Hasher};
use std::time::Instant;

#[derive(Default)]
struct Mix(u64);
impl Hasher for Mix {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x100000001b3);
        }
    }
    fn write_u128(&mut self, x: u128) {
        let mut z = (x as u64) ^ ((x >> 64) as u64).wrapping_mul(0x9E3779B97F4A7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        self.0 = z ^ (z >> 31);
    }
}
type Map = HashMap<u128, u128, BuildHasherDefault<Mix>>;

const DELTAS: [(i32, i32); 8] = [(-2, -1), (-2, 1), (-1, -2), (-1, 2), (1, -2), (1, 2), (2, -1), (2, 1)];
const TMP: u8 = 15;

struct Board {
    h: usize,
    w: usize,
    exist: Vec<bool>,
}

impl Board {
    fn new(h: usize, w: usize, removed: &[(usize, usize)]) -> Board {
        let mut exist = vec![true; h * w];
        for &(r, c) in removed {
            assert!(r < h && c < w, "removed cell out of range");
            exist[r * w + c] = false;
        }
        Board { h, w, exist }
    }
    fn neighbours(&self, p: usize) -> Vec<usize> {
        let (r, c) = ((p / self.w) as i32, (p % self.w) as i32);
        let mut v = Vec::new();
        for &(dr, dc) in DELTAS.iter() {
            let (rr, cc) = (r + dr, c + dc);
            if rr >= 0 && cc >= 0 && (rr as usize) < self.h && (cc as usize) < self.w {
                let q = rr as usize * self.w + cc as usize;
                if self.exist[q] {
                    v.push(q);
                }
            }
        }
        v
    }
}

/// Frontier DP.  Returns (number of Hamiltonian cycles, peak number of states in a layer).
fn count_dp(b: &Board, verbose: bool) -> (u128, usize) {
    let n = b.h * b.w;
    let w = b.w;
    let nslots = 2 * w + 1;
    assert!(nslots * 4 <= 128, "board too wide for a 128-bit state");
    let mask: u128 = if nslots * 4 == 128 { !0 } else { (1u128 << (4 * nslots)) - 1 };
    let last = match (0..n).rev().find(|&p| b.exist[p]) {
        Some(p) => p,
        None => return (0, 0),
    };
    let mut cur: Map = Map::default();
    cur.insert(0, 1);
    let mut peak = 1usize;
    for p in 0..n {
        let mut next: Map = Map::default();
        next.reserve(cur.len());
        if !b.exist[p] {
            for (&key, &cnt) in cur.iter() {
                debug_assert!(nslots * 4 == 128 || (key >> (4 * (nslots - 1))) == 0);
                let e = next.entry((key << 4) & mask).or_insert(0);
                *e = e.checked_add(cnt).expect("count overflow");
            }
        } else {
            let nb = b.neighbours(p);
            let nfwd = nb.iter().filter(|&&q| q > p).count();
            // earlier neighbours: (slot in the previous window, unprocessed neighbours left after p)
            let mut back: Vec<(usize, usize)> = Vec::new();
            for &q in nb.iter().filter(|&&q| q < p) {
                let rem = b.neighbours(q).iter().filter(|&&x| x > p).count();
                back.push((p - 1 - q, rem));
            }
            let k = back.len();
            // all choices of at most two earlier neighbours
            let mut choices: Vec<Vec<usize>> = vec![vec![]];
            for i in 0..k {
                choices.push(vec![i]);
            }
            for i in 0..k {
                for j in i + 1..k {
                    choices.push(vec![i, j]);
                }
            }
            let mut old = [0u8; 32];
            for (&key, &cnt) in cur.iter() {
                for s in 0..nslots {
                    old[s] = ((key >> (4 * s)) & 15) as u8;
                }
                'choice: for ch in choices.iter() {
                    let mut a = old;
                    let vstat: u8;
                    match ch.len() {
                        0 => {
                            if nfwd < 2 {
                                continue;
                            }
                            vstat = 1;
                        }
                        1 => {
                            let s = back[ch[0]].0;
                            let st = a[s];
                            if st == 0 || nfwd < 1 {
                                continue;
                            }
                            if st == 1 {
                                a[s] = TMP;
                                vstat = TMP;
                            } else {
                                a[s] = 0;
                                vstat = st;
                            }
                        }
                        _ => {
                            let (s1, s2) = (back[ch[0]].0, back[ch[1]].0);
                            let (st1, st2) = (a[s1], a[s2]);
                            if st1 == 0 || st2 == 0 {
                                continue;
                            }
                            vstat = 0;
                            if st1 == 1 && st2 == 1 {
                                a[s1] = TMP;
                                a[s2] = TMP;
                            } else if st1 == 1 {
                                a[s2] = 0;
                                a[s1] = st2;
                            } else if st2 == 1 {
                                a[s1] = 0;
                                a[s2] = st1;
                            } else if st1 != st2 {
                                a[s1] = 0;
                                a[s2] = 0;
                                for x in 0..nslots {
                                    if a[x] == st2 {
                                        a[x] = st1;
                                    }
                                }
                            } else {
                                // the two ends of one fragment: this closes a cycle
                                if p != last {
                                    continue;
                                }
                                a[s1] = 0;
                                a[s2] = 0;
                            }
                        }
                    }
                    // prune: nobody may need more edges than it has unprocessed neighbours left
                    for &(s, rem) in back.iter() {
                        let need = match a[s] {
                            0 => 0,
                            1 => 2,
                            _ => 1,
                        };
                        if need > rem {
                            continue 'choice;
                        }
                    }
                    // slide the window, relabel fragments in order of first appearance, encode
                    debug_assert!(a[nslots - 1] == 0);
                    let mut relabel = [0u8; 16];
                    let mut nextlab = 2u8;
                    let mut key2: u128 = 0;
                    let mut put = |slot: usize, st: u8, key2: &mut u128| {
                        let v = if st <= 1 {
                            st
                        } else {
                            if relabel[st as usize] == 0 {
                                relabel[st as usize] = nextlab;
                                nextlab += 1;
                            }
                            relabel[st as usize]
                        };
                        *key2 |= (v as u128) << (4 * slot);
                    };
                    put(0, vstat, &mut key2);
                    for s in 0..nslots - 1 {
                        put(s + 1, a[s], &mut key2);
                    }
                    if p == last && ch.len() == 2 {
                        debug_assert!(key2 == 0);
                    }
                    let e = next.entry(key2).or_insert(0);
                    *e = e.checked_add(cnt).expect("count overflow");
                }
            }
        }
        if next.len() > peak {
            peak = next.len();
        }
        if verbose {
            eprintln!("  cell {:3} ({},{}) states {}", p, p / w, p % w, next.len());
        }
        cur = next;
    }
    (cur.get(&0).copied().unwrap_or(0), peak)
}

/// Brute force: number of Hamiltonian cycles by depth-first search (small boards only).
fn count_bf(b: &Board) -> u128 {
    let n = b.h * b.w;
    let cells: Vec<usize> = (0..n).filter(|&p| b.exist[p]).collect();
    let m = cells.len();
    if m < 3 {
        return 0;
    }
    let mut idx = vec![usize::MAX; n];
    for (i, &p) in cells.iter().enumerate() {
        idx[p] = i;
    }
    let adj: Vec<Vec<usize>> = cells.iter().map(|&p| b.neighbours(p).iter().map(|&q| idx[q]).collect()).collect();
    if adj.iter().any(|a| a.len() < 2) {
        return 0;
    }
    fn dfs(v: usize, depth: usize, m: usize, adj: &Vec<Vec<usize>>, vis: &mut Vec<bool>, total: &mut u128) {
        if depth == m {
            if adj[v].contains(&0) {
                *total += 1;
            }
            return;
        }
        // every unvisited cell still needs two usable neighbours (unvisited, the head v, or the start 0)
        for u in 0..m {
            if !vis[u] {
                let mut ok = 0;
                for &x in adj[u].iter() {
                    if !vis[x] || x == v || x == 0 {
                        ok += 1;
                    }
                }
                if ok < 2 {
                    return;
                }
            }
        }
        for &u in adj[v].iter() {
            if !vis[u] {
                vis[u] = true;
                dfs(u, depth + 1, m, adj, vis, total);
                vis[u] = false;
            }
        }
    }
    let mut vis = vec![false; m];
    vis[0] = true;
    let mut total: u128 = 0;
    dfs(0, 1, m, &adj, &mut vis, &mut total);
    total / 2
}

/// Brute force straight from the definition: (length of the longest cycle, number of cycles of that length).
fn longest_cycles(nside: usize) -> (usize, u128) {
    let b = Board::new(nside, nside, &[]);
    let n = nside * nside;
    let adj: Vec<Vec<usize>> = (0..n).map(|p| b.neighbours(p)).collect();
    let mut by_len = vec![0u128; n + 1];
    fn dfs(s: usize, v: usize, len: usize, adj: &Vec<Vec<usize>>, vis: &mut Vec<bool>, by_len: &mut Vec<u128>) {
        for &u in adj[v].iter() {
            if u == s && len >= 3 {
                by_len[len] += 1;
            } else if u > s && !vis[u] {
                vis[u] = true;
                dfs(s, u, len + 1, adj, vis, by_len);
                vis[u] = false;
            }
        }
    }
    let mut vis = vec![false; n];
    for s in 0..n {
        vis[s] = true;
        dfs(s, s, 1, &adj, &mut vis, &mut by_len);
        vis[s] = false;
    }
    for len in (3..=n).rev() {
        if by_len[len] > 0 {
            return (len, by_len[len] / 2);
        }
    }
    (0, 0)
}

fn parse_cells(args: &[String]) -> Vec<(usize, usize)> {
    args.iter()
        .map(|s| {
            let mut it = s.split(',');
            let r: usize = it.next().unwrap().parse().expect("bad cell");
            let c: usize = it.next().expect("cell must be r,c").parse().expect("bad cell");
            (r, c)
        })
        .collect()
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: hc dp|bf H W [r,c ...] | hc lc N | hc selftest ROUNDS SEED");
        std::process::exit(2);
    }
    let t0 = Instant::now();
    match args[1].as_str() {
        "dp" | "dpv" | "bf" => {
            let h: usize = args[2].parse().unwrap();
            let w: usize = args[3].parse().unwrap();
            let removed = parse_cells(&args[4..]);
            let b = Board::new(h, w, &removed);
            if args[1] == "bf" {
                let c = count_bf(&b);
                println!("bf {}x{} removed={:?} count={} secs={:.2}", h, w, removed, c, t0.elapsed().as_secs_f64());
            } else {
                let (c, peak) = count_dp(&b, args[1] == "dpv");
                println!(
                    "dp {}x{} removed={:?} count={} peak_states={} secs={:.2}",
                    h, w, removed, c, peak, t0.elapsed().as_secs_f64()
                );
            }
        }
        "lc" => {
            let n: usize = args[2].parse().unwrap();
            let (len, c) = longest_cycles(n);
            println!("lc {}x{} longest_len={} count={} secs={:.2}", n, n, len, c, t0.elapsed().as_secs_f64());
        }
        "selftest" => {
            let rounds: usize = args[2].parse().unwrap();
            let mut seed: u64 = args[3].parse().unwrap();
            let mut rnd = move || {
                seed = seed.wrapping_add(0x9E3779B97F4A7C15);
                let mut z = seed;
                z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
                z ^ (z >> 31)
            };
            let (mut nonzero, mut bad) = (0usize, 0usize);
            for round in 0..rounds {
                let h = 3 + (rnd() % 4) as usize; // 3..6
                let w = 3 + (rnd() % 4) as usize;
                let nrem = (rnd() % 5) as usize;
                let mut removed = Vec::new();
                for _ in 0..nrem {
                    let cell = ((rnd() % h as u64) as usize, (rnd() % w as u64) as usize);
                    if !removed.contains(&cell) {
                        removed.push(cell);
                    }
                }
                let b = Board::new(h, w, &removed);
                let (d, _) = count_dp(&b, false);
                let f = count_bf(&b);
                if d != f {
                    bad += 1;
                    println!("MISMATCH round {} {}x{} removed={:?} dp={} bf={}", round, h, w, removed, d, f);
                }
                if f > 0 {
                    nonzero += 1;
                }
            }
            println!(
                "selftest rounds={} nonzero={} mismatches={} secs={:.2}",
                rounds, nonzero, bad, t0.elapsed().as_secs_f64()
            );
        }
        _ => {
            eprintln!("unknown mode");
            std::process::exit(2);
        }
    }
}
