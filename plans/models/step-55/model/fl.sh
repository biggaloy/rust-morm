#!/bin/bash
# fl.sh: the thirty-fourth review's FL2: row B2's XX000 runs the old-connection test, so a spare can make it discard a
# connection; the model now classes those discards as rows A2 to A4, B3 and B4 do, into the spares' counts and the bound
# per committed write, and counts them ("FL2 row B2's XX000 discards: ..."). FL2_OFF=1 leaves them out, as before.
# usage: bash fl.sh <model binary> [count] [seed0]; prints, per setting that reaches several servers, the FL2 counters,
# the spares' counts and every failed check, with FL2 on and then off
M=$1
n=${2:-256}
s0=${3:-0}
for off in "" 1; do
  echo "#### FL2_OFF=${off:-unset}"
  for s in "FJ2 the review's trace" "(c) savepoints first" "(c) lowering and back" "(h) wraparound" "(h) long transaction" "(k) removal" "(k) removal, writers before the open" "two servers, the function, migrations" "three servers, savepoints, migrations" "two servers, stored text, lowerings" "two servers" "three servers" "two servers, landing always, heavy" "several, one server" "(c) two servers, savepoints, stored text and migrations" "(c) two servers, held, migrations" "(h) two servers, the function, wraparound, lowerings and back" "(h) two servers, stored text, long transactions" "(h) several, one server, wraparound and long transactions" "(h) three servers, savepoints, everything" "(k) two servers, the function, no comment, removals" "(k) two servers, stored text, no comment, removals" "(k) several, one server, no comment, removals" "(k) three servers, savepoints, no comment, everything"; do
    FL2_OFF=$off V=1 "$M" "$s" 0 "$s0" "$n" straight | grep -E "^==|FL2 row B2|spare \((i|ii|iii)\) replacements|most replacements and closes by a write|FAIL" | grep -v " lit \| ez \| mid "
  done
done
