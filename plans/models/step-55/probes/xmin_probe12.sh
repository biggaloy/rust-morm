#!/bin/bash
# xmin_probe12: a vacuum that tries to truncate a table's end and is refused truncation's lock (the forty-first
# review's FS1), beside probe 11. Same method: a fresh table per case, the server's next xid,
# pg_snapshot_xmax(pg_current_snapshot()), read in a new session before and after the command, and the table's
# size in pages before and after. In the "held" cases another session holds ACCESS SHARE on the table
# (BEGIN; LOCK t IN ACCESS SHARE MODE; SELECT pg_sleep(9)) through the whole vacuum, which gives up on
# truncation after about five seconds; the VERBOSE runs show Postgres's own message for it. Controls: the same
# case with no lock held, TRUNCATE false with the lock held, and dead rows at the end too few for a vacuum to
# try truncation (one empty page of 59, below a sixteenth of the table).
# Throwaway primary, TCP only, autovacuum off, lc_messages C.
# Usage: xmin_probe12.sh BINDIR PORT NAME WAL_LEVEL   (run from a scratch dir, never /tmp)
#   WAL_LEVEL is minimal, replica or logical.
set -e
BIN=$1; PORT=$2; NAME=$3; WAL=$4
S=$PWD
export TMPDIR=$S
D=$S/vac12-$NAME-$WAL
rm -rf "$D"
"$BIN/initdb" -D "$D" -U postgres -A trust >/dev/null
cat >> "$D/postgresql.conf" <<CONF
port = $PORT
listen_addresses = '127.0.0.1'
unix_socket_directories = ''
autovacuum = off
lc_messages = 'C'
wal_level = $WAL
CONF
if [ "$WAL" = minimal ]; then echo "max_wal_senders = 0" >> "$D/postgresql.conf"; fi
"$BIN/pg_ctl" -D "$D" -l "$D/log" -w start >/dev/null
trap '"$BIN/pg_ctl" -D "$D" -w stop >/dev/null 2>&1 || true; rm -rf "$D"' EXIT
P="$BIN/psql -X -q -At -v ON_ERROR_STOP=1 -h 127.0.0.1 -p $PORT -U postgres"
$P -c "CREATE DATABASE w"
NX="SELECT pg_catalog.pg_snapshot_xmax(pg_catalog.pg_current_snapshot())"
echo "# $("$BIN/postgres" --version), wal_level = $($P -d w -c 'SHOW wal_level')"
printf '%-6s %-6s %-30s %s\n' "setup" "lock" "command" "before -> after (took)"
n=0
probe() {  # $1 setup kind, $2 held (ACCESS SHARE held by another session) or none, $3 command (the table is t)
  n=$((n+1))
  $P -d w -c "DROP TABLE IF EXISTS t" 2>/dev/null
  $P -d w -c "CREATE TABLE t (i int, pad text); INSERT INTO t SELECT g, repeat('x', 200) FROM generate_series(1,2000) g;"
  case $1 in
    end)  $P -d w -c "DELETE FROM t WHERE i > 400" ;;   # most of the table's 59 pages empty at its end
    end1) # every row on the last page: one empty page of 59, below a sixteenth, too few to try
          $P -d w -c "DELETE FROM t WHERE ctid >= pg_catalog.format('(%s,0)', pg_catalog.pg_relation_size('t') / 8192 - 1)::tid" ;;
  esac
  local pb; pb=$($P -d w -c "SELECT pg_catalog.pg_relation_size('t') / 8192")
  # live rows left on the table's last page
  local lr; lr=$($P -d w -c "SELECT count(*) FROM t WHERE ctid >= pg_catalog.format('(%s,0)', $pb - 1)::tid")
  local hp=
  if [ "$2" = held ]; then
    $P -d w -c "BEGIN; LOCK t IN ACCESS SHARE MODE; SELECT pg_sleep(9); COMMIT;" >/dev/null &
    hp=$!
    local g=0
    for _ in $(seq 200); do
      g=$($P -d w -c "SELECT count(*) FROM pg_catalog.pg_locks WHERE relation = 't'::regclass AND mode = 'AccessShareLock' AND granted AND pid <> pg_catalog.pg_backend_pid()")
      [ "$g" = 1 ] && break
      sleep 0.05
    done
    [ "$g" = 1 ] || { echo "lock not held"; exit 1; }
  fi
  local b; b=$($P -d w -c "$NX")
  local out; out=$($P -d w -c "$3" 2>&1)
  local a; a=$($P -d w -c "$NX")
  local pa; pa=$($P -d w -c "SELECT pg_catalog.pg_relation_size('t') / 8192")
  local held_after=
  if [ -n "$hp" ]; then
    held_after=$($P -d w -c "SELECT count(*) FROM pg_catalog.pg_locks WHERE relation = 't'::regclass AND mode = 'AccessShareLock' AND granted")
    wait "$hp"
  fi
  local msg; msg=$(printf '%s\n' "$out" | grep -o 'stopping truncate due to conflicting lock request' | head -1 || true)
  printf '%-6s %-6s %-30s %s -> %s (%d)  pages %s -> %s, last page live rows %s%s%s\n' "$1" "$2" "$3" "$b" "$a" $((a-b)) "$pb" "$pa" "$lr" \
    "${held_after:+  lock still held after: $held_after}" "${msg:+  [$msg]}"
}
probe end  none "VACUUM t"
probe end  held "VACUUM t"
probe end  held "VACUUM (VERBOSE) t"
probe end  none "VACUUM (FREEZE) t"
probe end  held "VACUUM (FREEZE) t"
probe end  held "VACUUM (FREEZE, VERBOSE) t"
probe end  held "VACUUM (TRUNCATE false) t"
probe end1 none "VACUUM t"
probe end1 none "VACUUM (FREEZE) t"
echo "# $n cases"
