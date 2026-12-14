import subprocess, re
M = 4611686018427387847
ok = bad = skipped = 0
for line in open('F:/git/bussiness-test/indep/pm/brute_log.txt'):
    m = re.match(r'(\d+) (\d+) a=(\d+) b=(\d+) maxsize=(\d+)', line)
    if not m: continue
    R, C, a, b, ms = [int(x) for x in m.groups()]
    D = R*C - 2*ms
    if D > 1:
        skipped += 1; continue
    for (r, c) in {(R, C), (C, R)}:
        out = subprocess.run(['F:/git/bussiness-test/indep/pm/dense_b.exe', str(r), str(c), str(D), str(M)], capture_output=True, text=True).stdout
        mm = re.search(r'res_f0=(\d+) res_f1=(\d+)', out)
        got = int(mm.group(2)) if D == 1 else int(mm.group(1))
        if got == b % M: ok += 1
        else: bad += 1; print('MISMATCH', r, c, D, b, got)
print('dense_b vs brute: OK', ok, 'BAD', bad, '(boards with deficiency>1 skipped:', skipped, ')')
