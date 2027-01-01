#!/bin/bash
# servers.sh start|stop ; PG on 561xx, pgb126 on 562xx, pgb120 on 563xx
W=/run/media/jahid/lincom/homecom/Git/Github/neurobin/rust-morm/.claude/worktrees/agent-ad0f85d69e06461e6/.claude/scratch
export TMPDIR=$W/tmp
declare -A B=([15]=$W/pg15/bin [16]=$W/pg16/bin [17]=/opt/pgsql-17/bin [18]=/usr/bin)
for v in 15 16 17 18; do
 D=$W/srv/$v; P=561$v
 if [ "$1" = stop ]; then for b in 126 120; do [ -f $D/b$b.pid ] && kill -INT $(cat $D/b$b.pid); done; ${B[$v]}/pg_ctl -D $D/data stop -m immediate; continue; fi
 mkdir -p $D
 [ -d $D/data ] || ${B[$v]}/initdb -A trust -U postgres -E UTF8 --locale=C -D $D/data >$D/init.log 2>&1
 ${B[$v]}/pg_ctl -D $D/data -l $D/pg.log -w -o "-p $P -c listen_addresses=127.0.0.1 -c unix_socket_directories= -c fsync=off -c max_connections=200" start >/dev/null
 for b in 126 120; do
  [ $b = 126 ] && { bin=$W/pgb-1.26.1/bin/pgbouncer; port=562$v; extra="max_prepared_statements = 200"; } || { bin=$W/pgb-1.20.1/bin/pgbouncer; port=563$v; extra=""; }
  cat > $D/b$b.ini <<I
[databases]
* = host=127.0.0.1 port=$P user=postgres
[pgbouncer]
listen_addr = 127.0.0.1
listen_port = $port
unix_socket_dir =
auth_type = any
admin_users = postgres
pool_mode = transaction
default_pool_size = ${POOL:-3}
server_round_robin = 1
max_client_conn = 500
logfile = $D/b$b.log
pidfile = $D/b$b.pid
$extra
I
  $bin -q -d $D/b$b.ini
 done
done
