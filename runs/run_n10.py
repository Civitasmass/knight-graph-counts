"""10 x 10 knight graph: maximal matchings (A289200) and dominating sets (A287071) with one-byte passes.

The 3^21 table takes 10.5 GB with one byte per counter, so the value is rebuilt from residues modulo
pairwise coprime moduli <= 256 (Chinese remainder theorem); one extra modulus is kept out of the
reconstruction and must agree with it.

Order of work (every finished step is a line in runs/n10.log; a rerun skips finished steps):
  A  exact 9x9 dominating sets (two 64-bit passes) against the published a(9)
  B  exact 10x9 boards (window width 9) for both problems
  F  10x10 "all matchings" residues against the published a(10) of A287225 (full-size check of the table)
     (F was done with the plain pass of mm3.exe; F2 repeats one modulus with the chunked pass of mm5.exe,
     which does all later passes)
  C  9x10 boards (window width 10) residues against step B
  D  10x10 maximal matchings: 12 moduli + 1 check modulus
  E  10x10 dominating sets: 14 moduli + 1 check modulus
Stop: create the file runs/STOP (checked between passes); the pid of the running pass is in the log.
This script prints nothing; read runs/n10.log.
"""
import ctypes
import datetime
import os
import pathlib
import re
import subprocess
import sys
import time
from math import prod

ROOT = pathlib.Path(__file__).resolve().parent.parent
EXE = str(ROOT / "build" / "mm5.exe")   # first passes of this log were made by mm3.exe (plain pass8)
LOG = ROOT / "runs" / "n10.log"
STOP = ROOT / "runs" / "STOP"
THREADS = 12
GIB = 1 << 30

A287225_10 = 244151636345172523021724077440553       # matchings, 10 x 10 (OEIS data)
A287071_9 = 449972212664372225366189                 # dominating sets, 9 x 9 (OEIS data)
MODS_MAX = [256, 255, 253, 251, 247, 241, 239, 233, 229, 227, 223, 217]
CHECK_MAX = 211
MODS_DOM = [256, 255, 253, 251, 247, 241, 239, 233, 229, 227, 223, 217, 211, 199]
CHECK_DOM = 197


class MEMSTAT(ctypes.Structure):
    _fields_ = [("dwLength", ctypes.c_ulong), ("dwMemoryLoad", ctypes.c_ulong),
                ("ullTotalPhys", ctypes.c_ulonglong), ("ullAvailPhys", ctypes.c_ulonglong),
                ("ullTotalPageFile", ctypes.c_ulonglong), ("ullAvailPageFile", ctypes.c_ulonglong),
                ("ullTotalVirtual", ctypes.c_ulonglong), ("ullAvailVirtual", ctypes.c_ulonglong),
                ("ullAvailExtendedVirtual", ctypes.c_ulonglong)]


def memory():
    m = MEMSTAT()
    m.dwLength = ctypes.sizeof(MEMSTAT)
    ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(m))
    return m.ullAvailPhys / GIB, (m.ullTotalPageFile - m.ullAvailPageFile) / GIB


def now():
    return datetime.datetime.now().astimezone().isoformat(timespec="seconds")


def log(line):
    with open(LOG, "a", encoding="utf-8", newline="") as f:
        f.write(line + "\n")
        f.flush()
        os.fsync(f.fileno())


def done_lines():
    if not LOG.exists():
        return []
    return [x.rstrip("\n") for x in open(LOG, encoding="utf-8")]


def find(pattern):
    for line in done_lines():
        m = re.search(pattern, line)
        if m:
            return m
    return None


def wait_for_room(need_gib):
    """Wait until the table fits in free RAM and system commit stays under budget."""
    for attempt in range(240):
        if STOP.exists():
            log(f"STOPPED {now()} stop file found")
            sys.exit(0)
        avail, commit = memory()
        if avail >= need_gib + 1.5 and commit + need_gib <= 94.0:
            return
        if attempt % 10 == 0:
            log(f"# {now()} waiting for memory: avail={avail:.1f} GiB commit={commit:.1f} GiB need={need_gib:.1f} GiB")
        time.sleep(30)
    log(f"FAIL {now()} no memory room after 2 hours")
    sys.exit(1)


def run(args, need_gib):
    wait_for_room(need_gib)
    p = subprocess.Popen([EXE] + [str(a) for a in args], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    log(f"# {now()} started pid={p.pid}: {' '.join(str(a) for a in args)}")
    out, err = p.communicate()
    if p.returncode != 0:
        log(f"FAIL {now()} rc={p.returncode} args={args} stderr={err.strip()[-300:]!r}")
        sys.exit(1)
    return out.strip()


def exact(h, w, mode):
    """Exact count with the two 64-bit passes (window width w <= 9)."""
    tag = {"all": "All", "maximal": "Maximal", "dom": "Dom"}[mode]
    pat = rf"^count {h}x{w} mode={tag} value=(\d+) "
    m = find(pat)
    if not m:
        log(run(["count", h, w, mode, THREADS], 3 ** (2 * w + 1) * 8 / GIB))
        m = find(pat)
    return int(m.group(1))


def residue(h, w, mode, mod, fast_only=False):
    """One-byte residue; finished lines of either pass kind are reused unless fast_only is set."""
    tag = {"all": "All", "maximal": "Maximal", "dom": "Dom"}[mode]
    kinds = "fast8" if fast_only else "(?:pass8|fast8)"
    pat = rf"^{kinds} {h}x{w} mode={tag} mod={mod} residue=(\d+) "
    m = find(pat)
    if not m:
        log(run(["fast8", h, w, mode, mod, THREADS, 6], 3 ** (2 * w + 1) / GIB + 0.5))
        m = find(pat)
    return int(m.group(1))


def crt(residues, mods):
    x, m = 0, 1
    for r, q in zip(residues, mods):
        t = ((r - x) * pow(m, -1, q)) % q
        x += m * t
        m *= q
    return x


def expect(label, got, want):
    if got != want:
        log(f"FAIL {now()} {label}: got {got}, expected {want}")
        sys.exit(1)
    log(f"CHECK {label}: {got} OK")


def full(mode, mods, check_mod, name):
    res = [residue(10, 10, mode, q) for q in mods]
    value = crt(res, mods)
    chk = residue(10, 10, mode, check_mod)
    expect(f"{name} 10x10 check modulus {check_mod}", chk, value % check_mod)
    log(f"RESULT {name} 10x10 value={value} moduli={mods} product_bits={prod(mods).bit_length()} "
        f"value_bits={value.bit_length()} check_mod={check_mod} finished={now()}")
    return value


def main():
    log(f"# {now()} run_n10 start exe={EXE} threads={THREADS}")
    # A
    expect("A dominating sets 9x9 against A287071(9)", exact(9, 9, "dom"), A287071_9)
    # B
    max_10x9 = exact(10, 9, "maximal")
    dom_10x9 = exact(10, 9, "dom")
    # F
    for q in (251, 256):
        expect(f"F all matchings 10x10 mod {q} against A287225(10)", residue(10, 10, "all", q), A287225_10 % q)
    # F2: the chunked pass itself at full size against the same published value
    expect("F2 fast pass, all matchings 10x10 mod 251 against A287225(10)",
           residue(10, 10, "all", 251, fast_only=True), A287225_10 % 251)
    # C (maximal), D
    for q in (251, 256):
        expect(f"C maximal 9x10 mod {q} against exact 10x9", residue(9, 10, "maximal", q), max_10x9 % q)
    full("maximal", MODS_MAX, CHECK_MAX, "maximal_matchings")
    # C (dom), E
    for q in (253, 255):
        expect(f"C dom 9x10 mod {q} against exact 10x9", residue(9, 10, "dom", q), dom_10x9 % q)
    full("dom", MODS_DOM, CHECK_DOM, "dominating_sets")
    log(f"ALLDONE {now()}")


if __name__ == "__main__":
    main()
