# Intended differences between stim-rs and python stim

These are deliberately not compared (not generated, or the python side raises `SkipCase`).
"UB" means upstream python stim has undefined behavior or crashes there, so no expected value exists.

## Python crashes or UB; stim-rs returns a clean error or a defined value
- `reference_detector_and_observable_signs` / `missing_detectors` with a `rec[-k]` reaching before
  the first measurement: python segfaults; stim-rs errors (recorded as `pycrash`, still checked).
- `reference_detector_and_observable_signs` with `rec[-0]`: python reads out of bounds and returns
  arbitrary bits; stim-rs errors (skipped).
- `get_final_qubit_coordinates` with a `QUBIT_COORDS` in a `REPEAT` that has more coordinates than
  the coordinate-shift vector: upstream reads out of bounds (python returns heap garbage); stim-rs
  treats the missing shift as 0 (skipped). Fixed in stim-rs; see tests/difftest_regressions.rs.
  Slice, 3d and detector diagrams, `explain_detector_error_model_errors`, `shortest_graphlike_error`
  and `search_for_undetectable_logical_errors` hit the same read; there stim-rs errors (skipped).
  The command line (`stim_rs::main`) runs upstream's code unguarded and prints garbage too (skipped).
- `Circuit.insert` of a tagged `CircuitRepeatBlock`: upstream keeps a dangling pointer to the tag, so
  python can print garbage; stim-rs copies the tag (skipped).
- `Circuit.solve_flow_measurements`: python checks the wrong row's flag, so an unsolvable flow can make a
  later, solvable flow in the same call come back as None. It also reads and writes out of bounds for
  many flows. stim-rs fixes both; the python side solves one flow per call to get correct values.
- `hits` files with an index past the end of the record (DEM replay, `convert_file`), flow text with a
  huge qubit index, and `to_qasm` with a lookback before the first measurement: python corrupts memory
  or crashes; stim-rs errors.
- `time_reversed_for_flows` with an unsatisfied flow whose input is shorter than the circuit: upstream
  reads out of bounds while building the error message; stim-rs widens the input first.
- `timeline-*` diagrams of a circuit with detectors or observables but no qubits: python segfaults;
  stim-rs errors. It also errors when a `tick` range would have left every such annotation undrawn
  but starts within the circuit, where python gives an empty picture.
- `timeslice-*` / `detslice-with-ops-*` diagrams whose tick range leaves no slices (rows unset):
  python dies with SIGFPE; stim-rs errors (fixed; `pycrash`, still checked).
- `CompiledDemSampler.sample(0)` then `sample_write(n>0)`: python loops forever; stim-rs works.
- `Tableau ** INT64_MIN`: python hangs (signed overflow); stim-rs handles it.
- `GateTarget(int)` / `target_sweep_bit` with values in [2^24, 2^32): python silently corrupts flag
  bits; stim-rs errors.
- `stim.gate_data("")`: python returns the internal `NOT_A_GATE` sentinel; stim-rs errors.
- `CompiledMeasurementSampler(reference_sample=...)` of the wrong length: python reads out of
  bounds or truncates; stim-rs errors. Empty file paths: python passes a null `FILE*`.
- `FlipSimulator.get_*_flips(bit_packed=True)` (1-D) with batch_size % 8 != 0: python leaks
  unmasked SIMD lane bits into the padding; stim-rs zeroes the padding (python side masked).
- `TableauSimulator.set_num_qubits(2^24+1)` and qubit indices > 2^24-1: python OOMs or segfaults;
  stim-rs errors.

## Rust API design differences
- `Debug` uses Rust-style formatting for `Circuit`, `CircuitInstruction`, `DetectorErrorModel`,
  `Dem*`, `PauliString`, `Tableau`, `CliffordString`, `Flow`, `GateData`, compiled samplers and the
  analysis result types; it does not reproduce python's `repr`. (`GateTarget`'s `Debug` does
  match python's `repr` and is compared everywhere.) `GateTarget`'s `Display` gives circuit syntax.
- `CircuitInstruction::new("REPEAT", ...)` is rejected; python builds a bodiless instruction.
- Unsigned parameter types (`usize`/`u64`/`u8`) exclude negative indices, repetition counts,
  `rounded` digits, etc. Unary `+` doesn't exist. Python-only argument types (numpy scalars, bools
  as Paulis) aren't exercised.
- `Circuit::detector_error_model_with` validates `approximate_disjoint_errors` is in [0, 1]
  up front; python only fails if an error actually exceeds the given threshold.
- `CircuitErrorLocation` equality also compares `noise_tag` (upstream's `operator==` ignores it).
  `FlippedMeasurement::record_index` is `Option<u64>` (python exposes `UINT64_MAX`), and
  `CircuitErrorLocation::new(..., None, ...)` means "no record index" (python defaults to 0).
- `GateData::tableau()` of `SPP`/`SPP_DAG` returns `None`; python raises.
- `DetectorErrorModel::get` keeps the tag of a `repeat` block; python's `__getitem__` drops it.
- `DemInstruction::new` rejects NaN probabilities (upstream only checks `p < 0 || p > 1`).
- `DetectorErrorModel::append_instruction(name, args, &[])` accepts empty targets; python's
  overload treats `targets=[]` as omitted.
- `PauliString("-i").sign`: Rust's `PauliSign` gives `0.0-1.0i`; python computes `-0.0-1.0i`
  (only the sign of the zero real part differs; the discrete sign is compared).
- `TableauSimulator::peek_*` take `&self` and don't grow `num_qubits` for out-of-range qubits,
  and an empty target list on a 0-qubit simulator doesn't grow it to 1 qubit.
- `CompiledDetectorSampler::sample_separate_observables` can't also prepend/append observables.
- `BitTable` inputs must have the exact bit width; packed numpy inputs only carry byte widths.
- Seedless randomness (`PauliString.random`, `Tableau.random`, `CliffordString.random`) is not
  comparable; only shapes/properties are checked.
