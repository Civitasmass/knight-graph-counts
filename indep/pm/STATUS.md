# STATUS (agent pm, started 2026-12-14 23:46 JST)

## Approach chosen
- Row-major cell-by-cell frontier DP over the n x n (or R x C) board. Each cell either stays unmatched
  or is matched to a forward neighbour (offsets +C-2, +C+2, +2C-1, +2C+1). State = bitmask of the
  next 2C+1 cells that are already covered.
- Impl A (production, a(n)): dense in-place DP over 2^(2C+1) states with a cyclic bit window, values
  mod several ~62-bit moduli (additions only), CRT afterwards in Python. Several moduli in parallel
  processes (<= 4 threads), extra moduli used as a check.
- Impl B (cross-check, exact): shift-based dense/sparse DP with exact 256-bit integers (different
  code path); also used for b(n) with pruning (max matching size = floor(n^2/2) for n>=3, so every
  cell except at most one must be matched) plus an unpruned (size,count) max-plus DP for small n.
- Impl C: brute-force enumerator (explicit adjacency + used mask), many square and non-square boards.

## Done
- (nothing yet; directory created)

## Next
- write brute force + DP code, validate small boards, reproduce published a(1..11), b(1..10)
- compute a(12), b(11), b(12); a(13), b(13) if it fits (memory <= 6 GB, <= 4 threads)

## Update (23:5x JST)
- brute.rs (brute force, explicit adjacency) matches published a(1..5), b(1..5) and DP on 37 boards (incl. non-square, both orientations): 69/69 OK (cmp_brute_log.txt).
- dense_exact.rs (Impl B, u256 exact) reproduces published a(1..10). Reachable states ~97% of 2^(2n+1) -> dense arrays are the right choice.
- Next: A (dense_mod.rs) vs published a(11); then a(12) with both A and B; then n=13 with A only (4 moduli parallel, ~1.1 GB each).

## Update 2 (JST ~00:20)
- a(11) = published (B exact and A mod-CRT), a(12) (A 6 moduli + B exact agree), a(13) (A, 4 moduli + 2 check moduli agree) DONE -> see crt_n12.txt, crt_n13.txt.
- b(1..10) reproduced by sparse_max (unpruned max-plus) and pruned near-perfect DP; b(11), b(12) from two implementations (sparse_max.rs, dense_b.rs) agree.
- sparse_max n=13 was killed by me (6.1 GB). b(13) via dense_b.rs (2.1 GB per modulus), running now.
- Remaining: b(13) CRT (3 moduli), Hopcroft-Karp check of max matching size, optional shift-based modular check of a(13), RESULT.md.

## Update 3
- b(13) = 978701703679153013743261536381760 (dense_b.rs, 3 moduli consistent). a(13) A-residues re-checked by independent shift-based modular DP (dense_shiftmod.rs) for 2 moduli: equal.
- hk.py: Hopcroft-Karp maximum matching = floor(n^2/2) for n=3..30 (0 for n=1,2).
- Running: unpruned max-plus DP for n=11 (sparse_max 11 11 255). Then write RESULT.md.

## FINAL (2026-12-15 00:12 JST)
- DONE. RESULT.md written. a(12), a(13), b(11), b(12), b(13) computed; all published a(1..11), b(1..10) reproduced (verify_log.txt: ALL OK).
- Weakest points: b(13) from a single implementation (dense_b.rs, 3 moduli consistent); a(13) CRT from one formulation (+2 residues from a second).
