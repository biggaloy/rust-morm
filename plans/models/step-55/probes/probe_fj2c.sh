#!/bin/bash
# probe_fj2c.sh <pg bin dir> <tag> <scratch dir>: the owner's option (c) on the read at open's leftovers, on a primary and a hot
# standby. (1) A standby session opened while replay is paused reads n=5 at open; the primary's cutover sets n=6; the
# session's own read still finds its server's 5, the <n> it opened under. (2) After the replay, inside a transaction, its
# function's 22P02 inside a savepoint is as it is and the savepoint clears it; the transaction commits; then a read of
# <n> on that session, outside any transaction, finds 6, the read option (c) makes at a transaction's end. (3) A
# lowering by hand and a cutover that bring the comment back to the value a standby session opened under: its read finds
# that value again while its function fails as stale, and the pg_description row's xmin, read beside the comment,
# differs from the one it opened under (the open question's option (b)).
set -u
B=$1; T=$2
# the clusters go in the scratch folder given, the worktree's .claude/scratch; the sockets under ~/.claude/scratch
W="$3/pgc-$T"
SOCK="$HOME/.claude/scratch/fj2c-$T"
rm -rf "$W" "$SOCK"; mkdir -p "$W" "$SOCK"
export TMPDIR="$W"
P=55442; S=55443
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
RD="SELECT d.description || ' xmin ' || d.xmin FROM pg_description d WHERE d.objoid = '_morm'::regnamespace AND d.classoid = 'pg_namespace'::regclass"
CUT() { echo "BEGIN; ALTER TYPE st RENAME TO _morm_retired_st$1; ALTER TYPE _morm_retired_st$1 RENAME VALUE 'a' TO '_morm_retired_7c1e9a04b52fd38$1_a'; ALTER TYPE _morm_retired_st$1 RENAME VALUE 'b' TO '_morm_retired_7c1e9a04b52fd38$1_b'; CREATE TYPE st AS ENUM ('a','b'); COMMENT ON SCHEMA _morm IS '$2'; COMMIT;"; }
q $P "CREATE SCHEMA _morm; COMMENT ON SCHEMA _morm IS 'n=5'; CREATE TYPE st AS ENUM ('a','b'); CREATE TABLE src (id int, txt text); INSERT INTO src VALUES (1,'a');
CREATE FUNCTION f(p int) RETURNS text LANGUAGE plpgsql AS \$\$ DECLARE v st; BEGIN SELECT txt INTO v FROM src WHERE id = p; RETURN v::text; END \$\$;" >/dev/null
"$B/pg_basebackup" -h "$SOCK" -p $P -U postgres -D "$W/s" -R -X stream >/dev/null
sed -i "s/^port = $P/port = $S/" "$W/s/postgresql.conf"
echo "hot_standby = on" >> "$W/s/postgresql.conf"
"$B/pg_ctl" -D "$W/s" -l "$W/s.log" -w start >/dev/null
sleep 1
echo "== $T: $("$B/postgres" --version)"
echo "the comment's row on the primary at the start: $(q $P "$RD")"
# (1) and (2)
q $S "SELECT pg_wal_replay_pause()" >/dev/null
q $P "$(CUT 1 n=6)" >/dev/null
echo "(1) primary after the cutover: $(q $P "$RD"), f(1) = $(q $P 'SELECT f(1)')"
F="$W/k.in"; O="$W/k.out"; rm -f "$F" "$O"; mkfifo "$F"
"$B/psql" -X -h "$SOCK" -p $S -U postgres -d postgres -At -v VERBOSITY=verbose < "$F" > "$O" 2>&1 &
exec 7>"$F"
echo "SELECT '(1) k read at open: ' || ($RD) || ', pid ' || pg_backend_pid();" >&7
echo "SELECT '(1) k before replay, f(1) = ' || f(1);" >&7
echo "SELECT '(1) k own read while the primary holds n=6: ' || ($RD);" >&7
sleep 1
q $S "SELECT pg_wal_replay_resume()" >/dev/null
sleep 2
echo "BEGIN;" >&7
echo "SAVEPOINT s1; SELECT f(1);" >&7
echo "ROLLBACK TO SAVEPOINT s1; SELECT '(2) k savepoint cleared, in its transaction';" >&7
echo "SAVEPOINT s2; SELECT f(1);" >&7
echo "ROLLBACK TO SAVEPOINT s2; SELECT '(2) k savepoint cleared again'; COMMIT;" >&7
echo "SELECT '(2) k read at its transaction''s end, outside it: ' || ($RD) || ', pid ' || pg_backend_pid();" >&7
exec 7>&-
wait
sed 's/^/  /' "$O"
# (3) a lowering by hand and a cutover that bring the comment back to n=6, which a standby session opened under
F="$W/m.in"; O="$W/m.out"; rm -f "$F" "$O"; mkfifo "$F"
"$B/psql" -X -h "$SOCK" -p $S -U postgres -d postgres -At -v VERBOSITY=verbose < "$F" > "$O" 2>&1 &
exec 8>"$F"
echo "SELECT '(3) m read at open: ' || ($RD) || ', pid ' || pg_backend_pid();" >&8
echo "SELECT '(3) m f(1) = ' || f(1);" >&8
sleep 1
q $P "COMMENT ON SCHEMA _morm IS 'n=5'" >/dev/null
echo "(3) primary after the lowering by hand: $(q $P "$RD")"
q $P "$(CUT 2 n=6)" >/dev/null
echo "(3) primary after the cutover back to n=6: $(q $P "$RD")"
q $P "COMMENT ON SCHEMA _morm IS 'n=6'" >/dev/null
echo "(3) primary after the same text set again by hand: $(q $P "$RD")"
sleep 2
echo "SELECT '(3) m own read after the replay: ' || ($RD);" >&8
echo "SELECT f(1);" >&8
exec 8>&-
wait
sed 's/^/  /' "$O"
echo "(3) a session opened after it: $(q $S "$RD"), f(1) = $(q $S 'SELECT f(1)')"
"$B/pg_ctl" -D "$W/s" -m fast stop >/dev/null
"$B/pg_ctl" -D "$W/p" -m fast stop >/dev/null
rm -rf "$W" "$SOCK"
