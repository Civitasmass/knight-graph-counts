# STATUS (independent check: maximal matchings of the n X n knight graph)

Last update: 2026-12-14 ~23:40 JST. State: FINISHED (RESULT.md written).

Approach:
- DP A (dp_a*.rs, Rust, u128): row-major transfer matrix, maximal matching <=> independent set I of unmatched
  vertices + perfect matching of G-I; 3 states per window cell.
- DP B (dp_b.cpp, C++ -static, unsigned __int128): different formulation (M/U/F states).
- Brute force: brute.py (Python, n<=5), brute.rs / brute_rect.rs / brute_fz.rs (Rust).

Results: a(1..8) = 1, 1, 10, 538, 94868, 59059198, 167292764792, 2817200655710536.
n=1..6 match the reference. n=7, 8: DP A == DP B. Rectangular boards and a 7x7 four-corner slice checked
against brute force. n=9 skipped (memory: about 13 GB for the hash tables, over the 10 GB cap).
