W=/run/media/jahid/lincom/homecom/Git/Github/neurobin/rust-morm/.claude/worktrees/agent-ad0f85d69e06461e6/.claude/scratch; cd $W
f='^[.]*\(race\|S15\|big\|sess\|off\|stress\|param\|error\|cap\|   after\)\|panic\|test result\|^error\|WRONG'
{
for v in 15 16 17; do T=probe36 timeout 200 bash run.sh proto5 $v "" > out-proto5-$v.txt 2>&1; grep -a "^[.]*\(raw \|direct |\|pooled |\)" out-proto5-$v.txt | sed 's/^\.//' > norm-proto5-$v.txt; echo "pg$v diff to 18:"; diff norm-proto5-18.txt norm-proto5-$v.txt | cut -c1-200; done
for v in 15 16 17; do echo "== b $v"; T=probe36b timeout 200 bash run.sh proto5 $v "" > out-proto5-36b-$v.txt 2>&1;  grep -a "$f" out-proto5-36b-$v.txt | cut -c1-200; done
for c in 1 7 100 1500; do P36_CHOP=$c P36_SECS=15 T=probe36b timeout 100 bash run.sh proto5 18 g_stress | grep -a "stress\|WRONG\|panic\|^error"; done
echo "== cancel"; for c in 0 100; do P36_CANCEL=1 P36_CHOP=$c P36_SECS=20 T=probe36b timeout 100 bash run.sh proto5 18 g_stress | grep -a "stress\|WRONG\|panic"; done; P36_CANCEL=1 P36_SECS=20 T=probe36b timeout 100 bash run.sh s15f4 18 g_stress | grep -a "stress\|panic"; for c in 1000 16000000; do P36_CAP=$c T=probe36b bash run.sh proto5 18 i_errors | grep -a "error among\|^cap\|panic"; done
echo "== tls"; for c in 0 7 1500; do REL="--features tls" P36_TLS=$W/tls/ca.crt PORT=56618 P36_CHOP=$c P36_SECS=15 T=probe36b timeout 400 bash run.sh proto5 18 g_stress | grep -a "stress\|WRONG\|panic\|^error\|^error"; done
REL="--features tls" P36_TLS=$W/tls/ca.crt PORT=56618 T=probe36 timeout 200 bash run.sh proto5 18 raws > out-tls.txt 2>&1; grep -a "^[.]*raw " out-tls.txt | sed 's/^\.//' | diff - <(grep "^raw" norm-proto5-18.txt) && echo tls raws same
for b in 1.21.0 1.22.1; do sed "s/56618/56718/; /client_tls/d; s/tls\.\(log\|pid\)/old.\1/" srv/18/tls.ini > srv/18/old.ini; pgb-$b/bin/pgbouncer -q -d srv/18/old.ini; sleep 1; echo "== pgbouncer $b"; PORT=56718 T=probe36 timeout 200 bash run.sh proto5 18 "" > out-$b.txt 2>&1; grep -a "^[.]*\(raw \|direct |\|pooled |\)" out-$b.txt | sed 's/^\.//' | diff - norm-proto5-18.txt | cut -c1-200; PORT=56718 P36_SECS=15 T=probe36b timeout 200 bash run.sh proto5 18 g_stress | grep -a "stress\|WRONG\|panic\|^error"; kill -INT $(cat srv/18/old.pid); sleep 1; done
echo DONE
} > batch.txt 2>&1
