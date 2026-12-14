// Brute-force enumerator (no DP, no memoisation) of maximal matchings of the n x n knight graph.
// Edge-by-edge include/exclude over edges sorted lexicographically; a vertex becomes "final" when its
// last incident edge has been decided; prune when two adjacent final vertices are both unmatched.
// Optional leaf verification (argv[3] = 1): explicit check that no edge has both endpoints unmatched.
// Parallel: tasks = prefixes of decisions of depth D, pulled by threads from an atomic counter.
// usage: brute.exe n threads verify
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

struct G {
    e: Vec<(usize, usize)>,
    nbr: Vec<u64>,
    fin_at: Vec<Vec<usize>>, // vertices becoming final after edge k
    fin_mask: Vec<u64>,
    verify: bool,
    v: usize,
    forbid: u64,
}

#[inline]
fn finalize(g: &G, k: usize, matched: u64, fin: u64) -> Option<u64> {
    let nf = fin | g.fin_mask[k];
    let mut cand = g.fin_mask[k] & !matched;
    while cand != 0 {
        let v = cand.trailing_zeros() as usize;
        cand &= cand - 1;
        if g.nbr[v] & nf & !matched != 0 { return None; }
    }
    Some(nf)
}

fn rec(g: &G, k: usize, matched: u64, fin: u64) -> u64 {
    if k == g.e.len() {
        if g.verify {
            for v in 0..g.v {
                if matched >> v & 1 == 0 {
                    assert!(g.nbr[v] & !matched == 0, "non-maximal leaf");
                }
            }
        }
        return 1;
    }
    let (a, b) = g.e[k];
    let mut t = 0;
    if let Some(nf) = finalize(g, k, matched, fin) { t += rec(g, k + 1, matched, nf); }
    if (g.forbid >> a & 1) == 0 && (g.forbid >> b & 1) == 0 && (matched >> a & 1) == 0 && (matched >> b & 1) == 0 { // RESTRICTED: FORBID cells never matched
        let m2 = matched | (1u64 << a) | (1u64 << b);
        if let Some(nf) = finalize(g, k, m2, fin) { t += rec(g, k + 1, m2, nf); }
    }
    t
}

fn gen(g: &G, k: usize, matched: u64, fin: u64, depth: usize, out: &mut Vec<(usize, u64, u64)>, leaves: &mut u64) {
    if k == g.e.len() { *leaves += rec(g, k, matched, fin); return; }
    if depth == 0 { out.push((k, matched, fin)); return; }
    let (a, b) = g.e[k];
    if let Some(nf) = finalize(g, k, matched, fin) { gen(g, k + 1, matched, nf, depth - 1, out, leaves); }
    if (g.forbid >> a & 1) == 0 && (g.forbid >> b & 1) == 0 && (matched >> a & 1) == 0 && (matched >> b & 1) == 0 { // RESTRICTED: FORBID cells never matched
        let m2 = matched | (1u64 << a) | (1u64 << b);
        if let Some(nf) = finalize(g, k, m2, fin) { gen(g, k + 1, m2, nf, depth - 1, out, leaves); }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // usage: brute R C threads verify
    let rr: usize = args[1].parse().unwrap();
    let cc: usize = args[2].parse().unwrap();
    let threads: usize = args[3].parse().unwrap();
    let verify = args.get(4).map(|s| s == "1").unwrap_or(false);
    let v = rr * cc;
    assert!(v <= 64);
    let mut e = vec![];
    let mut nbr = vec![0u64; v];
    for r in 0..rr as i32 {
        for c in 0..cc as i32 {
            for (dr, dc) in [(1, 2), (2, 1), (1, -2), (2, -1)] {
                let (r2, c2) = (r + dr, c + dc);
                if r2 >= 0 && r2 < rr as i32 && c2 >= 0 && c2 < cc as i32 {
                    let a = (r as usize) * cc + c as usize;
                    let b = (r2 as usize) * cc + c2 as usize;
                    e.push((a.min(b), a.max(b)));
                    nbr[a] |= 1u64 << b;
                    nbr[b] |= 1u64 << a;
                }
            }
        }
    }
    e.sort();
    e.dedup();
    let mut last = vec![usize::MAX; v];
    for (k, &(a, b)) in e.iter().enumerate() { last[a] = k; last[b] = k; }
    let mut fin_at = vec![vec![]; e.len()];
    let mut fin_mask = vec![0u64; e.len()];
    for x in 0..v { if last[x] != usize::MAX { fin_at[last[x]].push(x); fin_mask[last[x]] |= 1u64 << x; } }
    let mut forbid = 0u64;
    if let Ok(vv) = std::env::var("FORBID") { for t in vv.split(',') { if !t.is_empty() { forbid |= 1u64 << t.parse::<usize>().unwrap(); } } }
    let g = Arc::new(G { e, nbr, fin_at, fin_mask, verify, v, forbid });
    let _ = &g.fin_at;
    let t0 = Instant::now();
    let mut tasks = vec![];
    let mut leaves0 = 0u64;
    let depth = 26usize.min(g.e.len());
    gen(&g, 0, 0, 0, depth, &mut tasks, &mut leaves0);
    eprintln!("board={}x{} edges={} tasks={} t={:.1}s", rr, cc, g.e.len(), tasks.len(), t0.elapsed().as_secs_f64());
    let tasks = Arc::new(tasks);
    let ctr = Arc::new(AtomicUsize::new(0));
    let mut hs = vec![];
    for _ in 0..threads {
        let (g, tasks, ctr) = (g.clone(), tasks.clone(), ctr.clone());
        hs.push(std::thread::spawn(move || {
            let mut tot = 0u64;
            loop {
                let i = ctr.fetch_add(1, Ordering::Relaxed);
                if i >= tasks.len() { break; }
                let (k, m, f) = tasks[i];
                tot += rec(&g, k, m, f);
                if i % 20000 == 0 { eprintln!("task {}/{} t={:.1}s", i, tasks.len(), t0.elapsed().as_secs_f64()); }
            }
            tot
        }));
    }
    let mut total = leaves0;
    for h in hs { total += h.join().unwrap(); }
    println!("board={}x{} brute a={} verify={} threads={} time={:.2}s", rr, cc, total, verify, threads, t0.elapsed().as_secs_f64());
}
