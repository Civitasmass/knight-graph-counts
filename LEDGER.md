# LEDGER: counts on knight graphs

Working ledger of the session that produced this repository. State written 2026-12-15 01:40 JST (clock read
with `TZ=JST-9 date`); the Publication section was last updated 2026-12-15 12:25 JST. Values: `RESULTS.md` and
`results/values.json`. Dated reports with full commands:
`reports/`. Raw logs: `runs/`.

Row format: `config and path | result (checks, log) | nearest untested variant | status`.
$K_n$ = knight graph of the $n \times n$ board.

## Measured

### A301649: longest cycles (OEIS had n <= 6, and a(8) in a comment)
- `hc.exe dp 7 7 r,c` (frontier DP) for all 25 cells of the larger colour, `runs/run_longest.py 7 6`
  | a(7) = 3468176392 = sum of the 25 counts; the mirror images of every cell agree
  (`runs/a301649_n7.log`, `runs/a301649_n7.json`) | a(9): 41 cells on 9 x 9, window of 19 cells; the state
  count of the DP at that width is unmeasured (7 x 7 peaked at 17.0 M states, 8 x 7 at 22.5 M) | no code change
  needed to try it; memory need unmeasured
- `enumhc.exe 7 7 T r,c` (lists the cycles, no DP) for the 6 symmetry classes
  | 682189688, 51285696, 31895664, 15509512, 11608996, 93075384, each equal to the DP (`runs/enum_n7.log`)
  | the same enumeration for all 25 cells (only the 6 classes were enumerated) | config only
- Published values reproduced by both programs: 5x6 = 8, 6x6 = 9862, 5x8 = 44202, 6x7 = 1067638; by `hc.exe`
  also 8x6 = 55488142, 8x7 = 34524432316 (`runs/hc_8x7_full.log`) and Knuth's A383663(22..24) = 2213327,
  50139185, 682189688 (the last is 7 x 7 without a corner); a(3..5) = 1, 16, 120 straight from the definition
  (`hc.exe lc N`); 3000 random small boards against brute force, 0 mismatches (`runs/validate.log`)
  | a(6) from the definition (`lc 6`) was not run | config only

### A289200 maximal matchings (OEIS had n <= 6), A287071 dominating sets (n <= 9)
- two 64-bit passes of the dense in-place DP (`mm.exe`, `mm5.exe`, `km.exe count n n maximal`)
  | maximal matchings a(7), a(8), a(9) (`runs/mm_n8.log`, `runs/mm_n9.log`, `runs/mm3_n7_n8.log`,
  `runs/validate.log`, `runs/final_km.log`); a(9) again from nine one-byte passes (`runs/u8_maximal_9x9.log`)
  | - | done
- one-byte passes `mm5.exe fast8 10 10 maximal|dom m` (table of 3^21 bytes), `runs/run_n10.py`
  | maximal matchings a(10) from 12 moduli + check modulus 211; dominating sets a(10) from 14 moduli + check
  modulus 197 (`runs/n10.log`); two more moduli each (`runs/n10_extra.log`) and one residue each recomputed by
  `km.exe` (`runs/final_km.log`) | n = 11 needs 3^23 bytes = 94 GB, more than the 61.7 GiB of RAM here; a sparse
  table is untested | code change needed for n = 11
- 10 x 10 machinery checks in `runs/n10.log`: "all matchings" at 10 x 10 gives the published A287225(10) mod
  251 and mod 256; 9 x 10 (window 10) agrees with 10 x 9 (window 9) mod two moduli, for both problems
- transposed boards for maximal matchings: 9x8 = 8x9, 9x7 = 7x9, 8x7 = 7x8 (`runs/mm_transpose.log`)

### A287225 matchings (OEIS had n <= 11), A289202 maximum matchings (n <= 10)
- `km.exe fast8 n n all2|perfect|near m` (2 states per cell), `runs/run_base2.py`
  | matchings a(12)..a(15), maximum matchings a(11)..a(15) (`runs/base2.log`); published a(11) of A287225
  reproduced; boards 11 x w against w x 11 agree mod 251 and 256 for w = 12..15
  | n = 16: table of 2^33 bytes fits in memory; estimated several hours of passes, not run (the driver was
  stopped after n = 15 on purpose) | config only (`run_base2.py` continues to 16 if `runs/STOP` is absent)

### Exactness (every value in RESULTS.md)
- `runs/certify.py 15`: product of the moduli > an upper bound from Lemma 4.1 of the paper (product of
  "1 + later neighbours", block split of the board, matchings of the same board, 2^cells, Bregman), each
  evaluated in exact integer arithmetic; extra passes where the earlier "value unchanged for two more
  moduli" rule had stopped short
  | `results/values.json`, `runs/cert.log` | a bound-free route (wider counters) for the 3^21 table needs 21 GB
  or more and was not run | done for n <= 15

### Independent recomputation (agents that were told not to read this code)
- `indep/mm/`: maximal matchings a(1..8), two programs (Rust, C++) | a(7), a(8) equal to ours
  (`indep/mm/RESULT.md`) | a(9), a(10) by an independent program | not attempted (memory cap given to the agent)
- `indep/pm/`: matchings a(1..13), maximum matchings a(1..13) | a(12), a(13) and a(11), a(12), a(13) equal to
  ours (`indep/pm/RESULT.md`) | a(14): see the audit section below; a(15) by an independent program
  | a(15) not attempted

### One-command check
- `bash verify.sh` (builds, self-tests, a selection of published values, the six 7 x 7 class counts with both
  programs, several new values) | local trial of the first version: `runs/verify_local_run.txt`; CI run on
  GitHub (Linux, rustc 1.100.1) passed in 10 minutes for the first commit and in 23 minutes once the corner
  class was enumerated by default | - | runs in CI on every push

### Audit by another model family, and the checks it prompted
- Gemini 4 Carbon read the paper, code and logs (`reports/audit_brief_carbon.md` ->
  `reports/2026-12-15_audit_carbon.md`) | no error found in any value; about a dozen sentences corrected
  (`reports/2026-12-15_audit_response.md`) | a second audit round after the corrections was not run | -
- `runs/run_postaudit.py`, one job at a time: independent programs `indep/pm/dense_mod`, `dense_b` on
  14 x 14 mod a 62-bit prime; plain (not chunked) pass mod 251 for 10 x 10 maximal matchings and dominating
  sets and 15 x 15 matchings and one-cell-unmatched; chunked pass with 5-digit chunks at 10 x 10; residues
  of an intermediate build recomputed with `km.exe` | all 19 comparisons agree (`runs/postaudit.log`)
  | the independent programs at 15 x 15 (17 GB and 34 GB with their 64-bit counters) | not run
- `indep/mm/dp_b.exe 9` (independent C++ program for maximal matchings) | no result: stopped at step 50 of 81
  with 139 M states when memory ran out (`runs/dp_b_n9_attempt.log`); this run also caused the session's
  memory protection to end two other background jobs, which were then rerun one at a time
  | the same program with about 26 GB free, or a disk-backed table | needs more free memory than this
  machine had (about 23 GiB)

## Inferred (each with the cheapest test that could falsify it)
- The new values were not in the OEIS: the five entries were fetched live on 2026-12-14 23:43 JST and ended
  at n = 6, 6, 9, 11, 10; searches of the OEIS and of the web for the new numbers on 2026-12-14 and 12-15
  found only Knuth's 682189688. Falsifier: fetch the entries again.
- Maximal matchings a(9), a(10), dominating sets a(10), matchings a(15), maximum matchings a(15) are
  correct: they come from one program and rest on its checks (published terms, brute force on small boards,
  transposed boards, plain against chunked pass, certificates), not on a second implementation; for
  matchings and maximum matchings a(14) the independent check is modulo one 62-bit prime. Falsifier: an
  independent program for any of them.

## Not tried (neighbours of the above, no measurement behind them)
- A289204 paths in $K_n$ (6 terms in the OEIS): needs `hc.rs` extended to unused cells and path ends.
- A286882, A290785, A291099, A291705 (minimal dominating, irredundant, connected dominating sets): need more
  states per cell or connectivity in the frontier.
- A301649 a(9); maximal matchings and dominating sets for n = 11; matchings and maximum matchings for n = 16.

## Publication
- Not submitted to the OEIS (its policy on AI-assisted contributions; see README).
- Repository: https://github.com/Civitasmass/knight-graph-counts (public since 2026-12-15 00:49 JST).
- Archive: Zenodo, release v1.0.0, DOI 10.5281/zenodo.25203537 (all versions: 10.5281/zenodo.25203536).
- Preprint: `paper/knight_graph_counts.pdf`; deposited on Hexagon as hexagon:2612.02225. Hexagon's receipt:
  received 2026-12-15 03:24 UTC (12:24 JST), source-package SHA-256
  `56a9e75b31e4595305f26e1a257eaefe0adbe519aaa00763c6c4d0fe99b6f040`. The deposited file is
  `paper/single/knight_graph_counts.tex` of commit 3f15838 (SHA-256
  `997d929993521f19fd157be8cd50000b86a8fbb3bca3eb12ac318823a4577f83`; Hexagon's file inventory shows the same
  first 16 hex digits). Hexagon's private preview compiled it with TeX Live 2025 to 11 pages, second run without
  warnings, and Hexagon's compilation of the submitted package succeeded. The record becomes public only after
  moderation; at 2026-12-15 12:25 JST its status was "awaiting moderator review".
- How the deposit was made: from the repository owner's Hexagon account. The owner signed in and made the three
  contributors' confirmations; the session filled in the form and, on the owner's instruction, completed the
  last step.
- Extent of human understanding, as stated by the repository owner on 2026-12-15 for the deposit label: some
  parts, not all. The paper (Section 7) and the README say so from the commit that added this line.
