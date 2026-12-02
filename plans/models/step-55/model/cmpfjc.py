"""cmpfjc.py OLD NEW: compares two result files as cmpfj.py does, for the owner's option (c) on the read at open's
leftovers: it sets aside the settings that reach several servers, whose procedure option (c) changes, the four settings
this round added, and the lines of FJ2's and option (c)'s checks and counters. What's left should be the same line for
line. With --several it compares only the settings that reach several servers, setting aside the "R-1271 from t0+W on"
example text, which now prints more."""
import re
import sys

SEVERAL = ("several, one server", "two servers", "three servers", "two servers, landing always, heavy",
           "FJ2 the review's trace", "two servers, the function, migrations", "three servers, savepoints, migrations",
           "two servers, stored text, lowerings")
NEW = ("(c) savepoints first", "(c) lowering and back", "(c) two servers, savepoints, stored text and migrations",
       "(c) two servers, held, migrations")


def norm(p, several):
    out, skip = [], False
    for l in open(p, encoding="utf-8"):
        if l.startswith("== "):
            name = re.sub(r" \[(straight|pooled)\].*$", "", l[3:].rstrip("\n"))
            skip = name in NEW or ((name in SEVERAL) != several)
        if skip or (not several and any(k in l for k in ("FJ2", "(c)"))):
            continue
        l = re.sub(r"\(\d+\.\d+s\)", "", l)
        l = re.sub(r"   e\.g\. .*$", "", l.rstrip("\n"))
        out.append(l)
    return out


several = "--several" in sys.argv
args = [a for a in sys.argv[1:] if a != "--several"]
a, b = norm(args[0], several), norm(args[1], several)
if a == b:
    print("same", len(a), "lines")
else:
    import difflib
    for d in difflib.unified_diff(a, b, lineterm="", n=0):
        print(d)
