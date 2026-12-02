#!/bin/bash
# probe 3: pg_upgrade (17 to 18), dump and restore, and a restore into the live
# database with a session open: what happens to the comment row's (<n>, xmin)?
# usage: xmin_probe3.sh BIN17 BIN18 BASE PORT
set -e
B17=$1; B18=$2; BASE=$3; P=$4
mkdir -p "$BASE"; cd "$BASE"
trap 'for d in old new; do "$B17/pg_ctl" -D "$BASE/$d" -m immediate stop >/dev/null 2>&1; "$B18/pg_ctl" -D "$BASE/$d" -m immediate stop >/dev/null 2>&1; done; true' EXIT
BIN=$B17; . "$(dirname "$0")/xmin_lib.sh"
mkcluster "$BASE/old" $P; start "$BASE/old"
PSQL -p $P -c "CREATE DATABASE app" >/dev/null
PSQL -p $P -d app -c "CREATE SCHEMA _morm" >/dev/null
migrate $P app; migrate $P app; migrate $P app
PSQL -p $P -d app -c "DO \$\$ BEGIN FOR i IN 1..5000 LOOP PERFORM pg_current_xact_id(); COMMIT; END LOOP; END \$\$"
echo "== 17 before pg_upgrade: $(rd $P app); next $(PSQL -p $P -c "SELECT pg_snapshot_xmax(pg_current_snapshot())")"
stop "$BASE/old"
BIN=$B18; . "$(dirname "$0")/xmin_lib.sh"
rm -rf "$BASE/new"; "$B18/initdb" -D "$BASE/new" -U postgres -A trust --no-sync --no-data-checksums >/dev/null
sed -n '/^port/,$p' "$BASE/old/postgresql.conf" >> "$BASE/new/postgresql.conf"
mkdir -p "$BASE/upg"; ( cd "$BASE/upg" && "$B18/pg_upgrade" -b "$B17" -B "$B18" -d "$BASE/old" -D "$BASE/new" -U postgres -p $P -P $((P+1)) -s "${SOCKDIR:?set SOCKDIR to a short folder for pg_upgrade's sockets}" > "$BASE/upg.out" 2>&1 || { tail -20 "$BASE/upg.out"; exit 1; } )
start "$BASE/new"
echo "== 18 after pg_upgrade: $(rd $P app); next $(PSQL -p $P -c "SELECT pg_snapshot_xmax(pg_current_snapshot())")"
PSQL -p $P -d app -c "CREATE EXTENSION pageinspect" >/dev/null
echo "  page: $(PSQL -p $P -d app -c "$FROZENQ" | tail -1)"
echo "== a migration after pg_upgrade: $(migrate $P app; rd $P app)"
echo "== pg_dump, then pg_restore into a new database"
"$B18/pg_dump" -h 127.0.0.1 -p $P -U postgres -Fc -f "$BASE/app.dump" app
PSQL -p $P -c "CREATE DATABASE app2" >/dev/null
"$B18/pg_restore" -h 127.0.0.1 -p $P -U postgres -d app2 "$BASE/app.dump"
echo "  source: $(rd $P app)"; echo "  restored: $(rd $P app2)"
echo "== one session on app across a migration, then pg_restore --clean of the dump taken before it"
PSQL -p $P -d app <<EOF2
SELECT '  open:  ' || ($READQ) || ' pid=' || pg_backend_pid();
\! "$(dirname "$0")/xmin_mig.sh" "$B18" $P app
SELECT '  after a migration: ' || ($READQ);
\! "$B18/pg_restore" -h 127.0.0.1 -p $P -U postgres -d app --clean --if-exists "$BASE/app.dump"
SELECT '  after the restore: ' || ($READQ) || ' pid=' || pg_backend_pid();
EOF2
echo "== the same session-free check: the same text written again by hand"
before=$(rd $P app); setn $P "$(rd $P app | sed 's/.*generation \([0-9]*\).*/\1/')" app
echo "  $before  ->  $(rd $P app)"
