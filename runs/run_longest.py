"""Longest cycles of the N x N knight graph for odd N: sum over every majority-colour cell v of the
number of Hamiltonian cycles of the board without v.  Every cell is run separately (not just one per
symmetry class) so that the 8 mirror images of a cell cross-check each other.

Usage: python run_longest.py N [WORKERS]
Appends raw result lines to runs/a301649_n<N>.log and writes runs/a301649_n<N>.json.
"""
import concurrent.futures as cf
import datetime
import json
import os
import pathlib
import re
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
EXE = str(ROOT / "build" / "hc.exe")
N = int(sys.argv[1]) if len(sys.argv) > 1 else 7
WORKERS = int(sys.argv[2]) if len(sys.argv) > 2 else 6
LOG = ROOT / "runs" / f"a301649_n{N}.log"
OUT = ROOT / "runs" / f"a301649_n{N}.json"
BELOW_NORMAL = 0x4000


def now():
    return datetime.datetime.now().astimezone().isoformat(timespec="seconds")


def run(cell):
    r, c = cell
    t = time.time()
    p = subprocess.run([EXE, "dp", str(N), str(N), f"{r},{c}"], capture_output=True, text=True,
                       creationflags=BELOW_NORMAL)
    return cell, p.returncode, p.stdout.strip(), p.stderr.strip()[-300:], time.time() - t


def orbit_rep(r, c):
    m = N - 1
    return min([(r, c), (c, r), (m - r, c), (r, m - c), (m - r, m - c), (c, m - r), (m - c, r), (m - c, m - r)])


def main():
    assert N % 2 == 1, "odd N only"
    cells = [(r, c) for r in range(N) for c in range(N) if (r + c) % 2 == 0]
    counts = {}
    failed = []
    with open(LOG, "a", encoding="utf-8", newline="") as f:
        def log(s):
            f.write(s + "\n")
            f.flush()
            os.fsync(f.fileno())
            print(s, flush=True)

        log(f"# start {now()} N={N} workers={WORKERS} cells={len(cells)} exe={EXE}")
        with cf.ThreadPoolExecutor(WORKERS) as ex:
            futs = [ex.submit(run, cell) for cell in cells]
            for fut in cf.as_completed(futs):
                cell, rc, out, err, secs = fut.result()
                m = re.search(r"count=(\d+)", out)
                if rc != 0 or not m:
                    failed.append(cell)
                    log(f"FAILED cell={cell} rc={rc} out={out!r} err={err!r}")
                    continue
                counts[cell] = int(m.group(1))
                log(f"{out} wall={secs:.1f}")
        orbits = {}
        for cell, v in counts.items():
            orbits.setdefault(orbit_rep(*cell), []).append((cell, v))
        consistent = True
        for rep in sorted(orbits):
            vals = sorted(set(v for _, v in orbits[rep]))
            ok = len(vals) == 1
            consistent &= ok
            log(f"orbit rep={rep} size={len(orbits[rep])} values={vals} {'OK' if ok else 'INCONSISTENT'}")
        total = sum(counts.values())
        log(f"# end {now()} N={N} cells_done={len(counts)} failed={failed} symmetric_images_agree={consistent} "
            f"SUM={total}")
        tmp = OUT.with_suffix(".tmp")
        with open(tmp, "w", encoding="utf-8", newline="") as g:
            json.dump({"N": N, "finished": now(), "failed": [list(x) for x in failed],
                       "symmetric_images_agree": consistent, "sum": str(total),
                       "counts": {f"{r},{c}": str(v) for (r, c), v in sorted(counts.items())}}, g, indent=1)
            g.flush()
            os.fsync(g.fileno())
        os.replace(tmp, OUT)


if __name__ == "__main__":
    main()
