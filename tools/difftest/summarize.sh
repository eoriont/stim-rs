#!/bin/bash
# usage: tools/difftest/summarize.sh <out_dir>   Totals the per-job logs written by run_batch.sh.
out=${1:-/home/tarr/stim-rs/tmp/dt_batch}
grep -h "^area=" "$out"/log_*.txt | awk '{
  split($1,a,"="); split($2,c,"="); split($3,g,"="); split($4,b,"=");
  cases[a[2]]+=c[2]; agree[a[2]]+=g[2]; bad[a[2]]+=b[2]; jobs[a[2]]++ }
  END { for (k in cases) { printf "%-10s jobs=%d cases=%d agree=%d bad=%d\n", k, jobs[k], cases[k], agree[k], bad[k];
        tc+=cases[k]; ta+=agree[k]; tb+=bad[k] } printf "TOTAL      cases=%d agree=%d bad=%d\n", tc, ta, tb }' | sort
for k in skip pycrash; do
  echo "$k: $(grep -ho "$k=[0-9]*" "$out"/log_*.txt | awk -F= '{s+=$2} END {print s+0}')"
done
missing=$(grep -L "^TOTAL_BAD" "$out"/log_*.txt)
[ -n "$missing" ] && echo "unfinished/crashed jobs:" $missing
exit 0
