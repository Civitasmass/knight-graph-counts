"""Checks added after the pre-publication audit, run strictly one at a time with a memory guard.

1. The independent agents' programs (indep/pm, unchanged) on 14 x 14: matchings and perfect matchings
   modulo a 62-bit prime, compared with the certified values.
2. The plain block-by-block pass of km.exe (not the chunked one) for one modulus at full size:
   15 x 15 (matchings; matchings missing one cell) and 10 x 10 (maximal matchings; dominating sets).
3. The chunked pass with another chunk size (5 digits) at 10 x 10, and the residues that so far existed
   only from an intermediate build (10 x 10 "all" mod 256; ten moduli of 9 x 9 maximal matchings).

Every program line goes to runs/postaudit.log; residue lines of km.exe also to runs/crosscheck_a.log so that
certify.py checks them against the certified values.  The last line starts with POSTAUDIT_DONE or FAIL.
Stop: create runs/STOP_POST.  This script prints nothing.
"""
import ctypes
import datetime
import json
import os
import pathlib
import re
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
LOG = ROOT / "runs" / "postaudit.log"
XLOG = ROOT / "runs" / "crosscheck_a.log"
STOP = ROOT / "runs" / "STOP_POST"
KM = str(ROOT / "build" / "km.exe")
P62 = 4611686018427387847  # first modulus of indep/pm/primes.txt
GIB = 1 << 30
vals = json.load(open(ROOT / "results" / "values.json", encoding="utf-8"))


def value(seq, n):
    for r in vals["values"]:
        if r["sequence"] == seq and r["n"] == n:
            return int(r["value"])
    raise KeyError((seq, n))


def now():
    return datetime.datetime.now().astimezone().isoformat(timespec="seconds")


def log(line, path=LOG):
    with open(path, "a", encoding="utf-8", newline="") as f:
        f.write(line + "\n")
        f.flush()
        os.fsync(f.fileno())


class MEMSTAT(ctypes.Structure):
    _fields_ = [("dwLength", ctypes.c_ulong), ("dwMemoryLoad", ctypes.c_ulong),
                ("ullTotalPhys", ctypes.c_ulonglong), ("ullAvailPhys", ctypes.c_ulonglong),
                ("ullTotalPageFile", ctypes.c_ulonglong), ("ullAvailPageFile", ctypes.c_ulonglong),
                ("ullTotalVirtual", ctypes.c_ulonglong), ("ullAvailVirtual", ctypes.c_ulonglong),
                ("ullAvailExtendedVirtual", ctypes.c_ulonglong)]


def wait_for_room(need_gib):
    """Start only if the job leaves at least 8 GiB of physical memory free."""
    for attempt in range(360):
        if STOP.exists():
            log(f"STOPPED {now()} stop file found")
            sys.exit(0)
        m = MEMSTAT()
        m.dwLength = ctypes.sizeof(MEMSTAT)
        ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(m))
        avail, commit = m.ullAvailPhys / GIB, (m.ullTotalPageFile - m.ullAvailPageFile) / GIB
        if avail >= need_gib + 8.0 and commit + need_gib <= 90.0:
            return
        if attempt % 10 == 0:
            log(f"# {now()} waiting for memory: avail={avail:.1f} GiB commit={commit:.1f} GiB need={need_gib:.1f} GiB")
        time.sleep(30)
    log(f"FAIL {now()} no memory room after 3 hours")
    sys.exit(1)


def run(cmd, need_gib):
    wait_for_room(need_gib)
    t = time.time()
    p = subprocess.run(cmd, capture_output=True, text=True, creationflags=0x4000)
    out = p.stdout.strip()
    if p.returncode != 0 or not out:
        log(f"FAIL {now()} rc={p.returncode} cmd={cmd[1:]} stderr={p.stderr.strip()[-200:]!r}")
        sys.exit(1)
    log(f"{out}   [wall {time.time() - t:.0f}s]")
    return out


def expect(label, got, want):
    if got != want:
        log(f"FAIL {now()} {label}: got {got}, expected {want}")
        sys.exit(1)
    log(f"CHECK {label}: {got} OK")


def km(kind, h, w, mode, mod, need_gib, kc=None):
    args = [KM, kind, str(h), str(w), mode, str(mod), "8"] + ([str(kc)] if kc else [])
    out = run(args, need_gib)
    log(out, XLOG)
    return int(re.search(r"residue=(\d+)", out)[1])


def main():
    log(f"# {now()} run_postaudit start")
    # 1. independent programs, unchanged, beyond the size their memory cap had allowed
    out = run([str(ROOT / "indep" / "pm" / "dense_mod.exe"), "14", "14", str(P62)], 4.3)
    expect("independent dense_mod.rs, matchings 14x14 mod 62-bit prime",
           int(re.search(r"result=(\d+)", out)[1]), value("A287225", 14) % P62)
    out = run([str(ROOT / "indep" / "pm" / "dense_b.exe"), "14", "14", "0", str(P62)], 4.3)
    expect("independent dense_b.rs, perfect matchings 14x14 mod 62-bit prime",
           int(re.search(r"res_f0=(\d+)", out)[1]), value("A289202", 14) % P62)
    # 2. plain pass at full size
    expect("plain pass, matchings missing one cell 15x15 mod 251", km("pass8", 15, 15, "near", 251, 4.3),
           value("A289202", 15) % 251)
    expect("plain pass, matchings 15x15 mod 251", km("pass8", 15, 15, "all2", 251, 2.1), value("A287225", 15) % 251)
    # 3a. residues that existed only from an intermediate build
    for q in (256, 255, 253, 251, 247, 241, 239, 233, 229, 227):
        expect(f"km chunked pass, maximal matchings 9x9 mod {q}", km("fast8", 9, 9, "maximal", q, 1.2),
               value("A289200", 9) % q)
    expect("km chunked pass, all matchings (base 3) 10x10 mod 256", km("fast8", 10, 10, "all", 256, 10.5),
           value("A287225", 10) % 256)
    # 3b. another chunk size, then the plain pass, at 10 x 10
    expect("chunked pass with 5-digit chunks, maximal matchings 10x10 mod 251",
           km("fast8", 10, 10, "maximal", 251, 10.5, kc=5), value("A289200", 10) % 251)
    expect("chunked pass with 5-digit chunks, dominating sets 10x10 mod 251",
           km("fast8", 10, 10, "dom", 251, 10.5, kc=5), value("A287071", 10) % 251)
    expect("plain pass, maximal matchings 10x10 mod 251", km("pass8", 10, 10, "maximal", 251, 10.5),
           value("A289200", 10) % 251)
    expect("plain pass, dominating sets 10x10 mod 251", km("pass8", 10, 10, "dom", 251, 10.5),
           value("A287071", 10) % 251)
    log(f"POSTAUDIT_DONE {now()}")


if __name__ == "__main__":
    main()
