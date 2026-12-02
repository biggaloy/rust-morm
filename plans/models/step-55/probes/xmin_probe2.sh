#!/bin/bash
# probe 2: xid wraparound. Can a later row version of the comment carry the same
# (<n>, xmin) pair as an earlier one? Moves the xid counter round with pg_resetwal
# on a throwaway cluster, freezing every database before each hop.
# usage: xmin_probe2.sh BIN BASE PORT
set -e
BIN=$1; BASE=$2; P=$3; D="$BASE/wrap"
. "$(dirname "$0")/xmin_lib.sh"
mkdir -p "$BASE"; cd "$BASE"
trap '"$BIN/pg_ctl" -D "$D" -m immediate stop >/dev/null 2>&1 || true' EXIT
mkcluster "$D" $P; start "$D"
PSQL -p $P -c "ALTER DATABASE template0 ALLOW_CONNECTIONS true" >/dev/null
PSQL -p $P -c "CREATE SCHEMA _morm" >/dev/null
migrate $P; migrate $P
X=$(PSQL -p $P -c "SELECT d.xmin FROM pg_description d WHERE d.objoid = '_morm'::regnamespace AND d.objsubid = 0")
echo "version $(PSQL -p $P -c 'SHOW server_version'); written: $(rd $P), full xid of that write: $(PSQL -p $P -c "SELECT pg_current_xact_id()::text::bigint - 1")"
segfile() { # make the pg_xact segment holding xid $1 if it's missing: zeros, as pg_resetwal's docs say
  local seg; seg=$(printf '%04X' $(( $1 / 1048576 )))
  [ -f "$D/pg_xact/$seg" ] || dd if=/dev/zero of="$D/pg_xact/$seg" bs=8192 count=32 status=none
}
hop() { # $1 = next xid (32-bit), $2 = epoch
  "$BIN/vacuumdb" -h 127.0.0.1 -p $P -U postgres --all --freeze -q
  PSQL -p $P -c CHECKPOINT >/dev/null
  echo "  before hop: $(rd $P); oldest datfrozenxid $(PSQL -p $P -c "SELECT min(datfrozenxid::text::bigint) FROM pg_database"); next $(PSQL -p $P -c "SELECT pg_snapshot_xmax(pg_current_snapshot())")"
  stop "$D"
  segfile $1
  "$BIN/pg_resetwal" -x $1 -e $2 -D "$D" >/dev/null
  start "$D"
  echo "  hop to xid $1, epoch $2: next now $(PSQL -p $P -c "SELECT pg_snapshot_xmax(pg_current_snapshot())"); read: $(rd $P)"
}
hop $((1430 * 1048576)) 0
hop $((2860 * 1048576)) 0
hop $((X - 1)) 1
echo "== after the wrap, in one session: it opens, then another session lowers <n> to 1 (xid $((X - 1))) and migrates back to 2 (xid $X)"
PSQL -p $P <<EOF2
SELECT d.xmin::text::bigint AS x, pg_snapshot_xmin(pg_current_snapshot())::text::bigint AS h0 FROM pg_catalog.pg_description d WHERE d.objoid = '_morm'::regnamespace AND d.objsubid = 0 \gset
SELECT :h0 + (((:x - :h0 % 4294967296) % 4294967296) + 4294967296) % 4294967296 AS c \gset
SELECT '  open:  ' || ($READQ) || ' pid=' || pg_backend_pid() || ' next=' || pg_snapshot_xmax(pg_current_snapshot()) || ' H0=' || :h0 || ' C=' || :c;
\! "$BIN/psql" -X -q -h 127.0.0.1 -p $P -U postgres -c "COMMENT ON SCHEMA _morm IS 'morm statement generation 1'"
SELECT '  mid:   ' || ($READQ);
\! "$BIN/psql" -X -q -h 127.0.0.1 -p $P -U postgres -c "BEGIN" -c "COMMENT ON SCHEMA _morm IS 'morm statement generation 2'" -c "COMMIT"
SELECT '  later: ' || ($READQ) || ' pid=' || pg_backend_pid() || ' next=' || pg_snapshot_xmax(pg_current_snapshot()) || '  (b): ' || CASE WHEN ($READQ) = ('morm statement generation 2 | xmin=' || :x) THEN 'unchanged' ELSE 'changed' END || '; with the horizon: ' || CASE WHEN pg_snapshot_xmax(pg_current_snapshot())::text::bigint > :c THEN 'changed, N > C' ELSE 'unchanged' END;
EOF2
echo "  page: $(PSQL -p $P -c "CREATE EXTENSION IF NOT EXISTS pageinspect" -c "$FROZENQ" | tail -1)"
