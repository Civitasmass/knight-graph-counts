// enumhc.rs -- independent check for hc.rs: count Hamiltonian cycles of the knight graph on an
// H x W board (at most 64 cells) with removed cells by listing them one at a time.
//
// No dynamic programming here.  Pick a start cell s of smallest degree; for every pair {a, b} of its
// neighbours, walk from a through all other cells and finish on b (so each cycle is found once).
// A partial walk is abandoned when
//   - some unvisited cell has fewer than two usable neighbours (unvisited cells or the current head),
//   - two different unvisited neighbours of the head would both have to be visited next,
//   - the unvisited cells are not all reachable from the head through unvisited cells.
//
// Usage: enumhc H W THREADS [r,c ...]

use std::env;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::thread;
use std::time::Instant;

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> isize;
    fn SetPriorityClass(h: isize, class: u32) -> i32;
}

struct Graph {
    adj: Vec<u64>,
    moves: Vec<(i32, u64)>, // (shift, cells that may make this move)
}

fn build(h: usize, w: usize, removed: &[(usize, usize)]) -> (Graph, u64) {
    let n = h * w;
    assert!(n <= 64);
    let mut cells: u64 = if n == 64 { !0 } else { (1u64 << n) - 1 };
    for &(r, c) in removed {
        assert!(r < h && c < w);
        cells &= !(1u64 << (r * w + c));
    }
    let deltas: [(i32, i32); 8] = [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)];
    let mut adj = vec![0u64; n];
    let mut moves = Vec::new();
    for &(dr, dc) in deltas.iter() {
        let mut from: u64 = 0;
        for p in 0..n {
            let (r, c) = ((p / w) as i32 + dr, (p % w) as i32 + dc);
            if r >= 0 && c >= 0 && (r as usize) < h && (c as usize) < w {
                let q = r as usize * w + c as usize;
                from |= 1u64 << p;
                if cells >> p & 1 == 1 && cells >> q & 1 == 1 {
                    adj[p] |= 1u64 << q;
                }
            }
        }
        moves.push((dr * w as i32 + dc, from));
    }
    (Graph { adj, moves }, cells)
}

#[inline]
fn reachable(g: &Graph, start: u64, allowed: u64) -> u64 {
    let mut reach = start;
    let mut frontier = start;
    while frontier != 0 {
        let mut next = 0u64;
        for &(sh, from) in g.moves.iter() {
            let x = frontier & from;
            next |= if sh > 0 { x << sh } else { x >> (-sh) };
        }
        frontier = next & allowed & !reach;
        reach |= frontier;
    }
    reach
}

/// Moves worth trying from `head`, or None if this partial walk cannot be completed.
#[inline]
fn candidates(g: &Graph, head: usize, unvis: u64, target: usize) -> Option<u64> {
    let hb = 1u64 << head;
    let usable = unvis | hb;
    let mut forced = 0u64;
    let mut m = unvis;
    while m != 0 {
        let u = m.trailing_zeros() as usize;
        m &= m - 1;
        if u == target {
            if g.adj[u] & unvis == 0 {
                return None; // the last cell needs an unvisited predecessor
            }
        } else {
            let a = (g.adj[u] & usable).count_ones();
            if a < 2 {
                return None;
            }
            if a == 2 && g.adj[u] & hb != 0 {
                forced |= 1u64 << u;
            }
        }
    }
    if forced & forced.wrapping_sub(1) != 0 {
        return None;
    }
    if reachable(g, hb, unvis) != usable {
        return None;
    }
    let mut cand = g.adj[head] & unvis & !(1u64 << target);
    if forced != 0 {
        cand &= forced;
    }
    Some(cand)
}

fn walk(g: &Graph, head: usize, unvis: u64, target: usize, count: &mut u64) {
    if unvis == 1u64 << target {
        if g.adj[head] >> target & 1 == 1 {
            *count += 1;
        }
        return;
    }
    if let Some(mut cand) = candidates(g, head, unvis, target) {
        while cand != 0 {
            let u = cand.trailing_zeros() as usize;
            cand &= cand - 1;
            walk(g, u, unvis & !(1u64 << u), target, count);
        }
    }
}

fn collect(g: &Graph, head: usize, unvis: u64, target: usize, depth: usize, tasks: &mut Vec<(usize, u64, usize)>) {
    if depth == 0 || unvis == 1u64 << target {
        tasks.push((head, unvis, target));
        return;
    }
    if let Some(mut cand) = candidates(g, head, unvis, target) {
        while cand != 0 {
            let u = cand.trailing_zeros() as usize;
            cand &= cand - 1;
            collect(g, u, unvis & !(1u64 << u), target, depth - 1, tasks);
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: enumhc H W THREADS [r,c ...]");
        std::process::exit(2);
    }
    #[cfg(windows)]
    unsafe {
        SetPriorityClass(GetCurrentProcess(), 0x4000);
    }
    let t0 = Instant::now();
    let h: usize = args[1].parse().unwrap();
    let w: usize = args[2].parse().unwrap();
    let threads: usize = args[3].parse().unwrap();
    let removed: Vec<(usize, usize)> = args[4..]
        .iter()
        .map(|s| {
            let mut it = s.split(',');
            (it.next().unwrap().parse().unwrap(), it.next().unwrap().parse().unwrap())
        })
        .collect();
    let (g, cells) = build(h, w, &removed);
    let ncells = cells.count_ones();
    let mut total: u64 = 0;
    let mut ntasks = 0usize;
    // a cell without two neighbours kills every cycle
    let mut ok = ncells >= 3;
    let mut m = cells;
    let mut start = usize::MAX;
    while m != 0 {
        let v = m.trailing_zeros() as usize;
        m &= m - 1;
        let d = g.adj[v].count_ones();
        if d < 2 {
            ok = false;
        }
        if start == usize::MAX || d < g.adj[start].count_ones() {
            start = v;
        }
    }
    if ok {
        let nb: Vec<usize> = (0..h * w).filter(|&q| g.adj[start] >> q & 1 == 1).collect();
        let mut tasks: Vec<(usize, u64, usize)> = Vec::new();
        for i in 0..nb.len() {
            for j in i + 1..nb.len() {
                let (a, b) = (nb[i], nb[j]);
                let unvis = cells & !(1u64 << start) & !(1u64 << a);
                collect(&g, a, unvis, b, 9, &mut tasks);
            }
        }
        ntasks = tasks.len();
        let next = AtomicUsize::new(0);
        let sum = AtomicU64::new(0);
        thread::scope(|sc| {
            for _ in 0..threads.max(1) {
                sc.spawn(|| {
                    let mut local = 0u64;
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= tasks.len() {
                            break;
                        }
                        let (head, unvis, target) = tasks[i];
                        walk(&g, head, unvis, target, &mut local);
                    }
                    sum.fetch_add(local, Ordering::Relaxed);
                });
            }
        });
        total = sum.load(Ordering::Relaxed);
    }
    println!(
        "enum {}x{} removed={:?} cells={} count={} tasks={} threads={} secs={:.2}",
        h, w, removed, ncells, total, ntasks, threads, t0.elapsed().as_secs_f64()
    );
}
