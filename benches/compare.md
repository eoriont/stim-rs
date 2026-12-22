# Benchmark Comparison (`stim-rs` vs Python `stim`)

This document compares `stim-rs` (`0.2.0`) against official Python `stim` at the same upstream
Stim revision (`ffe0d04`, version `1.17.dev1793079540`).

---

## Surface Code Suite (`d = 5..25`)

### Environment

- **Host / CPU**: AMD EPYC 9654 96-Core Processor (x86_64, SSE2/AVX2/AVX-512),
  single allocation (`-c 16 --mem 32G`) running Python, Rust `W=128`, and Rust `W=256` back-to-back.
- **Rust (`stim-rs`)**: `--bench` (release profile, `-O3 -DNDEBUG`), compiled with GCC `11.4.0`:
  - `STIM_RS_SIMD_WIDTH=128` (128-bit SSE2, apples-to-apples with Python `_stim_sse2`, bit-identical seeded outputs)
  - `STIM_RS_SIMD_WIDTH=256` (256-bit AVX2, matching native host width)
- **Python**: `stim._stim_sse2` (128-bit SSE2 prebuilt wheel compiled with GCC `14.2.1`).

### Circuit & Workloads

- **Circuit**: `surface_code:rotated_memory_z`, `distance = d`, `rounds = d` for `d in [5, 9, 13, 17, 21, 25]`,
  with `after_clifford_depolarization = 0.001`, `before_round_data_depolarization = 0.001`,
  `before_measure_flip_probability = 0.001`, `after_reset_flip_probability = 0.001`.
- **Workloads** (1 warmup call, then median of 7 iterations; 3 iterations for `dem_extract` at `d >= 17`):
  1. **Measurement sampling (`meas_sample`)**: `10,000` bit-packed shots (`seed = 42`), `CompiledMeasurementSampler::sample` vs `CompiledMeasurementSampler.sample(shots, bit_packed=True)`.
  2. **Detection sampling (`det_sample`)**: `10,000` bit-packed shots (`seed = 42`), `CompiledDetectorSampler::sample_separate_observables` vs `CompiledDetectorSampler.sample(shots, bit_packed=True, separate_observables=True)`.
  3. **DEM sampling (`dem_sample`)**: `10,000` bit-packed shots (`seed = 42`), `CompiledDemSampler::sample` (`return_errors = false`) vs `CompiledDemSampler.sample(shots, bit_packed=True, return_errors=False)` on the decomposed DEM.
  4. **DEM extraction (`dem_extract`)**: `Circuit::detector_error_model_with(decompose_errors = true)` vs `Circuit.detector_error_model(decompose_errors=True)`.

### Results (median wall time in ms)

All 24 `(workload, d)` pairs at `W=128` matched Python's popcount/error-count checksums bit-for-bit (`ck_eq = true`).

#### Measurement sampling (`10,000` shots, bit-packed)

| `d` (`rounds`) | Python `W=128` | Rust `W=128` (`Rs/Py`) | Rust `W=256` (`Rs/Py`) | `W=128` checksum |
|---:|---:|---:|---:|---:|
| 5 | 0.668 ms | 0.791 ms (1.18×) | 0.460 ms (0.69×) | 441,771 (exact) |
| 9 | 3.286 ms | 4.221 ms (1.28×) | 2.410 ms (0.73×) | 2,388,633 (exact) |
| 13 | 10.454 ms | 12.094 ms (1.16×) | 7.348 ms (0.70×) | 7,084,347 (exact) |
| 17 | 25.532 ms | 29.430 ms (1.15×) | 17.452 ms (0.68×) | 15,920,371 (exact) |
| 21 | 47.306 ms | 55.141 ms (1.17×) | 33.350 ms (0.70×) | 30,294,214 (exact) |
| 25 | 80.535 ms | 94.239 ms (1.17×) | 59.873 ms (0.74×) | 51,887,049 (exact) |

#### Detection sampling (`10,000` shots, bit-packed, separate observables)

| `d` (`rounds`) | Python `W=128` | Rust `W=128` (`Rs/Py`) | Rust `W=256` (`Rs/Py`) | `W=128` checksum |
|---:|---:|---:|---:|---:|
| 5 | 0.590 ms | 0.830 ms (1.41×) | 0.484 ms (0.82×) | 18,236 (exact) |
| 9 | 3.450 ms | 4.327 ms (1.25×) | 2.380 ms (0.69×) | 121,337 (exact) |
| 13 | 10.646 ms | 12.285 ms (1.15×) | 7.459 ms (0.70×) | 383,207 (exact) |
| 17 | 26.110 ms | 29.435 ms (1.13×) | 17.536 ms (0.67×) | 878,094 (exact) |
| 21 | 45.908 ms | 54.793 ms (1.19×) | 34.795 ms (0.76×) | 1,680,123 (exact) |
| 25 | 79.441 ms | 94.363 ms (1.19×) | 60.374 ms (0.76×) | 2,860,150 (exact) |

#### DEM sampling (`10,000` shots, bit-packed)

| `d` (`rounds`) | Python `W=128` | Rust `W=128` (`Rs/Py`) | Rust `W=256` (`Rs/Py`) | `W=128` checksum |
|---:|---:|---:|---:|---:|
| 5 | 0.719 ms | 0.766 ms (1.07×) | 0.600 ms (0.84×) | 18,388 (exact) |
| 9 | 4.807 ms | 4.935 ms (1.03×) | 4.005 ms (0.83×) | 121,740 (exact) |
| 13 | 16.138 ms | 16.255 ms (1.01×) | 13.968 ms (0.87×) | 381,816 (exact) |
| 17 | 38.580 ms | 38.636 ms (1.00×) | 32.018 ms (0.83×) | 875,490 (exact) |
| 21 | 72.527 ms | 73.779 ms (1.02×) | 63.140 ms (0.87×) | 1,679,372 (exact) |
| 25 | 126.370 ms | 126.814 ms (1.00×) | 108.227 ms (0.86×) | 2,860,888 (exact) |

#### DEM extraction (`decompose_errors = true`)

| `d` (`rounds`) | Python `W=128` | Rust `W=128` (`Rs/Py`) | Rust `W=256` (`Rs/Py`) | `num_errors` |
|---:|---:|---:|---:|---:|
| 5 | 5.412 ms | 4.720 ms (0.87×) | 4.679 ms (0.86×) | 1,953 (exact) |
| 9 | 19.657 ms | 16.683 ms (0.85×) | 16.627 ms (0.85×) | 14,966 (exact) |
| 13 | 43.178 ms | 36.972 ms (0.86×) | 36.547 ms (0.85×) | 48,134 (exact) |
| 17 | 77.780 ms | 66.310 ms (0.85×) | 65.642 ms (0.84×) | 111,222 (exact) |
| 21 | 123.106 ms | 105.225 ms (0.85×) | 103.746 ms (0.84×) | 213,830 (exact) |
| 25 | 189.616 ms | 153.168 ms (0.81×) | 153.498 ms (0.81×) | 365,558 (exact) |

### Performance fixes applied

Initial runs revealed three binding-layer bottlenecks that made Rust `1.3–2.15×` slower than Python:

1. **Missing `-DNDEBUG` on C++ shims (`build.rs`)**: `cxx_build` did not define `NDEBUG`, leaving Stim's debug `assert(...)` checks active inside header-instantiated templates (`FrameSimulator<W>`, `DemSampler<W>`, `simd_bit_table<W>`). Adding `.define("NDEBUG", None)` aligned the shims with `libstim`'s Release build.
2. **Byte-by-byte `rust::Vec::push_back(0)` in `dem_ops.cc`**: `transpose_table_to_bit_packed` zero-filled the output `rust::Vec<uint8_t>` one byte at a time (~19.5M calls at `d=25`), making `dem_sample` `1.8–2.15×` slower than Python (`225 ms` vs `125 ms` at `d=25`). Pre-allocating the output `Vec<u8>` in Rust and writing directly into `&mut [u8]` with 64-bit `memcpy` stores brought `W=128` to `1.01×` (`126 ms`) and `W=256` to `0.87×` (`109 ms`).
3. **Extra `FrameSimulator` and `transposed_vs_ref` allocations in `sampling.cc`**: `CompiledMeasurementSampler` re-allocated a `FrameSimulator` and allocated a full intermediate `transposed_vs_ref` bit table on every call. Reusing `FrameSimulator` inside `CompiledMeasurementSamplerHandle` and fusing the `ref_sample` XOR into the 64×64 block transpose reduced `W=256` `meas_sample` at `d=25` from `89.1 ms` to `59.5 ms` (`0.75×` of Python).

At equal `W=128`, measurement and detection sampling are 13-41% slower than the PyPI wheel, worst at small `d`. The compiler accounts for it: the wheel is built with GCC 14.2 and this build with GCC 11.4. Python `stim` built from the same sources with GCC 11.4 (`setup.py build_ext`, upstream's flags) shows the same gap to the wheel, and `stim-rs` is level with or faster than that build:

| Workload | Python (GCC 11.4) / wheel | `stim-rs` / wheel | `stim-rs` / Python (GCC 11.4) |
|---|---:|---:|---:|
| `meas_sample` | 1.24-1.42× | 1.16-1.23× | 0.87-0.94× |
| `det_sample` | 1.25-1.41× | 1.18-1.41× | 0.94-1.00× |
| `dem_sample` | 1.03-1.07× | 1.02-1.07× | 0.98-1.00× |
| `dem_extract` | 0.85-0.88× | 0.87-0.89× | 1.01-1.03× |

Ranges are over `d = 5..25`; each time is the lower of two runs' medians, with all three builds run back to back in one allocation on 2026-12-22. A newer compiler was not available here to confirm from the other side. At `W=256` (AVX2) `stim-rs` is 13-33% faster than the wheel on all four workloads, but that compares different SIMD widths.

### Reproducing the surface-code benchmark

```bash
pip install --pre stim numpy
python benches/surface_code_bench.py
STIM_RS_SIMD_WIDTH=128 cargo bench --bench surface_code_bench
STIM_RS_SIMD_WIDTH=256 cargo bench --bench surface_code_bench
```

---

## `FlipSimulator` Benchmark Comparison (`stim-rs` vs Python `stim`)

This section compares `stim_rs::FlipSimulator` against official Python `stim.FlipSimulator`
(same upstream Stim revision `ffe0d04`, version `1.17.dev1793079540`) across three workloads on the
same compute node.

These are not like-for-like library comparisons. The Rust side uses 256-bit SIMD and the wheel 128-bit, and the
Rust API works on bit-packed data where the Python one takes or returns unpacked `bool` arrays, most of
all in `broadcast_pauli_errors`. The timings also predate the size checks added later.

### Environment

- **Host / CPU**: AMD EPYC 9654 96-Core Processor (x86_64, AVX2/AVX-512 capable)
- **Rust (`stim-rs`)**: `--release`, `STIM_RS_SIMD_WIDTH=256` (AVX2 256-bit SIMD words)
- **Python**: `stim._stim_sse2` (128-bit SSE2 build;
  this venv ships `_stim_sse2` and `_stim_polyfill`, without `_stim_avx2`)

### Workloads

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

### Results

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

### Observations

- **Surface code simulation**: `stim-rs` writes transposed bit-packed tables directly into a Rust
  `Vec<u8>` buffer via Stim's `inplace_transpose_64x64`, and benefits from 256-bit AVX2 vs the wheel's
  128-bit SSE2 build (~1.19× faster raw, ~1.93× faster when counting flips directly on packed bytes
  instead of calling `np.unpackbits`).
- **Bernoulli sampling**: Both bindings call `stim::biased_randomize_bits` directly on a caller
  buffer, yielding nearly identical throughput (~5.3–6.2 Gbit/s raw, ~4.0 Gbit/s with popcount).
- **`broadcast_pauli_errors`**: Taking a bit-packed `BitTable` mask lets the Rust C++ shim XOR
  whole bytes (`row_bytes[b] & rng_buffer.u8[b]`) instead of iterating over an unpacked `np.bool_`
  array bit-by-bit as in Stim's pybind wrapper, giving a 15.7× speedup while producing the exact
  same bits (`x_ones = 25,384`).

### Reproducing the `FlipSimulator` benchmark

Build and run the Rust benchmark:

```bash
cargo run --release --example flip_simulator -- --bench
```

Run the interactive demo checked against Python:

```bash
cargo run --release --example flip_simulator
```
