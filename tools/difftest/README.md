# Differential testing: stim-rs vs. official python stim

`tools/difftest/` generates thousands of randomized cases, runs each one through BOTH the official
python `stim` package and stim-rs, and compares the results exactly. The two must either both fail
or both succeed with byte-identical results. Floats are compared by their IEEE-754 bit patterns.

## Pieces
- `difftest.py`: the driver. For each area it builds cases, computes python results in a child
  process (so a segfault in python stim is recorded as `pycrash` instead of killing the run), pipes
  the cases to the Rust binary (restarting it after a crash, which counts as a mismatch), and
  compares.
- `areas/<area>.py`: `cases(rng, n)` yields `(op, [str args])`; `PY[op](*args) -> str` is the
  python implementation.
- `examples/difftest.rs` + `examples/difftest/<area>.rs`: the Rust side of every op.
- `common.py` / `examples/difftest/common.rs`: the canonical result formats both sides share.
- `gen.py`: random circuits (noise, MPP/SPP, feedback, sweep bits, repeat blocks, tags, coords),
  DEM-safe circuits with deterministic detectors/observables, generated codes, random DEMs.

Protocol: one case per line on stdin, `op<TAB>arg<TAB>...`, with `\\`, `\t`, `\n`, `\r` escaped.
The binary answers one line per case: `OK<TAB>result`, `ERR<TAB>message`, `PANIC<TAB>message`
or `UNKNOWN<TAB>op`. Only success vs. failure is compared for errors, not the message text.

Areas: `circuit`, `analysis`, `convert`, `dem`, `algebra`, `gates`, `sim`, `sampling`.

## Running
Python stim is a 128-bit SIMD build, so build the Rust side at width 128 (seeded samples are then
bit-identical for any shot count). Never run cargo on the login node:

```bash
. /home/tarr/stim-rs/env.sh
export STIM_RS_SIMD_WIDTH=128 CARGO_TARGET_DIR=$PWD/target128 TMPDIR=/home/tarr/stim-rs/tmp
srun -p debug --exclude=c03 -c 24 --mem 32G -t 60 cargo build --release --example difftest
srun -p debug --exclude=c03 -c 4 --mem 8G -t 60 /home/tarr/stim-rs/pyref/bin/python \
    tools/difftest/difftest.py --bin target128/release/examples/difftest --n 3000 --seed 1 \
    --out /home/tarr/stim-rs/tmp/dt          # optional: --areas circuit,dem
```

`tools/difftest/run_batch.sh <seed-from> <seed-to> <n>` runs one Slurm job per (seed, area).
Mismatches go to `<out>/mismatch_<area>_s<seed>.txt` (full args and both outputs); python crashes
go to `<out>/pycrash_<area>_s<seed>.txt`. The exit code is nonzero if anything disagreed.

Result kinds: `match`, `both_err`, `skip` (python has undefined behavior on this input, see below),
`pycrash` (python stim segfaulted, stim-rs returned a result or a clean error), `MISMATCH`,
`pybug` (a bug in the python half of the harness).

## Intended differences (not compared)
Listed in `INTENDED.md`, with the reason for each (python crashes or undefined behavior where
stim-rs returns a clean error, and deliberate Rust API choices such as Rust-style `Debug`).
