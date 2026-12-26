#!/usr/bin/env bash
# A throwaway primary and streaming hot standby whose xid counter pg_resetwal
# moved round past the xmin of the _morm comment, as proofs.md's xid
# wraparound probe did, for step 14's stale-session test (T-0311).
#
# In the database `wrap` it makes the objects the test calls (`st`, `t`, the
# DECLARE v st function and stored text holding _morm_retired_x) and the
# comment `morm statement generation 2`, at xid X. Then three hops of
# pg_resetwal -x, to 1499463680 and 2998927360 in epoch 0, each after every
# database is frozen and a checkpoint, with a zeroed pg_xact segment where one
# is missing, and a last hop to X - 1 in epoch 1, so the next xid is the full
# xid one below E = 2^32 + X, whose low 32 bits are the comment's xmin. Nothing
# assigns an xid after that hop (autovacuum is off): the test takes E - 1 and
# E itself. The standby is made after the wrap with pg_basebackup -R.
#
# Reads BASE (an empty directory for both clusters and their sockets), PPORT
# and SPORT; needs the Postgres binaries on PATH. Leaves both servers running.
set -euo pipefail

primary=$BASE/primary
standby=$BASE/standby
mkdir -p "$BASE"
psqlp() { psql -h 127.0.0.1 -p "$PPORT" -U postgres -v ON_ERROR_STOP=1 -qtA "$@"; }

initdb -D "$primary" -U postgres -A trust >/dev/null
cat >>"$primary/postgresql.conf" <<CONF
port = $PPORT
listen_addresses = '127.0.0.1'
unix_socket_directories = '$BASE'
wal_level = replica
autovacuum = off
fsync = off
CONF
echo "host replication all 127.0.0.1/32 trust" >>"$primary/pg_hba.conf"
start() { pg_ctl -D "$primary" -l "$BASE/primary.log" -w start >/dev/null; }
stop() { pg_ctl -D "$primary" -w stop >/dev/null; }
start

psqlp -d postgres -c "CREATE DATABASE wrap"
psqlp -d wrap <<'SQL'
CREATE TYPE st AS ENUM ('a', 'b', 'c');
CREATE TABLE t (id int PRIMARY KEY, s st);
INSERT INTO t VALUES (1, 'a');
CREATE TABLE bad (v text);
INSERT INTO bad VALUES ('_morm_retired_x');
CREATE FUNCTION f_declare(p text) RETURNS text LANGUAGE plpgsql AS
  $$ DECLARE v st; BEGIN v := p; RETURN v::text; END $$;
CREATE FUNCTION f_bad() RETURNS text LANGUAGE plpgsql AS
  $$ DECLARE v st; BEGIN SELECT b.v INTO v FROM bad b; RETURN v::text; END $$;
CREATE SCHEMA _morm;
COMMENT ON SCHEMA _morm IS 'morm statement generation 2';
SQL
x=$(psqlp -d wrap -c "SELECT xmin FROM pg_description WHERE objoid = '_morm'::regnamespace AND classoid = 'pg_namespace'::regclass")
echo "The comment's xmin: $x"

# Every database frozen, template0 opened for it, then a checkpoint.
freeze() {
  psqlp -d postgres -c "UPDATE pg_database SET datallowconn = true WHERE datname = 'template0'"
  vacuumdb -h 127.0.0.1 -p "$PPORT" -U postgres --all --freeze --quiet
  psqlp -d postgres -c "UPDATE pg_database SET datallowconn = false WHERE datname = 'template0'"
  psqlp -d postgres -c "CHECKPOINT"
}
# The next xid set to $2 in epoch $1, with its pg_xact segment there.
hop() {
  stop
  pg_resetwal -e "$1" -x "$2" -D "$primary" >/dev/null
  local segment
  segment=$(printf '%04X' $(($2 / 1048576)))
  if [ ! -f "$primary/pg_xact/$segment" ]; then
    dd if=/dev/zero of="$primary/pg_xact/$segment" bs=8192 count=32 status=none
  fi
  start
}
freeze
hop 0 1499463680
freeze
hop 0 2998927360
freeze
hop 1 $((x - 1))
next=$(psqlp -d wrap -c "SELECT pg_snapshot_xmax(pg_current_snapshot())")
echo "The next xid: $next, E - 1 = $((4294967296 + x - 1))"
if [ "$next" != $((4294967296 + x - 1)) ]; then
  echo "The next xid isn't E - 1." >&2
  exit 1
fi

pg_basebackup -h 127.0.0.1 -p "$PPORT" -U postgres -D "$standby" -R -X stream
pg_ctl -D "$standby" -l "$BASE/standby.log" -w -o "-p $SPORT -c hot_standby=on -c hot_standby_feedback=off" start >/dev/null
recovery=$(psql -h 127.0.0.1 -p "$SPORT" -U postgres -d wrap -qtAc "SELECT pg_is_in_recovery()")
if [ "$recovery" != t ]; then
  echo "The server on $SPORT isn't a standby." >&2
  exit 1
fi
next=$(psqlp -d wrap -c "SELECT pg_snapshot_xmax(pg_current_snapshot())")
if [ "$next" != $((4294967296 + x - 1)) ]; then
  echo "Making the standby took an xid: the next is $next." >&2
  exit 1
fi
echo "The wrapped primary answers on $PPORT and its standby on $SPORT."
