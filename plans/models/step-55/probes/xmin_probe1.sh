#!/bin/bash
# probe 1: does the comment row's xmin change at every write, and only then,
# on a primary and a standby, through vacuum, freeze, VACUUM FULL and autovacuum?
# usage: xmin_probe1.sh BIN BASE PORT
set -e
BIN=$1; BASE=$2; P=$3; S=$((P+1))
. "$(dirname "$0")/xmin_lib.sh"
mkdir -p "$BASE"; cd "$BASE"
trap 'for d in stb pri; do "$BIN/pg_ctl" -D "$BASE/$d" -m immediate stop >/dev/null 2>&1; done' EXIT
mkcluster "$BASE/pri" $P; start "$BASE/pri"
echo "version: $(PSQL -p $P -c 'SHOW server_version')"
PSQL -p $P -c "CREATE EXTENSION pageinspect; CREATE SCHEMA _morm; CREATE ROLE nobody LOGIN;" >/dev/null
rm -rf "$BASE/stb"; "$BIN/pg_basebackup" -h 127.0.0.1 -p $P -U postgres -D "$BASE/stb" -R -X stream >/dev/null
sed -i "s/^port = $P/port = $S/" "$BASE/stb/postgresql.conf"; start "$BASE/stb"
SYNC="$(dirname "$0")/xmin_sync.sh"; case "$SYNC" in /*) ;; *) SYNC="$PWD/$SYNC";; esac
both() { echo "  primary: $(rd $P)"; "$SYNC" "$BIN" $P $S; echo "  standby: $(rd $S)"; }
echo "== no comment yet"; both
echo "== migration 1"; migrate $P; both
echo "== migration 2"; migrate $P; both
echo "== read by a role with no grant"; echo "  $(PSQL -p $P -U nobody -d postgres -c "$READQ")"
echo "== a write rolled back"; PSQL -p $P -c "BEGIN; COMMENT ON SCHEMA _morm IS 'morm statement generation 9'; ROLLBACK;"; both
echo "== same text written again"; setn $P 2; both
echo "== lowering to 1 by hand"; setn $P 1; both
echo "== migration back to 2"; migrate $P; both
echo "== migration to 3, lowering to 2 by hand"; migrate $P; setn $P 2; both
echo "== two writes in one transaction, 5 then 2"; PSQL -p $P -c "BEGIN; COMMENT ON SCHEMA _morm IS 'morm statement generation 5'; COMMENT ON SCHEMA _morm IS 'morm statement generation 2'; COMMIT;"; both
echo "== write in a savepoint, released"; PSQL -p $P -c "BEGIN; SELECT pg_current_xact_id(); SAVEPOINT a; COMMENT ON SCHEMA _morm IS 'morm statement generation 2'; RELEASE a; SELECT pg_current_xact_id(); COMMIT;" | tr '\n' ' '; echo; both
echo "== comment dropped (IS NULL), then a migration"; PSQL -p $P -c "COMMENT ON SCHEMA _morm IS NULL"; both; migrate $P; both
echo "== schema dropped and made again, then a migration"; PSQL -p $P -c "DROP SCHEMA _morm; CREATE SCHEMA _morm"; migrate $P; both
setn $P 7; PSQL -p $P -c "SELECT pg_current_xact_id()" >/dev/null
echo "== set to 7; frozen bits before any vacuum"; both; echo "  page: $(PSQL -p $P -c "$FROZENQ" | tail -1)"
echo "== VACUUM pg_description"; PSQL -p $P -c "VACUUM pg_description"; both; echo "  page: $(PSQL -p $P -c "$FROZENQ" | tail -1)"
echo "== VACUUM FREEZE pg_description"; PSQL -p $P -c "VACUUM FREEZE pg_description"; both; echo "  page: $(PSQL -p $P -c "$FROZENQ" | tail -1)"
"$SYNC" "$BIN" $P $S; echo "  standby page: $(PSQL -p $S -c "$FROZENQ" | tail -1)"
echo "== VACUUM FULL pg_description"; PSQL -p $P -c "VACUUM FULL pg_description"; both; echo "  page: $(PSQL -p $P -c "$FROZENQ" | tail -1)"
echo "== VACUUM FULL FREEZE pg_description"; PSQL -p $P -c "VACUUM (FULL, FREEZE) pg_description"; both; echo "  page: $(PSQL -p $P -c "$FROZENQ" | tail -1)"
echo "== CLUSTER pg_description"; PSQL -p $P -c "CLUSTER pg_description USING pg_description_o_c_o_index" 2>&1 | head -2; both
echo "== vacuumdb --all --freeze"; "$BIN/vacuumdb" -h 127.0.0.1 -p $P -U postgres --all --freeze -q; both
echo "== a write after freezing"; migrate $P; both; echo "  page: $(PSQL -p $P -c "$FROZENQ" | tail -1)"
echo "== autovacuum's freezing: freeze_max_age 100000, min_age 0, xids burnt"
PSQL -p $P -c "ALTER SYSTEM SET autovacuum = on" -c "ALTER SYSTEM SET autovacuum_freeze_max_age = 100000" -c "ALTER SYSTEM SET vacuum_freeze_min_age = 0" -c "ALTER SYSTEM SET autovacuum_naptime = 1" >/dev/null
stop "$BASE/pri"; start "$BASE/pri"
before=$(PSQL -p $P -c "SELECT relfrozenxid FROM pg_class WHERE relname='pg_description'")
PSQL -p $P -c "DO \$\$ BEGIN FOR i IN 1..130000 LOOP PERFORM pg_current_xact_id(); COMMIT; END LOOP; END \$\$"
for i in $(seq 1 60); do
  after=$(PSQL -p $P -c "SELECT relfrozenxid FROM pg_class WHERE relname='pg_description'")
  [ "$after" != "$before" ] && break; sleep 1
done
echo "  pg_description relfrozenxid $before -> $after; last autovacuum: $(PSQL -p $P -c "SELECT last_autovacuum FROM pg_stat_sys_tables WHERE relname='pg_description'")"
both; echo "  page: $(PSQL -p $P -c "$FROZENQ" | tail -1)"
"$SYNC" "$BIN" $P $S; echo "  standby page: $(PSQL -p $S -c "$FROZENQ" | tail -1)"
echo "== one standby session across a lowering and a migration back on the primary"
PSQL -p $S <<EOF
SELECT 'open:  ' || ($READQ) || ' pid=' || pg_backend_pid();
\! "$BIN/psql" -X -q -h 127.0.0.1 -p $P -U postgres -c "COMMENT ON SCHEMA _morm IS 'morm statement generation 7'"
\! "$SYNC" "$BIN" $P $S
SELECT 'mid:   ' || ($READQ);
\! "$BIN/psql" -X -q -h 127.0.0.1 -p $P -U postgres -c "COMMENT ON SCHEMA _morm IS 'morm statement generation 8'"
\! "$SYNC" "$BIN" $P $S
SELECT 'later: ' || ($READQ);
\! "$BIN/psql" -X -q -h 127.0.0.1 -p $P -U postgres -c "VACUUM (FREEZE) pg_description" -c "VACUUM FULL pg_description" -c CHECKPOINT
\! "$SYNC" "$BIN" $P $S
SELECT 'after VACUUM FREEZE and FULL: ' || ($READQ);
SELECT 'snapshot on the standby: ' || pg_current_snapshot()::text || ' pid=' || pg_backend_pid();
EOF
stop "$BASE/stb"; stop "$BASE/pri"
