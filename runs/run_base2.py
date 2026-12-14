"""Matchings (A287225) and maximum matchings (A289202) of the n x n knight graph for n = 11..16.

Maximum matchings: for n >= 5 the knight graph has a Hamiltonian path, so a maximum matching is a
perfect matching (n even, mode "perfect") or leaves exactly one cell unmatched (n odd, mode "near").

Every value is rebuilt from one-byte passes of build/km.exe (fast8) modulo pairwise coprime moduli
<= 256.  Moduli are added until the reconstructed value has stayed the same for two further moduli
and the product of the moduli exceeds the value by at least 16 bits.

Checks before new values at a given width: the published a(11) of A287225, and for every new window
width W the board with 11 rows and W columns against the board with W rows and 11 columns (the
latter only needs a window of width 11).
Stop: create runs/STOP (looked at between passes).  This script prints nothing; read runs/base2.log.
"""
import ctypes
import datetime
import os
import pathlib
import re
import subprocess
import sys
import time
from math import gcd

ROOT = pathlib.Path(__file__).resolve().parent.parent
EXE = str(ROOT / "build" / "km.exe")
LOG = ROOT / "runs" / "base2.log"
STOP = ROOT / "runs" / "STOP"
THREADS = 12
GIB = 1 << 30
MODS = [256, 255, 253, 251, 247, 241, 239, 233, 229, 227, 223, 217, 211, 199, 197, 193, 191, 181, 179, 173,
        167, 163, 157, 151, 149, 139, 137, 131, 127, 113, 109, 107, 103, 101, 97, 89, 83, 79, 73, 71, 67, 61,
        59, 53, 47, 43, 41, 37, 29]
assert all(gcd(a, b) == 1 for i, a in enumerate(MODS) for b in MODS[i + 1:])
TAG = {"all2": "All2", "perfect": "Perfect", "near": "Near"}
A287225_11 = 6697138334086551576618194527162685383161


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


def find(pattern):
    if not LOG.exists():
        return None
    for line in open(LOG, encoding="utf-8"):
        m = re.search(pattern, line)
        if m:
            return m
    return None


def wait_for_room(need_gib):
    for attempt in range(480):
        if STOP.exists():
            log(f"STOPPED {now()} stop file found")
            sys.exit(0)
        avail, commit = memory()
        if avail >= need_gib + 1.5 and commit + need_gib <= 94.0:
            return
        if attempt % 20 == 0:
            log(f"# {now()} waiting for memory: avail={avail:.1f} GiB commit={commit:.1f} GiB need={need_gib:.1f} GiB")
        time.sleep(30)
    log(f"FAIL {now()} no memory room after 4 hours")
    sys.exit(1)


def residue(mode, h, w, mod):
    pat = rf"^fast8 {h}x{w} mode={TAG[mode]} mod={mod} residue=(\d+) "
    m = find(pat)
    if not m:
        digits = 2 * w + 1 + (1 if mode == "near" else 0)
        wait_for_room(2 ** digits / GIB + 0.3)
        args = ["fast8", str(h), str(w), mode, str(mod), str(THREADS)]
        p = subprocess.Popen([EXE] + args, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        log(f"# {now()} started pid={p.pid}: {' '.join(args)}")
        out, err = p.communicate()
        if p.returncode != 0:
            log(f"FAIL {now()} rc={p.returncode} args={args} stderr={err.strip()[-300:]!r}")
            sys.exit(1)
        log(out.strip())
        m = find(pat)
    return int(m.group(1))


def value(mode, h, w):
    """Exact value by adaptive reconstruction."""
    m = find(rf"^VALUE {mode} {h}x{w} value=(\d+) ")
    if m:
        return int(m.group(1))
    x, prod, stable, used = 0, 1, 0, []
    for q in MODS:
        r = residue(mode, h, w, q)
        x_new = x + prod * (((r - x) * pow(prod, -1, q)) % q)
        stable = stable + 1 if (used and x_new == x) else 0
        x, prod = x_new, prod * q
        used.append(q)
        if stable >= 2 and prod.bit_length() >= x.bit_length() + 16:
            log(f"VALUE {mode} {h}x{w} value={x} value_bits={x.bit_length()} product_bits={prod.bit_length()} "
                f"moduli={len(used)} unchanged_for_last={stable} finished={now()}")
            return x
    log(f"FAIL {now()} {mode} {h}x{w}: ran out of moduli")
    sys.exit(1)


def expect(label, got, want):
    if got != want:
        log(f"FAIL {now()} {label}: got {got}, expected {want}")
        sys.exit(1)
    log(f"CHECK {label}: {got} OK")


def transpose_check(mode, w):
    """Board with 11 rows and w columns (window width w) against w rows and 11 columns."""
    ref = value(mode, w, 11)
    for q in (251, 256):
        expect(f"transpose {mode} 11x{w} mod {q} against exact {w}x11", residue(mode, 11, w, q), ref % q)


def odd_mode(w):
    return "near" if w % 2 else "perfect"


def main():
    log(f"# {now()} run_base2 start exe={EXE} threads={THREADS}")
    expect("all2 11x11 against A287225(11)", value("all2", 11, 11), A287225_11)
    value("near", 11, 11)
    for w in (12, 13, 14):
        transpose_check("all2", w)
        transpose_check(odd_mode(w), w)
        value("all2", w, w)
        value(odd_mode(w), w, w)
    log(f"MILESTONE {now()} n<=14 finished")
    transpose_check("all2", 15)
    transpose_check("near", 15)
    value("all2", 15, 15)
    value("near", 15, 15)
    log(f"MILESTONE {now()} n=15 finished")
    transpose_check("all2", 16)
    transpose_check("perfect", 16)
    value("perfect", 16, 16)
    value("all2", 16, 16)
    log(f"ALLDONE {now()}")


if __name__ == "__main__":
    main()
