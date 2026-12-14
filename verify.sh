#!/usr/bin/env bash
# Build the four programs and re-check them against brute force, against published values, and
# against the new values reported in README.md.  Needs only rustc (no crates) and bash.
#
#   bash verify.sh          under half an hour on 4 cores, under 3 GB of memory
#   bash verify.sh full     adds the 7x7 corner class by enumeration and the 9x9 boards (10 GB, 16 cores: ~15 min more)
#
# Every line printed by the programs is kept in verify.log; the script stops at the first mismatch.
set -u
cd "$(dirname "$0")" || exit 1
MODE="${1:-quick}"
T="${THREADS:-4}"
B="${BUILD:-build}"
mkdir -p "$B"
: > verify.log

say() { printf '%s\n' "$*" | tee -a verify.log; }
fail() { say "FAILED: $*"; exit 1; }

for prog in hc enumhc km; do
  rustc -C opt-level=3 -C target-cpu=native -o "$B/$prog.exe" "src/$prog.rs" 2>>verify.log || fail "build of $prog"
done
say "built hc, enumhc, km with $(rustc --version)"

# expect <number> <command...>: the first count= / value= / residue= field printed must equal <number>
expect() {
  local want="$1"; shift
  local out got
  out="$("$@" 2>>verify.log)" || fail "$* exited with an error"
  printf '%s\n' "$out" >> verify.log
  got="$(printf '%s\n' "$out" | sed -nE 's/.*[ ](count|value|residue)=([0-9]+).*/\2/p' | head -n 1)"
  [ "$got" = "$want" ] || fail "$* gave $got, expected $want"
  say "ok  $want  <-  $*"
}
# selftest <command...>: must report mismatches=0
selftest() {
  local out
  out="$("$@" 2>>verify.log)" || fail "$* exited with an error"
  printf '%s\n' "$out" >> verify.log
  printf '%s\n' "$out" | grep -q 'mismatches=0 ' || fail "$* reported mismatches"
  say "ok  $(printf '%s\n' "$out" | tail -n 1)"
}
H="$B/hc.exe"; E="$B/enumhc.exe"; K="$B/km.exe"

say "== cycle programs against brute force and published closed-tour counts"
selftest $H selftest 2000 7
expect 1   $H lc 3
expect 16  $H lc 4
expect 120 $H lc 5
expect 30        $H dp 5 5 0,0          # Knuth, A383661(12)
expect 8         $H dp 5 6
expect 9862      $H dp 6 6              # A001230(3)
expect 44202     $H dp 8 5
expect 1067638   $H dp 7 6
expect 55488142  $H dp 8 6
expect 30        $E 5 5 "$T" 0,0
expect 9862      $E 6 6 "$T"
expect 44202     $E 5 8 "$T"
expect 1067638   $E 6 7 "$T"

say "== A301649(7): 48-cell cycles of the 7x7 board, by the cell left out (two programs)"
expect 682189688 $H dp 7 7 0,0          # also Knuth, A383663(24)
expect 51285696  $H dp 7 7 0,2
expect 31895664  $H dp 7 7 1,1
expect 15509512  $H dp 7 7 1,3
expect 11608996  $H dp 7 7 2,2
expect 93075384  $H dp 7 7 3,3
expect 51285696  $E 7 7 "$T" 0,2
expect 31895664  $E 7 7 "$T" 1,1
expect 15509512  $E 7 7 "$T" 1,3
expect 11608996  $E 7 7 "$T" 2,2
expect 93075384  $E 7 7 "$T" 3,3
[ $((4*682189688 + 8*51285696 + 4*31895664 + 4*15509512 + 4*11608996 + 93075384)) = 3468176392 ] || fail "sum"
say "ok  3468176392 = 4*682189688 + 8*51285696 + 4*31895664 + 4*15509512 + 4*11608996 + 93075384"

say "== matching / domination program against brute force (all boards up to 30 cells, six modes)"
selftest $K selftest "$T"

say "== published values (OEIS A287225, A289200, A287071, A289202)"
expect 478131755555352          $K count 7 7 all2 "$T"
expect 65146261730656227552     $K count 8 8 all2 "$T"
expect 244151636345172523021724077440553 $K count 10 10 all2 "$T"
expect 478131755555352          $K count 7 7 all "$T"
expect 59059198                 $K count 6 6 maximal "$T"
expect 20887111133              $K count 6 6 dom "$T"
expect 3967227644736410265      $K count 8 8 dom "$T"
expect 2849759680               $K count 8 8 perfect "$T"
expect 118928612871184          $K count 9 9 near "$T"
expect 58888109421793792        $K count 10 10 perfect "$T"

say "== new values that fit in two 64-bit passes"
expect 167292764792             $K count 7 7 maximal "$T"
expect 2817200655710536         $K count 8 8 maximal "$T"
expect 39590349016156548270368  $K count 11 11 near "$T"
expect 110398330187352570951589120 $K count 12 12 perfect "$T"
say "== residues of larger new values (one-byte passes)"
expect 103 $K fast8 12 12 all2 251 "$T"   # 1063728448589768645046659074865171480315387206064 mod 251

if [ "$MODE" = "full" ]; then
  say "== full: corner class by enumeration, 9x9 boards"
  expect 682189688 $E 7 7 "$T" 0,0
  expect 188546271519433460868      $K count 9 9 maximal "$T"
  expect 449972212664372225366189   $K count 9 9 dom "$T"
  expect 51516890628947512147926356 $K count 9 9 all "$T"
fi
say "ALL CHECKS PASSED ($MODE)"
