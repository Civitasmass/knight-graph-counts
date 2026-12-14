import re, glob
D = 'F:/git/bussiness-test/indep/pm/'
pubA = [1, 1, 47, 8617, 4437215, 18283403428, 478131755555352, 65146261730656227552,
        51516890628947512147926356, 244151636345172523021724077440553,
        6697138334086551576618194527162685383161]
pubB = [1, 1, 2, 16, 644, 10304, 65113608, 2849759680, 118928612871184, 58888109421793792]

def crt(pairs):
    x, M = 0, 1
    for (m, r) in pairs:
        t = ((r - x) * pow(M, -1, m)) % m
        x += M * t; M *= m
    return x, M

# ---- a(n): implementation B (exact u256)
aB = {}
for f in [D + 'logB_n1_10.txt', D + 'logB_n11.txt', D + 'logB_n12.txt']:
    for line in open(f):
        m = re.search(r'R=(\d+) C=(\d+) a=(\d+)', line)
        if m: aB[int(m.group(1))] = int(m.group(3))
# ---- a(n): implementation A (mod, CRT of the first K ascending moduli, K=4 for n>=12, 3 for n=11; others are checks)
aA = {}
aA_checks = {}
for n in (11, 12, 13):
    res = []
    for f in glob.glob(D + 'logA_n%d_m*.txt' % n):
        for line in open(f):
            m = re.search(r'R=(\d+) C=(\d+) M=(\d+) result=(\d+) other_nonzero=0', line)
            if m: res.append((int(m.group(3)), int(m.group(4))))
    res = sorted(set(res))
    K = 3 if n == 11 else 4
    x, M = crt(res[:K])
    aA[n] = x
    aA_checks[n] = [x % m == r for (m, r) in res[K:]]
# ---- a(n): implementation BM (shift-based modular) residues at n=13 vs A residues
bm_ok = []
for f in glob.glob(D + 'logBM_n13_m*.txt'):
    for line in open(f):
        m = re.search(r'M=(\d+) result=(\d+)', line)
        if m: bm_ok.append(aA[13] % int(m.group(1)) == int(m.group(2)))
print('a(n) table: published | impl B exact (u256) | impl A (mod+CRT)')
allok = True
for n in range(1, 14):
    pub = pubA[n - 1] if n <= 11 else None
    b = aB.get(n); a = aA.get(n)
    flags = []
    if pub is not None and b is not None: flags.append('B==pub' if b == pub else 'B!=pub')
    if pub is not None and a is not None: flags.append('A==pub' if a == pub else 'A!=pub')
    if a is not None and b is not None: flags.append('A==B' if a == b else 'A!=B')
    print(n, b if b is not None else a, flags)
    if any('!=' in f for f in flags): allok = False
print('A modulus checks (CRT residual moduli):', aA_checks)
print('BM (shift-based modular) residue checks at n=13:', bm_ok)
# ---- b(n)
bS_un = {}
for line in open(D + 'logS_unpruned_n1_10.txt'):
    m = re.search(r'R=(\d+) C=\d+ D=255 uncovered=(\d+) maxsize=(\d+) b=(\d+)', line)
    if m: bS_un[int(m.group(1))] = (int(m.group(3)), int(m.group(4)))
try:
    for line in open(D + 'logS_unpruned_n11.txt'):
        m = re.search(r'R=(\d+) C=\d+ D=255 uncovered=(\d+) maxsize=(\d+) b=(\d+)', line)
        if m: bS_un[int(m.group(1))] = (int(m.group(3)), int(m.group(4)))
except FileNotFoundError:
    pass
bS_pr = {}
for line in open(D + 'logS_pruned_n3_13.txt'):
    m = re.search(r'R=(\d+) C=\d+ D=\d+ uncovered=(\d+) maxsize=(\d+) b=(\d+)', line)
    if m: bS_pr[int(m.group(1))] = (int(m.group(3)), int(m.group(4)))
bDB = {}
bDB_chk = {}
for n in range(3, 14):
    res = []
    for f in glob.glob(D + 'logDB_n%d_m*.txt' % n):
        for line in open(f):
            m = re.search(r'D=(\d+) M=(\d+) res_f0=(\d+) res_f1=(\d+) other_nonzero=0', line)
            if m:
                dd = int(m.group(1))
                res.append((int(m.group(2)), int(m.group(4)) if dd == 1 else int(m.group(3))))
    res = sorted(set(res))
    x, M = crt(res[:2])
    bDB[n] = x
    bDB_chk[n] = [x % m == r for (m, r) in res[2:]]
print()
print('b(n) table: published | unpruned max-plus DP (size,b) | pruned sparse DP | dense_b (CRT)')
for n in range(1, 14):
    pub = pubB[n - 1] if n <= 10 else None
    u = bS_un.get(n); p = bS_pr.get(n); d = bDB.get(n)
    vals = [v for v in (u[1] if u else None, p[1] if p else None, d) if v is not None]
    agree = len(set(vals)) == 1
    pubflag = '' if pub is None else ('==pub' if pub in vals and all(v == pub for v in vals) else '!=pub')
    print(n, vals[0] if vals else None, 'maxsize', (u or p or (None,))[0], 'sources', len(vals), 'agree' if agree else 'DISAGREE', pubflag)
    if not agree or pubflag == '!=pub': allok = False
print('dense_b extra-modulus checks:', {n: v for n, v in bDB_chk.items() if v})
print('ALL OK' if allok else 'PROBLEM')
