#!/usr/bin/env bash
# Starts the standby job's streaming hot standby on 127.0.0.1:5433 (R-1244):
# a container from the same image as the job's postgres service, the primary,
# made with pg_basebackup -R, with hot_standby = on, hot_standby_feedback =
# off and max_standby_streaming_delay = 3s, so a recovery conflict ends a
# session in seconds. The step fails unless the standby answers and is in
# recovery; its container's log is printed when it doesn't answer.
#
# For step 14's stale sessions on the standby (T-0311): the primary gets
# max_prepared_transactions = 10, set with ALTER SYSTEM and a restart of its
# container, before the base backup, so the standby, which needs at least the
# primary's value, starts with it too; and the standby logs every statement
# (log_statement = all), for the tests that count its reads of <n>.
#
# Reads SERVER, the primary's container, and PG_MAJOR.
# covers: R-1244
set -euo pipefail

server=$SERVER
image=postgres:$PG_MAJOR

# The standby's container reaches the primary through the runner's port, from
# the docker network's address, which the image's pg_hba.conf leaves out for
# replication.
docker exec "$server" sh -c 'echo "host replication all all trust" >>"$PGDATA/pg_hba.conf"'
docker exec "$server" psql -U postgres -c "SELECT pg_reload_conf()"
docker exec "$server" psql -U postgres -c "ALTER SYSTEM SET max_prepared_transactions = 10"
docker restart "$server"
tries=0
until docker exec "$server" pg_isready -U postgres -t 5; do
  tries=$((tries + 1))
  if [ "$tries" -ge 60 ]; then
    echo "::error::The primary didn't come back after its restart."
    docker logs "$server" 2>&1
    exit 1
  fi
  sleep 1
done

docker run -d --name morm-standby --network host --user postgres --entrypoint sh "$image" -c \
  'pg_basebackup -h 127.0.0.1 -p 5432 -U postgres -D /tmp/standby -R -X stream &&
   exec postgres -D /tmp/standby -p 5433 -c hot_standby=on -c hot_standby_feedback=off -c max_standby_streaming_delay=3s -c log_statement=all'
# pg_isready gives up at once when nothing listens yet, so it's asked again,
# once a second, for up to a minute.
ready() {
  local tries=0
  until pg_isready -h 127.0.0.1 -p 5433 -t 5; do
    tries=$((tries + 1))
    if [ "$tries" -ge 60 ]; then
      return 1
    fi
    sleep 1
  done
}
if ! ready; then
  echo "::error::The hot standby didn't answer on 127.0.0.1:5433. Its container's log follows."
  docker logs morm-standby 2>&1
  exit 1
fi
recovery=$(psql "host=127.0.0.1 port=5433 user=postgres dbname=postgres" -tAc "SELECT pg_is_in_recovery()")
if [ "$recovery" != t ]; then
  echo "::error::The server on 127.0.0.1:5433 isn't a standby: pg_is_in_recovery() is $recovery."
  exit 1
fi
echo "The hot standby of Postgres $PG_MAJOR answers on 127.0.0.1:5433."
