"""Low-volume OEIS search helper: fetch JSON search pages, cache them, print compact rows.

Usage: python oeis_search.py [--pages N] [--sort created|modified|number|references] [--full] QUERY [QUERY ...]
Every fetched page is cached under scout/raw/ so repeated runs do not hit the site again.
"""
import os, sys, json, time, hashlib, pathlib, argparse
import urllib.parse, urllib.request, urllib.error

UA = "oeis-extend-scout/0.1 (hobby sequence extension, low volume)"
ROOT = pathlib.Path(__file__).resolve().parent
RAW = ROOT / "raw"
RAW.mkdir(exist_ok=True)


def fetch(q, start, sort=None):
    params = {"q": q, "fmt": "json", "start": str(start)}
    if sort:
        params["sort"] = sort
    url = "https://oeis.org/search?" + urllib.parse.urlencode(params)
    p = RAW / (hashlib.sha1(url.encode()).hexdigest()[:16] + ".json")
    if p.exists() and not os.environ.get("OEIS_FRESH"):
        body = p.read_text(encoding="utf-8")
    else:
        req = urllib.request.Request(url, headers={"User-Agent": UA})
        body = None
        for attempt in range(5):
            try:
                with urllib.request.urlopen(req, timeout=45) as r:
                    body = r.read().decode("utf-8")
                break
            except urllib.error.HTTPError as e:
                print(f"  [http {e.code} on attempt {attempt + 1}: {url}]", file=sys.stderr)
                time.sleep(5 * (attempt + 1))
            except Exception as e:  # network hiccup
                print(f"  [{type(e).__name__} on attempt {attempt + 1}: {url}]", file=sys.stderr)
                time.sleep(5 * (attempt + 1))
        if body is None:
            raise SystemExit(f"fetch failed: {url}")
        tmp = p.with_suffix(".tmp")
        tmp.write_text(body, encoding="utf-8", newline="")
        tmp.replace(p)
        time.sleep(1.0)
    d = json.loads(body) if body.strip() else None
    if d is None:
        return []
    if isinstance(d, dict):
        return d.get("results") or []
    return d


def row(e, full=False):
    data = e.get("data", "")
    terms = data.split(",") if data else []
    last = terms[-1] if terms else ""
    ext = " ;; ".join(x.strip() for x in e.get("ext", []))
    s = "A%06d | n=%d | off=%s | lastdig=%d | kw=%s | cr=%s | mod=%s | %s" % (
        e["number"], len(terms), str(e.get("offset", "")).split(",")[0], len(last.lstrip("-")),
        e.get("keyword", ""), str(e.get("created", ""))[:10], str(e.get("time", ""))[:10],
        e.get("name", "")[:170])
    if ext:
        s += "\n      ext: " + ext[:400]
    if full:
        s += "\n      data: " + data
    return s


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--pages", type=int, default=3)
    ap.add_argument("--sort", default=None)
    ap.add_argument("--full", action="store_true")
    ap.add_argument("queries", nargs="+")
    a = ap.parse_args()
    seen = set()
    for q in a.queries:
        print(f"=== {q}")
        for pg in range(a.pages):
            res = fetch(q, pg * 10, a.sort)
            for e in res:
                if e["number"] in seen:
                    continue
                seen.add(e["number"])
                print(row(e, a.full))
            if len(res) < 10:
                break


if __name__ == "__main__":
    main()
