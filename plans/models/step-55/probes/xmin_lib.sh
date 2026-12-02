# helpers for the xmin probes; source with BIN and BASE set
export TMPDIR="${TMPDIR:?set TMPDIR to a scratch folder on disk, never /tmp}"
PSQL() { "$BIN/psql" -X -q -A -t -v ON_ERROR_STOP=1 -h 127.0.0.1 -U postgres "$@"; }
mkcluster() { # dir port
  rm -rf "$1"; "$BIN/initdb" -D "$1" -U postgres -A trust --no-sync >/dev/null
  cat >>"$1/postgresql.conf" <<EOF
port = $2
listen_addresses = '127.0.0.1'
unix_socket_directories = ''
wal_level = replica
hot_standby = on
fsync = off
autovacuum = off
logging_collector = off
EOF
}
start() { "$BIN/pg_ctl" -D "$1" -l "$1.log" -w start >/dev/null; }
stop() { "$BIN/pg_ctl" -D "$1" -w -m fast stop >/dev/null; }
# the read morm would make: <n>'s text and the row's xmin, one query
READQ="SELECT coalesce(d.description,'<none>') || ' | xmin=' || coalesce(d.xmin::text,'<none>')
FROM (SELECT 1) one LEFT JOIN pg_catalog.pg_description d
  ON d.objoid = (SELECT oid FROM pg_catalog.pg_namespace WHERE nspname = '_morm')
 AND d.classoid = 'pg_catalog.pg_namespace'::pg_catalog.regclass AND d.objsubid = 0"
# the row's frozen bits, by pageinspect
FROZENQ="SELECT 'lp=' || lp || ' raw_xmin=' || t_xmin || ' frozen=' || ((t_infomask & 768) = 768) || ' text=' || coalesce(encode(substr(t_data, 13), 'escape'), '')
FROM generate_series(0, pg_relation_size('pg_description')/8192 - 1) b,
     LATERAL heap_page_items(get_raw_page('pg_description', b::int))
WHERE t_data IS NOT NULL AND position('morm statement generation' in encode(t_data,'escape')) > 0"
migrate() { # port: one migration tx step as contracts.md says
  PSQL -p "$1" -d "${2:-postgres}" -c "BEGIN; SELECT 1;
CREATE OPERATOR _morm.### (LEFTARG = int4, RIGHTARG = int4, FUNCTION = int4eq);
DROP OPERATOR _morm.### (int4, int4);
DO \$\$ DECLARE n int; BEGIN
  SELECT coalesce(substring(obj_description('_morm'::regnamespace, 'pg_namespace') from 'generation ([0-9]+)')::int, 0) INTO n;
  EXECUTE format('COMMENT ON SCHEMA _morm IS %L', 'morm statement generation ' || (n + 1));
END \$\$; COMMIT;" >/dev/null
}
setn() { PSQL -p "$1" -d "${3:-postgres}" -c "COMMENT ON SCHEMA _morm IS 'morm statement generation $2'" >/dev/null; }
rd() { PSQL -p "$1" -d "${2:-postgres}" -c "$READQ"; }
