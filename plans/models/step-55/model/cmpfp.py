"""cmpfp.py OLD NEW [-q]: compares two result files for the thirty-eighth review's FP1: the model now records each
spare (ii) after its transaction ended with the end it follows, and checks it against max + 1 per server and end,
with one new script, "(p) the alias held, quiet", and break 131. It prints, outside the timings and the example
text, every line that differs; with -q it sets aside this round's own lines ("(p) ", "lit FP", "break 131") and
prints the rest."""
import difflib
import re
import sys

args = [a for a in sys.argv[1:] if a != "-q"]
quiet = "-q" in sys.argv


def norm(p):
    out = []
    skip = False
    for l in open(p, encoding="utf-8"):
        # the new script's block, and break 131's runs, are this round's own
        if l.startswith("==") or l.startswith("-- break"):
            skip = quiet and ("(p) " in l or "break 131" in l)
        if skip or (quiet and ("(p) " in l or "lit FP" in l)):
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
