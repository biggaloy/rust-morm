set -euo pipefail
W=$1; export TMPDIR=$W/tmp
get(){ # dir url
  cd "$W/dl/$1"; f=$(basename "$2"); curl -fsSLO "$2"; curl -fsSLO "$2.sha256"; sha256sum -c <(awk -v f="$f" '{print $1"  "f}' "$f.sha256"); tar xf "$f"; }
get pg15 https://ftp.postgresql.org/pub/source/v15.20/postgresql-15.20.tar.bz2
get pg16 https://ftp.postgresql.org/pub/source/v16.16/postgresql-16.16.tar.bz2
get b1201 https://www.pgbouncer.org/downloads/files/1.20.1/pgbouncer-1.20.1.tar.gz
get b1261 https://www.pgbouncer.org/downloads/files/1.26.1/pgbouncer-1.26.1.tar.gz
for v in 15.20 16.16; do m=${v%%.*}; cd "$W/dl/pg$m/postgresql-$v"; ./configure --prefix="$W/pg$m" --without-icu --without-readline CFLAGS="-O2" >conf.log 2>&1; make -j6 >make.log 2>&1; make install >inst.log 2>&1; make -C contrib/citext install >cit.log 2>&1; echo built $v; done
for v in 1.20.1 1.26.1; do d=$W/dl/b${v//./}/pgbouncer-$v; cd "$d"; ./configure --prefix="$W/pgb-$v" >conf.log 2>&1; make -j6 CFLAGS="-O2 -std=gnu17" >make.log 2>&1; mkdir -p "$W/pgb-$v/bin"; cp pgbouncer "$W/pgb-$v/bin/"; echo built $v; done
