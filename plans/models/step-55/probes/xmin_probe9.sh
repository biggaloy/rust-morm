#!/bin/bash
# xmin_probe9.sh <pg bin dir> <port> (TMPDIR set to a folder on disk; the throwaway cluster goes there): FL1, spare (iii)'s start on a primary with no _morm comment.
# Each "read" is R-0981's statement; prints description|xmin|snapshot xmin|snapshot xmax.
# A: nothing running at the open: H0 is the next xid; a later read is unchanged until a transaction with an xid ends.
# B: A takes an xid, B takes one, A commits after B began; a session opens with B running: H0 is B's xid; nothing
#    changes the later read until B (at H0) ends.
set -u
B=$1; P=$2
H="${TMPDIR:?set TMPDIR to a folder on disk, as the other probes need}"
D="$H/pg9-$P"; rm -rf "$D"
"$B/initdb" -D "$D" -A trust -U postgres >/dev/null
cat >> "$D/postgresql.conf" <<EOF
port = $P
listen_addresses = '127.0.0.1'
unix_socket_directories = ''
lc_messages = 'C'
autovacuum = off
EOF
"$B/pg_ctl" -D "$D" -l "$D/log" -w start >/dev/null
Q() { "$B/psql" -h 127.0.0.1 -p "$P" -U postgres -d postgres -XAtq "$@"; }
READ="SELECT d.description, d.xmin::text, pg_catalog.pg_snapshot_xmin(pg_catalog.pg_current_snapshot())::text, pg_catalog.pg_snapshot_xmax(pg_catalog.pg_current_snapshot())::text FROM (SELECT) AS o LEFT JOIN pg_catalog.pg_description AS d ON d.objoid = (SELECT n.oid FROM pg_catalog.pg_namespace AS n WHERE n.nspname = '_morm') AND d.classoid = 'pg_catalog.pg_namespace'::pg_catalog.regclass AND d.objsubid = 0"
echo "version: $(Q -c 'SHOW server_version')"
echo "-- A: nothing running at the open"
o=$(Q -c "$READ"); echo "open:  $o"
sleep 0.3; echo "later, nothing run: $(Q -c "$READ")"
Q -c "SELECT 1" >/dev/null; echo "later, a statement with no xid: $(Q -c "$READ")"
x=$(Q -c "SELECT txid_current()"); echo "a transaction took and ended xid $x"
echo "later: $(Q -c "$READ")"
echo "-- B: A below H0 ends after B began; B at H0 runs at the open"
F="$H/fifo9-$P"; rm -f "$F.a" "$F.b"; mkfifo "$F.a" "$F.b"
( "$B/psql" -h 127.0.0.1 -p "$P" -U postgres -d postgres -XAtq < "$F.a" > "$H/a9-$P.out" ) &
( "$B/psql" -h 127.0.0.1 -p "$P" -U postgres -d postgres -XAtq < "$F.b" > "$H/b9-$P.out" ) &
exec 7>"$F.a" 8>"$F.b"
echo "BEGIN; SELECT 'A', txid_current();" >&7; sleep 0.3
echo "BEGIN; SELECT 'B', txid_current();" >&8; sleep 0.3
echo "COMMIT;" >&7; sleep 0.3
cat "$H/a9-$P.out" "$H/b9-$P.out"
o=$(Q -c "$READ"); echo "open with B running: $o"
sleep 0.3; echo "later, A ended before the open, B running: $(Q -c "$READ")"
echo "COMMIT;" >&8; sleep 0.3
echo "later, after B ended: $(Q -c "$READ")"
exec 7>&- 8>&-
wait
rm -f "$F.a" "$F.b" "$H/a9-$P.out" "$H/b9-$P.out"
"$B/pg_ctl" -D "$D" -w stop >/dev/null
rm -rf "$D"
