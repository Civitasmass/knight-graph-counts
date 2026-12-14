// km.rs -- counting on the knight graph of an H x W board with a dense in-place frontier DP.
// Generalises mm.rs (base 3 only) to base 2 or 3 and adds perfect / near-perfect matchings.
//
// Cells are processed in row-major order.  Each of the last 2W+1 cells carries one digit; the digit of
// cell q lives at slot q mod (2W+1).  Cell p re-uses the slot of cell p-(2W+1), which is its earliest
// neighbour (two rows up, one column left) and is finished once p has been processed, so the whole
// table (base^(2W+1) counters) is transformed in place, block by block.
//
// Base-3 modes (digits 0 = settled, 1, 2):
//   all      matchings.         1 = unmatched (kept although not needed), 2 = waits for a later partner
//   maximal  maximal matchings. 1 = unmatched: no later neighbour may stay unmatched, 2 = waits
//   dom      dominating sets.   1 = in the set, 2 = not in the set and not dominated yet
// Base-2 modes (digits 0 = settled, 1 = waits for a later partner):
//   all2     matchings
//   perfect  perfect matchings (every cell matched)
//   near     matchings that leave exactly one cell unmatched (one extra table digit: "already used")
// A cell whose last neighbour has been processed must not be waiting any more.
//
// Counters: two 64-bit passes (mod 2^64 and mod 2^64-1, exact below 2^128 by the Chinese remainder
// theorem), or one-byte passes mod m <= 256 (plain, or chunked and vectorised) combined outside.
//
//   km count H W MODE THREADS            exact count below 2^128 (two 64-bit passes)
//   km pass8 H W MODE M THREADS          residue mod M, plain one-byte pass
//   km fast8 H W MODE M THREADS [KC]     residue mod M, chunked one-byte pass (chunk = lowest KC digits)
//   km bf H W MODE                       brute force (small boards)
//   km selftest THREADS                  all boards up to 30 cells against brute force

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
    All2,
    Perfect,
    Near,
}

impl Mode {
    fn base(self) -> usize {
        match self {
            Mode::All | Mode::Maximal | Mode::Dom => 3,
            Mode::All2 | Mode::Perfect | Mode::Near => 2,
        }
    }
    /// one extra digit above the window digits ("an unmatched cell has been used")
    fn flag(self) -> bool {
        self == Mode::Near
    }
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

/// What happens at cell p: the table digits involved (block digit 0 is the slot of p itself, the
/// flag digit, if the mode has one, is last) and, for every old combination of those digits, the
/// list of new combinations.
fn plan_step(h: usize, w: usize, mode: Mode, p: usize, l: usize) -> (Vec<usize>, Vec<Vec<usize>>) {
    let b = mode.base();
    let nb = neighbours(h, w, p);
    let nfwd = nb.iter().filter(|&&q| q > p).count();
    let s0 = p % l;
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
    let kcell = bslots.len();
    if mode.flag() {
        bslots.push(l);
    }
    let kb = bslots.len();
    let nbk = b.pow(kb as u32);
    let wait: u8 = if b == 3 { 2 } else { 1 }; // the digit that still needs a later cell
    let mut trans: Vec<Vec<usize>> = vec![Vec::new(); nbk];
    for o in 0..nbk {
        let mut st = [0u8; 6];
        let mut x = o;
        for i in 0..kb {
            st[i] = (x % b) as u8;
            x /= b;
        }
        if !q_is_back && st[0] != 0 {
            continue; // slot s0 is free at this point, such states do not occur
        }
        let finalize = |mut s: [u8; 6], vst: u8| -> Option<usize> {
            for &(bi, rem) in backs.iter() {
                if rem == 0 {
                    if s[bi] == wait {
                        return None; // would never get what it waits for
                    }
                    s[bi] = 0;
                }
            }
            s[0] = vst;
            let mut idx = 0usize;
            for i in (0..kb).rev() {
                idx = idx * b + s[i] as usize;
            }
            Some(idx)
        };
        let mut out: Vec<usize> = Vec::new();
        match mode {
            Mode::Dom => {
                // p in the set: earlier neighbours that were waiting are now dominated
                let mut s2 = st;
                for &(bi, _) in backs.iter() {
                    if s2[bi] == 2 {
                        s2[bi] = 0;
                    }
                }
                out.extend(finalize(s2, if nfwd > 0 { 1 } else { 0 }));
                // p not in the set: dominated already, or it must wait for a later neighbour
                if backs.iter().any(|&(bi, _)| st[bi] == 1) {
                    out.extend(finalize(st, 0));
                } else if nfwd >= 1 {
                    out.extend(finalize(st, 2));
                }
            }
            Mode::All | Mode::Maximal => {
                // p stays unmatched (maximal: only if no earlier neighbour is unmatched)
                let back_f = backs.iter().any(|&(bi, _)| st[bi] == 1);
                if mode == Mode::All || !back_f {
                    out.extend(finalize(st, if nfwd > 0 { 1 } else { 0 }));
                }
                // p waits for a later partner
                if nfwd >= 1 {
                    out.extend(finalize(st, 2));
                }
                // p takes an earlier neighbour that is waiting
                for &(bi, _) in backs.iter() {
                    if st[bi] == 2 {
                        let mut s2 = st;
                        s2[bi] = 0;
                        out.extend(finalize(s2, 0));
                    }
                }
            }
            Mode::All2 | Mode::Perfect | Mode::Near => {
                // p stays unmatched
                if mode == Mode::All2 {
                    out.extend(finalize(st, 0));
                } else if mode == Mode::Near && st[kcell] == 0 {
                    let mut s2 = st;
                    s2[kcell] = 1;
                    out.extend(finalize(s2, 0));
                }
                // p waits for a later partner
                if nfwd >= 1 {
                    out.extend(finalize(st, 1));
                }
                // p takes an earlier neighbour that is waiting
                for &(bi, _) in backs.iter() {
                    if st[bi] == 1 {
                        let mut s2 = st;
                        s2[bi] = 0;
                        out.extend(finalize(s2, 0));
                    }
                }
            }
        }
        trans[o] = out;
    }
    (bslots, trans)
}

/// Index of the table entry that holds the answer after the last cell.
fn final_index(mode: Mode, powb: &[usize], l: usize) -> usize {
    if mode.flag() {
        powb[l]
    } else {
        0
    }
}

/// Reference pass (one block at a time); returns the residue for the given arithmetic.
fn dense<A: Arith>(ar: A, h: usize, w: usize, mode: Mode, threads: usize, verbose: bool) -> u64 {
    let b = mode.base();
    let n = h * w;
    let l = 2 * w + 1;
    let ndig = l + mode.flag() as usize;
    let powb: Vec<usize> = (0..=ndig).map(|i| b.pow(i as u32)).collect();
    let size = powb[ndig];
    let mut table: Vec<A::T> = vec![A::ZERO; size];
    table[0] = A::ONE;
    for p in 0..n {
        let (bslots, trans) = plan_step(h, w, mode, p, l);
        let kb = bslots.len();
        let nbk = b.pow(kb as u32);
        let off: Vec<usize> = (0..nbk)
            .map(|o| {
                let mut x = o;
                let mut t = 0usize;
                for i in 0..kb {
                    t += (x % b) * powb[bslots[i]];
                    x /= b;
                }
                t
            })
            .collect();
        let fs: Vec<usize> = (0..ndig).filter(|s| !bslots.contains(s)).collect();
        let nf = fs.len();
        let stride: Vec<usize> = fs.iter().map(|&s| powb[s]).collect();
        let nctx = b.pow(nf as u32);
        let nthr = threads.max(1).min(nctx);
        let ptr = SharedT(table.as_mut_ptr());
        let (trans_ref, off_ref, stride_ref) = (&trans, &off, &stride);
        thread::scope(|sc| {
            for t in 0..nthr {
                let lo = nctx / nthr * t + (nctx % nthr).min(t);
                let hi = nctx / nthr * (t + 1) + (nctx % nthr).min(t + 1);
                sc.spawn(move || {
                    let ptr = ptr;
                    let mut dig = vec![0usize; nf];
                    let mut base = 0usize;
                    let mut x = lo;
                    for i in 0..nf {
                        let d = x % b;
                        x /= b;
                        dig[i] = d;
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
                            for o in 0..nbk {
                                new[o] = A::ZERO;
                            }
                            for o in 0..nbk {
                                let v = tmp[o];
                                if v != A::ZERO {
                                    for &j in trans_ref[o].iter() {
                                        new[j] = ar.add(new[j], v);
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
                            if dig[i] < b - 1 {
                                dig[i] += 1;
                                base += stride_ref[i];
                                break;
                            } else {
                                dig[i] = 0;
                                base -= (b - 1) * stride_ref[i];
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
    let fin = final_index(mode, &powb, l);
    if size <= 50_000_000 {
        // nothing else may be left (in near mode entry 0 holds the perfect matchings, also fine)
        let stray = (1..size).filter(|&i| i != fin && ar.finish(table[i]) != 0).count();
        assert!(stray == 0, "stray states left: {}", stray);
    }
    ar.finish(table[fin])
}

/// Fast one-byte pass (mod m, 2 <= m <= 256).  Same table and same transitions as `dense`, but the
/// table is handled in contiguous chunks covering the lowest `kc` digits: for every assignment of the
/// remaining free digits, the chunks of all combinations of the high block digits are copied out, the
/// transitions are applied as whole-chunk additions (a block digit inside the chunk becomes a mask on
/// the source positions plus a shift of the destination), and the reduced sums are written back.
fn dense8_fast(m: u16, h: usize, w: usize, mode: Mode, threads: usize, kc_req: usize, verbose: bool) -> u64 {
    assert!(m >= 2 && m <= 256);
    let b = mode.base();
    let n = h * w;
    let l = 2 * w + 1;
    let ndig = l + mode.flag() as usize;
    let powb: Vec<usize> = (0..=ndig).map(|i| b.pow(i as u32)).collect();
    let size = powb[ndig];
    let kc = kc_req.min(l);
    let r = powb[kc];
    // exact reduction of sums below 256*243 < 2^16 by multiplication, checked exhaustively here
    let recip: u32 = 65536 / m as u32;
    let reduce = move |x: u16| -> u8 {
        let q = ((x as u32 * recip) >> 16) as u16;
        let mut v = x - q * m;
        v = if v >= m { v - m } else { v };
        v = if v >= m { v - m } else { v };
        v as u8
    };
    for x in 0..=65535u32 {
        assert!(reduce(x as u16) as u32 == x % m as u32, "reduction wrong for {}", x);
    }
    let mut table = vec![0u8; size];
    table[0] = 1;
    for p in 0..n {
        let (bslots, trans) = plan_step(h, w, mode, p, l);
        let kb = bslots.len();
        let nbk = b.pow(kb as u32);
        // a destination position receives at most nbk sources of at most 255 each
        assert!(nbk * 255 < 65536);
        let low: Vec<usize> = (0..kb).filter(|&i| bslots[i] < kc).collect(); // block digits inside the chunk
        let high: Vec<usize> = (0..kb).filter(|&i| bslots[i] >= kc).collect();
        let nstreams = b.pow(high.len() as u32);
        let nmask = b.pow(low.len() as u32);
        // for a block combination: (stream index, table offset of the stream, mask index, offset inside the chunk)
        let split = |o: usize| -> (usize, usize, usize, usize) {
            let mut st = [0usize; 6];
            let mut x = o;
            for i in 0..kb {
                st[i] = x % b;
                x /= b;
            }
            let (mut sid, mut soff) = (0usize, 0usize);
            for (k, &i) in high.iter().enumerate() {
                sid += st[i] * b.pow(k as u32);
                soff += st[i] * powb[bslots[i]];
            }
            let (mut mid, mut loff) = (0usize, 0usize);
            for (k, &i) in low.iter().enumerate() {
                mid += st[i] * b.pow(k as u32);
                loff += st[i] * powb[bslots[i]];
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
                    if (t / powb[bslots[i]]) % b != x % b {
                        ok = false;
                    }
                    x /= b;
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
        let fs: Vec<usize> = (kc..ndig).filter(|s| !bslots.contains(s)).collect();
        let nf = fs.len();
        let stride: Vec<usize> = fs.iter().map(|&s| powb[s]).collect();
        let nctx = b.pow(nf as u32);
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
                    let mut dig = vec![0usize; nf];
                    let mut base = 0usize;
                    let mut x = lo;
                    for i in 0..nf {
                        let d = x % b;
                        x /= b;
                        dig[i] = d;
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
                                let d0 = ((ds * r + t0) as isize + d) as usize;
                                let dst = &mut acc[d0..d0 + len];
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
                            if dig[i] < b - 1 {
                                dig[i] += 1;
                                base += stride_ref[i];
                                break;
                            } else {
                                dig[i] = 0;
                                base -= (b - 1) * stride_ref[i];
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
    let fin = final_index(mode, &powb, l);
    if size <= 50_000_000 {
        let stray = (1..size).filter(|&i| i != fin && table[i] != 0).count();
        assert!(stray == 0, "stray states left: {}", stray);
    }
    table[fin] as u64
}

/// Exact count (valid below 2^64 * (2^64 - 1)) from the two 64-bit residues.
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
    // st: 0 = undecided, 1 = matched, 2 = unmatched.  `budget` = unmatched cells still allowed
    // (usize::MAX = any number); with `exact` all of the budget must be used.
    fn rec(v: usize, n: usize, adj: &Vec<Vec<usize>>, st: &mut Vec<u8>, maximal: bool, budget: usize, exact: bool) -> u128 {
        if v == n {
            return if exact && budget != 0 { 0 } else { 1 };
        }
        if st[v] == 1 {
            return rec(v + 1, n, adj, st, maximal, budget, exact);
        }
        let mut total = 0u128;
        let blocked = maximal && adj[v].iter().any(|&u| u < v && st[u] == 2);
        if !blocked && budget > 0 {
            st[v] = 2;
            total += rec(v + 1, n, adj, st, maximal, if budget == usize::MAX { budget } else { budget - 1 }, exact);
            st[v] = 0;
        }
        for i in 0..adj[v].len() {
            let u = adj[v][i];
            if u > v && st[u] == 0 {
                st[v] = 1;
                st[u] = 1;
                total += rec(v + 1, n, adj, st, maximal, budget, exact);
                st[v] = 0;
                st[u] = 0;
            }
        }
        total
    }
    let mut st = vec![0u8; n];
    match mode {
        Mode::All | Mode::All2 => rec(0, n, &adj, &mut st, false, usize::MAX, false),
        Mode::Maximal => rec(0, n, &adj, &mut st, true, usize::MAX, false),
        Mode::Perfect => rec(0, n, &adj, &mut st, false, 0, true),
        Mode::Near => rec(0, n, &adj, &mut st, false, 1, true),
        Mode::Dom => unreachable!(),
    }
}

fn parse_mode(s: &str) -> Mode {
    match s {
        "all" => Mode::All,
        "maximal" => Mode::Maximal,
        "dom" => Mode::Dom,
        "all2" => Mode::All2,
        "perfect" => Mode::Perfect,
        "near" => Mode::Near,
        _ => panic!("mode must be all, maximal, dom, all2, perfect or near"),
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: km count|pass8|fast8|bf|selftest ... (see the head of km.rs)");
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
            let r = dense(Small8 { m }, h, w, mode, threads, args[1] == "pass8v");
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
            let kc: usize = if args.len() > 7 { args[7].parse().unwrap() } else if mode.base() == 3 { 6 } else { 10 };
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
                    for mode in [Mode::All, Mode::Maximal, Mode::Dom, Mode::All2, Mode::Perfect, Mode::Near] {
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
                        // the plain and the chunked one-byte passes, several chunk sizes and moduli
                        let s = dense(Small8 { m: 239 }, h, w, mode, threads, false);
                        cases += 1;
                        if s as u128 != y % 239 {
                            bad += 1;
                            println!("MISMATCH pass8 {}x{} {:?} got={} want={}", h, w, mode, s, y % 239);
                        }
                        for (kc, m) in [(1usize, 256u16), (2, 255), (3, 251), (4, 7), (5, 2), (6, 253), (9, 241), (12, 3)] {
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
