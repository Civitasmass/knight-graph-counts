#!/bin/bash
cd /f/git/bussiness-test/indep/pm
: > brute_log.txt
for R in 1 2 3 4 5; do
  for C in $(seq $R 12); do
    N=$((R*C))
    if [ $N -le 30 ]; then
      timeout 250 ./brute.exe $R $C >> brute_log.txt 2>&1 || echo "$R $C TIMEOUT" >> brute_log.txt
    fi
  done
done
echo DONE >> brute_log.txt
