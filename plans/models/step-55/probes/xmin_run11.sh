#!/bin/bash
# xmin_run11.sh: runs xmin_probe11.sh on 17 (/opt/pgsql-17/bin) and 18 (/usr/bin) at wal_level replica,
# minimal and logical, writing probe-xmin11-<major>-<wal_level>.txt in the current dir, which must be a
# scratch dir on disk (never /tmp): the probe's throwaway clusters go there too.
P=$(cd "$(dirname "$0")" && pwd)/xmin_probe11.sh
export TMPDIR=$PWD
for w in replica minimal logical; do
  "$P" /opt/pgsql-17/bin 55471 17 "$w" > "probe-xmin11-17-$w.txt" 2>&1
  "$P" /usr/bin 55481 18 "$w" > "probe-xmin11-18-$w.txt" 2>&1
done
