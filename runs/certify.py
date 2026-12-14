"""Certify that every reported matching / domination count is exact.

A count X is known only through residues X mod q for pairwise coprime moduli q.  The Chinese remainder
theorem gives X mod P (P = product of the moduli); this equals X as soon as P exceeds a PROVEN upper
bound U >= X.  This script computes such bounds with exact integer arithmetic, runs further one-byte
passes (build/km.exe fast8) wherever the residues already in the logs do not reach the bound, checks
every residue found in any log against the final value, and writes results/values.json.

Upper bounds used (K = knight graph of the board, cells in row-major order):
  matchings        M(K) <= prod over cells of (1 + number of later neighbours)            ["forward"]
                   M(K_{n x n}) <= M(K_{a x n}) * M(K_{(n-a) x n}) * M(K_{4 x n})        ["block"]
                   (a matching splits into its edges inside the top a rows, inside the other rows,
                    and across; the edges across lie in the four rows next to the cut)
  maximal matchings   <= M(K)     (every maximal matching is a matching)
  dominating sets     <= 2^(number of cells)
  perfect matchings   <= prod over the cells v of one colour of (d(v)!)^(1/d(v))          [Bregman]
  one cell unmatched  <= (m+1) * prod over the m cells of the smaller colour of (d(v)!)^(1/d(v))
                   (the unmatched cell has the larger colour; remove it and apply Bregman; degrees only drop)
Usage: python certify.py [max_n]      (default 14; run again with 15 when the 15 x 15 residues exist)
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
from math import factorial, gcd

ROOT = pathlib.Path(__file__).resolve().parent.parent
EXE = str(ROOT / "build" / "km.exe")
RUNS = ROOT / "runs"
LOG = RUNS / "cert.log"
OUT = ROOT / "results" / "values.json"
STOP = RUNS / "STOP_CERT"
THREADS = 8
GIB = 1 << 30
MODS = [256, 255, 253, 251, 247, 241, 239, 233, 229, 227, 223, 217, 211, 199, 197, 193, 191, 181, 179, 173,
        167, 163, 157, 151, 149, 139, 137, 131, 127, 113, 109, 107, 103, 101, 97, 89, 83, 79, 73, 71, 67, 61,
        59, 53, 47, 43, 41, 37, 29]
assert all(gcd(a, b) == 1 for i, a in enumerate(MODS) for b in MODS[i + 1:])
RESIDUE_LOGS = ["n10.log", "n10_extra.log", "base2.log", "u8_maximal_9x9.log", "final_km.log", "crosscheck_a.log",
                "crosscheck_b.log", "cert.log"]
COUNT_LOGS = ["validate.log", "mm_n8.log", "mm_n9.log", "mm3_n7_n8.log", "n10.log", "n10_extra.log",
              "mm_transpose.log", "final_km.log", "cert.log"]
TAG2Q = {"All": "matchings", "All2": "matchings", "Maximal": "maximal", "Dom": "dom", "Perfect": "perfect",
         "Near": "near"}
Q2MODE = {"matchings": "all2", "maximal": "maximal", "dom": "dom", "perfect": "perfect", "near": "near"}
BASE = {"matchings": 2, "maximal": 3, "dom": 3, "perfect": 2, "near": 2}
M64 = [2 ** 64, 2 ** 64 - 1]

# published OEIS data (fetched 2026-12-14) used only for comparison
PUBLISHED = {
    "matchings": [1, 1, 47, 8617, 4437215, 18283403428, 478131755555352, 65146261730656227552,
                  51516890628947512147926356, 244151636345172523021724077440553,
                  6697138334086551576618194527162685383161],
    "maximal": [1, 1, 10, 538, 94868, 59059198],
    "dom": [1, 1, 131, 29797, 13193525, 20887111133, 140629309631387, 3967227644736410265,
            449972212664372225366189],
    "maximum": [1, 1, 2, 16, 644, 10304, 65113608, 2849759680, 118928612871184, 58888109421793792],
}
SEQ = {"matchings": "A287225", "maximal": "A289200", "dom": "A287071", "maximum": "A289202"}


def now():
    return datetime.datetime.now().astimezone().isoformat(timespec="seconds")


def log(line):
    with open(LOG, "a", encoding="utf-8", newline="") as f:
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
    for attempt in range(240):
        if STOP.exists():
            log(f"STOPPED {now()} stop file found")
            sys.exit(0)
        m = MEMSTAT()
        m.dwLength = ctypes.sizeof(MEMSTAT)
        ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(m))
        avail, commit = m.ullAvailPhys / GIB, (m.ullTotalPageFile - m.ullAvailPageFile) / GIB
        if avail >= need_gib + 1.5 and commit + need_gib <= 94.0:
            return
        time.sleep(30)
    log(f"FAIL {now()} no memory room")
    sys.exit(1)


# ---------------------------------------------------------------- the graph and the bounds
def neighbours(h, w, p):
    r, c = divmod(p, w)
    out = []
    for dr, dc in ((-2, -1), (-2, 1), (-1, -2), (-1, 2), (1, -2), (1, 2), (2, -1), (2, 1)):
        rr, cc = r + dr, c + dc
        if 0 <= rr < h and 0 <= cc < w:
            out.append(rr * w + cc)
    return out


def forward_bound(h, w):
    """prod (1 + later neighbours): each matching is fixed by saying, for every cell, which later
    neighbour it is matched to, if any."""
    def one(hh, ww):
        b = 1
        for p in range(hh * ww):
            b *= 1 + sum(1 for q in neighbours(hh, ww, p) if q > p)
        return b
    return min(one(h, w), one(w, h))


def bregman_pow(h, w, side):
    """(prod over the cells v with (r+c)%2 == side of (d(v)!)^(1/d(v)))^840 as an exact integer."""
    b = 1
    for p in range(h * w):
        r, c = divmod(p, w)
        if (r + c) % 2 == side:
            d = len(neighbours(h, w, p))
            if d == 0:
                return 0
            b *= factorial(d) ** (840 // d)
    return b


# ---------------------------------------------------------------- residues
def load_residues():
    store = {}
    clash = []
    for name in RESIDUE_LOGS:
        p = RUNS / name
        if not p.exists():
            continue
        for line in open(p, encoding="utf-8"):
            m = re.match(r"^(?:pass8|fast8) (\d+)x(\d+) mode=(\w+) mod=(\d+) residue=(\d+) ", line)
            if m:
                h, w, tag, q, r = int(m[1]), int(m[2]), m[3], int(m[4]), int(m[5])
                key = (TAG2Q[tag], h, w)
                d = store.setdefault(key, {})
                if q in d and d[q] != r:
                    clash.append((key, q, d[q], r, name))
                d[q] = r
    if clash:
        log(f"FAIL {now()} conflicting residues: {clash}")
        sys.exit(1)
    return store


def load_counts():
    """Exact two-pass results: (quantity, h, w) -> (residue mod 2^64, residue mod 2^64-1)."""
    store = {}
    for name in COUNT_LOGS:
        p = RUNS / name
        if not p.exists():
            continue
        for line in open(p, encoding="utf-8"):
            m = re.match(r"^count (\d+)x(\d+) mode=(\w+) value=(\d+) res_mod_2\^64=(\d+) res_mod_2\^64-1=(\d+) ", line)
            if m:
                key = (TAG2Q[m[3]], int(m[1]), int(m[2]))
                val = (int(m[5]), int(m[6]))
                if key in store and store[key] != val:
                    log(f"FAIL {now()} conflicting 64-bit results for {key} in {name}")
                    sys.exit(1)
                store[key] = val
    return store


def run_pass(quantity, h, w, q):
    digits = 2 * w + 1 + (1 if quantity == "near" else 0)
    wait_for_room(BASE[quantity] ** digits / GIB + 0.3)
    args = ["fast8", str(h), str(w), Q2MODE[quantity], str(q), str(THREADS)]
    p = subprocess.run([EXE] + args, capture_output=True, text=True)
    if p.returncode != 0:
        log(f"FAIL {now()} rc={p.returncode} args={args} stderr={p.stderr.strip()[-300:]!r}")
        sys.exit(1)
    log(p.stdout.strip())
    return int(re.search(r"residue=(\d+)", p.stdout)[1])


def crt(pairs):
    x, m = 0, 1
    for q, r in pairs:
        x += m * (((r - x) * pow(m, -1, q)) % q)
        m *= q
    return x, m


RES = {}
CNT = {}
CERT = {}


def certified(quantity, h, w, exceeds, bound_name, bound_bits):
    """Exact value of `quantity` on the h x w board; `exceeds(P)` must hold for the modulus product."""
    key = (quantity, h, w)
    if key in CERT:
        return CERT[key]["value"]
    have = RES.setdefault(key, {})
    used = []
    prod = 1
    for q in MODS:
        if exceeds(prod):
            break
        if q not in have:
            have[q] = run_pass(quantity, h, w, q)
        used.append(q)
        prod *= q
    if not exceeds(prod):
        log(f"FAIL {now()} {key}: all moduli used, product {prod.bit_length()} bits still below the bound")
        sys.exit(1)
    value, _ = crt([(q, have[q]) for q in used])
    extra = [q for q in sorted(have, reverse=True) if q not in used]
    bad = [q for q in have if value % q != have[q]]
    pair = CNT.get(key)
    if pair is not None and (value % M64[0] != pair[0] or value % M64[1] != pair[1]):
        bad.append("64-bit pair")
    if bad:
        log(f"FAIL {now()} {key}: value {value} disagrees with residues {bad}")
        sys.exit(1)
    CERT[key] = {"quantity": quantity, "rows": h, "cols": w, "value": value, "moduli": used,
                 "residues": [have[q] for q in used], "product_bits": prod.bit_length(),
                 "value_bits": value.bit_length(), "bound": bound_name, "bound_bits": bound_bits,
                 "further_consistent_moduli": extra, "agrees_with_64bit_pair": pair is not None}
    log(f"CERT {quantity} {h}x{w} value={value} moduli={len(used)} product_bits={prod.bit_length()} "
        f"bound={bound_name} bound_bits={bound_bits} further_consistent_moduli={len(extra)} "
        f"pair={'yes' if pair is not None else 'no'}")
    return value


def certified_pair(quantity, h, w, bound, bound_name):
    """Value from the two 64-bit passes alone (moduli 2^64 and 2^64-1), exact when below their product."""
    key = (quantity, h, w)
    if key in CERT:
        return CERT[key]["value"]
    pair = CNT.get(key)
    if pair is None:
        log(f"FAIL {now()} {key}: no 64-bit result in the logs")
        sys.exit(1)
    value, prod = crt([(M64[0], pair[0]), (M64[1], pair[1])])
    if not prod > bound:
        log(f"FAIL {now()} {key}: 2^64(2^64-1) does not exceed the bound")
        sys.exit(1)
    have = RES.get(key, {})
    bad = [q for q in have if value % q != have[q]]
    if bad:
        log(f"FAIL {now()} {key}: 64-bit value disagrees with one-byte residues {bad}")
        sys.exit(1)
    CERT[key] = {"quantity": quantity, "rows": h, "cols": w, "value": value, "moduli": ["2^64", "2^64-1"],
                 "residues": list(pair), "product_bits": prod.bit_length(), "value_bits": value.bit_length(),
                 "bound": bound_name, "bound_bits": bound.bit_length(),
                 "further_consistent_moduli": sorted(have, reverse=True), "agrees_with_64bit_pair": True}
    log(f"CERT {quantity} {h}x{w} value={value} moduli=2^64,2^64-1 bound={bound_name} "
        f"bound_bits={bound.bit_length()} further_consistent_moduli={len(have)}")
    return value


def matchings(h, w):
    """M(K_{h x w}), certified; the window of the DP has the width of the second argument."""
    fb = forward_bound(h, w)
    total = 1
    for q in MODS:
        total *= q
    if total > fb:
        return certified("matchings", h, w, lambda p: p > fb, "forward", fb.bit_length())
    assert h == w, "block bound is set up for square boards"
    a = h // 2
    block = matchings(h, a) * matchings(h, h - a) * matchings(h, 4)
    return certified("matchings", h, w, lambda p: p > block, f"block {a}+{h - a} rows", block.bit_length())


def main():
    max_n = int(sys.argv[1]) if len(sys.argv) > 1 else 14
    RES.update(load_residues())
    CNT.update(load_counts())
    log(f"# {now()} certify start max_n={max_n} exe={EXE} residue sets={len(RES)} 64-bit results={len(CNT)}")
    rows = []

    def record(seq_key, n, value, key):
        pub = PUBLISHED[seq_key]
        status = "published" if n <= len(pub) else "new"
        if n <= len(pub) and pub[n - 1] != value:
            log(f"FAIL {now()} {seq_key} n={n}: {value} differs from the published {pub[n - 1]}")
            sys.exit(1)
        c = dict(CERT[key])
        c["value"] = str(value)
        rows.append({"sequence": SEQ[seq_key], "n": n, "status": status, **c})

    # matchings, all n (needed as bounds for the maximal matchings too)
    for n in range(3, max_n + 1):
        record("matchings", n, matchings(n, n), ("matchings", n, n))
    # maximal matchings
    for n in range(3, min(max_n, 10) + 1):
        bound = CERT[("matchings", n, n)]["value"]
        if n <= 9:
            v = certified_pair("maximal", n, n, bound, "matchings of the same board")
        else:
            v = certified("maximal", n, n, lambda p, b=bound: p > b, "matchings of the same board",
                          bound.bit_length())
        record("maximal", n, v, ("maximal", n, n))
    # dominating sets
    for n in range(3, min(max_n, 10) + 1):
        bound = 2 ** (n * n)
        if n <= 9:
            v = certified_pair("dom", n, n, bound, "2^cells")
        else:
            v = certified("dom", n, n, lambda p, b=bound: p > b, "2^cells", bound.bit_length())
        record("dom", n, v, ("dom", n, n))
    # maximum matchings: perfect (n even) or one cell unmatched (n odd), n >= 4
    for n in range(4, max_n + 1):
        if n % 2 == 0:
            b = min(bregman_pow(n, n, 0), bregman_pow(n, n, 1))
            v = certified("perfect", n, n, lambda p, b=b: p ** 840 > b, "Bregman", (b.bit_length() - 1) // 840 + 1)
            record("maximum", n, v, ("perfect", n, n))
        else:
            minority = 1  # cells with (r+c) odd: (n*n-1)/2 of them
            m = (n * n - 1) // 2
            b = (m + 1) ** 840 * bregman_pow(n, n, minority)
            v = certified("near", n, n, lambda p, b=b: p ** 840 > b, "Bregman, one cell removed",
                          (b.bit_length() - 1) // 840 + 1)
            record("maximum", n, v, ("near", n, n))
    OUT.parent.mkdir(exist_ok=True)
    tmp = OUT.with_suffix(".tmp")
    with open(tmp, "w", encoding="utf-8", newline="") as f:
        json.dump({"written": now(), "max_n": max_n, "moduli_order": MODS, "values": rows,
                   "all_certified_boards": [{**v, "value": str(v["value"])} for v in CERT.values()]}, f, indent=1)
        f.flush()
        os.fsync(f.fileno())
    os.replace(tmp, OUT)
    log(f"CERTDONE {now()} max_n={max_n} rows={len(rows)} new={sum(1 for r in rows if r['status'] == 'new')}")


if __name__ == "__main__":
    main()
