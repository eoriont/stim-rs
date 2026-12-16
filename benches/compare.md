# `FlipSimulator` Benchmark Comparison (`stim-rs` vs Python `stim`)

This document compares `stim_rs::FlipSimulator` against the official Python `stim.FlipSimulator`
(same upstream Stim revision `ffe0d04`, version `1.17.dev1793079540`) across three workloads on the
same compute node.

## Environment

- **Host / CPU**: `c04`, AMD EPYC 9654 96-Core Processor (x86_64, AVX2/AVX-512 capable)
- **Rust (`stim-rs`)**: `--release`, `STIM_RS_SIMD_WIDTH=256` (AVX2 256-bit SIMD words)
- **Python (`pyref`)**: `/home/tarr/stim-rs/pyref/bin/python`, `stim._stim_sse2` (128-bit SSE2 build;
  this venv ships `_stim_sse2` and `_stim_polyfill`, without `_stim_avx2`)

## Workloads

1. **Surface code batch simulation (`d=5, r=5`)**:
   - `surface_code:rotated_memory_x`, `distance=5`, `rounds=5`, `after_clifford_depolarization=0.005`,
     `before_measure_flip_probability=0.005`, `after_reset_flip_probability=0.005`.
   - `batch_size = 1024`, `50` iterations (`51,200` total shots) with `clear()`, `do`/`do_circuit()`,
     and transposed bit-packed export (`to_bit_tables` / `to_numpy`) of detector + observable flips.
   - Timed both **with** detector-flip popcount and **without** popcount (`no_popcount`).
2. **Bit-packed Bernoulli sampling (`p = 0.01`)**:
   - `100` batches of `1,000,000` bits (`100,000,000` bits total) written into a pre-allocated
     bit-packed buffer (`generate_bernoulli_samples_bit_packed_into` / `generate_bernoulli_samples(..., bit_packed=True, out=buf)`).
   - Timed both **with** popcount and **without** popcount (`no_popcount`).
3. **Masked Pauli error broadcasting (`100` qubits × `1024` instances, `p = 0.05`)**:
   - `200` iterations of `broadcast_pauli_errors` with an alternating `0xAA` mask.

## Results

| Workload | `stim-rs` (Rust, W=256) | Python `stim` (`_stim_sse2`, W=128) | Speedup (Rust / Python) | Checksum / parity |
|---|---:|---:|---:|---|
| Surface code `d=5, r=5` (51,200 shots, incl. popcount) | 7.901 ms (6.48M shots/s) | 15.242 ms (3.36M shots/s) | 1.93× | `det_ones`: 378,347 vs 378,719\* |
| Surface code `d=5, r=5` (51,200 shots, `no_popcount`) | 6.917 ms (7.40M shots/s) | 8.260 ms (6.20M shots/s) | 1.19× | — |
| Bernoulli `p=0.01` (100M bits, incl. popcount) | 25.316 ms (3.95 Gbit/s) | 24.972 ms (4.01 Gbit/s) | 0.99× | `ones = 1,001,003` (exact match) |
| Bernoulli `p=0.01` (100M bits, `no_popcount`) | 16.214 ms (6.17 Gbit/s) | 18.707 ms (5.35 Gbit/s) | 1.15× | — |
| `broadcast_pauli_errors` (`100q × 1024b`, 200 iters) | 7.238 ms (27,633 iters/s) | 113.308 ms (1,765 iters/s) | 15.65× | `x_ones = 25,384` (exact match) |

\* For the surface code loop, `clear()` randomizes `z_table.data` over its SIMD-padded backing
storage (`256`-row padding under `W=256` vs `128`-row padding under `W=128`), so iterations after
the first `clear()` draw from different offsets of the PRNG stream when `W` differs. Single-pass
seeded simulations with `batch_size` a multiple of 256 (such as `examples/flip_simulator.rs` and
`tests/flip_simulator.rs::seeded_exact_parity_with_python_stim`) match Python bit-for-bit.

## Observations

- **Surface code simulation**: `stim-rs` writes transposed bit-packed tables directly into a Rust
  `Vec<u8>` buffer via Stim's `inplace_transpose_64x64`, and benefits from 256-bit AVX2 vs `pyref`'s
  128-bit SSE2 build (~1.19× faster raw, ~1.93× faster when counting flips directly on packed bytes
  instead of calling `np.unpackbits`).
- **Bernoulli sampling**: Both bindings call `stim::biased_randomize_bits` directly on a caller
  buffer, yielding nearly identical throughput (~5.3–6.2 Gbit/s raw, ~4.0 Gbit/s with popcount).
- **`broadcast_pauli_errors`**: Taking a bit-packed `BitTable` mask lets the Rust C++ shim XOR
  whole bytes (`row_bytes[b] & rng_buffer.u8[b]`) instead of iterating over an unpacked `np.bool_`
  array bit-by-bit as in Stim's pybind wrapper, giving a 15.7× speedup while producing the exact
  same bits (`x_ones = 25,384`).

## Reproducing

Build and run the Rust benchmark:

```bash
cargo run --release --example flip_simulator -- --bench
```

Run the interactive demo checked against Python:

```bash
cargo run --release --example flip_simulator
```
