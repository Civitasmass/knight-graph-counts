"""Print the full text of OEIS entries (cached). Usage: python oeis_entry.py A289200 A301649 ..."""
import sys
from oeis_search import fetch

FIELDS = ["comment", "reference", "link", "formula", "example", "maple", "mathematica", "program", "xref", "ext"]


def show(anum, skip=()):
    res = fetch("id:" + anum, 0)
    if not res:
        print(f"##### {anum}: not found")
        return
    e = res[0]
    print(f"##### A{e['number']:06d}  {e.get('name', '')}")
    print(f"  keyword={e.get('keyword')} offset={e.get('offset')} author={e.get('author')}")
    print(f"  created={str(e.get('created'))[:10]} modified={str(e.get('time'))[:10]} revision={e.get('revision')}")
    print(f"  data: {e.get('data')}")
    for f in FIELDS:
        if f in skip:
            continue
        for line in e.get(f, []):
            print(f"  [{f}] {line[:600]}")


if __name__ == "__main__":
    args = sys.argv[1:]
    skip = set()
    if args and args[0].startswith("--skip="):
        skip = set(args[0][7:].split(","))
        args = args[1:]
    for a in args:
        show(a, skip)
