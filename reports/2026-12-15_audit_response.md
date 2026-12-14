# 2026-12-15: response to the pre-publication audit

Audit: `reports/2026-12-15_audit_carbon.md` (Gemini 4 Carbon, through the agy command-line tool, working in this repository's folder;
brief: `reports/audit_brief_carbon.md`). The auditor could read files but
not run commands. Every point was checked against the files before acting on it.

Outcome in one line: no error in any value; about a dozen sentences said more than the code and logs
support and were corrected; several cheap checks it proposed were run.

## Points that hold and were fixed

| audit point | what was wrong | change |
|---|---|---|
| 1.1 abstract | "one-byte residues" for all values, and table size 2^(2n+1) for all base-2 counts | abstract and "Arithmetic" paragraph now say which values use 64-bit passes and give the 2^32 table of the count with one unmatched cell |
| 1.3 program A | "the last cell of the board" | "the last cell that is present" (as in `hc.rs`) |
| 1.4 block matrix | called a 0-1 matrix; for dominating sets an entry can be 2 (last-row cells: both choices lead to the same word) | text corrected; also "at most" five positions and 2^5 counters in the mode with the extra digit |
| 1.5 dominating-set rule | condition "if it has a later neighbour" missing | added |
| 1.6 timings | ranges narrower than the logs | ranges recomputed from all logs (37 to 108 s and 20 to 90 s) |
| 1.7 scope of certification | "every value in the tables" although n <= 2 (and n = 3 for maximum matchings) are not run through `certify.py` | sentence restricted to n >= 3 (n >= 4) |
| 1.8 published terms | "reproduces every term" although the program has no mode that returns the trivial value 1 of maximum matchings for n = 2 | sentence restricted to 3 <= n <= 10 for maximum matchings, with the reason |
| 1.9 "forbidden to read" | the agents were instructed, not technically prevented | "instructed not to read" everywhere |
| 1.10 km against mm | "whose residues km.rs reproduces" said more than one residue per mode | the residues in question were recomputed with `km.exe` (`runs/postaudit.log`); wording now names exactly what was recomputed |
| 1.11 `verify.sh` | description said more than the script did (three programs built, a selection of published values, corner class not enumerated by default, 2000 instead of 3000 random boards) | script now uses 3000 boards and enumerates the corner class by default; description corrected |
| 2 Lemma 3.1 / 4.1(e) | index convention for (r, c) not stated; convention for degree 0 not carried into (e) | both stated |
| 4 `certify.py` | bit lengths of bounds computed in two ways; "better of the two colour classes" although the two are equal by symmetry; transposed boards not mentioned | bit lengths unified; text corrected |
| 6 prior work | parity argument credited to Schwenk; no reference for the frontier method; no remark on why Pfaffians do not apply | wording changed; Enting (1980), Kasteleyn (1961), Jelliss added; non-planarity of the knight graph for n >= 5 stated with its one-line proof |
| 8 disclosure | audit not mentioned; "supplied the computer" understated the author's standing rules; model names not uniform | all three changed |

## Points that do not hold as stated

- 1.2 "no log for the 5 x 5 computation": the log existed (`runs/a301649_n5_cells.log`); the standard driver was
  run in addition (`runs/a301649_n5.log`, `runs/a301649_n5.json`).
- 6, reference for the finite-lattice method: the citation given by the auditor (J. Phys. A 13 (1980)
  L409-L414, "Generating functions for polygons on the square lattice") does not match the paper; the reference
  used is I. G. Enting, "Generating functions for enumerating self-avoiding rings on the square lattice",
  J. Phys. A: Math. Gen. 13 (1980), 3713-3722 (checked against the publisher's page).
- 8.2 "check that Mythos 5.2 is an official model name": it is the name given to the session by its own system
  configuration (model id `claude-mythos-5-2`).

## Checks proposed by the audit

| proposed check | result | log |
|---|---|---|
| standard log for the 5 x 5 board | 30 for each corner, 0 for the other nine cells, sum 120 | `runs/a301649_n5.log` |
| independent C++ program `indep/mm/dp_b` on 9 x 9 | NOT obtained: at step 50 of 81 its hash tables (139 M states) outgrew the free memory and the run was stopped | `runs/dp_b_n9_attempt.log` |
| independent programs `indep/pm/dense_mod`, `dense_b` on 14 x 14, modulo a 62-bit prime | both residues equal those of the certified values | `runs/postaudit.log` |
| the same on 15 x 15 | not run: 17 GB (matchings) and 34 GB (one cell unmatched) with 64-bit counters | - |
| plain pass for one modulus: 10 x 10 maximal matchings, dominating sets; 15 x 15 matchings, one cell unmatched | all four residues agree | `runs/postaudit.log` |
| chunked pass with 5-digit chunks at 10 x 10 | both residues agree | `runs/postaudit.log` |
| residues that existed only from an intermediate build (9 x 9 maximal matchings, ten moduli; 10 x 10 base-3 matchings mod 256) | recomputed with `km.exe`, all agree | `runs/postaudit.log` |

Nearest variants still untested: an independent program for maximal matchings n = 9, 10 and dominating sets
n = 10 (needs a different data structure or more memory than the agents were given); the independent
programs at 15 x 15 with 32-bit counters (a mechanical change to the agents' code, not made).
