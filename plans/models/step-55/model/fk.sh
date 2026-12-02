#!/bin/bash
# fk.sh: the thirty-third review's FK1, the owner's option (a): with no comment row at a connection's open, C is the
# open's lowest running xid; usage: bash fk.sh <model binary> [count] [seed0] [faults]
# "(k) removal" (the review's probe 1: passes now, fails under switch 52, C as for an xmin of 0) and "(k) removal,
# writers before the open" (its probe 5: passes now, fails under FK1_OPT=n0, C from the open's next xid) are the
# scripts; the other settings are the last round's that reach several servers and this round's random ones.
M=$1
n=${2:-256}
s0=${3:-0}
fs=${4:-0 47 48 49 50 51 52}
for f in $fs; do
  for s in "FJ2 the review's trace" "(c) savepoints first" "(c) lowering and back" "(h) wraparound" "(h) long transaction" "(k) removal" "(k) removal, writers before the open" "two servers, the function, migrations" "three servers, savepoints, migrations" "two servers, stored text, lowerings" "two servers" "three servers" "two servers, landing always, heavy" "several, one server" "(c) two servers, savepoints, stored text and migrations" "(c) two servers, held, migrations" "(h) two servers, the function, wraparound, lowerings and back" "(h) two servers, stored text, long transactions" "(h) several, one server, wraparound and long transactions" "(h) three servers, savepoints, everything" "(k) two servers, the function, no comment, removals" "(k) two servers, stored text, no comment, removals" "(k) several, one server, no comment, removals" "(k) three servers, savepoints, no comment, everything"; do
    V=1 "$M" "$s" "$f" "$s0" "$n" straight | grep -E "^==|FAIL|FJ2|\(c\)|\(h\)|\(k\)" | grep -v " ez \| mid \|lit I[0-9]\|lit R-\|lit F[A-I]"
  done
done
