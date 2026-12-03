#!/bin/bash
# xmin_probe11: which vacuums and ANALYZEs take an xid, by what the command does, at each wal_level.
# For each case a fresh table is set up, then the server's next xid, pg_snapshot_xmax(pg_current_snapshot()),
# is read in a new session before and after the command; "took" is after minus before.
# Throwaway primary, TCP only, autovacuum off, lc_messages C.
# Usage: xmin_probe11.sh BINDIR PORT NAME WAL_LEVEL   (run from a scratch dir, never /tmp)
#   WAL_LEVEL is minimal, replica or logical.
set -e
BIN=$1; PORT=$2; NAME=$3; WAL=$4
S=$PWD
export TMPDIR=$S
D=$S/vac11-$NAME-$WAL
rm -rf "$D"
"$BIN/initdb" -D "$D" -U postgres -A trust >/dev/null
cat >> "$D/postgresql.conf" <<EOF
port = $PORT
listen_addresses = '127.0.0.1'
unix_socket_directories = ''
autovacuum = off
lc_messages = 'C'
wal_level = $WAL
EOF
if [ "$WAL" = minimal ]; then echo "max_wal_senders = 0" >> "$D/postgresql.conf"; fi
"$BIN/pg_ctl" -D "$D" -l "$D/log" -w start >/dev/null
trap '"$BIN/pg_ctl" -D "$D" -w stop >/dev/null 2>&1 || true; rm -rf "$D"' EXIT
P="$BIN/psql -X -q -At -v ON_ERROR_STOP=1 -h 127.0.0.1 -p $PORT -U postgres"
$P -c "CREATE DATABASE w"
NX="SELECT pg_catalog.pg_snapshot_xmax(pg_catalog.pg_current_snapshot())"
echo "# $("$BIN/postgres" --version), wal_level = $($P -d w -c 'SHOW wal_level')"
printf '%-44s %-40s %s\n' "setup" "command" "before -> after (took)"
n=0
probe() {  # $1 setup kind, $2 command (the table is named t)
  n=$((n+1))
  $P -d w -c "DROP TABLE IF EXISTS t"
  case $1 in
    middle) $P -d w -c "CREATE TABLE t (i int); INSERT INTO t SELECT generate_series(1,1000); DELETE FROM t WHERE i BETWEEN 2 AND 990;" ;;
    clean)  $P -d w -c "CREATE TABLE t (i int); INSERT INTO t SELECT generate_series(1,1000);" ;;
    end)    $P -d w -c "CREATE TABLE t (i int); INSERT INTO t SELECT generate_series(1,1000); DELETE FROM t WHERE i > 10;" ;;
    all)    $P -d w -c "CREATE TABLE t (i int); INSERT INTO t SELECT generate_series(1,1000); DELETE FROM t;" ;;
    end-truncated) $P -d w -c "CREATE TABLE t (i int); INSERT INTO t SELECT generate_series(1,1000); DELETE FROM t WHERE i > 10;"
                   $P -d w -c "VACUUM t" ;;
    empty)  $P -d w -c "CREATE TABLE t (i int);" ;;
    rows)   $P -d w -c "CREATE TABLE t (i int); INSERT INTO t SELECT generate_series(1,1000);" ;;
    analyzed) $P -d w -c "CREATE TABLE t (i int); INSERT INTO t SELECT generate_series(1,1000);"
              $P -d w -c "ANALYZE t" ;;
    indexed) $P -d w -c "CREATE TABLE t (i int); INSERT INTO t SELECT generate_series(1,1000); DELETE FROM t WHERE i > 10; CREATE INDEX t_i ON t (i);" ;;
  esac
  local pages_before; pages_before=$($P -d w -c "SELECT pg_catalog.pg_relation_size('t') / 8192")
  local b; b=$($P -d w -c "$NX")
  $P -d w -c "$2"
  local a; a=$($P -d w -c "$NX")
  local pages_after; pages_after=$($P -d w -c "SELECT pg_catalog.pg_relation_size('t') / 8192")
  printf '%-44s %-40s %s -> %s (%d)  pages %s -> %s\n' "$1" "$2" "$b" "$a" $((a-b)) "$pages_before" "$pages_after"
}
probe middle        "VACUUM t"
probe clean         "VACUUM t"
probe end           "VACUUM t"
probe all           "VACUUM t"
probe end           "VACUUM (FREEZE) t"
probe end-truncated "VACUUM (FREEZE) t"
probe middle        "VACUUM (FREEZE) t"
probe end           "VACUUM (FREEZE, TRUNCATE true) t"
probe end           "VACUUM (TRUNCATE false) t"
probe end           "VACUUM (FREEZE, TRUNCATE false) t"
probe empty         "ANALYZE t"
probe rows          "ANALYZE t"
probe analyzed      "ANALYZE t"
probe all           "ANALYZE t"
probe empty         "VACUUM (ANALYZE) t"
probe middle        "VACUUM (ANALYZE) t"
probe end           "VACUUM (ANALYZE, TRUNCATE false) t"
probe rows          "VACUUM (FULL) t"
probe empty         "VACUUM (FULL) t"
probe rows          "VACUUM (FULL, FREEZE) t"
probe indexed       "CLUSTER t USING t_i"
echo "# $n cases"
