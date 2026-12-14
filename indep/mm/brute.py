#!/usr/bin/env python3
# Brute-force enumerator of maximal matchings of the n X n knight graph (definition based).
# Enumerates edge by edge (include / exclude), prunes as soon as a vertex becomes final (no later
# incident edge) and is unmatched while an already-final unmatched neighbour exists.
# At every leaf the definition is re-checked explicitly: matching is maximal iff no edge has both
# endpoints unmatched (equivalently: no edge can be added).
import sys

def build(n):
    cells = [(r, c) for r in range(n) for c in range(n)]
    idx = {rc: i for i, rc in enumerate(cells)}
    edges = []
    for (r, c) in cells:
        for dr, dc in ((1, 2), (2, 1), (1, -2), (2, -1)):
            r2, c2 = r + dr, c + dc
            if 0 <= r2 < n and 0 <= c2 < n:
                a, b = idx[(r, c)], idx[(r2, c2)]
                edges.append((min(a, b), max(a, b)))
    edges = sorted(set(edges))
    return n * n, edges

def count(n, verify_leaf=True):
    V, edges = build(n)
    E = len(edges)
    nbr = [[] for _ in range(V)]
    for a, b in edges:
        nbr[a].append(b)
        nbr[b].append(a)
    last = [-1] * V
    for k, (a, b) in enumerate(edges):
        last[a] = k
        last[b] = k
    finals_at = [[] for _ in range(E)]
    for v in range(V):
        if last[v] >= 0:
            finals_at[last[v]].append(v)
    # isolated vertices (last == -1) have no edges: irrelevant for maximality
    matched = [False] * V
    final = [False] * V
    sys.setrecursionlimit(10000)
    total = 0

    def finalize(k):
        # returns list of newly finalised vertices, or None on violation
        newly = []
        ok = True
        for v in finals_at[k]:
            final[v] = True
            newly.append(v)
        for v in newly:
            if not matched[v]:
                for x in nbr[v]:
                    if final[x] and not matched[x]:
                        ok = False
        return newly, ok

    def rec(k):
        nonlocal total
        if k == E:
            if verify_leaf:
                for a, b in edges:
                    assert matched[a] or matched[b], "non-maximal leaf"
            total += 1
            return
        a, b = edges[k]
        # option 1: exclude edge k
        newly, ok = finalize(k)
        if ok:
            rec(k + 1)
        for v in newly:
            final[v] = False
        # option 2: include edge k
        if not matched[a] and not matched[b]:
            matched[a] = matched[b] = True
            newly, ok = finalize(k)
            if ok:
                rec(k + 1)
            for v in newly:
                final[v] = False
            matched[a] = matched[b] = False

    rec(0)
    return total

if __name__ == "__main__":
    for n in range(1, int(sys.argv[1]) + 1):
        print("n=%d a(n)=%d" % (n, count(n)), flush=True)
