import sys, re, glob
# usage: crt.py n K   : reconstruct a(n) from first K moduli, verify against the remaining ones
n = int(sys.argv[1]); K = int(sys.argv[2])
res = []
for f in sorted(glob.glob('F:/git/bussiness-test/indep/pm/logA_n%d_m*.txt' % n)):
    for line in open(f):
        m = re.search(r'R=(\d+) C=(\d+) M=(\d+) result=(\d+) other_nonzero=(\d+)', line)
        if m:
            assert int(m.group(1)) == n and int(m.group(2)) == n and int(m.group(5)) == 0
            res.append((int(m.group(3)), int(m.group(4))))
res = sorted(set(res))
print('moduli available', len(res))
use = res[:K]; chk = res[K:]
x, M = 0, 1
for (m, r) in use:
    # solve x' = x + M*t with x' = r mod m
    t = ((r - x) * pow(M, -1, m)) % m
    x += M * t
    M *= m
print('a(%d) =' % n, x)
print('bits', x.bit_length(), 'modulus product bits', M.bit_length())
for (m, r) in chk:
    print('check modulus', m, 'OK' if x % m == r else 'FAIL')
