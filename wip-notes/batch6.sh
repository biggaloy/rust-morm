W=/run/media/jahid/lincom/homecom/Git/Github/neurobin/rust-morm/.claude/worktrees/agent-ad0f85d69e06461e6/.claude/scratch; cd $W; t=proto6
f='^[.]*\(race\|S15\|big\|sess\|off\|stress\|error among\|cap\)\|panic\|test result\|^error\|WRONG'
{
for v in 15 16 17; do T=probe36 timeout 200 bash run.sh $t $v "" > out-$t-$v.txt 2>&1; grep -a "^[.]*\(raw \|direct |\|pooled |\)" out-$t-$v.txt | sed 's/^\.//' > norm-$t-$v.txt; echo "pg$v lines $(wc -l < norm-$t-$v.txt) diff to 18:"; diff norm-$t-18.txt norm-$t-$v.txt | cut -c1-200; done
for v in 15 16 17; do echo "== b $v"; T=probe36b timeout 200 bash run.sh $t $v "" > out-$t-36b-$v.txt 2>&1;  grep -a "$f" out-$t-36b-$v.txt | cut -c1-200; done
export PORT=56818
for c in 1 3 7 100 1500; do P36_CHOP=$c P36_SECS=12 T=probe36b timeout 100 bash run.sh $t 18 g_stress | grep -a "stress chop\|WRONG S\|panic" | cut -c1-250; done
echo "== 60 s"; P36_SECS=60 T=probe36b timeout 200 bash run.sh $t 18 g_stress | grep -a "stress chop\|WRONG S\|panic" | cut -c1-250
echo "== cancel"; for c in 0 100; do P36_CANCEL=1 P36_CHOP=$c P36_SECS=15 T=probe36b timeout 100 bash run.sh $t 18 g_stress | grep -a "stress\|WRONG S\|panic" | cut -c1-250; done
echo "== cap 1000";  P36_CAP=1000 T=probe36b bash run.sh $t 18 i_errors | grep -a "error among\|^cap\|panic" | cut -c1-250
echo "== tls"; for c in 0 7; do REL="--features tls" P36_TLS=$W/tls/ca.crt PORT=56618 P36_CHOP=$c P36_SECS=12 T=probe36b timeout 400 bash run.sh $t 18 g_stress | grep -a "stress chop\|WRONG S\|panic\|^error" | cut -c1-250; done
REL="--features tls" P36_TLS=$W/tls/ca.crt PORT=56618 T=probe36 timeout 200 bash run.sh $t 18 raws > out-tls.txt 2>&1; grep -a "^[.]*raw " out-tls.txt | sed 's/^\.//' | diff - <(grep "^raw" norm-$t-18.txt) && echo tls raws same
for b in 1.21.0 1.22.1; do pgb-$b/bin/pgbouncer -q -d srv/18/old.ini; sleep 1; echo "== pgbouncer $b"; PORT=56718 T=probe36 timeout 200 bash run.sh $t 18 "" > out-$b.txt 2>&1; grep -a "^[.]*\(raw \|direct |\|pooled |\)" out-$b.txt | sed 's/^\.//' | diff - norm-$t-18.txt | cut -c1-200; PORT=56718 P36_SECS=12 T=probe36b timeout 200 bash run.sh $t 18 g_stress | grep -a "stress chop\|WRONG S\|panic" | cut -c1-250; kill -INT $(cat srv/18/old.pid); sleep 1; done
echo DONE
} > batch6.txt 2>&1
