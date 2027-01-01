set -euo pipefail
W=$1; export TMPDIR=$W/tmp
for v in 1.21.0 1.22.1; do d=$W/dl/b${v//./}; mkdir -p $d; cd $d; f=pgbouncer-$v.tar.gz; curl -fsSLO https://www.pgbouncer.org/downloads/files/$v/$f; curl -fsSLO https://www.pgbouncer.org/downloads/files/$v/$f.sha256; sha256sum -c <(awk -v f="$f" '{print $1"  "f}' $f.sha256); tar xf $f; cd pgbouncer-$v; ./configure >conf.log 2>&1; nice make -j3 CFLAGS="-O2 -std=gnu17" pgbouncer >make.log 2>&1; mkdir -p $W/pgb-$v/bin; cp pgbouncer $W/pgb-$v/bin/; echo built $v; done
