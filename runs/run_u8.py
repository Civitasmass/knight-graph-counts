"""Rebuild one count from one-byte passes (Chinese remainder theorem) as a second arithmetic route.

Usage: python run_u8.py H W MODE THREADS CHECK_MOD MOD [MOD ...]
Appends raw lines to runs/u8_<MODE>_<H>x<W>.log; the last line starts with RESULT or FAIL.
"""
import datetime
import os
import pathlib
import re
import subprocess
import sys
from math import prod

ROOT = pathlib.Path(__file__).resolve().parent.parent
EXE = str(ROOT / "build" / "mm3.exe")


def main():
    h, w, mode, threads, check_mod = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3], sys.argv[4], int(sys.argv[5])
    mods = [int(x) for x in sys.argv[6:]]
    log_path = ROOT / "runs" / f"u8_{mode}_{h}x{w}.log"

    def log(line):
        with open(log_path, "a", encoding="utf-8", newline="") as f:
            f.write(line + "\n")
            f.flush()
            os.fsync(f.fileno())
        print(line, flush=True)

    def residue(q):
        p = subprocess.run([EXE, "pass8", str(h), str(w), mode, str(q), threads], capture_output=True, text=True)
        if p.returncode != 0:
            log(f"FAIL rc={p.returncode} mod={q} stderr={p.stderr.strip()[-200:]!r}")
            sys.exit(1)
        log(p.stdout.strip())
        return int(re.search(r"residue=(\d+)", p.stdout).group(1))

    res = [residue(q) for q in mods]
    x, m = 0, 1
    for r, q in zip(res, mods):
        x += m * (((r - x) * pow(m, -1, q)) % q)
        m *= q
    chk = residue(check_mod)
    ok = chk == x % check_mod
    stamp = datetime.datetime.now().astimezone().isoformat(timespec="seconds")
    log(f"{'RESULT' if ok else 'FAIL'} {mode} {h}x{w} value={x} moduli={mods} product_bits={prod(mods).bit_length()} "
        f"value_bits={x.bit_length()} check_mod={check_mod} check={'OK' if ok else 'MISMATCH'} finished={stamp}")


if __name__ == "__main__":
    main()
