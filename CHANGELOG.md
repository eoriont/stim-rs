# Changelog

All notable changes to `stim-rs` are documented in this file.

## [0.2.0] - 2026-12-16

### Behavior changes

- **Seeded RNG compatibility**: Seeded samplers and simulators now seed Stim's `std::mt19937_64` via `stim::externally_seeded_rng`, matching Python `stim` instead of seeding with the raw integer as in `0.1.0`. Seeded outputs therefore change relative to `0.1.0`, and now match official Python `stim` bit-for-bit when compiled with the same SIMD width.
- **SIMD flag alignment**: `build.rs` now passes the same x86_64 SIMD architecture flags to the C++ shim as Stim's `CMakeLists.txt` (`-march=native` when `STIM_RS_SIMD_WIDTH` is unset; `-mavx2 -msse2` for `256`, `-mno-avx2 -msse2` for `128`, and `-mno-avx2 -mno-sse2` for `64`). Previously the shim and `libstim` could disagree on `stim::MAX_BITWORD_WIDTH`.
- **Always-optimized `libstim`**: `build.rs` now always builds the vendored `libstim` static library with CMake's `Release` profile (even for Cargo debug builds) and builds only the `libstim` target.
- **DEM error handling**: Invalid arguments passed to `DetectorErrorModel` append methods now return `Err(StimError)` instead of aborting the process.

### Added

- **Full Python API parity** (435 of 438 symbols from `stim/doc/stim.pyi` mapped; the remaining 3 are deprecated or Python-only syntax):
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
  - Added GitHub Actions CI workflow (`.github/workflows/ci.yml`) covering formatting, clippy, parity checks, macOS, and Ubuntu 64/128/256-bit SIMD matrix.
- **Crate packaging**: configured `Cargo.toml` `include` list and CMake `find_package` guards in `build.rs` so `cargo package` bundles only the files needed to build from source under crates.io's 10 MB limit.

### Compatibility

- All `0.1.0` public types and methods (`Circuit`, `Sampler`, `SamplerOptions`, `SurfaceCodeConfig`, `DetectorErrorModel`, `DetectorErrorModelFlat`, `DemOptions`, `DetectionBatch`, etc.) remain available.

## [0.1.0] - 2025-11-10

- Initial release with basic `Circuit` parsing, surface-code generation, measurement `Sampler`, detection-event sampling, and initial `DetectorErrorModel` inspection and mutation.
