#!/bin/bash
# fi.sh: the thirty-first review's FI1; usage: bash fi.sh <model binary> [count] [seed0]
# FI1: in any span of stale_cooldown, I4 allows 4 × max + 4 stale-driven opens plus 2 × max + 2 per move of the pool's
# last-read <n> from stale_cooldown before the span to its end, a move's epoch's max + 2 and its *replace* action's max;
# "lit FI1" is the thirtieth round's 2 × max per move, as an older wording's check. The first two settings put moves
# close together with stored text toggled, under a role limit at the pool's size; the review's trace is the first's.
M=$1
n=${2:-256}
s0=${3:-0}
for s in "FI1 the review's trace" "max 1, role limit 1, moves and stored text" "role limit, moves and stored text" "role limit" "role limit, heavy" "max 1" "max 2, budget 2, heavy" "heavy" "stored text only, no schema change" "defaults"; do
  V=1 "$M" "$s" 0 "$s0" "$n" straight | grep -E "^==|FAIL|FI1|most stale-driven opens|FF1 most|ms simulated =" | grep -v " ez \| mid \|lit I[0-9]\|lit R-\|lit FD1\|lit FE\|lit FF1\|lit FG\|lit FH"
done
