#!/bin/bash
# Cross-check DP A, DP B and brute force on rectangular boards (and transposes).
cd /f/git/bussiness-test/indep/mm || exit 1
for rc in "3 4" "3 5" "3 6" "3 7" "3 8" "4 5" "4 6" "4 7" "4 8" "5 6" "5 7" "5 8" "6 7"; do
  set -- $rc
  R=$1; C=$2
  a1=$(./dp_a_rect.exe $R $C 2>/dev/null | sed 's/.* a=\([0-9]*\) .*/\1/')
  a2=$(./dp_a_rect.exe $C $R 2>/dev/null | sed 's/.* a=\([0-9]*\) .*/\1/')
  b1=$(./dp_b.exe $R $C 2>/dev/null | sed 's/.* a=\([0-9]*\) .*/\1/')
  b2=$(./dp_b.exe $C $R 2>/dev/null | sed 's/.* a=\([0-9]*\) .*/\1/')
  br=$(timeout 300 ./brute_rect.exe $R $C 5 0 2>/dev/null | sed 's/.* a=\([0-9]*\) .*/\1/')
  [ -z "$br" ] && br="TIMEOUT"
  echo "board ${R}x${C}: dpA=$a1 dpA_T=$a2 dpB=$b1 dpB_T=$b2 brute=$br"
done
