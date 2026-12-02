#!/bin/bash
# probe_fj2.sh <pg bin dir> <tag>: a primary and a hot standby; a connection opened on the standby while its replay
# is paused after a cutover reads the old <n> as it opens and compiles the function against the old type; after the
# replay its read finds the new <n> and its call fails with the retired type's 22P02, while a connection opened after
# the replay reads the new <n> and answers
set -u
B=$1; T=$2
W="$(cd "$(dirname "$0")/.." && pwd)/pg-$T"
SOCK="$HOME/.claude/scratch/fj2s-$T"
rm -rf "$W" "$SOCK"; mkdir -p "$W" "$SOCK"
export TMPDIR="$W"
P=55432; S=55433
"$B/initdb" -D "$W/p" -A trust -U postgres >/dev/null
cat >> "$W/p/postgresql.conf" <<EOF
port = $P
listen_addresses = ''
unix_socket_directories = '$SOCK'
wal_level = replica
lc_messages = 'C'
log_error_verbosity = verbose
EOF
"$B/pg_ctl" -D "$W/p" -l "$W/p.log" -w start >/dev/null
q() { "$B/psql" -X -q -h "$SOCK" -p "$1" -U postgres -d postgres -v ON_ERROR_STOP=0 -v VERBOSITY=verbose -At -c "$2" 2>&1; }
q $P "CREATE SCHEMA _morm; COMMENT ON SCHEMA _morm IS 'n=5'; CREATE TYPE st AS ENUM ('a','b'); CREATE TABLE src (id int, txt text); INSERT INTO src VALUES (1,'a');
CREATE FUNCTION f(p int) RETURNS text LANGUAGE plpgsql AS \$\$ DECLARE v st; BEGIN SELECT txt INTO v FROM src WHERE id = p; RETURN v::text; END \$\$;" >/dev/null
"$B/pg_basebackup" -h "$SOCK" -p $P -U postgres -D "$W/s" -R -X stream >/dev/null
sed -i "s/^port = $P/port = $S/" "$W/s/postgresql.conf"
echo "hot_standby = on" >> "$W/s/postgresql.conf"
"$B/pg_ctl" -D "$W/s" -l "$W/s.log" -w start >/dev/null
sleep 1
echo "== $T: $("$B/postgres" --version)"
q $S "SELECT pg_wal_replay_pause()" >/dev/null
# the cutover, on the primary, in one transaction
q $P "BEGIN; ALTER TYPE st RENAME TO _morm_retired_st; ALTER TYPE _morm_retired_st RENAME VALUE 'a' TO '_morm_retired_7c1e9a04b52fd386_a'; ALTER TYPE _morm_retired_st RENAME VALUE 'b' TO '_morm_retired_7c1e9a04b52fd386_b'; CREATE TYPE st AS ENUM ('a','b'); COMMENT ON SCHEMA _morm IS 'n=6'; COMMIT;" >/dev/null
echo "primary after the cutover: f(1) = $(q $P 'SELECT f(1)'), comment = $(q $P "SELECT obj_description('_morm'::regnamespace)")"
# k2: one session on the standby, opened while its replay is paused, kept open across the replay
F="$W/k2.in"; O="$W/k2.out"; rm -f "$F" "$O"; mkfifo "$F"
"$B/psql" -X -h "$SOCK" -p $S -U postgres -d postgres -At -v VERBOSITY=verbose < "$F" > "$O" 2>&1 &
exec 7>"$F"
echo "SELECT 'read at open: ' || obj_description('_morm'::regnamespace) || ', pid ' || pg_backend_pid();" >&7
echo "SELECT 'k2 before replay, f(1) = ' || f(1);" >&7
sleep 1
q $S "SELECT pg_wal_replay_resume()" >/dev/null
sleep 2
echo "SELECT 'k2 after replay, comment = ' || obj_description('_morm'::regnamespace) || ', pid ' || pg_backend_pid();" >&7
echo "SELECT 'k2 after replay, f(1) = ' || f(1);" >&7
echo "BEGIN; SAVEPOINT s; SELECT f(1); ROLLBACK TO SAVEPOINT s; SELECT 'k2 savepoint cleared'; COMMIT;" >&7
exec 7>&-
wait
sed 's/^/  /' "$O"
echo "k3, opened after the replay: read at open $(q $S "SELECT obj_description('_morm'::regnamespace)"), f(1) = $(q $S 'SELECT f(1)')"
"$B/pg_ctl" -D "$W/s" -m fast stop >/dev/null
"$B/pg_ctl" -D "$W/p" -m fast stop >/dev/null
rm -rf "$W" "$SOCK"
