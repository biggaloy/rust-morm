#!/bin/bash
# xmin_probe10: does a vacuum or ANALYZE take an xid? R-0981's read in a new session after each command,
# on a throwaway primary, TCP only, autovacuum off. Usage: xmin_probe10.sh BINDIR PORT NAME (run from a scratch dir).
set -e
BIN=$1; PORT=$2; NAME=$3
S=$PWD   # the scratch dir it runs from, never /tmp
export TMPDIR=$S
D=$S/vac-$NAME
rm -rf "$D"
"$BIN/initdb" -D "$D" -U postgres -A trust >/dev/null
cat >> "$D/postgresql.conf" <<EOF
port = $PORT
listen_addresses = '127.0.0.1'
unix_socket_directories = ''
autovacuum = off
lc_messages = 'C'
EOF
"$BIN/pg_ctl" -D "$D" -l "$D/log" -w start >/dev/null
P="$BIN/psql -X -q -At -h 127.0.0.1 -p $PORT -U postgres"
$P -c "CREATE DATABASE w"
$P -d w -c "CREATE TABLE m (i int); INSERT INTO m SELECT generate_series(1,1000); DELETE FROM m WHERE i BETWEEN 2 AND 990;"
$P -d w -c "CREATE TABLE t (i int); INSERT INTO t SELECT generate_series(1,1000); DELETE FROM t WHERE i > 10;"
READ="SELECT coalesce(d.description,'') || '|' || coalesce(d.xmin::text,'') || '|' || pg_catalog.pg_snapshot_xmin(pg_catalog.pg_current_snapshot())::text || '|' || pg_catalog.pg_snapshot_xmax(pg_catalog.pg_current_snapshot())::text FROM (SELECT) AS o LEFT JOIN pg_catalog.pg_description AS d ON d.objoid = (SELECT n.oid FROM pg_catalog.pg_namespace AS n WHERE n.nspname = '_morm') AND d.classoid = 'pg_catalog.pg_namespace'::pg_catalog.regclass AND d.objsubid = 0"
echo "start            $($P -d w -c "$READ")"
for cmd in "VACUUM m" "VACUUM t" "VACUUM (FREEZE) t" "VACUUM (ANALYZE) t" "ANALYZE t" "VACUUM (FULL) t" "CLUSTER t USING t_i" "VACUUM (FULL, FREEZE) t"; do
  if [ "$cmd" = "CLUSTER t USING t_i" ]; then $P -d w -c "CREATE INDEX t_i ON t (i)" ; echo "after index      $($P -d w -c "$READ")"; fi
  $P -d w -c "$cmd"
  printf '%-16s %s\n' "$cmd" "$($P -d w -c "$READ")"
done
"$BIN/pg_ctl" -D "$D" -w stop >/dev/null
rm -rf "$D"
