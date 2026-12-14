"""Send a brief to a reviewer model through the agy command-line gateway and save its answer.

Usage: python ask_reviewer.py MODEL BRIEF_FILE OUT_FILE [TIMEOUT_MINUTES]
The reviewer runs with the repository root as its working folder (it can read the files, it cannot run
commands).  The raw event stream goes to OUT_FILE + ".stream.jsonl".
"""
import json
import os
import pathlib
import subprocess
import sys
import threading
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
AGY = str(pathlib.Path(os.environ["LOCALAPPDATA"]) / "agy" / "bin" / "agy.exe")


def main():
    model, brief_file, out_file = sys.argv[1], pathlib.Path(sys.argv[2]), pathlib.Path(sys.argv[3])
    limit = float(sys.argv[4]) * 60 if len(sys.argv) > 4 else 3000.0
    brief = brief_file.read_text(encoding="utf-8")
    line = json.dumps({"event": "user", "message": {"role": "user", "content": brief}}, ensure_ascii=False)
    p = subprocess.Popen([AGY, "--model", model, "-p=", "--input-format", "stream-json", "--output-format",
                          "stream-json"], cwd=str(ROOT), stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                         stderr=subprocess.STDOUT)
    p.stdin.write((line + "\n").encode("utf-8"))
    p.stdin.close()
    result = {}
    stream_path = pathlib.Path(str(out_file) + ".stream.jsonl")

    def pump():
        with open(stream_path, "wb") as raw:
            for chunk in p.stdout:
                raw.write(chunk)
                raw.flush()
                try:
                    ev = json.loads(chunk.decode("utf-8", errors="replace"))
                except Exception:
                    continue
                if isinstance(ev, dict) and ev.get("event") == "result":
                    result["ev"] = ev
                    return

    t = threading.Thread(target=pump, daemon=True)
    t.start()
    t0 = time.time()
    while t.is_alive() and time.time() - t0 < limit:
        time.sleep(2)
    try:
        p.kill()
    except Exception:
        pass
    ev = result.get("ev")
    if not ev:
        print(f"NO RESULT after {time.time() - t0:.0f} s (stream kept in {stream_path})")
        sys.exit(1)
    res = ev.get("result", ev)
    text = res.get("response") or ""
    out_file.write_text(text, encoding="utf-8", newline="")
    print(f"status={res.get('status')} chars={len(text)} secs={time.time() - t0:.0f} usage={res.get('usage')}")
    if not text.strip():
        sys.exit(1)


if __name__ == "__main__":
    main()
