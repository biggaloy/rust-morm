#!/bin/bash
# xmin_run12.sh: runs xmin_probe12.sh on 17 (/opt/pgsql-17/bin) and 18 (/usr/bin) at wal_level replica,
# minimal and logical, writing probe-xmin12-<major>-<wal_level>.txt in the current dir, which must be a
# scratch dir on disk (never /tmp): the probe's throwaway clusters go there too.
P=$(cd "$(dirname "$0")" && pwd)/xmin_probe12.sh
export TMPDIR=$PWD
for w in replica minimal logical; do
  "$P" /opt/pgsql-17/bin 55472 17 "$w" > "probe-xmin12-17-$w.txt" 2>&1
  "$P" /usr/bin 55482 18 "$w" > "probe-xmin12-18-$w.txt" 2>&1
done
