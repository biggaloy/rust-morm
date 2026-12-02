#!/bin/bash
# probe 5: is a subtransaction's xid, in progress, in another session's
# pg_current_snapshot() list, and what do pg_visible_in_snapshot and
# pg_xact_status say of it?
# usage: xmin_probe5.sh BIN BASE PORT
set -e
BIN=$1; BASE=$2; P=$3; D="$BASE/sub"
. "$(dirname "$0")/xmin_lib.sh"
mkdir -p "$BASE"; cd "$BASE"
trap '"$BIN/pg_ctl" -D "$D" -m immediate stop >/dev/null 2>&1; true' EXIT
mkcluster "$D" $P; start "$D"
echo "version $(PSQL -p $P -d postgres -c 'SHOW server_version')"
Q="$BIN/psql -X -q -A -t -h 127.0.0.1 -p $P -U postgres -d postgres"
$Q -c "CREATE TABLE t (a int)"
N=$($Q -c "SELECT pg_snapshot_xmax(pg_current_snapshot())"); T=$N; S=$((N+1))
$Q <<EOF
BEGIN;
SELECT 'top ' || pg_current_xact_id();
SAVEPOINT s;
INSERT INTO t VALUES (3);
SELECT 'sub ' || xmin FROM t WHERE a = 3;
\! $Q -c "SELECT pg_current_xact_id()" > /dev/null
\! $Q -c "SELECT 'other session: snapshot ' || pg_current_snapshot() || '; sub $S in its list: ' || (SELECT count(*) FROM pg_snapshot_xip(pg_current_snapshot()) x WHERE x::text::bigint = $S) || '; pg_visible_in_snapshot(sub): ' || pg_visible_in_snapshot('$S'::xid8, pg_current_snapshot()) || '; pg_visible_in_snapshot(top $T): ' || pg_visible_in_snapshot('$T'::xid8, pg_current_snapshot()) || '; pg_xact_status(sub): ' || pg_xact_status('$S'::xid8) || '; sub row seen: ' || (SELECT count(*) FROM t WHERE a = 3)"
COMMIT;
EOF
