// DP B: count maximal matchings of the R x C knight graph with a DIFFERENT state formulation than dp_a.rs.
// Row-major cell order; each window cell has a 2-bit state:
//   0 = M : matched (or already finalised / irrelevant)
//   1 = U : currently unmatched (may still be matched by a later neighbour)
//   2 = F : unmatched but FORCED to be matched later (an adjacent vertex was finalised unmatched)
// Processing cell i: either i stays U, or i is matched to an earlier neighbour u in state U or F (u -> M).
// After that, every cell j whose last neighbour index lastnb(j) == i is finalised (ascending j):
//   state F  -> reject (it can never be matched any more);
//   state U  -> j is unmatched for good: every neighbour of j in the window that is U becomes F;
//   then slot j becomes 0.
// Maximality <=> no edge has both endpoints finally unmatched.  Counts: unsigned __int128.
// usage: dp_b R [C]
#include <bits/stdc++.h>
using namespace std;
typedef unsigned long long u64;
typedef unsigned __int128 u128;

static inline u64 mix(u64 x) {
    x += 0x9E3779B97F4A7C15ULL;
    x = (x ^ (x >> 30)) * 0xBF58476D1CE4E5B9ULL;
    x = (x ^ (x >> 27)) * 0x94D049BB133111EBULL;
    return x ^ (x >> 31);
}
static const u64 EMPTY = ~0ULL;

struct Table {
    vector<u64> keys;
    vector<u128> vals;
    u64 mask;
    size_t cnt;
    explicit Table(size_t cap) {
        size_t c = 16;
        while (c < cap) c <<= 1;
        keys.assign(c, EMPTY);
        vals.assign(c, 0);
        mask = c - 1;
        cnt = 0;
    }
    void add(u64 k, u128 v) {
        if ((cnt + 1) * 10 > (mask + 1) * 7) grow();
        u64 h = mix(k) & mask;
        while (true) {
            if (keys[h] == EMPTY) { keys[h] = k; vals[h] = v; cnt++; return; }
            if (keys[h] == k) {
                u128 s = vals[h] + v;
                if (s < v) { fprintf(stderr, "u128 overflow\n"); exit(2); }
                vals[h] = s;
                return;
            }
            h = (h + 1) & mask;
        }
    }
    void grow() {
        Table t((mask + 1) * 2);
        for (size_t i = 0; i <= mask; i++)
            if (keys[i] != EMPTY) t.add(keys[i], vals[i]);
        keys.swap(t.keys);
        vals.swap(t.vals);
        mask = t.mask;
        cnt = t.cnt;
    }
};

static string u128s(u128 x) {
    if (x == 0) return "0";
    string s;
    while (x) { s += char('0' + (int)(x % 10)); x /= 10; }
    reverse(s.begin(), s.end());
    return s;
}

int main(int argc, char** argv) {
    int R = atoi(argv[1]);
    int C = argc > 2 ? atoi(argv[2]) : R;
    int N = R * C, W = 2 * C + 2;
    if (2 * W > 64) { fprintf(stderr, "window too wide\n"); return 1; }
    vector<vector<int>> nb(N), earlier(N), canon(N);
    vector<int> lastnb(N);
    int dr[8] = {1, 2, 1, 2, -1, -2, -1, -2}, dc[8] = {2, 1, -2, -1, 2, 1, -2, -1};
    for (int r = 0; r < R; r++)
        for (int c = 0; c < C; c++)
            for (int d = 0; d < 8; d++) {
                int r2 = r + dr[d], c2 = c + dc[d];
                if (r2 >= 0 && r2 < R && c2 >= 0 && c2 < C) nb[r * C + c].push_back(r2 * C + c2);
            }
    for (int i = 0; i < N; i++) {
        lastnb[i] = i;
        for (int x : nb[i]) {
            lastnb[i] = max(lastnb[i], x);
            if (x < i) earlier[i].push_back(x);
        }
    }
    for (int j = 0; j < N; j++) canon[lastnb[j]].push_back(j);  // ascending j
    vector<char> forced(N, 0);
    if (const char* fe = getenv("FORBID")) { string t = fe; stringstream ss(t); string tok; while (getline(ss, tok, ',')) if (!tok.empty()) forced[atoi(tok.c_str())] = 1; }
    auto t0 = chrono::steady_clock::now();
    auto el = [&]() { return chrono::duration<double>(chrono::steady_clock::now() - t0).count(); };
    Table cur(16);
    cur.add(0, 1);
    size_t peak = 1;
    for (int i = 0; i < N; i++) {
        Table nxt(cur.cnt * 2 + 16);
        int sh = 2 * (i % W);
        auto emit = [&](u64 ns, u128 c) {
            for (int j : canon[i]) {
                int sj = (int)((ns >> (2 * (j % W))) & 3);
                if (sj == 2) return;
                if (sj == 1) {
                    for (int x : nb[j]) {
                        if (x < i - W + 1) continue;  // long gone, slot is stale
                        int s2 = 2 * (x % W);
                        if (((ns >> s2) & 3) == 1) ns += (1ULL << s2);  // U -> F
                    }
                }
                ns &= ~(3ULL << (2 * (j % W)));
            }
            nxt.add(ns, c);
        };
        for (size_t h = 0; h <= cur.mask; h++) {
            if (cur.keys[h] == EMPTY) continue;
            u64 st = cur.keys[h];
            u128 cnt = cur.vals[h];
            // option 1: cell i stays unmatched for now (state U)
            emit(st | (1ULL << sh), cnt);
            // option 2: cell i matched to an earlier neighbour u that is U or F
            if (forced[i]) continue;  // RESTRICTED: cell i must stay unmatched
            for (int u : earlier[i]) {
                if (forced[u]) continue;  // RESTRICTED: forced cells are never matched
                int su = 2 * (u % W);
                int s = (int)((st >> su) & 3);
                if (s == 1 || s == 2) emit(st & ~(3ULL << su), cnt);
            }
        }
        cur = std::move(nxt);
        peak = max(peak, cur.cnt);
        fprintf(stderr, "step %d/%d states %zu t=%.1fs\n", i + 1, N, cur.cnt, el());
    }
    u128 total = 0;
    for (size_t h = 0; h <= cur.mask; h++)
        if (cur.keys[h] != EMPTY) {
            if (cur.keys[h] != 0) { fprintf(stderr, "nonzero final state!\n"); return 3; }
            total += cur.vals[h];
        }
    printf("board=%dx%d dpB a=%s peak_states=%zu time=%.2fs\n", R, C, u128s(total).c_str(), peak, el());
    return 0;
}
