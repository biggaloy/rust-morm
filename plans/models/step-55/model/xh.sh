#!/bin/bash
# xh.sh: the owner's option (b) on xid wraparound, the xmin compare with an xid horizon (xid.rs); usage:
# bash xh.sh <model binary> [count] [seed0] [faults]
# The procedure: a read on a connection counts its server changed when <n> or the comment row's xmin differs from the
# open's, or the read's next xid is above C. Switch 50 is option (c)'s <n>-only compare (FJ2_OPT=c without the I8
# exclusion option (c) stated), switch 51 the xmin compare without the horizon. "(c) lowering and back" (passes now,
# fails under switch 50), "(h) wraparound" (passes now, fails under switch 51) and "(h) long transaction" are the
# scripts; the other settings are option (c)'s settings that reach several servers and this round's random ones.
M=$1
n=${2:-256}
s0=${3:-0}
fs=${4:-0 47 48 49 50 51}
for f in $fs; do
  for s in "FJ2 the review's trace" "(c) savepoints first" "(c) lowering and back" "(h) wraparound" "(h) long transaction" "two servers, the function, migrations" "three servers, savepoints, migrations" "two servers, stored text, lowerings" "two servers" "three servers" "two servers, landing always, heavy" "several, one server" "(c) two servers, savepoints, stored text and migrations" "(c) two servers, held, migrations" "(h) two servers, the function, wraparound, lowerings and back" "(h) two servers, stored text, long transactions" "(h) several, one server, wraparound and long transactions" "(h) three servers, savepoints, everything"; do
    V=1 "$M" "$s" "$f" "$s0" "$n" straight | grep -E "^==|FAIL|FJ2|\(c\)|\(h\)" | grep -v " ez \| mid \|lit I[0-9]\|lit R-\|lit F[A-I]"
  done
done
