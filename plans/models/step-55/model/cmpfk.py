"""cmpfk.py OLD NEW: compares two result files, for the thirty-third review's FK1 (the owner's option (a)): it sets
aside this round's six settings, the lines of its counters and checks ("(k)") and switch 52's lines. Every other
setting, those that reach several servers included, never finds no comment row, so what's left should be the same line
for line, apart from timings and the example text."""
import re
import sys

NEW = ("(k) removal", "(k) removal, writers before the open", "(k) two servers, the function, no comment, removals",
       "(k) two servers, stored text, no comment, removals", "(k) several, one server, no comment, removals",
       "(k) three servers, savepoints, no comment, everything")


def norm(p):
    out, skip = [], False
    for l in open(p, encoding="utf-8"):
        if l.startswith("== "):
            name = re.sub(r" \[(straight|pooled)\].*$", "", l[3:].rstrip("\n"))
            skip = name in NEW
        if skip or "(k)" in l or l.startswith("switch 52 "):
            continue
        l = re.sub(r"\(\d+\.\d+s\)", "", l.rstrip("\n"))
        l = re.sub(r"   e\.g\. .*$", "", l)
        l = re.sub(r" e\.g\. [^;|]*", "", l)
        out.append(l)
    return out


a, b = norm(sys.argv[1]), norm(sys.argv[2])
if a == b:
    print("same", len(a), "lines")
else:
    import difflib
    for d in difflib.unified_diff(a, b, lineterm="", n=0):
        print(d)
