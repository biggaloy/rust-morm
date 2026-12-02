"""cmplines.py OLD NEW: compares two result files line for line, setting aside timings, example text, and the switch
lines' "e.g." tails, for breaks.txt and faults*.txt. Lines naming switches 50 and 51 or "(h)" are this round's."""
import re
import sys


def norm(p):
    out = []
    for l in open(p, encoding="utf-8"):
        l = re.sub(r"\(\d+\.\d+s\)", "", l.rstrip("\n"))
        l = re.sub(r"   e\.g\. .*$", "", l)
        l = re.sub(r" e\.g\. [^;|]*", "", l)
        if l.startswith("switch 50 ") or l.startswith("switch 51 "):
            continue
        out.append(l)
    return out


a, b = norm(sys.argv[1]), norm(sys.argv[2])
if a == b:
    print("same", len(a), "lines")
else:
    import difflib
    for d in difflib.unified_diff(a, b, lineterm="", n=0):
        print(d)
