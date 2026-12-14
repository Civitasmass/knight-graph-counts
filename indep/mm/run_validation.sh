#!/bin/bash
# Re-runs all the small-board validations and writes one log (log_validation.txt).
cd /f/git/bussiness-test/indep/mm || exit 1
export PYTHONIOENCODING=utf-8
{
echo "== reference A289200 n=1..6: 1, 1, 10, 538, 94868, 59059198"
echo "== DP A (dp_a_sq.exe) n=1..6"
for n in 1 2 3 4 5 6; do ./dp_a_sq.exe $n 2>/dev/null; done
echo "== DP B (dp_b.exe) n=1..6"
for n in 1 2 3 4 5 6; do ./dp_b.exe $n 2>/dev/null; done
echo "== brute force Python (brute.py) n=1..5"
/c/Python313/python brute.py 5
echo "== brute force Rust (brute_rect.exe, leaf verification on) n=1..6"
for n in 1 2 3 4 5; do ./brute_rect.exe $n $n 2 1 2>/dev/null; done
./brute_rect.exe 6 6 4 1 2>/dev/null
echo "== restricted slice: corner cell 0 unmatched (dp_a_r0 / dp_b_r0 / brute_r0), n=5,6 all three; n=7 DPs only"
for n in 5 6; do ./dp_a_r0.exe $n 2>/dev/null; ./dp_b_r0.exe $n $n 2>/dev/null; ./brute_r0.exe $n $n 4 1 2>/dev/null; done
./dp_a_r0.exe 7 2>/dev/null; ./dp_b_r0.exe 7 7 2>/dev/null
echo "== restricted slice: 4 corners unmatched (FORBID), n=6 all three; n=7 DPs (brute n=7 in log_brute_fz_7x7_corners.txt)"
export FORBID=0,5,30,35
./dp_a_fz.exe 6 6 2>/dev/null; ./dp_b_fz.exe 6 6 2>/dev/null; ./brute_fz.exe 6 6 4 1 2>/dev/null
export FORBID=0,6,42,48
./dp_a_fz.exe 7 7 2>/dev/null; ./dp_b_fz.exe 7 7 2>/dev/null
cat log_brute_fz_7x7_corners.txt
} > log_validation.txt 2>&1
