#!/usr/bin/env bash
# Re-run every check against published values and brute force, into runs/validate.log.
# Expected values are in the trailing comments; runs/check_validate.py compares them.
set -u
cd /f/git/bussiness-test || exit 1
H=build/hc.exe; E=build/enumhc.exe; M=build/mm5.exe
{
echo "# validate start $(TZ=JST-9 date '+%Y-%m-%dT%H:%M:%S+09:00')"
sha256sum src/hc.rs src/enumhc.rs src/mm.rs build/hc.exe build/enumhc.exe build/mm5.exe
echo "## hc: random small boards against brute force; longest cycles straight from the definition"
$H selftest 3000 7
$H lc 3
$H lc 4
$H lc 5
echo "## hc: published closed-tour counts"
$H dp 5 5 0,0
$H dp 5 6
$H dp 6 5
$H dp 6 6
$H dp 8 5
$H dp 5 8
$H dp 7 6
$H dp 6 7
$H dp 8 6
$H dp 7 7 6,6
$H dp 7 7 6,4 6,5 6,6
$H dp 7 7 6,2 6,3 6,4 6,5 6,6
echo "## enumhc: the same published counts by enumeration"
$E 5 5 2 0,0
$E 5 6 2
$E 6 6 2
$E 5 8 2
$E 6 7 2
$E 7 6 2
echo "## mm5: self-test (dp and fast pass against brute force), then published values"
$M selftest 2
for n in 1 2 3 4 5 6 7 8; do $M count $n $n maximal 2; done
for n in 3 4 5 6 7 8; do $M count $n $n all 2; done
for n in 1 2 3 4 5 6 7 8; do $M count $n $n dom 2; done
echo "# validate end $(TZ=JST-9 date '+%Y-%m-%dT%H:%M:%S+09:00')"
} > runs/validate.log 2>&1
