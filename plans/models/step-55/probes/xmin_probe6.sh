#!/bin/bash
# probe 6: the xid horizon as written in (the owner's option (b) on xid wraparound),
# with the one statement morm sends for every read of <n> (at open, R-0981's read at
# a failure, the read at a transaction's end), on a primary and a hot standby:
#   A. the read itself: no write, the same text set again, a lowering and a migration
#      back, a role with no grant, and no xid assigned by any read;
#   B. a transaction holding an xid since before the comment's last write: the spare,
#      on the primary and the standby, and its end (pg_log_standby_snapshot());
#   C. a subtransaction's xid: a write in a savepoint while a session is open, and a
#      transaction whose top xid predates the open writing in a savepoint after it;
#   D. xid wraparound by pg_resetwal: a lowering and a migration back whose write has
#      the 32 bits the session opened under, on the primary and on a standby built
#      after the wrap, the write at top level and in a subtransaction whose parent
#      took its xid before the session opened.
# usage: xmin_probe6.sh BIN BASE PORT   (TMPDIR set to a folder on disk)
set -e
BIN=$1; BASE=$2; P=$3; S=$((P+1))
. "$(dirname "$0")/xmin_lib.sh"
HERE="$(cd "$(dirname "$0")" && pwd)"
SYNC="$HERE/xmin_sync.sh"
mkdir -p "$BASE"; cd "$BASE"
trap 'for d in stb pri; do "$BIN/pg_ctl" -D "$BASE/$d" -m immediate stop >/dev/null 2>&1; done; true' EXIT
# the one statement: the comment's text and its row's xmin, and the snapshot's lowest
# running xid and next xid, full 64-bit, from the snapshot the row was read under
READ="SELECT d.description, d.xmin::text, pg_catalog.pg_snapshot_xmin(pg_catalog.pg_current_snapshot())::text, pg_catalog.pg_snapshot_xmax(pg_catalog.pg_current_snapshot())::text FROM (SELECT) AS o LEFT JOIN pg_catalog.pg_description AS d ON d.objoid = (SELECT n.oid FROM pg_catalog.pg_namespace AS n WHERE n.nspname = '_morm') AND d.classoid = 'pg_catalog.pg_namespace'::pg_catalog.regclass AND d.objsubid = 0"
# at open: keep t, x, and C = h0 + ((x - h0) mod 2^32); later: changed when t or x
# differ, or the later read's next xid n2 > C
OPENQ="WITH r AS ($READ) SELECT r.description AS t, r.xmin AS x, r.pg_snapshot_xmin AS h0, r.pg_snapshot_xmax AS n0 FROM r \\gset"
CQ="SELECT :h0::bigint + (((:x::bigint - :h0::bigint % 4294967296) % 4294967296) + 4294967296) % 4294967296 AS c \\gset"
LATERQ="WITH r AS ($READ) SELECT r.description AS t2, r.xmin AS x2, r.pg_snapshot_xmax AS n2 FROM r \\gset"
VERDICT="SELECT CASE WHEN :'t2' <> :'t' THEN 'changed: <n>' WHEN :'x2' <> :'x' THEN 'changed: xmin' WHEN :n2::bigint > :c::bigint THEN 'changed: next xid ' || :n2 || ' above C' ELSE 'unchanged' END AS v \\gset"
session() { # port, user, label, shell command run between the open read and the later one, database
  "$BIN/psql" -X -q -A -t -v ON_ERROR_STOP=1 -h 127.0.0.1 -p $1 -U $2 -d ${5:-postgres} <<EOF
$OPENQ
$CQ
SELECT '  $3 open:  ' || :'t' || ' | xmin ' || :x || ' | H0 ' || :h0 || ' N0 ' || :n0 || ' | C ' || :c || ' (C - N0 = ' || (:c::bigint - :n0::bigint) || ') pid ' || pg_backend_pid();
\! $4
$LATERQ
$VERDICT
SELECT '  $3 later: ' || :'t2' || ' | xmin ' || :x2 || ' | N ' || :n2 || ' pid ' || pg_backend_pid() || ' -> ' || :'v';
EOF
}
nextxid() { PSQL -p $1 -c "SELECT pg_snapshot_xmax(pg_current_snapshot())"; }
mkstandby() {
  rm -rf "$BASE/stb"; "$BIN/pg_basebackup" -h 127.0.0.1 -p $P -U postgres -D "$BASE/stb" -R -X stream >/dev/null
  sed -i "s/^port = $P/port = $S/" "$BASE/stb/postgresql.conf"; start "$BASE/stb"
}
Q="\"$BIN/psql\" -X -q -h 127.0.0.1 -p $P -U postgres -d postgres"
mkcluster "$BASE/pri" $P; start "$BASE/pri"
PSQL -p $P -c "CREATE SCHEMA _morm" >/dev/null; migrate $P
PSQL -p $P -c "CREATE ROLE app LOGIN" >/dev/null
mkstandby
echo "version $(PSQL -p $P -c 'SHOW server_version')"

echo "== A. the read: one statement, the same at open and later"
echo "  a read on the primary: $(PSQL -p $P -c "$READ" | tr '\n' ' ')"
echo "  a read on the standby: $(PSQL -p $S -c "$READ" | tr '\n' ' ')"
echo "  no comment row (schema absent in a new database): $(PSQL -p $P -c 'CREATE DATABASE empty' && PSQL -p $P -d empty -c "$READ" | tr '\n' ' ')"
a=$(nextxid $P); for i in $(seq 1 50); do PSQL -p $P -U app -d postgres -c "$READ" >/dev/null; PSQL -p $S -U app -d postgres -c "$READ" >/dev/null; done; b=$(nextxid $P)
echo "  next xid before 100 reads by role app (no grant) on both: $a, after: $b"
echo "  -- no write while open"
session $P app primary true; session $S app standby true
echo "  -- the same text set again by hand while open"
session $P app primary "$Q -c \"COMMENT ON SCHEMA _morm IS 'morm statement generation 1'\""
session $S app standby "$Q -c \"COMMENT ON SCHEMA _morm IS 'morm statement generation 1'\" && $SYNC $BIN $P $S"
echo "  -- a lowering by hand and a migration back while open"
session $P app primary "$Q -c \"COMMENT ON SCHEMA _morm IS 'morm statement generation 0'\" && $HERE/xmin_mig.sh $BIN $P postgres"
session $S app standby "$Q -c \"COMMENT ON SCHEMA _morm IS 'morm statement generation 0'\" && $HERE/xmin_mig.sh $BIN $P postgres && $SYNC $BIN $P $S"

echo "== B. a transaction holding an xid since before the comment's last write"
"$BIN/psql" -X -q -A -t -h 127.0.0.1 -p $P -U postgres -d postgres -c "SELECT 'long transaction xid ' || pg_current_xact_id(), pg_sleep(5)" &
LONG=$!; sleep 1; migrate $P; "$SYNC" "$BIN" $P $S
echo "  the last write's xmin: $(PSQL -p $P -c "SELECT d.xmin FROM pg_description d WHERE d.objoid = '_morm'::regnamespace AND d.objsubid = 0")"
session $P app primary true; session $S app standby true
echo "  -- once it has ended"
wait $LONG; "$SYNC" "$BIN" $P $S
session $P app primary true; session $S app "standby, before a running-xacts record" true
PSQL -p $P -c "SELECT pg_log_standby_snapshot()" >/dev/null; "$SYNC" "$BIN" $P $S
session $S app "standby, after pg_log_standby_snapshot()" true

echo "== C. subtransactions"
echo "  -- a lowering at top level and a migration back in a savepoint, while open"
SUBW="$Q -c \"BEGIN\" -c \"COMMENT ON SCHEMA _morm IS 'morm statement generation 0'\" -c \"SAVEPOINT s\" -c \"COMMENT ON SCHEMA _morm IS 'morm statement generation 4'\" -c \"SELECT 'sub xid ' || xmin FROM pg_description d WHERE d.objoid = '_morm'::regnamespace AND d.objsubid = 0\" -c \"RELEASE s\" -c \"COMMIT\""
PSQL -p $P -c "COMMENT ON SCHEMA _morm IS 'morm statement generation 4'" >/dev/null; "$SYNC" "$BIN" $P $S
session $P app primary "$SUBW"
session $S app standby "$SUBW >/dev/null && $SYNC $BIN $P $S"
echo "  -- a transaction takes its top xid before the open and writes in a savepoint after it"
for port in $P $S; do
  "$BIN/psql" -X -q -A -t -h 127.0.0.1 -p $P -U postgres -d postgres <<EOF >"$BASE/c2.out" &
BEGIN;
SELECT 'top xid ' || pg_current_xact_id();
SELECT pg_sleep(2);
COMMENT ON SCHEMA _morm IS 'morm statement generation 0';
SAVEPOINT s;
COMMENT ON SCHEMA _morm IS 'morm statement generation 4';
SELECT 'sub xid ' || xmin FROM pg_description d WHERE d.objoid = '_morm'::regnamespace AND d.objsubid = 0;
RELEASE s;
COMMIT;
EOF
  BG=$!; sleep 1
  [ $port = $S ] && "$SYNC" "$BIN" $P $S
  session $port app "$([ $port = $P ] && echo primary || echo standby)" "sleep 2; $SYNC $BIN $P $S"
  wait $BG; sed 's/^/  /' "$BASE/c2.out"
done

echo "== D. xid wraparound by pg_resetwal"
"$BIN/pg_ctl" -D "$BASE/stb" -m immediate stop >/dev/null
D="$BASE/pri"
PSQL -p $P -c "ALTER DATABASE template0 ALLOW_CONNECTIONS true" >/dev/null
# four databases, one per case, each with its own comment row, written about 20 xids apart
burn() { while [ "$(nextxid $P)" -lt "$1" ]; do PSQL -p $P -c "SELECT pg_current_xact_id()" >/dev/null; done; }
declare -A XS
for i in 1 2 3 4; do
  PSQL -p $P -c "CREATE DATABASE w$i" >/dev/null; PSQL -p $P -d w$i -c "CREATE SCHEMA _morm" >/dev/null
done
for i in 1 2 3 4; do
  migrate $P w$i; migrate $P w$i
  XS[$i]=$(PSQL -p $P -d w$i -c "SELECT d.xmin FROM pg_description d WHERE d.objoid = '_morm'::regnamespace AND d.objsubid = 0")
  echo "  w$i written: $(rd $P w$i), full xid $(( $(nextxid $P) - 1 ))"
  burn $(( $(nextxid $P) + 20 ))
done
segfile() { local seg; seg=$(printf '%04X' $(( $1 / 1048576 ))); [ -f "$D/pg_xact/$seg" ] || dd if=/dev/zero of="$D/pg_xact/$seg" bs=8192 count=32 status=none; }
hop() {
  "$BIN/vacuumdb" -h 127.0.0.1 -p $P -U postgres --all --freeze -q; PSQL -p $P -c CHECKPOINT >/dev/null
  stop "$D"; segfile $1; "$BIN/pg_resetwal" -x $1 -e $2 -D "$D" >/dev/null; start "$D"
  echo "  hop to xid $1, epoch $2: next now $(nextxid $P); w1 reads: $(rd $P w1)"
}
hop $((1430 * 1048576)) 0
hop $((2860 * 1048576)) 0
hop $((XS[1] - 4)) 1
mkstandby
echo "  a standby built after the wrap: w1 reads $(rd $S w1), next xid $(nextxid $S)"
WRAP() { echo "$Q -d w$1 -c \"COMMENT ON SCHEMA _morm IS 'morm statement generation 1'\" && $HERE/xmin_mig.sh $BIN $P w$1 && $SYNC $BIN $P $S"; }
i=1
for port in $P $S; do
  nm=$([ $port = $P ] && echo primary || echo standby)
  X=${XS[$i]}; E=$(( 4294967296 + X ))
  echo "  -- $nm, w$i: the session opens with next xid E-1, a lowering takes E-1 and a migration back E (E = $E, low 32 bits $X)"
  burn $((E - 1)); "$SYNC" "$BIN" $P $S
  session $port app "$nm" "$(WRAP $i) >/dev/null" w$i
  echo "     after: next xid $(nextxid $P); the row now: $(rd $P w$i)"
  i=$((i + 1))
done
for port in $P $S; do
  nm=$([ $port = $P ] && echo primary || echo standby)
  X=${XS[$i]}; E=$(( 4294967296 + X ))
  echo "  -- $nm, w$i: a parent takes E-1 before the session opens, then writes a lowering and, in a savepoint, a migration back with E after it (E = $E, low 32 bits $X)"
  burn $((E - 1)); "$SYNC" "$BIN" $P $S
  "$BIN/psql" -X -q -A -t -h 127.0.0.1 -p $P -U postgres -d w$i <<EOF >"$BASE/d2.out" &
BEGIN;
SELECT 'top xid ' || pg_current_xact_id();
SELECT pg_sleep(2);
COMMENT ON SCHEMA _morm IS 'morm statement generation 1';
SAVEPOINT s;
COMMENT ON SCHEMA _morm IS 'morm statement generation 2';
SELECT 'sub xid ' || xmin FROM pg_description d WHERE d.objoid = '_morm'::regnamespace AND d.objsubid = 0;
RELEASE s;
COMMIT;
EOF
  BG=$!; sleep 1; "$SYNC" "$BIN" $P $S
  session $port app "$nm" "sleep 2; $SYNC $BIN $P $S" w$i
  wait $BG; sed 's/^/     /' "$BASE/d2.out"
  i=$((i + 1))
done
