# RESULT: maximal matchings of the n X n knight graph (independent recomputation)

Written 2026-12-14 (JST). Everything here was computed from scratch in this directory
(F:\git\bussiness-test\indep\mm\); nothing outside it was read.

## Values

| n | a(n) | status |
|---|------|--------|
| 1 | 1 | matches OEIS reference |
| 2 | 1 | matches |
| 3 | 10 | matches |
| 4 | 538 | matches |
| 5 | 94868 | matches |
| 6 | 59059198 | matches |
| 7 | 167292764792 | DP A and DP B agree (not brute-forced in full, see below) |
| 8 | 2817200655710536 | DP A and DP B agree (not brute-forced) |
| 9 | not computed | does not fit the 10 GB / 20 min limits (see obstacles) |

Counts are exact integers: DP A uses Rust u128 with checked addition (panics on overflow), DP B uses
C++ unsigned __int128 with a wrap-around check. No overflow occurred (a(8) is about 2.8e15; u128 holds 3.4e38).

## Method

Row-major transfer matrix (broken profile) over the cells; the knight reaches 2 rows away, so the live window
is 2n+2 cells, with 2 bits of state per cell. Two different formulations were implemented:

- DP A (`dp_a.rs`, `dp_a_sq.rs`, `dp_a_rect.rs`; Rust). A matching is maximal iff the set I of unmatched vertices is
  independent, so a(n) = number of pairs (independent set I, perfect matching of G - I). Cell states:
  D (matched / finished), I (in the unmatched independent set), N (committed to be matched to a LATER cell).
  A new cell is I (needs no earlier neighbour in I), N, or matched to an earlier neighbour in state N.
  A cell is finalised (N rejected, I -> D) once its last neighbour has been processed.
- DP B (`dp_b.cpp`; C++). Direct definition: states M (matched), U (unmatched so far), F (unmatched and forced
  to be matched later). A new cell is U or is matched to an earlier neighbour in U or F. When a cell's last
  neighbour has been processed it is finalised: F -> reject; U -> it is unmatched for good, so every neighbour
  still in the window that is U becomes F (this is what enforces "no edge with both ends unmatched").
  Different state meaning, different transitions, different language and hash table than DP A.

Both are hash-map DPs (state -> count), single threaded.

## Validation actually run (all logs in this directory; consolidated in `log_validation.txt`)

1. Published values n=1..6 (1, 1, 10, 538, 94868, 59059198): reproduced exactly by DP A, DP B, the Rust brute force
   (n=1..6, with an explicit leaf check that no edge has both endpoints unmatched) and the Python brute force (n=1..5).
2. Brute-force enumerators (no DP, no memoisation): `brute.py` (Python, edge include/exclude with pruning) and
   `brute.rs` / `brute_rect.rs` (Rust, bitmasks, multithreaded). They enumerate every maximal matching once.
3. Rectangular boards (also against brute force, and transposed boards through DP A and DP B, which use a different
   window width for R x C and C x R): 3x4, 3x5, 3x6, 3x7, 3x8, 4x5, 4x6, 4x7, 4x8, 5x6, 5x7, 5x8, 6x7. All five numbers
   (DP A, DP A transposed, DP B, DP B transposed, brute force) agree on all 13 boards (log_rect_crosscheck.txt).
   Largest brute-forced board: 6x7 = 2060663456 leaves. This exercises 7- and 8-wide windows.
4. Slice check on the real 7x7 board against brute force: count of maximal matchings in which all four corner cells
   are unmatched = 6132871664. DP A, DP B and the brute force enumerator (5 threads, 702 s, 6.13e9 leaves) agree.
   A second slice (corner cell 0 unmatched = 78215112642 on 7x7) was checked DP A vs DP B only; the same slice
   was checked against brute force for n=5 and n=6. Also 4-corner slice for n=6 (3971240) all three methods agree.
5. DP A and DP B agree with each other for n=7 and n=8 (separately written, different formulations).

## Run times and memory (shared machine, so times vary between runs)

| run | time | peak states | peak working set |
|---|---|---|---|
| DP A n=6 | 0.6 s | 441,719 | - |
| DP A n=7 | 13.3 s (first run 18.8 s) | 4,040,324 | 1.04 GB |
| DP A n=8 | 242 s (first run 163 s) | 30,499,200 | 8.26 GB |
| DP B n=6 | 0.2 s | 186,350 | - |
| DP B n=7 | 4.5 s (first run 5.5 s) | 2,493,443 | 0.38 GB |
| DP B n=8 | 72 s (first run 97 s) | 21,001,664 | 3.00 GB |
| brute force Rust n=6 (4 threads) | 2.3-3.4 s | - | - |
| brute force Rust 7x7 four-corner slice (5 threads) | 702 s | - | - |

Raw outputs: `final_*.out.txt` and `final_*.err.txt` (final reruns with peak working set in `final_summary.txt`),
`log_dp_a_n7.txt`, `log_dp_a_n8.txt` / `.err`, `log_dp_b_n7.txt`, `log_dp_b_n8.txt` / `.err`, `log_dp_a_n1-6.txt`,
`log_brute_py_n1-5.txt`, `log_brute_fz_7x7_corners.txt`, `log_rect_crosscheck.txt`, `log_validation.txt`.
Every run was identical in value between first run and rerun.

## Obstacles and doubts (plain list)

- n=9 was NOT computed. Peak states grow about 7.5x to 8.4x per n (DP B: 0.19M, 2.5M, 21.0M for n=6, 7, 8), so n=9
  would be about 170-230M states. At 24 bytes per entry and a hash table that must be a power of two, one level is about 6.4 GB and two
  levels (current and next) about 13 GB, over the 10 GB cap; a single pass would also take roughly 15-30 minutes. DP A at n=8 already
  reached 8.26 GB. I did not implement a disk-based or sharded variant.
- The full n=7 and n=8 values have NOT been confirmed by an exhaustive brute force. A full 7x7 enumeration has 1.67e11
  leaves; at the measured rate (about 8.7e6 leaves per second with 5 threads) that is about 5.3 hours, far over the per-run limit. The evidence for
  n=7, 8 is: (a) two independently formulated DPs agree, (b) both reproduce the six published values and 13 rectangular boards
  against brute force, (c) a 6.1e9-leaf slice of 7x7 matches brute force. The two DPs and the brute force were all written
  by me in one sitting, so a shared misunderstanding of the problem statement would not be caught by these checks (but the
  published n=1..6 values would expose most such misunderstandings, e.g. in the knight graph or in the meaning of maximal).
- n=8 itself has no brute-force slice check; only DP A = DP B. The window logic does reach the 8-wide case through the
  3x8, 4x8, 5x8 board checks against brute force.
- DP A at n=8 used 8.26 GB working set, close to the 10 GB cap (the hash table is sized at 2x the previous level before
  growth). The first run was not memory-instrumented; the second one was. No failure occurred.
- Wall-clock times are noisy because other jobs were running on the machine (n=8 DP A took 163 s the first time, 242 s the second).
- `dp_a.rs` is the first square-only version (used for the first n=7 and n=8 runs); `dp_a_sq.rs` is an identical copy;
  `dp_a_rect.rs` generalises to R x C boards. Final reruns used `dp_a_sq.exe`. The `*_r0` and `*_fz` programs are the same code
  with extra "these cells must stay unmatched" constraints (env var FORBID) used only for the slice checks.
- No threads were used in the DPs (single thread each); only the brute force used up to 5 threads.
