#!/bin/bash
# usage: tools/difftest/run_batch.sh <seed_from> <seed_to> <cases_per_area> [areas] [out_dir]
# Submits one Slurm job per (seed, area); each writes <out>/log_<area>_s<seed>.txt.
# Environment: PYTHON (python with stim installed), BIN (the Rust binary),
# SBATCH_ARGS (extra sbatch options).
# Afterwards: tools/difftest/summarize.sh <out_dir>
set -e
cd "$(dirname "$0")/../.."
from=$1; to=$2; n=$3
areas=${4:-circuit,analysis,convert,dem,algebra,gates,sim,sampling}
out=${5:-dt_out}
python=${PYTHON:-python3}
bin=${BIN:-target128/release/examples/difftest}
mkdir -p "$out"
for s in $(seq "$from" "$to"); do
  for a in ${areas//,/ }; do
    sbatch $SBATCH_ARGS -Q -c 2 --mem 8G -t 120 -J "dt_$a" -o "$out/log_${a}_s$s.txt" \
      --wrap "$python tools/difftest/difftest.py --bin $bin --areas $a --n $n --seed $s --out $out --show 2"
  done
done
