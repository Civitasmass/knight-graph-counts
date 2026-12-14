# RESULT (agent pm, finished 2026-12-15 00:10 JST)

All work is in `F:\git\bussiness-test\indep\pm\`. Nothing outside this directory was read.

## Results

### a(n) = number of matchings (OEIS A287225 values for n <= 11 reproduced exactly)

| n | a(n) | source / status |
|---|------|-----------------|
| 1 | 1 | = published |
| 2 | 1 | = published |
| 3 | 47 | = published |
| 4 | 8617 | = published |
| 5 | 4437215 | = published |
| 6 | 18283403428 | = published |
| 7 | 478131755555352 | = published |
| 8 | 65146261730656227552 | = published |
| 9 | 51516890628947512147926356 | = published |
| 10 | 244151636345172523021724077440553 | = published |
| 11 | 6697138334086551576618194527162685383161 | = published (exact u256 run and CRT run both) |
| **12** | **1063728448589768645046659074865171480315387206064** | NEW (160 bits); exact u256 run == CRT of 4 moduli, 2 further moduli agree |
| **13** | **985551712070804058411218159242791830989962084285336525184** | NEW (190 bits); CRT of 4 moduli (248 bits), 2 further moduli agree, plus 2 residues re-derived by a second DP formulation |

### b(n) = number of maximum matchings (OEIS A289202 values for n <= 10 reproduced exactly)

| n | max matching size | b(n) | status |
|---|-------------------|------|--------|
| 1 | 0 | 1 | = published |
| 2 | 0 | 1 | = published |
| 3 | 4 | 2 | = published |
| 4 | 8 | 16 | = published |
| 5 | 12 | 644 | = published |
| 6 | 18 | 10304 | = published |
| 7 | 24 | 65113608 | = published |
| 8 | 32 | 2849759680 | = published |
| 9 | 40 | 118928612871184 | = published |
| 10 | 50 | 58888109421793792 | = published |
| **11** | 60 | **39590349016156548270368** | NEW; 3 independent runs agree (unpruned max-plus DP, pruned DP, dense_b) |
| **12** | 72 | **110398330187352570951589120** | NEW; 2 independent implementations agree |
| **13** | 84 | **978701703679153013743261536381760** | NEW (110 bits); ONE implementation only (dense_b.rs, 3 moduli mutually consistent) |

## Method (short)

Row-major frontier ("broken profile") DP over the cells of an R x C board. Cell p is either already covered by an
earlier cell's edge, or left unmatched, or matched to one of its forward knight neighbours
(offsets +C-2, +C+2, +2C-1, +2C+1, with board-edge checks). The state is the bitmask of which of the next 2C+1
cells are already covered. About 97 % of all 2^(2C+1) masks are reachable (measured: 2,031,616 of 2,097,152 at n=10),
so dense arrays are used, not hash maps.

* a(n): **Impl A** `dense_mod.rs` - dense in-place DP over 2^(2C+1) states with a cyclic bit window (bit index = cell
  position mod 2C+1, processed in decreasing state order so the update can be done in place), values
  modulo a 62-bit prime. Only additions occur, so exact answers follow by Chinese remainder theorem (CRT) with
  several moduli (`crt.py`). Eight primes below 2^62 from `primes.py` (Miller-Rabin). 4 moduli (248 bits) are used for
  the reconstruction, the others are held back as checks. **Impl B** `dense_exact.rs` - separate code path: shift-based
  push-style double-buffered DP with exact 256-bit integers (n <= 12). **Impl BM** `dense_shiftmod.rs` - the
  B formulation with u64 residues, used to re-derive 2 residues of a(13).
* b(n): `sparse_max.rs` keeps, per window state, (minimum number of uncovered cells, number of partial matchings
  attaining it) - a max-plus semiring with multiplicity - using a hash map and u128 counts with overflow checks. Unpruned (D=255)
  it is a plain max-plus DP; with a bound D on uncovered cells it is the pruned "near-perfect matching" DP.
  `dense_b.rs` is a second, dense in-place implementation of the pruned DP (flag bit "one cell left uncovered"),
  modulo primes + CRT; it is the only implementation that reached n=13.

## Argument for the maximum matching size

* Upper bound: a matching with k edges covers 2k distinct vertices, so k <= floor(n^2/2). This is attained for
  n >= 3, but not for n = 2 (the 2x2 knight graph has no edges, so the maximum is 0) and n = 1 (0 = floor(1/2)).
* Lower bound (attained): the knight graph is bipartite, so I computed the true maximum matching size with
  Hopcroft-Karp (`hk.py`, `hk_log.txt`): it equals floor(n^2/2) for every n = 3..30 (n=11: 60, n=12: 72, n=13: 84).
  (A Hamiltonian path / knight tour would also do; the n=3 case has an isolated centre cell and 4 = floor(9/2) edges
  on the 8-cycle.) Hence for n = 12 the maximum is a perfect matching (72 edges, 0 uncovered cells) and for odd n
  the maximum leaves exactly 1 cell uncovered (n=11: 60, n=13: 84).
* Consequently b(n) = number of matchings with at most (n^2 mod 2) uncovered cells, which is what the pruned DPs
  count. Because the pruned count is exactly the number of matchings with floor(n^2/2) edges, and floor(n^2/2) is
  an upper bound, no assumption beyond the HK result is needed: a positive pruned count already proves the maximum.
* Cross-checks against the published data: the unpruned max-plus DP (which does not assume any maximum size) gave
  the maximum size and b(n) for n=1..11 and these match A289202 for n <= 10 (sizes 0,0,4,8,12,18,24,32,40,50, the
  floor(n^2/2) pattern, with the n=2 exception); the n=11 unpruned run gave 60.
  For n = 12 and 13 the maximum size 72 and 84 rests on the upper bound plus Hopcroft-Karp plus the positive
  pruned DP count (no unpruned DP was run there: it needs about 33 M and 130 M states with larger values; n=12 unpruned would be
  ~2.5+ GB and ~16 min, n=13 impossible within 6 GB; I skipped it).

## Validation actually run (all logs saved)

1. Brute force (`brute.rs`, explicit adjacency, DFS over vertices; independent of the DP code): 37 boards R x C with
   R <= C, R*C <= 30 (1xk..., 2xk up to 2x12, 3xk up to 3x10, 4x4..4x7, 5x5, 5x6, `brute_log.txt`). It reproduces
   published a(1..5) and b(1..5) (1,1,47,8617,4437215 and 1,1,2,16,644).
2. `cmp_brute.py`: Impl A (mod) and Impl B (exact) vs brute force on all 37 boards in both orientations (R x C and C x R,
   so non-square boards with window width C and R both tested): 69 of 69 agree (`cmp_brute_log.txt`).
3. `cmp_b.py`: sparse_max.exe (unpruned D=255, and pruned with D = RC - 2*maxsize) vs brute-force b and max size on the
   same boards, both orientations: 138 of 138 agree. `cmp_b2.py`: dense_b.exe vs brute force on the 32
   orientation-board pairs whose deficiency is <= 1: 32 of 32 agree (`cmp_b_log.txt`, `cmp_b2_log.txt`).
4. Published values: a(1..10) by Impl B exact; a(11) by Impl B exact AND Impl A + CRT; b(1..10) by unpruned DP,
   pruned DP and dense_b + CRT (three-way). All equal the supplied A287225 / A289202 values (`verify.py` -> `verify_log.txt`, "ALL OK").
5. New values: a(12) by Impl B exact == Impl A CRT (4 moduli) with 2 more moduli confirming; a(13) by Impl A (4+2 moduli),
   and Impl BM residues for 2 moduli equal Impl A's residues (`logBM_n13_m*.txt`). b(11): three independent runs; b(12): sparse_max
   pruned and dense_b equal; b(13): dense_b with 3 moduli, the third checks the CRT reconstruction made from two.

## Run times (wall, shared machine)

| run | time |
|-----|------|
| Impl A n=11 / 12 / 13 (one modulus; 3-4 in parallel) | 3.7 s / 20 s / 96 s |
| Impl B exact n=11 / 12 | 9.5 s / 37 s (2.1 GB at n=12) |
| Impl BM n=13 (one modulus, 2.1 GB) | 83-86 s |
| sparse_max unpruned n=10 / 11 | 41 s / 234 s (2.3 GB) |
| sparse_max pruned n=11 / 12 | 90 s / 146 s |
| dense_b n=12 / 13 (one modulus; n=13 uses 2.1 GB, 2 in parallel) | 10.5 s / 141 s |

Peak: <= 4 processes at once, total memory <= ~4.4 GB for my jobs.

## Obstacles and doubts

* `sparse_max.exe 13 13 1` (hash-map version of the pruned b DP for n=13) was killed by me at p~20-25 after its
  working set hit 6.1 GB (18 M states already at p=20), over the 6 GB budget (`logS_pruned_n13_KILLED.txt`). So **b(13)
  rests on dense_b.rs alone** (no second implementation at n=13). The same program agreed with brute force (32 boards),
  published b(3..10) and the two other implementations at n=11 and n=12, and its 3 independent moduli agree.
  The 110-bit reconstructed value is well below the 124-bit modulus product, which would be very unlikely by chance.
* a(13): no exact 256-bit run (would need 8.6 GB). It is a CRT value (190 bits < 248 bits of 4 moduli, 2 extra moduli
  agree) from one formulation (A), confirmed by a second formulation (BM) only through 2 of the residues.
* The unpruned max-plus DP was not run for n=12 or n=13 (memory/time), so the maximum matching size for those n comes from
  upper bound + Hopcroft-Karp + positive pruned count, not from an unpruned DP (it is nevertheless a rigorous argument).
* The brute force only covers boards of at most 30 cells (about 2e8 matchings is its practical limit); non-square boards
  with a dimension of 1 or 2 are degenerate (few or no edges per row). The larger a(n) values depend on the DP being right
  at larger window widths, which was tested against published a(6..11) and across 12 and 13 by two formulations.
* One benign hiccup: my first `cmp_b` shell loop passed the wrong number of arguments to dense_b (ignored; stderr hidden), then
  redone properly. Moduli are chosen prime but it is irrelevant (only additions are used).
* A list-prime check: the 8 primes below 2^62 are listed in `primes.txt` (not independently verified by a second primality test beyond Miller-Rabin
  with 12 fixed bases, which is deterministic for numbers below 3.3e24).
