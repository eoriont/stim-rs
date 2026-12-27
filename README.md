# stim-rs

Safe Rust bindings for [Stim](https://github.com/quantumlib/Stim), Google's stabilizer circuit simulator.

The crate vendors Stim (`1.17.dev`, commit `ffe0d043`), compiles `libstim` as a static library via CMake, and exposes a safe Rust API over C++20 `cxx` shims.

## Prerequisites

- Rust 1.81+ (2021 edition)
- A C++20 compiler (`gcc` or `clang`)
- `cmake` (>= 3.13) and `make` or `ninja`
- Python, `pybind11`, and `GTest` are not required

## Building from a git checkout

```bash
git clone --recurse-submodules https://github.com/eoriont/stim-rs
cd stim-rs
cargo test
```

## Quick start

Generate a rotated surface code circuit, extract its detector error model, and sample detection events:

```rust
use stim_rs::{
    Circuit, CircuitGeneratedOptions, DetectorErrorModelOptions,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let circuit = Circuit::generated(
        "surface_code:rotated_memory_z",
        3,
        3,
        CircuitGeneratedOptions {
            after_clifford_depolarization: 0.001,
            before_round_data_depolarization: 0.001,
            before_measure_flip_probability: 0.001,
            after_reset_flip_probability: 0.001,
        },
    )?;

    let dem = circuit.detector_error_model_with(DetectorErrorModelOptions {
        decompose_errors: true,
        ..Default::default()
    })?;
    assert_eq!(dem.num_detectors(), circuit.num_detectors());

    let mut sampler = circuit.compile_detector_sampler(Some(42))?;
    let (dets, obs) = sampler.sample_separate_observables(128, false)?;
    assert_eq!(dets.rows(), 128);
    assert_eq!(obs.rows(), 128);

    Ok(())
}
```

Pauli strings, tableaus, and stabilizer simulation:

```rust
use stim_rs::{Circuit, PauliString, Tableau, ToTableauOptions, TableauSimulator};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let xx: PauliString = "XX".parse()?;
    let yy: PauliString = "YY".parse()?;
    assert_eq!(&xx * &yy, "-ZZ".parse()?);

    let bell = Circuit::from_text("H 0\nCNOT 0 1")?;
    let tab = Tableau::from_circuit(&bell, ToTableauOptions::default())?;
    assert_eq!(tab.call(&"Z_".parse()?)?, "+XX".parse()?);

    let mut sim = TableauSimulator::new(Some(7));
    sim.do_circuit(&bell)?;
    assert_eq!(sim.peek_observable_expectation(&xx)?, 1);

    Ok(())
}
```

## Python to Rust API mapping

All 28 classes and module-level functions from `stim/doc/stim.pyi` are mapped below. For the complete symbol-by-symbol table, see `parity/*.tsv` (checked by `tools/parity.py`). Where Python returns `numpy.ndarray` bit arrays, `stim-rs` returns a bit-packed `BitTable` (`rows × cols`, little-endian bit order within each byte).

| Python (`stim`) | Rust (`stim_rs`) | Key notes / differences |
|---|---|---|
| `Circuit` | `Circuit` | `from_text`, `from_file`, `generated`, `append`, `slice`, `flattened`, `diagram`, `inverse`, `to_tableau`, `detector_error_model_with` (0.1.0 `detector_error_model` returns `DetectorErrorModelFlat`) |
| `CircuitInstruction` | `CircuitInstruction` | `new`, `name`, `targets_copy`, `gate_args_copy`, `tag`, `target_groups` |
| `CircuitRepeatBlock` | `CircuitRepeatBlock` | `new`, `repeat_count`, `body_copy`, `tag` |
| `PauliString` | `PauliString` | `FromStr`, `from_text`, `from_paulis`, `PauliSign`, `*`, `+`, `commutes`, `after`, `before`, `to_tableau`, `iter_all` |
| `PauliStringIterator` | `PauliStringIterator` | Implements `Iterator<Item = PauliString>` |
| `Flow` | `Flow` | `new`, `FromStr`, `input_copy`, `output_copy`, `measurements_copy`, `included_observables_copy` |
| `Tableau` | `Tableau` | `new`, `from_named_gate`, `from_circuit`, `from_stabilizers`, `random`, `then`, `call`, `inverse`, `pow`, `to_circuit`, `to_stabilizers`, `to_numpy` |
| `TableauIterator` | `TableauIterator` | Implements `Iterator<Item = Tableau>` and `Clone` |
| `TableauSimulator` | `TableauSimulator` | `new`, gate methods (`h`, `cnot`, `s`, ...), `do_circuit`, `do_tableau`, `do_pauli_string`, `measure`, `measure_observable`, `peek_bloch`, `canonical_stabilizers`, `state_vector` |
| `FlipSimulator` | `FlipSimulator` | `new`, `do_circuit`, `broadcast_pauli_errors`, `generate_bernoulli_samples_bit_packed`, `to_bit_tables`, `peek_pauli_flips`, `clear` |
| `GateData` | `GateData` | `gate_data(name)`, `all_gate_data()` map, `is_unitary`, `is_noisy_gate`, `tableau`, `flows`, `unitary_matrix`, `aliases` |
| `GateTarget` | `GateTarget` | `new`, `qubit`, `x`, `y`, `z`, `rec`, `sweep_bit`, `combiner`, `is_*` predicates |
| `CliffordString` | `CliffordString` | `new`, `from_text`, `from_pauli_string`, `from_circuit`, `random`, `*`, `pow`, `x_outputs`, `z_outputs` |
| `DetectorErrorModel` | `DetectorErrorModel` | `new`, `from_text`, `from_file`, `from_circuit`, `append`, `flattened`, `rounded`, `diagram`, `shortest_graphlike_error`, `compile_sampler` |
| `DemInstruction` | `DemInstruction` | `new`, `kind`, `args_copy`, `targets_copy`, `tag`, `separated_target_groups` |
| `DemRepeatBlock` | `DemRepeatBlock` | `new`, `repeat_count`, `body_copy`, `tag` |
| `DemTarget` | `DemTarget` | `FromStr`, `relative_detector_id`, `logical_observable_id`, `separator`, `val`, `checked_shift` |
| `CompiledMeasurementSampler` | `CompiledMeasurementSampler` | `Circuit::compile_sampler`, `sample` -> `BitTable`, `sample_write` (0.1.0 `Sampler` kept for compatibility) |
| `CompiledDetectorSampler` | `CompiledDetectorSampler` | `Circuit::compile_detector_sampler`, `sample`, `sample_separate_observables`, `sample_into`, `sample_write` |
| `CompiledDemSampler` | `CompiledDemSampler` | `DetectorErrorModel::compile_sampler`, `sample` -> `DemSampleBatch`, `sample_write` |
| `CompiledMeasurementsToDetectionEventsConverter` | `CompiledMeasurementsToDetectionEventsConverter` | `Circuit::compile_m2d_converter`, `convert`, `convert_separate_observables`, `convert_file` |
| `ExplainedError` | `ExplainedError` | Returned by `explain_detector_error_model_errors`, `shortest_graphlike_error`, `search_for_undetectable_logical_errors` |
| `CircuitErrorLocation` | `CircuitErrorLocation` | `tick_offset`, `flipped_pauli_product`, `flipped_measurement`, `instruction_targets`, `stack_frames`, `noise_tag` |
| `CircuitErrorLocationStackFrame` | `CircuitErrorLocationStackFrame` | `instruction_offset`, `iteration_index`, `instruction_repetitions_arg` |
| `CircuitTargetsInsideInstruction` | `CircuitTargetsInsideInstruction` | `gate`, `args`, `target_range_start`, `target_range_end`, `targets_in_range`, `tag` |
| `FlippedMeasurement` | `FlippedMeasurement` | `record_index`, `observable` |
| `DemTargetWithCoords` | `DemTargetWithCoords` | `dem_target`, `coords` |
| `GateTargetWithCoords` | `GateTargetWithCoords` | `gate_target`, `coords` |
| Module functions | Free functions | `gate_data`, `target_x`/`y`/`z`/`inv`/`rec`/`sweep_bit`/`pauli`/`combiner`/`combined_paulis`, `target_relative_detector_id`, `target_logical_observable_id`, `target_separator`, `read_shot_data_file`, `read_shot_data_file_separate_observables`, `write_shot_data_file`, `main` |

## Seeds and SIMD width

### `STIM_RS_SIMD_WIDTH`

On non-MSVC `x86_64` targets, `build.rs` controls Stim's SIMD word width via `STIM_RS_SIMD_WIDTH`:

- **Unset (default)**: compiles both `libstim` and the C++ shim with `-march=native`. Binaries built this way are tuned for the build host and may crash with `SIGILL` on older CPUs that lack the host's SIMD extensions (for example, AVX2).
- **`STIM_RS_SIMD_WIDTH=256`**: `-mavx2 -msse2` (256-bit AVX2 words).
- **`STIM_RS_SIMD_WIDTH=128`**: `-mno-avx2 -msse2` (128-bit SSE2 words; portable across x86_64).
- **`STIM_RS_SIMD_WIDTH=64`**: `-mno-avx2 -mno-sse2` (64-bit scalar fallback).

On Windows with MSVC the same variable selects the width, with MSVC's own flags:

- **Unset (default)**: `/arch:AVX2` (256-bit words) when the build machine has AVX2 and is not cross-compiling, otherwise 128-bit SSE2 words. A binary built with AVX2 will not run on a CPU without it.
- **`STIM_RS_SIMD_WIDTH=256`**: `/arch:AVX2`.
- **`STIM_RS_SIMD_WIDTH=128`**: 128-bit SSE2 words.
- **`STIM_RS_SIMD_WIDTH=64`**: 64-bit scalar fallback.

Both `libstim` and the C++ shim receive the same flags so they always agree on `stim::MAX_BITWORD_WIDTH`. `libstim` is always built with CMake's `Release` profile even under `cargo test` / debug builds.

### Reproducibility and Python parity

- **Changed from `0.1.0`**: `0.2.0` combines the seed with Stim's version-specific constant before initializing the rng, as Python `stim` does. `0.1.0` used the raw integer. Seeded results therefore differ from `stim-rs` `0.1.0`.
- **Matching Python `stim`**: seeded sampling and simulation produce bit-identical results to official Python `stim` of the same revision when built with the same SIMD width (for example, `STIM_RS_SIMD_WIDTH=128` against Python's `_stim_sse2` build, or `256` against `_stim_avx2`). Different SIMD widths use different internal bit-table padding, so seeded streams can diverge across widths. This has been checked on Linux with GCC's standard library only: Stim draws noise through the C++ standard library's random distributions, so seeded results can also differ on macOS (libc++) and from one standard library to another.

## Examples

Run any example with `cargo run --example <name>` (use `--release` for larger shot counts):

- `basic_circuit` — parse a circuit, sample measurements, and inspect its DEM.
- `dem_builder` — build, mutate, combine, and inspect a `DetectorErrorModel`.
- `surface_code` — generate a surface code circuit and decode detection events with `fusion-blossom`.
- `flip_simulator` — batch Pauli-frame simulation, masked error broadcasting, and `--bench` mode.
- `tableau_pauli` — `PauliString` algebra, `Tableau` composition/synthesis, and `TableauSimulator`.
- `detector_sampling_file` — stream detection events and observables to disk and convert measurement files with `m2d`.
- `circuit_analysis` — DEM extraction, shortest graphlike error search, error explanation, detecting regions, missing detectors, and MaxSAT export.

## Benchmarks

See [benches/compare.md](benches/compare.md) for measurements comparing `stim-rs` against official Python `stim` on surface codes (`d = 5..25`) for measurement sampling, detection sampling, DEM extraction, DEM sampling, and `FlipSimulator`.

## Status

- **Coverage**: `0.2.0` maps 435 of 438 public symbols from `stim/doc/stim.pyi`. The 3 unmapped entries are `PauliString.__pos__` (Rust has no unary `+`) and two deprecated `Circuit` aliases (`append_operation`, `flattened_operations`).
- **Stability**: pre-`1.0`. Existing `0.1.0` public names remain supported, but newer `0.2.0` Rust-side option structs and helper signatures may still evolve before `1.0`.
- **Platforms**: CI runs the tests on Linux `x86_64` (GCC; 64-, 128- and 256-bit and the default width), macOS (Apple Clang) and Windows `x86_64` (MSVC; the same four widths). The `difftest` example, which forks a process per case, runs on Unix only; on Windows it prints a message and exits.
- **Rust version**: 1.81 or newer. The newest versions of some dependencies need a newer Rust. On 1.81 to 1.83, set `rust-version` in your `Cargo.toml` and create the lockfile with a recent Cargo: `CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=fallback cargo +stable generate-lockfile`.
- **Crash safety**: the API returns errors for inputs that make Stim itself crash or corrupt memory, as far as they are known. The exception is `stim_rs::main`, which runs Stim's own command line without the per-call checks. See its documentation.
- **Memory limit**: Stim's bit vectors and tables may use at most three quarters of the memory available to the process (physical memory, or a lower `ulimit` or cgroup limit) in total. A call that would pass the limit returns an error, or panics if the method has no `Result`. Set `STIM_RS_MAX_MEMORY_BYTES` to choose the limit yourself. Other memory (instruction lists, results held in Rust) is not counted, so a very large computation can still exhaust memory.
- **Patched Stim build**: `build.rs` compiles Stim from a copy of the `stim/` sources with two small patches that make its allocations checked (see `include/stim_rs/alloc.h`). The submodule itself is unmodified. If a Stim update changes the patched lines, the build fails with a message saying so.
- **Long computations**: methods that walk every repetition of a `REPEAT` block take as long as the block says, and timeline diagrams unroll it.
