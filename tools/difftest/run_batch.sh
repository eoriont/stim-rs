#!/bin/bash
# usage: tools/difftest/run_batch.sh <seed_from> <seed_to> <cases_per_area> [areas] [out_dir]
# Submits one Slurm job per (seed, area); each writes <out>/log_<area>_s<seed>.txt.
# Afterwards: tools/difftest/summarize.sh <out_dir>
set -e
cd "$(dirname "$0")/../.."
from=$1; to=$2; n=$3
areas=${4:-circuit,analysis,convert,dem,algebra,gates,sim,sampling}
out=${5:-/home/tarr/stim-rs/tmp/dt_batch}
mkdir -p "$out"
for s in $(seq "$from" "$to"); do
  for a in ${areas//,/ }; do
    sbatch -Q -p debug --exclude=c03 -c 2 --mem 8G -t 120 -J dt_$a -o "$out/log_${a}_s$s.txt" \
      --wrap "export TMPDIR=/home/tarr/stim-rs/tmp; /home/tarr/stim-rs/pyref/bin/python tools/difftest/difftest.py --bin target128/release/examples/difftest --areas $a --n $n --seed $s --out $out --show 2"
  done
done
