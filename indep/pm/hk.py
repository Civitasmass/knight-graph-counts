"""Maximum matching size of the n x n knight graph via Hopcroft-Karp (the graph is bipartite:
colour = (r+c) mod 2).  Upper bound floor(n^2/2) is trivial (a matching covers 2 vertices per edge);
HK gives the exact maximum, so this is an independent determination of the maximum matching size."""
import sys
from collections import deque

def knight_graph(n):
    adj = {}
    for r in range(n):
        for c in range(n):
            nb = []
            for dr, dc in ((1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1)):
                rr, cc = r + dr, c + dc
                if 0 <= rr < n and 0 <= cc < n:
                    nb.append((rr, cc))
            adj[(r, c)] = nb
    return adj

def hopcroft_karp(left, adj):
    INF = 1 << 30
    pair_u = {u: None for u in left}
    pair_v = {}
    dist = {}

    def bfs():
        q = deque()
        for u in left:
            if pair_u[u] is None:
                dist[u] = 0
                q.append(u)
            else:
                dist[u] = INF
        found = False
        while q:
            u = q.popleft()
            for v in adj[u]:
                w = pair_v.get(v)
                if w is None:
                    found = True
                elif dist[w] == INF:
                    dist[w] = dist[u] + 1
                    q.append(w)
        return found

    def dfs(u):
        for v in adj[u]:
            w = pair_v.get(v)
            if w is None or (dist[w] == dist[u] + 1 and dfs(w)):
                pair_u[u] = v
                pair_v[v] = u
                return True
        dist[u] = INF
        return False

    sys.setrecursionlimit(100000)
    size = 0
    while bfs():
        for u in left:
            if pair_u[u] is None and dfs(u):
                size += 1
    return size, pair_u

if __name__ == '__main__':
    for n in range(1, 31):
        adj = knight_graph(n)
        left = [v for v in adj if (v[0] + v[1]) % 2 == 0]
        size, pu = hopcroft_karp(left, adj)
        # verify the matching found is valid
        used = set()
        edges = 0
        for u, v in pu.items():
            if v is None:
                continue
            assert v in adj[u]
            assert u not in used and v not in used
            used.add(u); used.add(v)
            edges += 1
        assert edges == size
        print('n=%d vertices=%d HK_max_matching=%d floor(n^2/2)=%d %s' % (n, n * n, size, n * n // 2, 'EQUAL' if size == n * n // 2 else 'DIFFERENT'))
