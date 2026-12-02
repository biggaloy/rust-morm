#!/bin/bash
# probe 7: how long a hot standby's snapshot xmin stays behind a transaction that took
# an xid and ended (spare (ii)'s length on a standby): a transaction with an xid and no
# write, and one with a write, each ended; the standby's pg_snapshot_xmin after each of
# a sync, pg_log_standby_snapshot(), another committed write, and a checkpoint.
# usage: xmin_probe7.sh BIN BASE PORT   (TMPDIR set to a folder on disk)
set -e
BIN=$1; BASE=$2; P=$3; S=$((P+1))
. "$(dirname "$0")/xmin_lib.sh"
SYNC="$(cd "$(dirname "$0")" && pwd)/xmin_sync.sh"
mkdir -p "$BASE"; cd "$BASE"
trap 'for d in stb pri; do "$BIN/pg_ctl" -D "$BASE/$d" -m immediate stop >/dev/null 2>&1; done; true' EXIT
mkcluster "$BASE/pri" $P; start "$BASE/pri"
PSQL -p $P -c "CREATE SCHEMA _morm" >/dev/null; PSQL -p $P -c "CREATE TABLE t (a int)" >/dev/null; migrate $P
rm -rf "$BASE/stb"; "$BIN/pg_basebackup" -h 127.0.0.1 -p $P -U postgres -D "$BASE/stb" -R -X stream >/dev/null
sed -i "s/^port = $P/port = $S/" "$BASE/stb/postgresql.conf"; start "$BASE/stb"
echo "version $(PSQL -p $P -c 'SHOW server_version')"
snap() { echo "    primary $(PSQL -p $P -c 'SELECT pg_current_snapshot()')  standby $(PSQL -p $S -c 'SELECT pg_current_snapshot()')"; }
for kind in "no write" "a write"; do
  echo "== a transaction with an xid and $kind, across a migration"
  if [ "$kind" = "no write" ]; then body="SELECT pg_current_xact_id()"; else body="INSERT INTO t VALUES (1)"; fi
  "$BIN/psql" -X -q -A -t -h 127.0.0.1 -p $P -U postgres -d postgres -c "BEGIN" -c "$body" -c "SELECT pg_sleep(3)" -c "COMMIT" >/dev/null &
  BG=$!; sleep 1; migrate $P; "$SYNC" "$BIN" $P $S
  echo "  while it runs:"; snap
  wait $BG; "$SYNC" "$BIN" $P $S
  echo "  ended, synced:"; snap
  sleep 2; echo "  2 s later:"; snap
  PSQL -p $P -c "SELECT pg_log_standby_snapshot()" >/dev/null; "$SYNC" "$BIN" $P $S
  echo "  after pg_log_standby_snapshot():"; snap
  PSQL -p $P -c "INSERT INTO t VALUES (2)" >/dev/null; "$SYNC" "$BIN" $P $S
  echo "  after another committed write:"; snap
  PSQL -p $P -c "CHECKPOINT" >/dev/null; "$SYNC" "$BIN" $P $S
  echo "  after a checkpoint:"; snap
  PSQL -p $P -c "SELECT pg_log_standby_snapshot()" >/dev/null; "$SYNC" "$BIN" $P $S
  echo "  after a second pg_log_standby_snapshot():"; snap
done
