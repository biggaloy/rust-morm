#!/usr/bin/env bash
# Starts the pooler job's PgBouncers, each in transaction mode, in front of the
# job's Postgres on 127.0.0.1:5432 (R-1238). Each instance has its own fixed
# config, .github/pgbouncer/<version>[-<name>].ini, and each version comes from
# its own pinned source:
#
# - 1.19.1 and 1.20.1: built from pgbouncer.org's tarballs, whose SHA-256 must
#   be the one below, inside a container from a Debian image pinned by digest,
#   their build inputs installed there from Debian's archive, and run in that
#   image as a non-root user, through docker run --user, since PgBouncer
#   refuses to run as root.
# - 1.22: from the runner's apt sources.
# - 1.26.1: from CloudNativePG's image on ghcr.io, pinned by digest.
#
# So an Ubuntu mirror outage skips only 1.22, and a Debian archive outage only
# 1.19.1 and 1.20.1. A version that can't be installed in a run, after one
# retry, or whose tarball's SHA-256 doesn't match, is skipped, not failed: the
# script writes a ::warning:: naming the PgBouncer and Postgres versions, and
# writes each version's result, ran or skipped, to $GITHUB_OUTPUT as
# pgbouncer_<version>, which each version's test step reads in its if:. It
# then finishes normally, with status 0. A PgBouncer that installs but doesn't
# answer, or whose SHOW VERSION reports another version, fails the job.
#
# Before the instances start, it makes the roles their configs log in as:
# morm_berlin, whose timezone is Europe/Berlin and whose
# standard_conforming_strings is off, morm_utc, whose timezone is UTC
# (T-0300), and morm_nonstandard, whose timezone is UTC and whose
# standard_conforming_strings is off (R-1221). Each apt command is cut off
# after 5 minutes, so a mirror that hangs counts as a failure.
#
# Reads PG_MAJOR, GITHUB_OUTPUT and RUNNER_TEMP; RETRY_DELAY and READY_PAUSE
# exist for tests/tests/repo_policy.rs.
# covers: R-1238
set -euo pipefail

pg=$PG_MAJOR
output=$GITHUB_OUTPUT
retry_delay=${RETRY_DELAY:-10}
ready_pause=${READY_PAUSE:-1}
configs="$PWD/.github/pgbouncer"
work="$RUNNER_TEMP/pgbouncer"
image=ghcr.io/cloudnative-pg/pgbouncer:1.26.1-202610260932-trixie@sha256:7e21afe7cfd4f77fde5bcf80237b99538ac9c35550faae6b1ff8cf744188dd7c
debian=debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e
builder=morm-pgbouncer-builder
sha_1_19_1=58c3eff9bb72c18133b28e1f034fd59356ea76281c65e127432ca101c208a394
sha_1_20_1=24992cf557d73426d7048698dffc7b019e6364d4d8757ae2cf5e2471286a2088
mkdir -p "$work"

# Runs a command, and once more after a pause if it fails.
twice() {
  if ! "$@"; then
    sleep "$retry_delay"
    "$@"
  fi
}

# Records a version's result for its test step's if:.
result() {
  echo "pgbouncer_${1//./_}=$2" >>"$output"
}

# Skips a version, with the warning the README's notice describes.
skip() {
  echo "::warning::PgBouncer $1 skipped on Postgres $pg: $2"
  result "$1" skipped
}

# The configs of a version's instances.
configs_of() {
  local config
  for config in "$configs/$1.ini" "$configs/$1"-*.ini; do
    if [ -e "$config" ]; then
      echo "$config"
    fi
  done
}

# A config's value for key, or nothing.
setting() {
  sed -n "s/^$2 = //p" "$1"
}

# Whether PgBouncer answers on host and port. pg_isready gives up at once when
# nothing listens yet, as before a container's PgBouncer has started, so it's
# asked again, once every READY_PAUSE seconds, 30 times.
ready() {
  local tries=0
  until pg_isready -h "$1" -p "$2" -t 5; do
    tries=$((tries + 1))
    if [ "$tries" -ge 30 ]; then
      return 1
    fi
    sleep "$ready_pause"
  done
}

# Fails the job unless the instance answers on its port, and on its socket
# directory when it has one, and SHOW VERSION reports the version it stands
# for: exactly "PgBouncer <version>", or a value starting "PgBouncer 1.22."
# for apt's.
check() {
  local version=$1 config=$2 container=${3:-}
  local port dir host reported
  port=$(setting "$config" listen_port)
  dir=$(setting "$config" unix_socket_dir)
  for host in 127.0.0.1 $dir; do
    if ! ready "$host" "$port"; then
      echo "::error::PgBouncer $version ($(basename "$config")) didn't answer on $host:$port."
      if [ -n "$container" ]; then
        docker logs "$container" 2>&1
      fi
      exit 1
    fi
    if ! reported=$(psql "host=$host port=$port user=postgres dbname=pgbouncer" -tAc "SHOW VERSION"); then
      echo "::error::PgBouncer $version ($(basename "$config")) on $host:$port didn't run SHOW VERSION."
      exit 1
    fi
    case "$version:$reported" in
      "1.22:PgBouncer 1.22."* | "$version:PgBouncer $version") ;;
      *)
        echo "::error::PgBouncer $version ($(basename "$config")) on $host:$port reports \"$reported\"."
        exit 1
        ;;
    esac
  done
  echo "PgBouncer $version ($(basename "$config")) answers on port $port: $reported."
}

# Starts each of a version's instances in its own container from image, as
# the runner's user.
start_containers() {
  local version=$1 from=$2 config name dir
  shift 2
  for config in $(configs_of "$version"); do
    name=morm-pgbouncer-$(basename "$config" .ini)
    dir=$(setting "$config" unix_socket_dir)
    local mounts=(-v "$configs:/etc/pgbouncer/morm:ro")
    if [ -n "$dir" ]; then
      mkdir -p "$dir"
      chmod 777 "$dir"
      mounts+=(-v "$dir:$dir")
    fi
    docker run -d --name "$name" --network host --user "$(id -u):$(id -g)" "${mounts[@]}" \
      "$@" "$from" "${PGBOUNCER_BIN[@]}" "/etc/pgbouncer/morm/$(basename "$config")"
  done
  for config in $(configs_of "$version"); do
    check "$version" "$config" "morm-pgbouncer-$(basename "$config" .ini)"
  done
}

# The roles the instances log in as.
psql "host=127.0.0.1 port=5432 user=postgres dbname=postgres" -v ON_ERROR_STOP=1 -c "
  CREATE ROLE morm_berlin LOGIN;
  ALTER ROLE morm_berlin SET timezone = 'Europe/Berlin';
  ALTER ROLE morm_berlin SET standard_conforming_strings = off;
  CREATE ROLE morm_utc LOGIN;
  ALTER ROLE morm_utc SET timezone = 'UTC';
  CREATE ROLE morm_nonstandard LOGIN;
  ALTER ROLE morm_nonstandard SET timezone = 'UTC';
  ALTER ROLE morm_nonstandard SET standard_conforming_strings = off;"

# 1.22, from the runner's apt sources.
install_apt() {
  sudo timeout 300 apt-get update && sudo timeout 300 apt-get install -y 'pgbouncer=1.22.*'
}
if twice install_apt; then
  sudo systemctl stop pgbouncer
  for config in $(configs_of 1.22); do
    pgbouncer -d "$config"
  done
  for config in $(configs_of 1.22); do
    check 1.22 "$config"
  done
  result 1.22 ran
else
  skip 1.22 "install failed"
fi

# 1.26.1, from the pinned image.
pull() {
  docker pull "$image"
}
if twice pull; then
  PGBOUNCER_BIN=()
  start_containers 1.26.1 "$image"
  result 1.26.1 ran
else
  skip 1.26.1 "install failed"
fi

# 1.19.1 and 1.20.1, built from their tarballs in the pinned Debian image.
build_inputs() {
  printf 'FROM %s\nRUN apt-get update && apt-get install -y --no-install-recommends build-essential libevent-dev libssl-dev pkg-config\n' "$debian" |
    docker build -t "$builder" -
}
download() {
  curl -fsSL -o "$work/$2" "https://www.pgbouncer.org/downloads/files/$1/$2"
}
build() {
  docker run --rm --user "$(id -u):$(id -g)" -v "$work:/work" -w /work "$builder" \
    sh -c "tar xzf $2 && cd pgbouncer-$1 && ./configure --prefix=/work/$1 && make && make install"
}
if twice build_inputs; then
  have_builder=yes
else
  have_builder=no
fi
for version in 1.19.1 1.20.1; do
  file=pgbouncer-$version.tar.gz
  expected_var=sha_${version//./_}
  expected=${!expected_var}
  if [ "$have_builder" = no ]; then
    skip "$version" "install failed: the build inputs couldn't be installed from Debian's archive"
  elif ! twice download "$version" "$file"; then
    skip "$version" "install failed: $file couldn't be downloaded"
  else
    found=$(sha256sum "$work/$file" | cut -d ' ' -f 1)
    if [ "$found" != "$expected" ]; then
      skip "$version" "$file has SHA-256 $found, not the pinned $expected"
    elif ! twice build "$version" "$file"; then
      skip "$version" "install failed: $file didn't build"
    else
      PGBOUNCER_BIN=("/work/$version/bin/pgbouncer")
      start_containers "$version" "$builder" -v "$work:/work:ro"
      result "$version" ran
    fi
  fi
done
