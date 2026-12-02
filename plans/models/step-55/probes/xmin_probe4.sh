#!/bin/bash
# probe 4: the xid horizon (the open question's recommended option). At open, one
# query reads <n>, the row's xmin X and the snapshot's xmin H0 (64-bit), and gives
# C = the first full xid at or after H0 whose low 32 bits are X. A later read counts
# the server changed when <n> or xmin differ, or when its snapshot's xmax N > C.
# Checks: a long transaction older than the last write (a spare change), its end,
# and the same on a hot standby.
# usage: xmin_probe4.sh BIN BASE PORT
set -e
BIN=$1; BASE=$2; P=$3; S=$((P+1))
. "$(dirname "$0")/xmin_lib.sh"
SYNC="$(cd "$(dirname "$0")" && pwd)/xmin_sync.sh"
mkdir -p "$BASE"; cd "$BASE"
trap 'for d in stb pri; do "$BIN/pg_ctl" -D "$BASE/$d" -m immediate stop >/dev/null 2>&1; done; true' EXIT
mkcluster "$BASE/pri" $P; start "$BASE/pri"
PSQL -p $P -c "CREATE SCHEMA _morm" >/dev/null; migrate $P
rm -rf "$BASE/stb"; "$BIN/pg_basebackup" -h 127.0.0.1 -p $P -U postgres -D "$BASE/stb" -R -X stream >/dev/null
sed -i "s/^port = $P/port = $S/" "$BASE/stb/postgresql.conf"; start "$BASE/stb"
echo "version $(PSQL -p $P -c 'SHOW server_version')"
OPENQ="WITH r AS (SELECT d.description AS t, d.xmin::text::bigint AS x,
  pg_snapshot_xmin(pg_current_snapshot())::text::bigint AS h0,
  pg_snapshot_xmax(pg_current_snapshot())::text::bigint AS n0
  FROM pg_catalog.pg_description d
  WHERE d.objoid = (SELECT oid FROM pg_catalog.pg_namespace WHERE nspname = '_morm')
    AND d.classoid = 'pg_catalog.pg_namespace'::pg_catalog.regclass AND d.objsubid = 0)
SELECT t, x, h0, n0, h0 + (((x - h0 % 4294967296) % 4294967296) + 4294967296) % 4294967296 AS c FROM r"
NOWQ="SELECT d.description AS t2, d.xmin::text::bigint AS x2,
  pg_snapshot_xmax(pg_current_snapshot())::text::bigint AS n2
  FROM pg_catalog.pg_description d
  WHERE d.objoid = (SELECT oid FROM pg_catalog.pg_namespace WHERE nspname = '_morm')
    AND d.classoid = 'pg_catalog.pg_namespace'::pg_catalog.regclass AND d.objsubid = 0"
session() { # port, label, shell command run between the open read and the later one
  "$BIN/psql" -X -q -A -t -v ON_ERROR_STOP=1 -h 127.0.0.1 -p $1 -U postgres -d postgres <<EOF
$OPENQ \gset
SELECT '  $2 open:  ' || :'t' || ' X=' || :x || ' H0=' || :h0 || ' N0=' || :n0 || ' C=' || :c || ' (C - N0 = ' || (:c - :n0) || ')';
\! $3
$NOWQ \gset
SELECT '  $2 later: ' || :'t2' || ' X=' || :x2 || ' N=' || :n2 || '  changed: ' ||
  CASE WHEN :'t2' <> :'t' THEN 'yes, <n>' WHEN :x2 <> :x THEN 'yes, xmin' WHEN :n2 > :c THEN 'yes, N > C (spare)' ELSE 'no' END;
EOF
}
W="\"$BIN/psql\" -X -q -h 127.0.0.1 -p $P -U postgres -d postgres"
echo "== no write while open, primary and standby"
session $P primary "true"; session $S standby "true"
echo "== a lowering and a migration back while open"
session $P primary "$W -c \"COMMENT ON SCHEMA _morm IS 'morm statement generation 0'\" && $(dirname "$0")/xmin_mig.sh $BIN $P postgres"
session $S standby "$W -c \"COMMENT ON SCHEMA _morm IS 'morm statement generation 0'\" && $(dirname "$0")/xmin_mig.sh $BIN $P postgres && $SYNC $BIN $P $S"
echo "== a transaction holding an xid since before the last write: sessions opened meanwhile"
"$BIN/psql" -X -q -h 127.0.0.1 -p $P -U postgres -d postgres -c "SELECT pg_current_xact_id(), pg_sleep(6)" >/dev/null &
LONG=$!; sleep 1; migrate $P; "$SYNC" "$BIN" $P $S
session $P primary "true"; session $S standby "true"
echo "== and once it has ended"
wait $LONG; "$SYNC" "$BIN" $P $S
session $P primary "true"; session $S standby "true"
