# Changelog

All notable changes to `stim-rs` are documented in this file.

## [0.2.0] - 2026-12-16

### Behavior changes

- **Seeded RNG compatibility**: Seeds are now combined with Stim's version-specific constant before initializing the rng, as Python `stim` does. `0.1.0` used the raw integer. Seeded outputs therefore change relative to `0.1.0`, and now match official Python `stim` bit-for-bit when compiled with the same SIMD width.
- **SIMD flag alignment**: `build.rs` now passes the same x86_64 SIMD architecture flags to the C++ shim as Stim's `CMakeLists.txt` (`-march=native` when `STIM_RS_SIMD_WIDTH` is unset; `-mavx2 -msse2` for `256`, `-mno-avx2 -msse2` for `128`, and `-mno-avx2 -mno-sse2` for `64`). Previously the shim and `libstim` could disagree on `stim::MAX_BITWORD_WIDTH`.
- **Always-optimized `libstim`**: `build.rs` now always builds the vendored `libstim` static library with CMake's `Release` profile (even for Cargo debug builds) and builds only the `libstim` target.
- **New error variant**: `StimError` gained `InvalidArgument`, so an exhaustive `match` on it needs a new arm. `DetectorErrorModel::append_from_file` returns it for unusable paths.
- **Panics**: `DemTarget::{relative_detector, observable, shift}` panic on ids that Stim can't represent. `0.1.0` didn't check. Use `relative_detector_id`, `logical_observable_id` and `checked_shift` for a `Result`.
- **DEM error handling**: Invalid arguments passed to `DetectorErrorModel` append methods now return `Err(StimError)` instead of aborting the process.

### Fixed after the 2026-12-21 review

- Calls that crashed on circuits with hostile sizes now return an error: `count_determined_measurements`, `has_flow` / `has_all_flows` (signed), `reference_detector_and_observable_signs`, `flow_generators`, `solve_flow_measurements`, `missing_detectors`, `CompiledDetectorSampler::sample_write` and `convert_file`.
- `missing_detectors` rejects a zero lookback (`rec[-0]`), which upstream reads and writes one bit out of bounds.
- `convert_file` returns an error when an output path names the same file as an input, instead of emptying the input.
- Added `tests/hostile_sizes.rs`, which calls the circuit entry points with hostile sizes.
- Stim is now built from a patched copy of its sources in which every bit-vector allocation is counted: the total may not pass three quarters of the available memory (`STIM_RS_MAX_MEMORY_BYTES` overrides this), and a failed allocation raises an error instead of being written to. This covers calls that have no size check of their own, including `stim_rs::main`.
- `detecting_regions` and `get_detector_coordinates` (circuits and detector error models) return an error instead of exhausting memory when asked to list an absurd number of detectors, observables or ticks.
- CI gained jobs for the default SIMD width, ASan + UBSan, Rust 1.81 and `cargo package`.
- `benches/compare.md`: the 128-bit sampling gap to the PyPI wheel is the compiler. Python `stim` built with the same GCC 11.4 shows the same gap.
- The four tests that compare seeded output with the Python wheel run on Linux with GCC's standard library only.

### Windows

- Builds and passes the tests with MSVC on `x86_64`. The shim no longer uses `__int128`, the memory limit reads physical memory through the Windows API, `STIM_RS_SIMD_WIDTH` selects Stim's word width through MSVC flags (see the README), and both `libstim` and the shim are compiled with `/EHsc` so an error releases the files and buffers it held.
- `DetectorErrorModel` detector-shift totals saturate at 2^64 - 1 instead of being computed in 128 bits.
- The `difftest` example is Unix-only; elsewhere it prints a message and exits with status 2.
- `Cargo.lock` moves the `cmake` crate to 0.1.58, which recognises Visual Studio 2026.

### Added

- **Python API coverage by name** (435 of 438 symbols from `stim/doc/stim.pyi` mapped; the remaining 3 are deprecated or Python-only syntax):
  - **Pauli and flow algebra**: `PauliString`, `PauliStringIterator`, `PauliSign`, `Flow`, `BitTable`.
  - **Stabilizer tableaus**: `Tableau`, `TableauIterator`, `TableauNumpy`, `TableauNumpyBitPacked`, including circuit/stabilizer/unitary/state-vector conversions and synthesis.
  - **Gates and targets**: `GateData`, `gate_data()`, `GateTarget`, `CliffordString`, and `target_*` helper constructors (`target_x`, `target_y`, `target_z`, `target_inv`, `target_rec`, `target_sweep_bit`, `target_pauli`, `target_combiner`, `target_combined_paulis`).
  - **Simulators**: `TableauSimulator` and `FlipSimulator` (with bit-packed exports, Bernoulli sampling, and Pauli error broadcasting).
  - **Circuit operations and conversions**: full `Circuit`, `CircuitInstruction`, and `CircuitRepeatBlock` editing, slicing, flattening, iteration, `Circuit::generated`, coordinate queries, `Circuit::inverse`, `Circuit::to_tableau`, `Circuit::to_crumble_url`, flow checking (`has_flow`, `has_all_flows`, `flow_generators`), and `Diagram` / SVG / text rendering (`Circuit::diagram`, `DetectorErrorModel::diagram`).
  - **Circuit analysis**: `Circuit::detector_error_model_with`, `explain_detector_error_model_errors`, `shortest_graphlike_error`, `search_for_undetectable_logical_errors`, `shortest_error_sat_problem`, `likeliest_error_sat_problem`, `detecting_regions`, `missing_detectors`, and matched error types (`ExplainedError`, `CircuitErrorLocation`, `CircuitErrorLocationStackFrame`, `CircuitTargetsInsideInstruction`, `FlippedMeasurement`, `DemTargetWithCoords`, `GateTargetWithCoords`).
  - **Detector error models**: full `DetectorErrorModel`, `DemInstruction`, `DemRepeatBlock`, `DemTarget`, `target_relative_detector_id`, `target_logical_observable_id`, `target_separator`, `CompiledDemSampler`, and DEM shortest graphlike error search.
  - **Compiled sampling, conversion, I/O, and CLI**: `CompiledMeasurementSampler`, `CompiledDetectorSampler`, `CompiledMeasurementsToDetectionEventsConverter`, `read_shot_data_file`, `read_shot_data_file_separate_observables`, `write_shot_data_file`, `SampleFormat`, and `stim_rs::main` CLI entrypoint.
- **Upstream Stim sync**: updated the `stim` submodule from `197d9a64` to `ffe0d043` (61 commits, Stim `1.17.dev`).
- **Examples, benchmarks, and tooling**:
  - Added examples `flip_simulator`, `tableau_pauli`, `detector_sampling_file`, and `circuit_analysis`.
  - Added `tools/parity.py` and `parity/*.tsv` coverage tables.
  - Added surface-code benchmarks (`benches/surface_code_bench.rs`, `benches/surface_code_bench.py`) and comparison report (`benches/compare.md`).
  - Added a differential fuzzer against Python `stim` (`tools/difftest`) and a sanitizer runner (`tools/asan_test.sh`).
  - Added GitHub Actions CI workflow (`.github/workflows/ci.yml`) covering formatting, clippy, parity checks, macOS, and Ubuntu 64/128/256-bit SIMD matrix.
- **Crate packaging**: configured `Cargo.toml` `include` list and CMake `find_package` guards in `build.rs` so `cargo package` bundles only the files needed to build from source under crates.io's 10 MB limit.

### Fixed relative to Python `stim`

- `Circuit::solve_flow_measurements` no longer loses the solution of a flow because another flow in the same call is unsolvable.
- Many inputs that crash Python `stim` or make it read or write out of bounds return an error or a defined result. `tools/difftest/INTENDED.md` lists them.

### Compatibility

- All `0.1.0` public types and methods (`Circuit`, `Sampler`, `SamplerOptions`, `SurfaceCodeConfig`, `DetectorErrorModel`, `DetectorErrorModelFlat`, `DemOptions`, `DetectionEventBatch`, etc.) remain available.

## [0.1.0] - 2025-11-10

- Initial release with basic `Circuit` parsing, surface-code generation, measurement `Sampler`, detection-event sampling, and initial `DetectorErrorModel` inspection and mutation.
