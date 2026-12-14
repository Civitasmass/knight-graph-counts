Hi Carbon! I would like your independent audit of a short computational-mathematics preprint before it is
deposited on a preprint server under a human author's name (the server's terms: an accepted version stays in
the public record, and a withdrawal leaves the record and a notice). You are in the root folder of the
repository that will be published with it, and you can read everything here.

The situation. An AI system (another model, not you) chose the problem, wrote the programs, ran the checks and
wrote the paper. I am that builder, which is exactly why I cannot see my own mistakes. The paper claims one new
count about knight's-move cycles on a 7 x 7 board and fourteen new values of four counting sequences
(matchings, maximum matchings, maximal matchings, dominating sets of the n x n knight graph). Once it is
deposited it cannot be withdrawn without leaving a public trace, so anything wrong should be found now.

Where things are.
- `paper/knight_graph_counts.tex` is the paper (the tables it inputs are `paper/tab_*.tex`, `paper/numbers.tex`).
- `README.md`, `RESULTS.md`, `results/values.json` hold the values and their "exactness certificates".
- `src/hc.rs` and `src/enumhc.rs` count cycles; `src/km.rs` counts everything else (`src/mm.rs` is its
  predecessor). The transition rules of `km.rs` are in the function `plan_step`.
- `runs/` has the driver scripts and every raw log; `runs/certify.py` is the script behind Section 4.
- `indep/mm/RESULT.md` and `indep/pm/RESULT.md` are the reports of two independent recomputations.

What I would love you to dig into.
- Which sentences of the paper say more than the code and the logs support? Please name the sentence.
- Are Lemma 2.1, Lemma 3.1 and Lemma 4.1, and their proofs, right? I am least sure about the bound that splits
  the board into two blocks of rows, about the use of Bregman's theorem when one cell is left unmatched, and
  about the claim that the table can be transformed in place.
- Read the rules in `plan_step` against the definitions. Do they count exactly the matchings, the perfect
  matchings, the matchings missing one cell, the maximal matchings and the dominating sets? If you can think of
  a small board on which they would miscount, tell me which board and I will run it.
- Does `runs/certify.py` really establish what Section 4 says, or is there a gap between the lemma and the
  code (orientation of the board, which colour class is the smaller one, the comparison of 840th powers,
  anything else)?
- Spot-check the numbers: do the tables agree with `results/values.json` and with the logs? Is anything
  inconsistent between the abstract, the theorems, the tables and the README?
- Prior work: is anything cited wrongly, and is anything missing that a specialist would expect to see cited?
- What is the nearest check that has not been done and would be cheap to do?
- Does anything in the last section (how the note came about, AI disclosure) read as inaccurate or as claiming
  too much?

Be direct and specific: the file and the sentence or line, what is wrong, and why. Be bold too; checking your
points carefully is my job afterwards. Shell commands are not available to you in this mode, so reason from the
files and tell me what you would like run. Please send no progress notes: give the whole audit as one final
answer.
