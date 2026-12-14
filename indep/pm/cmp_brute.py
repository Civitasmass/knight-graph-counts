import subprocess, re, sys
MODS = [4611686018427387847, 4611686018427387787]  # checked prime-ness separately; any modulus works for additions
def run(exe, *args):
    out = subprocess.run([exe] + [str(a) for a in args], capture_output=True, text=True).stdout
    return out
ok = 0
bad = 0
for line in open('F:/git/bussiness-test/indep/pm/brute_log.txt'):
    m = re.match(r'(\d+) (\d+) a=(\d+) b=(\d+) maxsize=(\d+)', line)
    if not m:
        continue
    R, C, a = int(m.group(1)), int(m.group(2)), int(m.group(3))
    for (r, c) in {(R, C), (C, R)}:
        o = run('F:/git/bussiness-test/indep/pm/dense_exact.exe', r, c)
        mm = re.search(r'a=(\d+)', o)
        gotB = int(mm.group(1))
        o2 = run('F:/git/bussiness-test/indep/pm/dense_mod.exe', r, c, MODS[0])
        gotA = int(re.search(r'result=(\d+)', o2).group(1))
        good = (gotB == a) and (gotA == a % MODS[0])
        if good:
            ok += 1
        else:
            bad += 1
            print('MISMATCH', r, c, a, gotB, gotA)
print('boards-orientations OK', ok, 'BAD', bad)
