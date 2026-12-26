#!/usr/bin/env bash
# Starts the standby job's second, throwaway primary and standby, whose xid
# counter pg_resetwal moved round (wrapped_cluster.sh, for step 14's T-0311):
# a container from the job's image, on the host's network, the primary on
# 127.0.0.1:5434 and the standby on 127.0.0.1:5435. The step fails unless
# both answer; the container's log is printed when they don't.
#
# Reads PG_MAJOR.
set -euo pipefail

image=postgres:$PG_MAJOR
docker run -d --name morm-wrapped --network host --user postgres \
  -v "$PWD/.github/scripts:/scripts:ro" --entrypoint bash "$image" -c \
  'BASE=/var/lib/postgresql/wrapped PPORT=5434 SPORT=5435 bash /scripts/wrapped_cluster.sh && exec sleep infinity'
# Freezing every database three times takes a while; it's asked once a
# second, for up to five minutes.
tries=0
until docker logs morm-wrapped 2>&1 | grep -q "The wrapped primary answers"; do
  tries=$((tries + 1))
  running=$(docker inspect -f '{{.State.Running}}' morm-wrapped)
  if [ "$tries" -ge 300 ]; then
    running=timeout
  fi
  if [ "$running" != true ]; then
    echo "::error::The wrapped primary and standby didn't start. Their container's log follows."
    docker logs morm-wrapped 2>&1
    exit 1
  fi
  sleep 1
done
docker logs morm-wrapped 2>&1
