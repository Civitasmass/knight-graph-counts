// Brute-force enumerator of matchings of the R x C knight graph.
// usage: brute R C   -> prints "R C a b maxsize"
// Explicit adjacency from the definition (|dr|,|dc|) in {(1,2),(2,1)}; DFS over vertices,
// each vertex is either left unmatched or matched to a higher-index unused neighbour.
use std::env;

struct S {
    n: usize,
    adj: Vec<Vec<usize>>,
    total: u128,
    best: usize,
    cnt: u128,
}

fn dfs(s: &mut S, v: usize, used: u64, size: usize) {
    if v == s.n {
        s.total += 1;
        if size > s.best {
            s.best = size;
            s.cnt = 1;
        } else if size == s.best {
            s.cnt += 1;
        }
        return;
    }
    if used >> v & 1 == 1 {
        dfs(s, v + 1, used, size);
        return;
    }
    dfs(s, v + 1, used, size);
    let k = s.adj[v].len();
    for i in 0..k {
        let u = s.adj[v][i];
        if u > v && (used >> u & 1) == 0 {
            dfs(s, v + 1, used | (1u64 << u), size + 1);
        }
    }
}

fn main() {
    let a: Vec<String> = env::args().collect();
    let r: usize = a[1].parse().unwrap();
    let c: usize = a[2].parse().unwrap();
    let n = r * c;
    assert!(n <= 63);
    let mut adj = vec![vec![]; n];
    for r1 in 0..r as i32 {
        for c1 in 0..c as i32 {
            for r2 in 0..r as i32 {
                for c2 in 0..c as i32 {
                    let dr = (r1 - r2).abs();
                    let dc = (c1 - c2).abs();
                    if (dr == 1 && dc == 2) || (dr == 2 && dc == 1) {
                        adj[(r1 * c as i32 + c1) as usize].push((r2 * c as i32 + c2) as usize);
                    }
                }
            }
        }
    }
    let mut s = S { n, adj, total: 0, best: 0, cnt: 0 };
    dfs(&mut s, 0, 0, 0);
    println!("{} {} a={} b={} maxsize={}", r, c, s.total, s.cnt, s.best);
}
