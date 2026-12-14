// mm.rs -- matchings and maximal matchings of the knight graph on an H x W board.
//
// Method: dense in-place frontier DP over the cells in row-major order.  Each of the last 2W+1 cells
// carries one base-3 digit:
//   (mode dom counts dominating sets with the same table; its digits are explained in the code)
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
//   mm pass8 H W MODE M THREADS          one pass with one-byte counters mod M (2 <= M <= 256)
//   mm fast8 H W MODE M THREADS [KC]     the same residue by the chunked, vectorised pass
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
    Dom,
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

/// Counter arithmetic for one pass.
trait Arith: Copy + Send + Sync {
    type T: Copy + Send + Sync + PartialEq;
    const ZERO: Self::T;
    const ONE: Self::T;
    fn add(self, a: Self::T, b: Self::T) -> Self::T;
    /// sum of tmp[i] over the listed sources
    #[inline(always)]
    fn sum(self, tmp: &[Self::T; 243], srcs: &[u8]) -> Self::T {
        let mut acc = Self::ZERO;
        for &i in srcs {
            acc = self.add(acc, tmp[i as usize]);
        }
        acc
    }
    /// residue in canonical form
    fn finish(self, a: Self::T) -> u64;
    fn name(self) -> String;
}

/// mod 2^64
#[derive(Clone, Copy)]
struct Wrap64;
impl Arith for Wrap64 {
    type T = u64;
    const ZERO: u64 = 0;
    const ONE: u64 = 1;
    #[inline(always)]
    fn add(self, a: u64, b: u64) -> u64 {
        a.wrapping_add(b)
    }
    fn finish(self, a: u64) -> u64 {
        a
    }
    fn name(self) -> String {
        "2^64".to_string()
    }
}

/// mod 2^64-1 (end-around carry; u64::MAX is a second representation of zero)
#[derive(Clone, Copy)]
struct Carry64;
impl Arith for Carry64 {
    type T = u64;
    const ZERO: u64 = 0;
    const ONE: u64 = 1;
    #[inline(always)]
    fn add(self, a: u64, b: u64) -> u64 {
        let (s, o) = a.overflowing_add(b);
        s.wrapping_add(o as u64)
    }
    fn finish(self, a: u64) -> u64 {
        if a == u64::MAX {
            0
        } else {
            a
        }
    }
    fn name(self) -> String {
        "2^64-1".to_string()
    }
}

/// mod m for 2 <= m <= 256, one byte per counter
#[derive(Clone, Copy)]
struct Small8 {
    m: u16,
    lut: &'static [u8], // lut[x] = x mod m for x < LUT_SIZE
}
const LUT_SIZE: usize = 256 * 82; // sums of up to 81 one-byte values (a block has at most 81 states)
impl Small8 {
    fn new(m: u16) -> Small8 {
        let lut: Vec<u8> = (0..LUT_SIZE).map(|x| (x % m as usize) as u8).collect();
        Small8 { m, lut: Box::leak(lut.into_boxed_slice()) }
    }
}
impl Arith for Small8 {
    type T = u8;
    const ZERO: u8 = 0;
    const ONE: u8 = 1;
    #[inline(always)]
    fn add(self, a: u8, b: u8) -> u8 {
        let s = a as u16 + b as u16;
        (if s >= self.m { s - self.m } else { s }) as u8
    }
    #[inline(always)]
    fn sum(self, tmp: &[u8; 243], srcs: &[u8]) -> u8 {
        let mut acc = 0usize;
        for &i in srcs {
            acc += tmp[i as usize] as usize;
        }
        self.lut[acc]
    }
    fn finish(self, a: u8) -> u64 {
        a as u64
    }
    fn name(self) -> String {
        self.m.to_string()
    }
}

#[derive(Clone, Copy)]
struct SharedT<T>(*mut T);
unsafe impl<T> Send for SharedT<T> {}
unsafe impl<T> Sync for SharedT<T> {}

/// What happens at cell p: the table digits involved (block digit 0 is the slot of p itself)
/// and, for every old combination of those digits, the list of new combinations.
fn plan_step(h: usize, w: usize, mode: Mode, p: usize, l: usize) -> (Vec<usize>, Vec<Vec<usize>>) {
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
        if mode == Mode::Dom {
            // digits: 1 = in the set (kept while it has unprocessed neighbours), 2 = not in the set
            // and not dominated yet, 0 = nothing more to require
            // p in the set: earlier neighbours that were waiting are now dominated
            let mut s2 = st;
            for &(bi, _) in backs.iter() {
                if s2[bi] == 2 {
                    s2[bi] = 0;
                }
            }
            if let Some(i) = finalize(s2, if nfwd > 0 { 1 } else { 0 }) {
                trans[o].push(i);
            }
            // p not in the set: dominated already, or it must wait for a later neighbour
            if backs.iter().any(|&(bi, _)| st[bi] == 1) {
                if let Some(i) = finalize(st, 0) {
                    trans[o].push(i);
                }
            } else if nfwd >= 1 {
                if let Some(i) = finalize(st, 2) {
                    trans[o].push(i);
                }
            }
            continue;
        }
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
    (bslots, trans)
}

/// One pass of the dense DP; returns the residue for the given arithmetic.
fn dense<A: Arith>(ar: A, h: usize, w: usize, mode: Mode, threads: usize, verbose: bool) -> u64 {
    let n = h * w;
    let l = 2 * w + 1;
    let pow3: Vec<usize> = (0..=l).map(|i| 3usize.pow(i as u32)).collect();
    let size = pow3[l];
    let mut table: Vec<A::T> = vec![A::ZERO; size];
    table[0] = A::ONE;
    for p in 0..n {
        let (bslots, trans) = plan_step(h, w, mode, p, l);
        let kb = bslots.len();
        let nbk = 3usize.pow(kb as u32);
        // the same transitions listed by destination
        let mut in_start = vec![0usize; nbk + 1];
        for o in 0..nbk {
            for &j in trans[o].iter() {
                in_start[j + 1] += 1;
            }
        }
        for j in 0..nbk {
            assert!(in_start[j + 1] <= 81, "too many sources for one destination");
            in_start[j + 1] += in_start[j];
        }
        let mut in_src = vec![0u8; in_start[nbk]];
        let mut fill = in_start.clone();
        for o in 0..nbk {
            for &j in trans[o].iter() {
                in_src[fill[j]] = o as u8;
                fill[j] += 1;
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
        let ptr = SharedT(table.as_mut_ptr());
        let (in_start_ref, in_src_ref, off_ref, stride_ref) = (&in_start, &in_src, &off, &stride);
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
                    let mut tmp = [A::ZERO; 243];
                    let mut new = [A::ZERO; 243];
                    for _ in lo..hi {
                        let mut any = false;
                        for o in 0..nbk {
                            let v = unsafe { *ptr.0.add(base + off_ref[o]) };
                            tmp[o] = v;
                            any |= v != A::ZERO;
                        }
                        if any {
                            for j in 0..nbk {
                                new[j] = ar.sum(&tmp, &in_src_ref[in_start_ref[j]..in_start_ref[j + 1]]);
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
            eprintln!("  pass mod {} cell {:3} ({},{}) done", ar.name(), p, p / w, p % w);
        }
    }
    if size <= 50_000_000 {
        // everything except the empty state must have been resolved
        let stray = table.iter().skip(1).filter(|&&v| ar.finish(v) != 0).count();
        assert!(stray == 0, "stray states left: {}", stray);
    }
    ar.finish(table[0])
}

/// Fast one-byte pass (mod m, 2 <= m <= 256).  Same table and same transitions as `dense`, but the
/// table is handled in contiguous chunks covering the lowest `kc` digits: for every assignment of the
/// remaining free digits, the chunks of all combinations of the high block digits are copied out, the
/// transitions are applied as whole-chunk additions (a block digit inside the chunk becomes a mask on
/// the source positions plus a shift of the destination), and the reduced sums are written back.
fn dense8_fast(m: u16, h: usize, w: usize, mode: Mode, threads: usize, kc_req: usize, verbose: bool) -> u64 {
    assert!(m >= 2 && m <= 256);
    let n = h * w;
    let l = 2 * w + 1;
    let pow3: Vec<usize> = (0..=l).map(|i| 3usize.pow(i as u32)).collect();
    let size = pow3[l];
    let kc = kc_req.min(l);
    let r = pow3[kc];
    // exact reduction of sums below 256*81 by multiplication, checked exhaustively here
    let recip: u32 = 65536 / m as u32;
    let reduce = move |x: u16| -> u8 {
        let q = ((x as u32 * recip) >> 16) as u16;
        let mut v = x - q * m;
        v = if v >= m { v - m } else { v };
        v = if v >= m { v - m } else { v };
        v as u8
    };
    for x in 0..(256u32 * 81) {
        assert!(reduce(x as u16) as u32 == x % m as u32, "reduction wrong for {}", x);
    }
    let mut table = vec![0u8; size];
    table[0] = 1;
    for p in 0..n {
        let (bslots, trans) = plan_step(h, w, mode, p, l);
        let kb = bslots.len();
        let nbk = 3usize.pow(kb as u32);
        let low: Vec<usize> = (0..kb).filter(|&i| bslots[i] < kc).collect(); // block digits inside the chunk
        let high: Vec<usize> = (0..kb).filter(|&i| bslots[i] >= kc).collect();
        let nstreams = 3usize.pow(high.len() as u32);
        let nmask = 3usize.pow(low.len() as u32);
        // for a block combination: (stream index, table offset of the stream, mask index, offset inside the chunk)
        let split = |o: usize| -> (usize, usize, usize, usize) {
            let mut st = [0usize; 5];
            let mut x = o;
            for i in 0..kb {
                st[i] = x % 3;
                x /= 3;
            }
            let (mut sid, mut soff) = (0usize, 0usize);
            for (k, &i) in high.iter().enumerate() {
                sid += st[i] * 3usize.pow(k as u32);
                soff += st[i] * pow3[bslots[i]];
            }
            let (mut mid, mut loff) = (0usize, 0usize);
            for (k, &i) in low.iter().enumerate() {
                mid += st[i] * 3usize.pow(k as u32);
                loff += st[i] * pow3[bslots[i]];
            }
            (sid, soff, mid, loff)
        };
        let mut stream_off = vec![0usize; nstreams];
        for o in 0..nbk {
            let (sid, soff, _, _) = split(o);
            stream_off[sid] = soff;
        }
        // masks: positions of the chunk whose low block digits equal the combination
        let mut masks = vec![0u8; nmask * r];
        for mid in 0..nmask {
            for t in 0..r {
                let mut ok = true;
                let mut x = mid;
                for &i in low.iter() {
                    if (t / pow3[bslots[i]]) % 3 != x % 3 {
                        ok = false;
                    }
                    x /= 3;
                }
                if ok {
                    masks[mid * r + t] = 0xFF;
                }
            }
        }
        // transitions as (source stream, destination stream, mask, shift)
        let mut ops: Vec<(usize, usize, usize, isize)> = Vec::new();
        for o in 0..nbk {
            let (ssid, _, smid, sloff) = split(o);
            for &j in trans[o].iter() {
                let (dsid, _, _, dloff) = split(j);
                ops.push((ssid, dsid, smid, dloff as isize - sloff as isize));
            }
        }
        // per destination position at most 81 sources of at most 255 each fit in 16 bits
        let fs: Vec<usize> = (kc..l).filter(|s| !bslots.contains(s)).collect();
        let nf = fs.len();
        let stride: Vec<usize> = fs.iter().map(|&s| pow3[s]).collect();
        let nctx = 3usize.pow(nf as u32);
        let nthr = threads.max(1).min(nctx);
        let ptr = SharedT(table.as_mut_ptr());
        let (ops_ref, masks_ref, stream_off_ref, stride_ref) = (&ops, &masks, &stream_off, &stride);
        let use_mask = !low.is_empty();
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
                    let mut old = vec![0u8; nstreams * r];
                    let mut acc = vec![0u16; nstreams * r];
                    for _ in lo..hi {
                        let mut any = 0u8;
                        for s in 0..nstreams {
                            let src = unsafe { std::slice::from_raw_parts(ptr.0.add(base + stream_off_ref[s]), r) };
                            let dst = &mut old[s * r..(s + 1) * r];
                            dst.copy_from_slice(src);
                            for &v in dst.iter() {
                                any |= v;
                            }
                        }
                        if any != 0 {
                            for a in acc.iter_mut() {
                                *a = 0;
                            }
                            for &(ss, ds, mid, d) in ops_ref.iter() {
                                let (t0, t1) = if d >= 0 { (0usize, r - d as usize) } else { ((-d) as usize, r) };
                                let len = t1 - t0;
                                let src = &old[ss * r + t0..ss * r + t0 + len];
                                let d0 = (ds * r + t0) as isize + d;
                                let dst = &mut acc[d0 as usize..d0 as usize + len];
                                if use_mask {
                                    let msk = &masks_ref[mid * r + t0..mid * r + t0 + len];
                                    for ((a, &v), &k) in dst.iter_mut().zip(src.iter()).zip(msk.iter()) {
                                        *a += (v & k) as u16;
                                    }
                                } else {
                                    for (a, &v) in dst.iter_mut().zip(src.iter()) {
                                        *a += v as u16;
                                    }
                                }
                            }
                            for s in 0..nstreams {
                                let dst = unsafe { std::slice::from_raw_parts_mut(ptr.0.add(base + stream_off_ref[s]), r) };
                                let src = &acc[s * r..(s + 1) * r];
                                for (o, &x) in dst.iter_mut().zip(src.iter()) {
                                    *o = reduce(x);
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
            eprintln!("  fast pass mod {} cell {:3} ({},{}) done", m, p, p / w, p % w);
        }
    }
    if size <= 50_000_000 {
        let stray = table.iter().skip(1).filter(|&&v| v != 0).count();
        assert!(stray == 0, "stray states left: {}", stray);
    }
    table[0] as u64
}

/// Exact count (valid below 2^64 * (2^64 - 1)) from the two residues.
fn count(h: usize, w: usize, mode: Mode, threads: usize, verbose: bool) -> (u128, u64, u64) {
    let a = dense(Wrap64, h, w, mode, threads, verbose);
    let b = dense(Carry64, h, w, mode, threads, verbose);
    let m = u64::MAX as u128; // 2^64 - 1
    let t = ((b as u128) + m - (a as u128 % m)) % m;
    ((a as u128) + (t << 64), a, b)
}

fn brute(h: usize, w: usize, mode: Mode) -> u128 {
    let n = h * w;
    let adj: Vec<Vec<usize>> = (0..n).map(|p| neighbours(h, w, p)).collect();
    if mode == Mode::Dom {
        // every cell is in the set or has a neighbour in the set
        assert!(n <= 26);
        let closed: Vec<u32> = (0..n).map(|p| adj[p].iter().fold(1u32 << p, |m, &q| m | 1u32 << q)).collect();
        let mut total = 0u128;
        for set in 0u32..(1u32 << n) {
            if closed.iter().all(|&c| c & set != 0) {
                total += 1;
            }
        }
        return total;
    }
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
        "dom" => Mode::Dom,
        _ => panic!("mode must be all, maximal or dom"),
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
        "pass8" | "pass8v" => {
            let h: usize = args[2].parse().unwrap();
            let w: usize = args[3].parse().unwrap();
            let mode = parse_mode(&args[4]);
            let m: u16 = args[5].parse().unwrap();
            assert!(m >= 2 && m <= 256);
            let threads: usize = args[6].parse().unwrap();
            let r = dense(Small8::new(m), h, w, mode, threads, args[1] == "pass8v");
            println!(
                "pass8 {}x{} mode={:?} mod={} residue={} threads={} secs={:.2}",
                h, w, mode, m, r, threads, t0.elapsed().as_secs_f64()
            );
        }
        "fast8" | "fast8v" => {
            let h: usize = args[2].parse().unwrap();
            let w: usize = args[3].parse().unwrap();
            let mode = parse_mode(&args[4]);
            let m: u16 = args[5].parse().unwrap();
            let threads: usize = args[6].parse().unwrap();
            let kc: usize = if args.len() > 7 { args[7].parse().unwrap() } else { 6 };
            let r = dense8_fast(m, h, w, mode, threads, kc, args[1] == "fast8v");
            println!(
                "fast8 {}x{} mode={:?} mod={} residue={} threads={} kc={} secs={:.2}",
                h, w, mode, m, r, threads, kc, t0.elapsed().as_secs_f64()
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
                    for mode in [Mode::All, Mode::Maximal, Mode::Dom] {
                        if mode == Mode::Dom && h * w > 24 {
                            continue;
                        }
                        let (x, _, _) = count(h, w, mode, threads, false);
                        let y = brute(h, w, mode);
                        cases += 1;
                        if x != y {
                            bad += 1;
                            println!("MISMATCH {}x{} {:?} dp={} bf={}", h, w, mode, x, y);
                        }
                        // the fast one-byte pass, for several chunk sizes and moduli
                        for (kc, m) in [(1usize, 256u16), (2, 255), (3, 251), (4, 7), (5, 2), (6, 253), (9, 241)] {
                            let f = dense8_fast(m, h, w, mode, threads, kc, false);
                            cases += 1;
                            if f as u128 != y % m as u128 {
                                bad += 1;
                                println!("MISMATCH fast {}x{} {:?} kc={} mod={} got={} want={}", h, w, mode, kc, m, f, y % m as u128);
                            }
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
