\set ON_ERROR_STOP 0
\set QUIET 1
\pset format unaligned
\pset tuples_only on
SET client_min_messages = warning;
DROP SCHEMA IF EXISTS c36 CASCADE; CREATE SCHEMA c36; SET search_path = c36, public;
CREATE EXTENSION IF NOT EXISTS citext SCHEMA public;
CREATE TABLE t(id int8 primary key, n int4 not null, s varchar(20) not null, d numeric(10,2) not null, ts timestamptz not null, j jsonb not null);
INSERT INTO t SELECT g, g, 'n'||g, g+0.5, now(), '{}' FROM generate_series(1,20000) g; CREATE INDEX t_n ON t(n) INCLUDE (id); VACUUM ANALYZE t;
\echo -- 1. index-only scan, plain / cast to the same type / cast to another
EXPLAIN (COSTS off) SELECT id, n FROM t WHERE n < 100;
EXPLAIN (COSTS off, VERBOSE) SELECT ("id")::int8, ("n")::int4 FROM t WHERE n < 100;
EXPLAIN (COSTS off, VERBOSE) SELECT ("id")::int4, ("n")::int8 FROM t WHERE n < 100;
\echo -- 2. varchar(20) cast to varchar and text; numeric(10,2) to numeric
EXPLAIN (COSTS off, VERBOSE) SELECT (s)::varchar, (s)::text, (d)::numeric, (ts)::timestamptz FROM t;
\echo -- 3. ORDER BY / DISTINCT / GROUP BY names: after n became bigint, sort uses the output or input column
ALTER TABLE t ALTER n TYPE bigint;
EXPLAIN (COSTS off, VERBOSE) SELECT (n)::int4 FROM t ORDER BY "n" LIMIT 1;
EXPLAIN (COSTS off, VERBOSE) SELECT (n)::int4 AS n FROM t ORDER BY t."n" LIMIT 1;
\echo -- 4. what explicit casts do to a value (silent loss unless an error)
SELECT 'numeric 2.5::int4 = '||(2.5::numeric)::int4;
SELECT 'float8 2.5::int4 = '||(2.5::float8)::int4;
SELECT 'int8 2^53+1 ::float8 = '||((9007199254740993)::int8)::float8::numeric;
SELECT 'numeric 0.1234567890123456789::float8 = '||(0.1234567890123456789::numeric)::float8;
SELECT 'timestamptz::date = '||('2026-01-02 03:04:05+00'::timestamptz)::date;
SELECT 'timestamptz::time = '||('2026-01-02 03:04:05+00'::timestamptz)::time;
SELECT 'timestamptz::timestamp in another zone = '||(SELECT set_config('timezone','Asia/Tokyo',false) IS NULL)||' '||('2026-01-02 03:04:05+00'::timestamptz)::timestamp;
SET timezone='UTC';
SELECT 'int8 to int2 too big'; SELECT (70000::int8)::int2;
SELECT 'text bytea'; SELECT (('\x61ff'::bytea)::text);
SELECT 'text abc::varchar(2) = '||('abc'::text)::varchar(2);
SELECT 'bool true::int4 = '||(true)::int4;
SELECT 'bigint::timestamptz'; SELECT (1::int8)::timestamptz;
SELECT 'uuid::int8'; SELECT (gen_random_uuid())::int8;
SELECT 'int4 97::"char" = '||(97::int4)::"char";
SELECT 'interval::time = '||('26:00'::interval)::time;
SELECT 'text[] of int = '||(ARRAY[1,2]::int8[])::int4[]::text;
\echo -- 5. the parse-time check
CREATE TABLE g(id int8, n int4, v varchar(9), a int4[], c citext, e float8);
INSERT INTO g VALUES (1,2,'x','{1}','q',7);
\echo -- same types: plan
EXPLAIN (COSTS off, VERBOSE) SELECT id, n FROM g WHERE id = 1 AND (ARRAY[n] = NULL::int4[]) IS NOT TRUE AND (ARRAY[v] = NULL::varchar[]) IS NOT TRUE AND (ARRAY[c] = NULL::citext[]) IS NOT TRUE;
\echo -- other types
SELECT n FROM g WHERE (ARRAY[n] = NULL::int8[]) IS NOT TRUE;
SELECT v FROM g WHERE (ARRAY[v] = NULL::text[]) IS NOT TRUE;
SELECT e FROM g WHERE (ARRAY[e] = NULL::int8[]) IS NOT TRUE;
SELECT e FROM g WHERE (ARRAY[c] = NULL::text[]) IS NOT TRUE;
SELECT a FROM g WHERE (ARRAY[a] = NULL::int4[]) IS NOT TRUE;
\echo -- json has no equality
SELECT (ARRAY['{}'::json] = NULL::json[]) IS NOT TRUE;
\echo -- in RETURNING
INSERT INTO g(id,n) VALUES (2,3) RETURNING CASE WHEN (ARRAY[n] = NULL::int8[]) IS NOT TRUE THEN n END;
SELECT 'rows after the refused insert: '||count(*) FROM g;
