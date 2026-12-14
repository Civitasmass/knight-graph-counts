import sys, re, glob
# usage: crt_b.py n K : reconstruct b(n) from first K moduli (ascending), check the rest
n = int(sys.argv[1]); K = int(sys.argv[2])
res = []
for f in sorted(glob.glob('F:/git/bussiness-test/indep/pm/logDB_n%d_m*.txt' % n)):
    for line in open(f):
        m = re.search(r'D=(\d+) M=(\d+) res_f0=(\d+) res_f1=(\d+) other_nonzero=(\d+)', line)
        if m:
            D = int(m.group(1)); assert int(m.group(5)) == 0
            r = int(m.group(4)) if D == 1 else int(m.group(3))
            if D == 1: assert int(m.group(3)) == 0
            res.append((int(m.group(2)), r))
res = sorted(set(res))
use = res[:K]; chk = res[K:]
x, M = 0, 1
for (m, r) in use:
    t = ((r - x) * pow(M, -1, m)) % m
    x += M * t; M *= m
print('b(%d) =' % n, x, ' bits', x.bit_length(), 'of', M.bit_length(), 'checks:', ['OK' if x % m == r else 'FAIL' for (m, r) in chk])
