"""cmpfo.py OLD NEW [-q]: compares two result files for the thirty-seventh review's FO1 and FO2: spare (ii) is now
classed by the text's condition at the open, a transaction that took its xid before the comment's last write or at
or before the last xid since with its 32 bits, where it was classed by C against the open's next xid. It prints,
outside the timings and the example text, every line that differs, so the differences can be checked to be only the
spares' counts and this round's counters and checks; with -q it sets aside this round's own lines ("(o) ", "lit FO")
and prints the rest."""
import difflib
import re
import sys

args = [a for a in sys.argv[1:] if a != "-q"]
quiet = "-q" in sys.argv


def norm(p):
    out = []
    for l in open(p, encoding="utf-8"):
        if quiet and ("(o) " in l or "lit FO" in l):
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
