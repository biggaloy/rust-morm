"""cmpxh.py OLD NEW: compares two result files, for the owner's option (b) on xid wraparound: it sets aside the settings
that reach several servers, whose procedure the xid horizon changes, this round's six settings, and the lines of the
round's counters and checks ("(h)"). What's left should be the same line for line, apart from timings and the example
text. With --several it compares only the settings that reach several servers, all their lines."""
import re
import sys

SEVERAL = ("several, one server", "two servers", "three servers", "two servers, landing always, heavy",
           "FJ2 the review's trace", "two servers, the function, migrations", "three servers, savepoints, migrations",
           "two servers, stored text, lowerings", "(c) savepoints first", "(c) lowering and back",
           "(c) two servers, savepoints, stored text and migrations", "(c) two servers, held, migrations")
NEW = ("(h) wraparound", "(h) long transaction", "(h) two servers, the function, wraparound, lowerings and back",
       "(h) two servers, stored text, long transactions", "(h) several, one server, wraparound and long transactions",
       "(h) three servers, savepoints, everything")


def norm(p, several):
    out, skip = [], False
    for l in open(p, encoding="utf-8"):
        if l.startswith("== "):
            name = re.sub(r" \[(straight|pooled)\].*$", "", l[3:].rstrip("\n"))
            skip = name in NEW or ((name in SEVERAL) != several)
        if skip or (not several and "(h)" in l):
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
