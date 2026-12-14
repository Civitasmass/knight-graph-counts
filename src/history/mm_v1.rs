// mm.rs -- matchings and maximal matchings of the knight graph on an H x W board.
//
// Method: dense in-place frontier DP over the cells in row-major order.  Each of the last 2W+1 cells
// carries one base-3 digit:
//   0 = settled: matched to an earlier cell, or nothing about it matters any more
//   1 = F: stays unmatched (kept only while it still has unprocessed neighbours)
//   2 = P: matched, its partner is a later cell that has not been chosen yet
// Processing cell p: either p stays unmatched (in "maximal" mode only if no earlier neighbour is F,
// so that no edge has two unmatched ends), or p waits for a later partner (P), or p takes an earlier
// neighbour that is P.  A cell whose last neighbour has been processed must not be P any more.
// The digit of cell q lives at slot q mod (2W+1); cell p re-uses the slot of cell p-(2W+1), which is
// exactly the earliest neighbour of p (two rows up, one column left) and is finished after p.
// So the whole table (3^(2W+1) counters) is transformed in place, block by block, in parallel.
//
// Counters are u64 residues.  Two passes: mod 2^64 (wrapping) and mod 2^64-1 (end-around carry);
// the exact value below 2^64*(2^64-1) follows by the Chinese remainder theorem.
//
// Modes:
//   mm count H W all|maximal THREADS     exact count (both passes)
//   mm bf H W all|maximal                brute force (small boards)
//   mm selftest THREADS                  all boards up to 30 cells, DP against brute force

use std::env;
use std::thread;
use std::time::Instant;

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> isize;
    fn SetPriorityClass(h: isize, class: u32) -> i32;
}

fn lower_priority() {
    #[cfg(windows)]
    unsafe {
        SetPriorityClass(GetCurrentProcess(), 0x4000); // BELOW_NORMAL_PRIORITY_CLASS
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    All,
    Maximal,
}

const DELTAS: [(i32, i32); 8] = [(-2, -1), (-2, 1), (-1, -2), (-1, 2), (1, -2), (1, 2), (2, -1), (2, 1)];

fn neighbours(h: usize, w: usize, p: usize) -> Vec<usize> {
    let (r, c) = ((p / w) as i32, (p % w) as i32);
    let mut v = Vec::new();
    for &(dr, dc) in DELTAS.iter() {
        let (rr, cc) = (r + dr, c + dc);
        if rr >= 0 && cc >= 0 && (rr as usize) < h && (cc as usize) < w {
            v.push(rr as usize * w + cc as usize);
        }
    }
    v
}

#[derive(Clone, Copy)]
struct Shared(*mut u64);
unsafe impl Send for Shared {}
unsafe impl Sync for Shared {}

#[inline(always)]
fn add<const E: bool>(a: u64, b: u64) -> u64 {
    if E {
        let (s, o) = a.overflowing_add(b);
        s.wrapping_add(o as u64)
    } else {
        a.wrapping_add(b)
    }
}

/// One pass of the dense DP; returns the residue (mod 2^64 if !E, mod 2^64-1 if E).
fn dense<const E: bool>(h: usize, w: usize, mode: Mode, threads: usize, verbose: bool) -> u64 {
    let n = h * w;
    let l = 2 * w + 1;
    let pow3: Vec<usize> = (0..=l).map(|i| 3usize.pow(i as u32)).collect();
    let size = pow3[l];
    let mut table = vec![0u64; size];
    table[0] = 1;
    for p in 0..n {
        let nb = neighbours(h, w, p);
        let nfwd = nb.iter().filter(|&&q| q > p).count();
        let s0 = p % l;
        // block digit 0 is slot s0; the other block digits are the slots of the remaining earlier neighbours
        let mut bslots = vec![s0];
        let mut backs: Vec<(usize, usize)> = Vec::new(); // (block digit, unprocessed neighbours left after p)
        let mut q_is_back = false;
        for &q in nb.iter().filter(|&&q| q < p) {
            let rem = neighbours(h, w, q).iter().filter(|&&x| x > p).count();
            if p - q == l {
                assert!(rem == 0);
                q_is_back = true;
                backs.push((0, rem));
            } else {
                let s = q % l;
                assert!(!bslots.contains(&s));
                bslots.push(s);
                backs.push((bslots.len() - 1, rem));
            }
        }
        let kb = bslots.len();
        let nbk = 3usize.pow(kb as u32);
        let mut trans: Vec<Vec<usize>> = vec![Vec::new(); nbk];
        for o in 0..nbk {
            let mut st = [0u8; 5];
            let mut x = o;
            for i in 0..kb {
                st[i] = (x % 3) as u8;
                x /= 3;
            }
            if !q_is_back && st[0] != 0 {
                continue; // slot s0 is free at this point, such states do not occur
            }
            let finalize = |mut s: [u8; 5], vst: u8| -> Option<usize> {
                for &(bi, rem) in backs.iter() {
                    if rem == 0 {
                        if s[bi] == 2 {
                            return None; // would never get its partner
                        }
                        s[bi] = 0;
                    }
                }
                s[0] = vst;
                let mut idx = 0usize;
                for i in (0..kb).rev() {
                    idx = idx * 3 + s[i] as usize;
                }
                Some(idx)
            };
            // p stays unmatched
            let back_f = backs.iter().any(|&(bi, _)| st[bi] == 1);
            if mode == Mode::All || !back_f {
                if let Some(i) = finalize(st, if nfwd > 0 { 1 } else { 0 }) {
                    trans[o].push(i);
                }
            }
            // p waits for a later partner
            if nfwd >= 1 {
                if let Some(i) = finalize(st, 2) {
                    trans[o].push(i);
                }
            }
            // p takes an earlier neighbour that is waiting
            for &(bi, _) in backs.iter() {
                if st[bi] == 2 {
                    let mut s2 = st;
                    s2[bi] = 0;
                    if let Some(i) = finalize(s2, 0) {
                        trans[o].push(i);
                    }
                }
            }
        }
        let off: Vec<usize> = (0..nbk)
            .map(|o| {
                let mut x = o;
                let mut t = 0usize;
                for i in 0..kb {
                    t += (x % 3) * pow3[bslots[i]];
                    x /= 3;
                }
                t
            })
            .collect();
        let fs: Vec<usize> = (0..l).filter(|s| !bslots.contains(s)).collect();
        let nf = fs.len();
        let stride: Vec<usize> = fs.iter().map(|&s| pow3[s]).collect();
        let nctx = 3usize.pow(nf as u32);
        let nthr = threads.max(1).min(nctx);
        let ptr = Shared(table.as_mut_ptr());
        let (trans_ref, off_ref, stride_ref) = (&trans, &off, &stride);
        thread::scope(|sc| {
            for t in 0..nthr {
                let lo = nctx / nthr * t + (nctx % nthr).min(t);
                let hi = nctx / nthr * (t + 1) + (nctx % nthr).min(t + 1);
                sc.spawn(move || {
                    let ptr = ptr;
                    let mut dig = vec![0u8; nf];
                    let mut base = 0usize;
                    let mut x = lo;
                    for i in 0..nf {
                        let d = x % 3;
                        x /= 3;
                        dig[i] = d as u8;
                        base += d * stride_ref[i];
                    }
                    let mut tmp = [0u64; 243];
                    let mut new = [0u64; 243];
                    for _ in lo..hi {
                        let mut any = 0u64;
                        for o in 0..nbk {
                            let v = unsafe { *ptr.0.add(base + off_ref[o]) };
                            tmp[o] = v;
                            any |= v;
                        }
                        if any != 0 {
                            for o in 0..nbk {
                                new[o] = 0;
                            }
                            for o in 0..nbk {
                                let v = tmp[o];
                                if v != 0 {
                                    for &j in trans_ref[o].iter() {
                                        new[j] = add::<E>(new[j], v);
                                    }
                                }
                            }
                            for o in 0..nbk {
                                unsafe {
                                    *ptr.0.add(base + off_ref[o]) = new[o];
                                }
                            }
                        }
                        let mut i = 0;
                        while i < nf {
                            if dig[i] < 2 {
                                dig[i] += 1;
                                base += stride_ref[i];
                                break;
                            } else {
                                dig[i] = 0;
                                base -= 2 * stride_ref[i];
                                i += 1;
                            }
                        }
                    }
                });
            }
        });
        if verbose {
            eprintln!("  pass {} cell {:3} ({},{}) done", if E { "e" } else { "w" }, p, p / w, p % w);
        }
    }
    if size <= 50_000_000 {
        // everything except the empty state must have been resolved
        let stray = table.iter().skip(1).filter(|&&v| v != 0 && !(E && v == u64::MAX)).count();
        assert!(stray == 0, "stray states left: {}", stray);
    }
    let r = table[0];
    if E && r == u64::MAX {
        0
    } else {
        r
    }
}

/// Exact count (valid below 2^64 * (2^64 - 1)) from the two residues.
fn count(h: usize, w: usize, mode: Mode, threads: usize, verbose: bool) -> (u128, u64, u64) {
    let a = dense::<false>(h, w, mode, threads, verbose);
    let b = dense::<true>(h, w, mode, threads, verbose);
    let m = u64::MAX as u128; // 2^64 - 1
    let t = ((b as u128) + m - (a as u128 % m)) % m;
    ((a as u128) + (t << 64), a, b)
}

fn brute(h: usize, w: usize, mode: Mode) -> u128 {
    let n = h * w;
    let adj: Vec<Vec<usize>> = (0..n).map(|p| neighbours(h, w, p)).collect();
    // 0 = undecided, 1 = matched, 2 = unmatched
    fn rec(v: usize, n: usize, adj: &Vec<Vec<usize>>, st: &mut Vec<u8>, mode: Mode) -> u128 {
        if v == n {
            return 1;
        }
        if st[v] == 1 {
            return rec(v + 1, n, adj, st, mode);
        }
        let mut total = 0u128;
        let blocked = mode == Mode::Maximal && adj[v].iter().any(|&u| u < v && st[u] == 2);
        if !blocked {
            st[v] = 2;
            total += rec(v + 1, n, adj, st, mode);
            st[v] = 0;
        }
        for i in 0..adj[v].len() {
            let u = adj[v][i];
            if u > v && st[u] == 0 {
                st[v] = 1;
                st[u] = 1;
                total += rec(v + 1, n, adj, st, mode);
                st[v] = 0;
                st[u] = 0;
            }
        }
        total
    }
    let mut st = vec![0u8; n];
    rec(0, n, &adj, &mut st, mode)
}

fn parse_mode(s: &str) -> Mode {
    match s {
        "all" => Mode::All,
        "maximal" => Mode::Maximal,
        _ => panic!("mode must be all or maximal"),
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: mm count H W all|maximal THREADS | mm bf H W all|maximal | mm selftest THREADS");
        std::process::exit(2);
    }
    lower_priority();
    let t0 = Instant::now();
    match args[1].as_str() {
        "count" | "countv" => {
            let h: usize = args[2].parse().unwrap();
            let w: usize = args[3].parse().unwrap();
            let mode = parse_mode(&args[4]);
            let threads: usize = args[5].parse().unwrap();
            let (x, a, b) = count(h, w, mode, threads, args[1] == "countv");
            println!(
                "count {}x{} mode={:?} value={} res_mod_2^64={} res_mod_2^64-1={} threads={} secs={:.2}",
                h, w, mode, x, a, b, threads, t0.elapsed().as_secs_f64()
            );
        }
        "bf" => {
            let h: usize = args[2].parse().unwrap();
            let w: usize = args[3].parse().unwrap();
            let mode = parse_mode(&args[4]);
            let x = brute(h, w, mode);
            println!("bf {}x{} mode={:?} value={} secs={:.2}", h, w, mode, x, t0.elapsed().as_secs_f64());
        }
        "selftest" => {
            let threads: usize = args[2].parse().unwrap();
            let (mut cases, mut bad) = (0, 0);
            for h in 1..=7usize {
                for w in 1..=7usize {
                    if h * w > 30 {
                        continue;
                    }
                    for mode in [Mode::All, Mode::Maximal] {
                        let (x, _, _) = count(h, w, mode, threads, false);
                        let y = brute(h, w, mode);
                        cases += 1;
                        if x != y {
                            bad += 1;
                            println!("MISMATCH {}x{} {:?} dp={} bf={}", h, w, mode, x, y);
                        }
                    }
                }
            }
            println!("selftest cases={} mismatches={} secs={:.2}", cases, bad, t0.elapsed().as_secs_f64());
        }
        _ => {
            eprintln!("unknown mode");
            std::process::exit(2);
        }
    }
}
