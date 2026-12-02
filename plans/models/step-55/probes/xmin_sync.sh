#!/bin/bash
# xmin_sync.sh BIN P S: wait until the standby on S has replayed the primary on P's current WAL
BIN=$1; P=$2; S=$3
lsn=$("$BIN/psql" -X -A -t -h 127.0.0.1 -p $P -U postgres -d postgres -c "SELECT pg_current_wal_lsn()")
for i in $(seq 1 300); do
  ok=$("$BIN/psql" -X -A -t -h 127.0.0.1 -p $S -U postgres -d postgres -c "SELECT pg_last_wal_replay_lsn() >= '$lsn'")
  [ "$ok" = t ] && exit 0; sleep 0.1
done
echo "standby did not catch up" >&2; exit 1
