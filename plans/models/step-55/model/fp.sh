#!/bin/bash
# fp.sh: the thirty-eighth review's FP1. After a transaction that spare (ii) or the crossing counts ends on a server,
# each connection opened there while it ran and still open then counts as changed once more, at its next read, at
# most max + 1 per server and end. The model records each spare (ii) after its transaction ended with the end it
# follows, the latest end on that server of a transaction the condition counts (xid.rs, XState::sp2a), and checks
# that each such connection was open at that end and that no end has more than max + 1 (world.rs, end_checks);
# "lit FP1" is the wording before the fix, which ended the cost with the transaction.
# usage: bash fp.sh <model binary> [count] [seed0]; prints, per setting with long transactions or this round's
# scripts, the spares' counts, this round's counters and every failed check but older wordings' of earlier rounds
M=$1
n=${2:-256}
s0=${3:-0}
for s in "(o) the alias held" "(o) the crossing, first read unchanged" "(p) the alias held, quiet" "(h) wraparound" "(h) long transaction" "(k) removal" "(k) removal, writers before the open" "(h) two servers, the function, wraparound, lowerings and back" "(h) two servers, stored text, long transactions" "(h) several, one server, wraparound and long transactions" "(h) three servers, savepoints, everything" "(k) two servers, the function, no comment, removals" "(k) two servers, stored text, no comment, removals" "(k) several, one server, no comment, removals" "(k) three servers, savepoints, no comment, everything"; do
  V=1 "$M" "$s" 0 "$s0" "$n" straight | grep -E "^==|spare \(ii\)|\(p\)|FAIL" | grep -v " ez \| mid \|lit I[0-9]\|lit R-\|lit F[A-O]"
done
