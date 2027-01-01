W=/run/media/jahid/lincom/homecom/Git/Github/neurobin/rust-morm/.claude/worktrees/agent-ad0f85d69e06461e6/.claude/scratch
v=18
export TMPDIR=$W/tmp RUST_MIN_STACK=67108864 MORM_TEST_PG_MAJOR=$v MORM_TEST_DIRECT_DSN="host=127.0.0.1 port=561$v user=postgres dbname=postgres" MORM_TEST_LOG="cat $W/srv/$v/pg.log"
for t in proto5 s15f4; do cd $W/$t; export CARGO_TARGET_DIR=$W/target-$t
MORM_TEST_TRANSPORT=pgbouncer MORM_TEST_DSN="host=127.0.0.1 port=565$v user=postgres dbname=postgres" MORM_TEST_PGBOUNCER_ADMIN_DSN="host=127.0.0.1 port=565$v user=postgres dbname=pgbouncer" MORM_TEST_PGBOUNCER_NO_PREPARED=127.0.0.1:564$v cargo test --offline -p morm-tests --features pooler --no-fail-fast --test smoke --test pooler --test pooler_stale --test pooler_reads > $W/suite4-pooler-$t.txt 2>&1
MORM_TEST_TRANSPORT=tcp MORM_TEST_TCP=127.0.0.1:561$v MORM_TEST_DSN="host=127.0.0.1 port=561$v user=postgres dbname=postgres" cargo test --offline -p morm-tests --no-fail-fast --test smoke --test unnamed --test reads --test statements --test stale --test decoding > $W/suite4-direct-$t.txt 2>&1
cargo test --offline -p morm --lib > $W/suite4-unit-$t.txt 2>&1
for k in pooler direct unit; do echo "== $t $k"; grep -a "^test result\|^test .*FAILED\|^error" $W/suite4-$k-$t.txt | cut -c1-170; done; done
