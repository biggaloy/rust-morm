#!/bin/bash
# probe 8: the thirty-third review's FK1 and FK2, with the one statement morm sends for
# every read of <n>, on a primary and a hot standby:
#   A. no comment row at the open (FK1, the review's probe 1): a session opens with no
#      `_morm` comment, compiles a `DECLARE v st` function, a migration swaps the type and
#      writes the comment, the comment is removed again (DROP SCHEMA _morm, or
#      COMMENT ON SCHEMA _morm IS NULL), and the session reads again and calls the
#      function. Each later read is judged three ways: the rule as written now, C = the
#      open's lowest running xid when there's no row (option (a)); the old text's gap,
#      C computed as for an xmin of 0; and C from the open's next xid. Also no write
#      between, and an unrelated xid between (the spare while there's no comment).
#   B. the review's probe 5: no comment; T1 and T2 take xids and stay open, T3 takes one
#      and commits; a session opens; T1 sets the comment and commits, T2 removes it and
#      commits; the session reads again.
#   C. a prepared transaction across the comment's write (FK2): sessions opened after
#      it, with idle_in_transaction_session_timeout, after a restart of both servers, and
#      after COMMIT PREPARED.
# usage: xmin_probe8.sh BIN BASE PORT   (TMPDIR set to a folder on disk)
set -e
BIN=$1; BASE=$2; P=$3; S=$((P+1))
. "$(dirname "$0")/xmin_lib.sh"
HERE="$(cd "$(dirname "$0")" && pwd)"
SYNC="$HERE/xmin_sync.sh"
mkdir -p "$BASE"; cd "$BASE"
trap 'for d in stb pri; do "$BIN/pg_ctl" -D "$BASE/$d" -m immediate stop >/dev/null 2>&1; done; true' EXIT
READ="SELECT d.description, d.xmin::text, pg_catalog.pg_snapshot_xmin(pg_catalog.pg_current_snapshot())::text, pg_catalog.pg_snapshot_xmax(pg_catalog.pg_current_snapshot())::text FROM (SELECT) AS o LEFT JOIN pg_catalog.pg_description AS d ON d.objoid = (SELECT n.oid FROM pg_catalog.pg_namespace AS n WHERE n.nspname = '_morm') AND d.classoid = 'pg_catalog.pg_namespace'::pg_catalog.regclass AND d.objsubid = 0"
OPENQ="WITH r AS ($READ) SELECT coalesce(r.description, '') AS t, coalesce(r.xmin, '') AS x, r.pg_snapshot_xmin AS h0, r.pg_snapshot_xmax AS n0 FROM r \\gset"
# C three ways: as written now (no row: C = H0); the old gap (no row: as for an xmin of 0); from the open's next xid
CQ="SELECT :h0::bigint + coalesce((((nullif(:'x', '')::bigint - :h0::bigint % 4294967296) % 4294967296) + 4294967296) % 4294967296, 0) AS c,
  :h0::bigint + (((coalesce(nullif(:'x', '')::bigint, 0) - :h0::bigint % 4294967296) % 4294967296) + 4294967296) % 4294967296 AS c_old,
  :n0::bigint AS c_n0 \\gset"
LATERQ="WITH r AS ($READ) SELECT coalesce(r.description, '') AS t2, coalesce(r.xmin, '') AS x2, r.pg_snapshot_xmax AS n2 FROM r \\gset"
V() { echo "CASE WHEN :'t2' <> :'t' THEN 'changed: <n>' WHEN :'x2' <> :'x' THEN 'changed: xmin' WHEN :n2::bigint > :$1::bigint THEN 'changed: N ' || :n2 || ' > ' || :$1 ELSE 'UNCHANGED' END"; }
VERDICT="SELECT $(V c) AS v, $(V c_old) AS v_old, $(V c_n0) AS v_n0 \\gset"
session() { # port, label, shell command between the open read and the later one, database, call f (1 or 0)
  "$BIN/psql" -X -q -A -t -v ON_ERROR_STOP=1 -h 127.0.0.1 -p $1 -U postgres -d $4 <<EOF
$OPENQ
$CQ
SELECT '  $2 open:  ' || coalesce(nullif(:'t', ''), '<no row>') || ' | xmin ' || coalesce(nullif(:'x', ''), '<none>') || ' | H0 ' || :h0 || ' N0 ' || :n0 || ' | C ' || :c || ' (old gap: ' || :c_old || ', from N0: ' || :c_n0 || ') pid ' || pg_backend_pid();
\if $5
SELECT '  $2 f(1) after the open: ' || f(1);
\endif
\! $3
$LATERQ
$VERDICT
SELECT '  $2 later: ' || coalesce(nullif(:'t2', ''), '<no row>') || ' | xmin ' || coalesce(nullif(:'x2', ''), '<none>') || ' | N ' || :n2 || ' pid ' || pg_backend_pid();
SELECT '    as written (no row: C = H0): ' || :'v';
SELECT '    the old gap (no row: C as for xmin 0): ' || :'v_old';
SELECT '    C from the open''s next xid: ' || :'v_n0';
\if $5
\set ON_ERROR_STOP 0
\set VERBOSITY sqlstate
SELECT '  $2 f(1) later, same pid: ' || f(1);
\echo '  ^ (an ERROR line above is the stale session''s error)'
\endif
EOF
}
nextxid() { PSQL -p $1 -c "SELECT pg_snapshot_xmax(pg_current_snapshot())"; }
mkstandby() {
  rm -rf "$BASE/stb"; "$BIN/pg_basebackup" -h 127.0.0.1 -p $P -U postgres -D "$BASE/stb" -R -X stream >/dev/null
  sed -i "s/^port = $P/port = $S/" "$BASE/stb/postgresql.conf"; start "$BASE/stb"
}
setupdb() { # db, whether _morm exists (with no comment)
  PSQL -p $P -c "CREATE DATABASE $1" >/dev/null
  PSQL -p $P -d $1 -c "CREATE TYPE st AS ENUM ('a', 'b'); CREATE TABLE src (id int, txt text); INSERT INTO src VALUES (1, 'a');
CREATE FUNCTION f(p int) RETURNS text LANGUAGE plpgsql AS \$\$ DECLARE v st; BEGIN SELECT txt INTO v FROM src WHERE id = p; RETURN v::text; END \$\$;" >/dev/null
  if [ "$2" = 1 ]; then PSQL -p $P -d $1 -c "CREATE SCHEMA _morm" >/dev/null; fi
}
# a migration as the review's: the type swapped and kept under a retired name, labels renamed, the comment written
MIG() { echo "\"$BIN/psql\" -X -q -h 127.0.0.1 -p $P -U postgres -d $1 -c \"BEGIN; CREATE SCHEMA IF NOT EXISTS _morm; ALTER TYPE st RENAME TO _morm_retired_st; ALTER TYPE _morm_retired_st RENAME VALUE 'a' TO '_morm_retired_0123456789abcdef_a'; ALTER TYPE _morm_retired_st RENAME VALUE 'b' TO '_morm_retired_0123456789abcdef_b'; CREATE TYPE st AS ENUM ('a', 'b'); CREATE OPERATOR _morm.### (LEFTARG = int4, RIGHTARG = int4, FUNCTION = int4eq); DROP OPERATOR _morm.### (int4, int4); COMMENT ON SCHEMA _morm IS 'morm statement generation 1'; COMMIT;\""; }
RM() { # db, how
  if [ "$2" = drop ]; then echo "\"$BIN/psql\" -X -q -h 127.0.0.1 -p $P -U postgres -d $1 -c 'DROP SCHEMA _morm'";
  else echo "\"$BIN/psql\" -X -q -h 127.0.0.1 -p $P -U postgres -d $1 -c 'COMMENT ON SCHEMA _morm IS NULL'"; fi
}
mkcluster "$BASE/pri" $P
echo "max_prepared_transactions = 5" >> "$BASE/pri/postgresql.conf"
start "$BASE/pri"
mkstandby
echo "version $(PSQL -p $P -c 'SHOW server_version')"

echo "== A. no comment row at the open, the comment written and removed again (FK1)"
for c in "pri drop" "pri null" "stb drop" "stb null"; do
  set -- $c; db="a_$1_$2"; port=$P; [ $1 = stb ] && port=$S
  setupdb $db $([ $2 = null ] && echo 1 || echo 0); "$SYNC" "$BIN" $P $S
  echo "  -- $([ $1 = pri ] && echo primary || echo standby), removed by $([ $2 = drop ] && echo 'DROP SCHEMA _morm' || echo 'COMMENT ON SCHEMA _morm IS NULL')"
  session $port "$1" "$(MIG $db) && $(RM $db $2) && $SYNC $BIN $P $S" $db 1 2>&1
  echo "  a new session's f(1): $(PSQL -p $port -d $db -c 'SELECT f(1)')"
done
echo "  -- no write between, primary and standby"
setupdb a_quiet 0; "$SYNC" "$BIN" $P $S
session $P pri true a_quiet 0; session $S stb true a_quiet 0
echo "  -- an unrelated transaction with an xid between (the spare while there's no comment)"
session $P pri "\"$BIN/psql\" -X -q -h 127.0.0.1 -p $P -U postgres -d postgres -c 'CREATE TABLE IF NOT EXISTS unrelated (i int)'" a_quiet 0
session $S stb "\"$BIN/psql\" -X -q -h 127.0.0.1 -p $P -U postgres -d postgres -c 'DROP TABLE IF EXISTS unrelated' && $SYNC $BIN $P $S" a_quiet 0

echo "== B. the review's probe 5: the row written and removed by transactions that took their xids before the open"
for side in pri stb; do
  port=$P; [ $side = stb ] && port=$S
  db="b_$side"; setupdb $db 1; "$SYNC" "$BIN" $P $S
  rm -f "$BASE/t1.in" "$BASE/t2.in"; mkfifo "$BASE/t1.in" "$BASE/t2.in"
  "$BIN/psql" -X -q -A -t -h 127.0.0.1 -p $P -U postgres -d $db < "$BASE/t1.in" > "$BASE/t1.out" 2>&1 &
  T1=$!
  "$BIN/psql" -X -q -A -t -h 127.0.0.1 -p $P -U postgres -d $db < "$BASE/t2.in" > "$BASE/t2.out" 2>&1 &
  T2=$!
  exec 3>"$BASE/t1.in" 4>"$BASE/t2.in"
  echo "BEGIN; SELECT 'T1 xid ' || pg_current_xact_id();" >&3
  sleep 0.3
  echo "BEGIN; SELECT 'T2 xid ' || pg_current_xact_id();" >&4
  sleep 0.3
  PSQL -p $P -d $db -c "BEGIN; SELECT 'T3 xid ' || pg_current_xact_id(); COMMIT;" > "$BASE/t3.out"
  # T1 and T2 have written no WAL yet: a running-xacts record tells the standby they run, as a write of theirs would
  # pg_current_wal_lsn() can be behind that record, so wait for the insert position, flushed
  lsn=$(PSQL -p $P -c "SELECT pg_log_standby_snapshot()")
  PSQL -p $P -c "SELECT pg_switch_wal()" >/dev/null
  for i in $(seq 1 300); do [ "$(PSQL -p $S -c "SELECT pg_last_wal_replay_lsn() >= '$lsn'")" = t ] && break; sleep 0.1; done
  echo "  the standby's snapshot before the open: $(PSQL -p $S -c "SELECT pg_current_snapshot()")"
  cat > "$BASE/between.sh" <<EOF
echo "COMMENT ON SCHEMA _morm IS 'morm statement generation 1'; COMMIT;" >&3
sleep 0.5
"$BIN/psql" -X -q -A -t -h 127.0.0.1 -p $P -U postgres -d $db -c "$READ" | sed 's/^/  another session after T1: /'
echo "COMMENT ON SCHEMA _morm IS NULL; COMMIT;" >&4
sleep 0.5
"$SYNC" "$BIN" $P $S
EOF
  echo "  -- $([ $side = pri ] && echo primary || echo standby)"
  session $port $side "bash $BASE/between.sh" $db 0
  exec 3>&- 4>&-; wait $T1 $T2 || true
  echo "  $(head -1 "$BASE/t1.out"), $(head -1 "$BASE/t2.out"), $(head -1 "$BASE/t3.out")"
done

echo "== C. a prepared transaction across the comment's write (FK2)"
PSQL -p $P -c "CREATE DATABASE c_prep" >/dev/null
PSQL -p $P -d c_prep -c "CREATE SCHEMA _morm; COMMENT ON SCHEMA _morm IS 'morm statement generation 1'; CREATE TABLE held (i int)" >/dev/null
PSQL -p $P -d c_prep -c "BEGIN; INSERT INTO held VALUES (1); SELECT 'prepared transaction xid ' || pg_current_xact_id(); PREPARE TRANSACTION 'held';"
PSQL -p $P -d c_prep -c "COMMENT ON SCHEMA _morm IS 'morm statement generation 2'"; "$SYNC" "$BIN" $P $S
echo "  the comment's xmin: $(PSQL -p $P -d c_prep -c "SELECT d.xmin FROM pg_description d WHERE d.objoid = '_morm'::regnamespace AND d.objsubid = 0")"
session $P pri true c_prep 0; session $S stb true c_prep 0
echo "  -- idle_in_transaction_session_timeout = 1s, 2 s later, no session from that transaction"
PSQL -p $P -c "ALTER SYSTEM SET idle_in_transaction_session_timeout = '1s'" >/dev/null; PSQL -p $P -c "SELECT pg_reload_conf()" >/dev/null
sleep 2
echo "  sessions: $(PSQL -p $P -c "SELECT count(*) FROM pg_stat_activity WHERE backend_type = 'client backend' AND pid <> pg_backend_pid()"), pg_prepared_xacts: $(PSQL -p $P -c "SELECT count(*) || ' (' || string_agg(gid || ' xid ' || transaction, ', ') || ')' FROM pg_prepared_xacts")"
session $P pri true c_prep 0; session $S stb true c_prep 0
echo "  -- after a restart of the primary and the standby"
stop "$BASE/stb"; stop "$BASE/pri"; start "$BASE/pri"; start "$BASE/stb"; "$SYNC" "$BIN" $P $S
echo "  pg_prepared_xacts after the restart: $(PSQL -p $P -c "SELECT count(*) FROM pg_prepared_xacts")"
session $P pri true c_prep 0; session $S stb true c_prep 0
echo "  -- after COMMIT PREPARED"
PSQL -p $P -d c_prep -c "COMMIT PREPARED 'held'"; "$SYNC" "$BIN" $P $S
PSQL -p $P -c "SELECT pg_log_standby_snapshot()" >/dev/null; "$SYNC" "$BIN" $P $S
session $P pri true c_prep 0; session $S stb true c_prep 0
