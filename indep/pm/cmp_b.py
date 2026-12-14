import subprocess, re
ok = bad = 0
for line in open('F:/git/bussiness-test/indep/pm/brute_log.txt'):
    m = re.match(r'(\d+) (\d+) a=(\d+) b=(\d+) maxsize=(\d+)', line)
    if not m: continue
    R, C, a, b, ms = [int(x) for x in m.groups()]
    for (r, c) in {(R, C), (C, R)}:
        for D in (255, r*c - 2*ms):
            out = subprocess.run(['F:/git/bussiness-test/indep/pm/sparse_max.exe', str(r), str(c), str(D)], capture_output=True, text=True).stdout
            mm = re.search(r'maxsize=(\d+) b=(\d+)', out)
            if mm and int(mm.group(1)) == ms and int(mm.group(2)) == b:
                ok += 1
            else:
                bad += 1; print('MISMATCH', r, c, D, b, ms, out)
print('b-checks OK', ok, 'BAD', bad)
