"""cmpfj.py OLD NEW: compares two result files as cmp.py does, also setting aside the settings that reach several
servers, whose world the thirty-second review's FJ2 changed, the four settings its fix added, and FJ2's counters and
checks. What's left should be the same line for line."""
import re
import sys

NEW = ("stored text only, no schema change", "record shapes only, no schema change", "max 1, role limit 1, moves and stored text", "role limit, moves and stored text", "FI1 the review's trace",
       "several, one server", "two servers", "three servers", "two servers, landing always, heavy",
       "FJ2 the review's trace", "two servers, the function, migrations", "three servers, savepoints, migrations", "two servers, stored text, lowerings")


def norm(p):
    out, skip = [], False
    for l in open(p, encoding="utf-8"):
        if l.startswith("== "):
            skip = any(l.startswith("== " + n + " [") for n in NEW)
        if skip or any(k in l for k in ("FE1", "FF1", "R-0981", "FG1", "FG2", "FH1", "FH2", "FI1", "FJ2")):
            continue
        l = re.sub(r"\(\d+\.\d+s\)", "", l)
        l = re.sub(r"   e\.g\. .*$", "", l.rstrip("\n"))
        out.append(l)
    return out


a, b = norm(sys.argv[1]), norm(sys.argv[2])
if a == b:
    print("same", len(a), "lines")
else:
    import difflib
    for d in difflib.unified_diff(a, b, lineterm="", n=0):
        print(d)
