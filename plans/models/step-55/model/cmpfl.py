"""cmpfl.py OLD NEW: compares two result files for the thirty-fourth review's FL2: row B2's XX000 now classes the
connections it discards by their server's read, as rows A2 to A4, B3 and B4 do, so spare (i), (ii) and (iii) counts
and the bound per committed write take its discards too. It prints, outside the timings and the example text, every
line that differs, so the differences can be checked to be only the spares' counts, the FL2 counters and the checks
that read those lists; with -q it sets aside the FL2 counters' lines and prints the rest."""
import difflib
import re
import sys

args = [a for a in sys.argv[1:] if a != "-q"]
quiet = "-q" in sys.argv


def norm(p):
    out = []
    for l in open(p, encoding="utf-8"):
        if quiet and "FL2 row B2" in l:
            continue
        l = re.sub(r"\(\d+\.\d+s\)", "", l.rstrip("\n"))
        l = re.sub(r"   e\.g\. .*$", "", l)
        l = re.sub(r" e\.g\. [^;|]*", "", l)
        out.append(l)
    return out


a, b = norm(args[0]), norm(args[1])
if a == b:
    print("same", len(a), "lines")
else:
    for d in difflib.unified_diff(a, b, lineterm="", n=0):
        print(d)
