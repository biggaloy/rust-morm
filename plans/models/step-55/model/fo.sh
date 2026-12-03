#!/bin/bash
# fo.sh: the thirty-seventh review's FO1 and FO2. The crossing counts a transaction that took its xid at or before the
# last xid since with the comment row's 32 bits, and a connection opened in it counts as changed once a transaction
# with an xid at or after that xid has ended there. The model now classes spare (ii) by that condition at the open
# (xid.rs, OpenRd::older), where it classed it by C against the open's next xid, which put such a connection whose C
# was at or above its open's next xid in spare (i); FO_OFF=1 keeps the earlier classing.
# usage: bash fo.sh <model binary> [count] [seed0]; prints, per setting that reaches several servers with the xid
# world, the spares' counts, this round's counters and every failed check but older wordings' of earlier rounds, with
# the fix and then with FO_OFF=1
M=$1
n=${2:-256}
s0=${3:-0}
for off in "" 1; do
  echo "#### FO_OFF=${off:-unset}"
  for s in "(o) the alias held" "(o) the crossing, first read unchanged" "FJ2 the review's trace" "(c) savepoints first" "(c) lowering and back" "(h) wraparound" "(h) long transaction" "(k) removal" "(k) removal, writers before the open" "two servers, the function, migrations" "three servers, savepoints, migrations" "two servers, stored text, lowerings" "two servers" "three servers" "two servers, landing always, heavy" "several, one server" "(c) two servers, savepoints, stored text and migrations" "(c) two servers, held, migrations" "(h) two servers, the function, wraparound, lowerings and back" "(h) two servers, stored text, long transactions" "(h) several, one server, wraparound and long transactions" "(h) three servers, savepoints, everything" "(k) two servers, the function, no comment, removals" "(k) two servers, stored text, no comment, removals" "(k) several, one server, no comment, removals" "(k) three servers, savepoints, no comment, everything"; do
    FO_OFF=$off V=1 "$M" "$s" 0 "$s0" "$n" straight | grep -E "^==|\(o\)|spare|FAIL" | grep -v " ez \| mid \|lit I[0-9]\|lit R-\|lit F[A-N]"
  done
done
