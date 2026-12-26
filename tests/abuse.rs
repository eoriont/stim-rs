//! Adversarial inputs for every public type: absurd sizes, wrapping counts, extreme indexes, NaN and
//! infinite arguments, empty inputs, aliasing, deep nesting, hostile file paths and file contents,
//! cross-thread use, and objects reused after a failed operation.
//!
//! None of these may crash, abort, hang or corrupt memory. Run the suite under AddressSanitizer and
//! UBSan as well (see `tools/asan_test.sh`): several of these inputs used to write out of bounds
//! inside Stim without any visible symptom in an ordinary build.
//!
//! Where a test expects an error for an input that official python stim also rejects, the comment
//! says so. Inputs that crash or hang python stim itself (huge sizes, wrapping counts) have no
//! reference behaviour; for those the contract is simply "returns `Err` instead of corrupting memory".

use std::path::PathBuf;
use std::sync::Arc;
use stim_rs::*;

/// Far more qubits than any machine can hold as a tableau (n^2 bits) or simulator.
const HUGE_QUBITS: usize = 1 << 31;

fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("stim_rs_abuse_{}_{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Panics if this process still holds a file under `dir` open. A leaked handle is invisible on
/// Unix until the descriptors run out, but on Windows it blocks deleting the file.
fn assert_no_open_files(dir: &std::path::Path, after: &str) {
    #[cfg(target_os = "linux")]
    for entry in std::fs::read_dir("/proc/self/fd").unwrap().flatten() {
        if let Ok(target) = std::fs::read_link(entry.path()) {
            assert!(
                !target.starts_with(dir),
                "{target:?} left open after {after}"
            );
        }
    }
    #[cfg(windows)]
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        use std::os::windows::fs::OpenOptionsExt;
        if entry.path().is_file() {
            let exclusive = std::fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(entry.path());
            assert!(
                exclusive.is_ok(),
                "{:?} left open after {after}: {exclusive:?}",
                entry.path()
            );
        }
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    let _ = (dir, after);
}

// ------------------------------------------------------------------------------------------------
// Sizes that used to wrap Stim's buffer arithmetic or dereference a failed allocation.
// ------------------------------------------------------------------------------------------------

#[test]
fn pauli_string_huge_sizes_are_errors() {
    assert!(PauliString::new(usize::MAX).is_err());
    assert!(PauliString::new(usize::MAX - 100).is_err());
    assert!(PauliString::new(1 << 62).is_err());
    assert!(PauliString::random(usize::MAX, false, Some(0)).is_err());
    assert!(PauliString::iter_all(usize::MAX, Default::default()).is_err());

    let x = PauliString::from_text("X").unwrap();
    assert!(x.repeat(1 << 45).is_err());
    assert!(x.repeat(usize::MAX).is_err());
    let mut y = x.clone();
    assert!(y.repeat_assign(usize::MAX).is_err());
    assert_eq!(y, x, "failed repeat_assign must leave the value untouched");

    // A tableau is quadratic in the length: 2^31 qubits is 2^62 bits per table.
    let long = PauliString::new(HUGE_QUBITS).unwrap();
    assert!(long.try_to_tableau().is_err());
    let result = std::panic::catch_unwind(|| long.to_tableau());
    assert!(
        result.is_err(),
        "to_tableau must panic, not abort, when it can't allocate"
    );
}

#[test]
fn pauli_string_sparse_text_with_huge_index_is_an_error() {
    // Upstream sizes the string from the largest index (2^64-2 here, wrapping the allocation to
    // nothing) before noticing the index is invalid, after writing X1000000 out of bounds.
    assert!(PauliString::from_text("X1000000*Z18446744073709551614").is_err());
    assert!(PauliString::from_text("Z18446744073709551615").is_err());
    assert!(PauliString::from_text("X99999999999999999999999999").is_err());
    // Python: stim.PauliString("X16777216") raises (qubit target larger than 16777215).
    assert!(PauliString::from_text("X16777216").is_err());
    assert_eq!(PauliString::from_text("X3").unwrap().to_string(), "+___X");
}

#[test]
fn pauli_string_unitary_matrix_too_large_is_an_error() {
    let p = PauliString::new(26).unwrap();
    assert!(p.to_unitary_matrix("little").is_err());
    let p = PauliString::new(40).unwrap();
    assert!(p.to_unitary_matrix("big").is_err());
    let p = PauliString::new(1).unwrap();
    assert!(p.to_unitary_matrix("middle").is_err());
}

#[test]
fn clifford_string_huge_sizes_are_errors() {
    assert!(CliffordString::new(usize::MAX).is_err());
    assert!(CliffordString::new(1 << 62).is_err());
    assert!(CliffordString::random(usize::MAX, Some(0)).is_err());
    let c = CliffordString::from_text("H,S").unwrap();
    assert!(c.repeat(usize::MAX).is_err());
    assert!(c.repeat(1 << 60).is_err());
    let mut d = c.clone();
    assert!(d.repeat_assign(usize::MAX).is_err());
    assert_eq!(d, c);
}

#[test]
fn tableau_huge_sizes_are_errors() {
    assert!(Tableau::new(usize::MAX).is_err());
    assert!(Tableau::new(1 << 32).is_err());
    assert!(Tableau::new(4_000_000).is_err());
    assert!(Tableau::random(1 << 31, Some(0)).is_err());
    let c = Circuit::from_text("H 16000000").unwrap();
    assert!(Tableau::from_circuit(&c, Default::default()).is_err());
    assert!(c.to_tableau(Default::default()).is_err());
}

#[test]
fn tableau_dense_outputs_too_large_are_errors() {
    let t = Tableau::new(20).unwrap();
    assert!(t.to_unitary_matrix("little").is_err());
    let t = Tableau::new(45).unwrap();
    assert!(t.to_state_vector("little").is_err());
    let t = Tableau::new(70).unwrap();
    assert!(t.to_state_vector("big").is_err());
}

#[test]
fn tableau_iter_all_rejects_sizes_upstream_cannot_iterate() {
    // Upstream computes `1 << num_qubits` on an int: undefined from 31 qubits up.
    assert!(Tableau::iter_all(31, false).is_err());
    assert!(Tableau::iter_all(40, true).is_err());
    assert!(Tableau::iter_all(usize::MAX, true).is_err());
    let mut it = Tableau::iter_all(0, false).unwrap();
    assert!(it.next().is_some());
}

#[test]
fn tableau_simulator_huge_targets_are_errors_and_leave_state_alone() {
    let mut sim = TableauSimulator::new(Some(5));
    sim.h(&[0]).unwrap();
    let before = sim.current_inverse_tableau();
    // 16_000_000 is a valid target value, but the simulator would need a ~30 TB tableau.
    assert!(sim.h(&[16_000_000]).is_err());
    assert!(sim.x(&[16_777_215]).is_err());
    assert!(sim.h(&[16_777_216]).is_err());
    assert!(sim.h(&[usize::MAX]).is_err());
    assert!(sim.measure(16_000_000).is_err());
    assert!(sim.measure_many(&[0, 16_000_000]).is_err());
    assert!(sim.measure_kickback(16_000_000).is_err());
    assert!(sim.reset(&[16_000_000]).is_err());
    assert!(sim.postselect_z(&[16_000_000], false).is_err());
    assert!(sim.set_num_qubits(usize::MAX).is_err());
    assert!(sim.set_num_qubits(16_000_000).is_err());
    assert!(sim
        .do_circuit(&Circuit::from_text("H 16000000").unwrap())
        .is_err());
    assert!(sim
        .do_tableau(&Tableau::new(1).unwrap(), &[16_000_000])
        .is_err());
    assert_eq!(sim.num_qubits(), before.len());
    assert_eq!(sim.current_inverse_tableau(), before);
    assert!(sim.measure_many(&[]).unwrap().is_empty());
    sim.h(&[0]).unwrap();
    assert!(!sim.measure(0).unwrap());
}

#[test]
fn tableau_simulator_huge_observables_are_errors() {
    let mut sim = TableauSimulator::new(Some(0));
    let mut obs = PauliString::new(HUGE_QUBITS).unwrap();
    obs.set(1000, 1).unwrap();
    assert!(sim.peek_observable_expectation(&obs).is_err());
    assert!(sim.measure_observable(&obs, 0.0).is_err());
    assert!(sim.postselect_observable(&obs, false).is_err());
    assert!(sim.do_pauli_string(&obs).is_err());
    assert_eq!(sim.num_qubits(), 0);
}

#[test]
fn flip_simulator_huge_sizes_are_errors() {
    assert!(FlipSimulator::new(usize::MAX, Default::default()).is_err());
    assert!(FlipSimulator::new(1 << 62, Default::default()).is_err());
    let options = FlipSimulatorOptions {
        num_qubits: u32::MAX as usize,
        ..Default::default()
    };
    assert!(FlipSimulator::new(1 << 32, options).is_err());

    let mut sim = FlipSimulator::new(1 << 16, Default::default()).unwrap();
    let m = Circuit::from_text("M 0").unwrap();
    assert!(sim.do_circuit_repeated(&m, 1 << 62).is_err());
    assert!(sim
        .do_circuit(&Circuit::from_text("REPEAT 4611686018427387904 {\n M 0\n}").unwrap())
        .is_err());
    assert!(sim.set_pauli_flip('X', u32::MAX as usize - 1, 0).is_err());
    assert!(sim.generate_bernoulli_samples(usize::MAX, 0.5).is_err());
    assert!(sim
        .generate_bernoulli_samples_bit_packed(usize::MAX, 0.5)
        .is_err());
    // The simulator still works after all of those failures.
    assert_eq!(sim.num_measurements(), 0);
    sim.do_circuit(&Circuit::from_text("X 0\nM 0").unwrap())
        .unwrap();
    assert_eq!(sim.num_measurements(), 1);
    assert_eq!(
        sim.generate_bernoulli_samples(5, 1.0).unwrap(),
        vec![true; 5]
    );
}

#[test]
fn circuit_samplers_with_huge_shot_counts_are_errors() {
    let no_outputs = Circuit::from_text("H 0").unwrap();
    let mut s = no_outputs.compile_sampler(Default::default()).unwrap();
    assert!(s.sample(usize::MAX).is_err());
    assert!(s.sample_bit_packed(usize::MAX).is_err());
    let mut d = no_outputs.compile_detector_sampler(None).unwrap();
    assert!(d.sample(usize::MAX, Default::default()).is_err());
    let transposed = DetectorSampleOptions {
        transposed: true,
        ..Default::default()
    };
    assert!(d.sample(usize::MAX, transposed).is_err());
    assert!(no_outputs
        .sample_detection_events(usize::MAX, Some(0))
        .is_err());
    let mut plain = Sampler::new(&no_outputs, Default::default()).unwrap();
    assert!(plain.sample(usize::MAX).is_err());
    assert!(plain.sample_bit_packed(usize::MAX).is_err());

    // Samplers stay usable after the failures.
    assert_eq!(s.sample(3).unwrap().rows(), 3);
    assert_eq!(plain.sample(2).unwrap().len(), 2);
}

#[test]
fn circuits_with_absurd_measurement_counts_are_rejected_before_allocating() {
    let c = Circuit::from_text("REPEAT 1000000000000000000 {\n M 0\n}").unwrap();
    assert!(c.compile_sampler(Default::default()).is_err());
    assert!(c.compile_m2d_converter(true).is_err());
    assert!(Sampler::new(
        &c,
        SamplerOptions {
            skip_reference_sample: true,
            seed: Some(0)
        }
    )
    .is_err());
}

#[test]
fn shot_data_reads_with_huge_bit_counts_are_errors() {
    let dir = scratch_dir("shot_huge");
    let path = dir.join("data.b8");
    std::fs::write(&path, [0xFFu8; 64]).unwrap();
    for format in ["b8", "01", "r8", "hits", "dets", "ptb64"] {
        let counts = ShotDataCounts::measurements(usize::MAX - 7);
        assert!(
            read_shot_data_file(&path, format, counts).is_err(),
            "{format}"
        );
        assert!(read_shot_data_file_separate_observables(&path, format, counts).is_err());
    }
    let counts = ShotDataCounts {
        num_measurements: 0,
        num_detectors: usize::MAX,
        num_observables: usize::MAX,
    };
    assert!(read_shot_data_file(&path, "b8", counts).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn dem_sampler_wrapping_error_counts_are_errors() {
    // count_errors() = 2^32 * 2^32 = 2^64, which upstream wraps to 0.
    let nested = DetectorErrorModel::from_text(
        "repeat 4294967296 {\n repeat 4294967296 {\n error(0.1) D0\n }\n}",
    )
    .unwrap();
    assert!(nested.compile_sampler(Some(0)).is_err());

    // Detector 2^54: the detector table (2^54 x 1024 bits) wraps to a few KB.
    let far = DetectorErrorModel::from_text("error(0.1) D18014398509481984").unwrap();
    assert!(far.compile_sampler(Some(0)).is_err());

    let small = DetectorErrorModel::from_text("error(0.5) D0 L0").unwrap();
    let mut sampler = small.compile_sampler(Some(0)).unwrap();
    assert!(sampler.sample(1 << 56, Default::default()).is_err());
    assert!(sampler.sample(usize::MAX, Default::default()).is_err());
    let batch = sampler.sample(10, Default::default()).unwrap();
    assert_eq!(batch.det_data.rows(), 10);
}

#[test]
fn bit_table_shape_overflow_panics_instead_of_wrapping() {
    let result = std::panic::catch_unwind(|| BitTable::new(1 << 63, 16));
    assert!(result.is_err());
    let result = std::panic::catch_unwind(|| BitTable::new(usize::MAX, 9));
    assert!(result.is_err());
    // A zero-width table of many rows is fine (no bytes needed).
    let t = BitTable::new(1 << 40, 0);
    assert_eq!(t.rows(), 1 << 40);
    assert!(t.as_bytes().is_empty());
}

#[test]
fn dem_sampler_replay_buffer_shape_is_checked() {
    let dem = DetectorErrorModel::from_text("error(0.5) D0\nerror(0.5) D1").unwrap();
    let mut sampler = dem.compile_sampler(Some(0)).unwrap();
    let wrong_cols = BitTable::new(3, 5);
    let options = DemSampleOptions {
        recorded_errors_to_replay: Some(&wrong_cols),
        ..Default::default()
    };
    assert!(sampler.sample(3, options).is_err());
    let wrong_rows = BitTable::new(4, 2);
    let options = DemSampleOptions {
        recorded_errors_to_replay: Some(&wrong_rows),
        ..Default::default()
    };
    assert!(sampler.sample(3, options).is_err());
}

// ------------------------------------------------------------------------------------------------
// Deeply nested blocks (Stim recurses once per level when parsing, copying, printing, freeing).
// ------------------------------------------------------------------------------------------------

fn nested_text(depth: usize, open: &str, body: &str) -> String {
    let mut text = String::new();
    for _ in 0..depth {
        text.push_str(open);
        text.push_str(" {\n");
    }
    text.push_str(body);
    text.push('\n');
    for _ in 0..depth {
        text.push_str("}\n");
    }
    text
}

#[test]
fn deeply_nested_text_is_an_error_not_a_stack_overflow() {
    let deep = nested_text(100_000, "REPEAT 2", "H 0");
    assert!(Circuit::from_text(&deep).is_err());
    let mut c = Circuit::new();
    assert!(c.append_from_stim_program_text(&deep).is_err());
    assert!(c.is_empty());
    assert!(CircuitInstruction::from_text(&deep).is_err());

    let deep_dem = nested_text(100_000, "repeat 2", "error(0.1) D0");
    assert!(DetectorErrorModel::from_text(&deep_dem).is_err());
    let mut d = DetectorErrorModel::new();
    assert!(d.append_from_text(&deep_dem).is_err());
    assert!(DemInstruction::from_text(&deep_dem).is_err());

    // Braces inside comments and tags don't count.
    let commented = format!("# {}\nH[{}] 0", "{".repeat(10_000), "{".repeat(10_000));
    assert_eq!(Circuit::from_text(&commented).unwrap().len(), 1);
}

#[test]
fn programmatic_nesting_is_capped_and_the_cap_depth_is_fully_usable() {
    // Build up nesting one level at a time through the public API until it is refused.
    let mut c = Circuit::from_text("X_ERROR(0.125) 0\nM 0\nDETECTOR rec[-1]").unwrap();
    let mut depth = 0;
    loop {
        let mut wrapped = Circuit::from_text("H 1").unwrap();
        match wrapped.append_repeat_block(&CircuitRepeatBlock::new(1, c.clone(), "").unwrap()) {
            Ok(()) => {
                c = wrapped;
                depth += 1;
            }
            Err(_) => break,
        }
        assert!(depth < 10_000, "nesting was never refused");
    }
    assert!(depth >= 100, "cap is unreasonably low: {depth}");
    // Every other way of adding a level is refused too.
    assert!(c.repeated(3).is_err());
    let product = std::panic::catch_unwind(|| &c * 3);
    assert!(
        product.is_err(),
        "operator form panics instead of nesting deeper"
    );
    let mut d = c.clone();
    assert!(d.repeat_in_place(3).is_err());
    assert_eq!(d, c);
    assert!(d
        .insert(0, CircuitRepeatBlock::new(2, c.clone(), "").unwrap())
        .is_err());

    // At the cap, the whole API still works without overflowing the (2 MB) test-thread stack.
    let text = c.to_string();
    assert_eq!(Circuit::from_text(&text).unwrap(), c);
    assert_eq!(c.count_measurements().unwrap(), 1);
    assert_eq!(c.clone(), c);
    assert!(!c.flattened().is_empty());
    assert!(!c.without_noise().is_empty());
    let dem = DetectorErrorModel::from_circuit(&c, Default::default()).unwrap();
    assert!(!dem.to_string().is_empty());
    assert_eq!(
        DetectorErrorModel::from_text(&dem.to_string()).unwrap(),
        dem
    );
    let mut sampler = c.compile_detector_sampler(Some(0)).unwrap();
    assert_eq!(sampler.sample(1, Default::default()).unwrap().rows(), 1);
    drop(c);
}

#[test]
fn dem_programmatic_nesting_is_capped() {
    let mut d = DetectorErrorModel::from_text("error(0.1) D0").unwrap();
    let mut depth = 0;
    loop {
        let mut wrapped = DetectorErrorModel::from_text("error(0.1) D1").unwrap();
        match wrapped.append_repeat_block(2, &d, "") {
            Ok(()) => {
                d = wrapped;
                depth += 1;
            }
            Err(_) => break,
        }
        assert!(depth < 10_000, "nesting was never refused");
    }
    assert!(depth >= 100);
    assert!(d.try_repeated(3).is_err());
    let text = d.to_string();
    assert_eq!(DetectorErrorModel::from_text(&text).unwrap(), d);
    assert!(d.num_errors() > 0);
    let _ = d.compile_sampler(Some(1));
}

// ------------------------------------------------------------------------------------------------
// Arguments that Stim casts to integers.
// ------------------------------------------------------------------------------------------------

#[test]
fn observable_index_out_of_integer_range_is_rejected() {
    // Upstream accepts this and then casts 1e300 to size_t (undefined behaviour).
    assert!(Circuit::from_text("M 0\nOBSERVABLE_INCLUDE(1e300) rec[-1]").is_err());
    assert!(Circuit::from_text("M 0\nOBSERVABLE_INCLUDE(18446744073709551616) rec[-1]").is_err());
    let mut c = Circuit::from_text("M 0").unwrap();
    assert!(c
        .append_from_stim_program_text("H 0\nOBSERVABLE_INCLUDE(1e300) rec[-1]")
        .is_err());
    assert_eq!(
        c.to_string(),
        "M 0",
        "rejected text must not be half-appended"
    );
    assert!(CircuitInstruction::from_text("OBSERVABLE_INCLUDE(1e300) rec[-1]").is_err());

    // Python accepts large-but-representable indices; so do we, for circuit-level operations.
    let big = Circuit::from_text("M 0\nOBSERVABLE_INCLUDE(10000000000) rec[-1]").unwrap();
    assert_eq!(big.num_observables(), 10_000_000_001);
    // Analyses that cast the index to int32/uint32 refuse it instead.
    assert!(DetectorErrorModel::from_circuit(&big, Default::default()).is_err());
    assert!(big.flow_generators().is_err());
    assert!(big
        .has_flow(&Flow::from_text("1 -> 1").unwrap(), false)
        .is_err());
}

#[test]
fn nan_and_infinite_arguments_are_rejected() {
    let mut sim = TableauSimulator::new(Some(0));
    for p in [f64::NAN, f64::INFINITY, -f64::INFINITY, -0.5, 1.5] {
        assert!(sim.x_error(&[0], p).is_err(), "{p}");
        assert!(sim.depolarize1(&[0], p).is_err());
        assert!(sim.depolarize2(&[0, 1], p).is_err());
        assert!(sim
            .measure_observable(&PauliString::from_text("Z").unwrap(), p)
            .is_err());
        let mut c = Circuit::new();
        assert!(c
            .append("X_ERROR", &[GateTarget::qubit(0).unwrap()], &[p], "")
            .is_err());
        assert!(c.is_empty());
        let mut d = DetectorErrorModel::new();
        assert!(d
            .append_error(p, &[DemTarget::relative_detector(0)], "")
            .is_err());
        let mut f = FlipSimulator::new(4, Default::default()).unwrap();
        assert!(f.generate_bernoulli_samples(10, p).is_err());
    }
    assert!(Circuit::from_text("X_ERROR(nan) 0").is_err());
    assert!(Circuit::from_text("X_ERROR(inf) 0").is_err());
    assert!(DetectorErrorModel::from_text("error(nan) D0").is_err());
    let mut c = Circuit::new();
    assert!(c
        .append(
            "OBSERVABLE_INCLUDE",
            &[GateTarget::rec(-1).unwrap()],
            &[f64::NAN],
            ""
        )
        .is_err());

    // Complex signs.
    for (re, im) in [
        (f32::NAN, 0.0),
        (f32::INFINITY, 0.0),
        (0.5, 0.5),
        (2.0, 0.0),
    ] {
        assert!(PauliSign::from_complex(re, im).is_err());
        let mut p = PauliString::from_text("X").unwrap();
        assert!(p.set_sign_complex(re, im).is_err());
        assert!(p.mul_complex(re, im).is_err());
        assert!(p.div_complex(re, im).is_err());
        assert_eq!(p.to_string(), "+X");
    }

    // Dense matrices and state vectors.
    assert!(Tableau::from_state_vector(&[(f32::NAN, 0.0), (0.0, 0.0)], "little").is_err());
    assert!(Tableau::from_state_vector(&[(0.0, 0.0), (0.0, 0.0)], "little").is_err());
    assert!(Tableau::from_state_vector(&[], "little").is_err());
    assert!(Tableau::from_state_vector(&[(1.0, 0.0); 3], "little").is_err());
    let nan_matrix = [[(f32::NAN, 0.0), (0.0, 0.0)], [(0.0, 0.0), (1.0, 0.0)]];
    assert!(Tableau::from_unitary_matrix(&nan_matrix, "little").is_err());
    assert!(PauliString::from_unitary_matrix(&nan_matrix, "little", false).is_err());
    let ragged: Vec<Vec<(f32, f32)>> = vec![vec![(1.0, 0.0)], vec![(0.0, 0.0), (1.0, 0.0)]];
    assert!(Tableau::from_unitary_matrix(&ragged, "little").is_err());
    let empty: Vec<Vec<(f32, f32)>> = vec![];
    let _ = Tableau::from_unitary_matrix(&empty, "little");
    assert!(sim
        .set_state_from_state_vector(&[(f32::NAN, 0.0), (1.0, 0.0)], "little")
        .is_err());

    // approx_equals with odd tolerances is just a comparison (python: c.approx_equals(c, atol=nan)
    // and atol=inf are both True).
    let a = Circuit::from_text("X_ERROR(0.1) 0").unwrap();
    assert!(a.approx_equals(&a, f64::NAN));
    assert!(a.approx_equals(&a, f64::INFINITY));
    let d = DetectorErrorModel::from_text("error(0.1) D0").unwrap();
    assert!(d.approx_equals(&d, f64::NAN));
}

// ------------------------------------------------------------------------------------------------
// Extreme indexes and slices.
// ------------------------------------------------------------------------------------------------

#[test]
fn extreme_indexes_are_errors() {
    let p = PauliString::from_text("XYZ").unwrap();
    assert!(p.get(usize::MAX).is_err());
    assert!(p.get(3).is_err());
    assert!(p.get_signed(isize::MIN).is_err());
    assert!(p.get_signed(-4).is_err());
    assert_eq!(p.get_signed(-3).unwrap(), 1);
    let mut q = p.clone();
    assert!(q.set(usize::MAX, 1).is_err());
    assert!(q.set_signed(isize::MIN, 1).is_err());
    assert!(q.set(0, 4).is_err());
    assert_eq!(q, p);
    assert!(p
        .slice(Some(isize::MIN), Some(isize::MAX), Some(isize::MIN))
        .is_ok());
    assert!(p.slice(None, None, Some(0)).is_err());
    assert!(p
        .slice(Some(isize::MAX), Some(isize::MIN), Some(-1))
        .is_ok());

    let c = CliffordString::from_text("H,S,I").unwrap();
    assert!(c.get(isize::MIN).is_err());
    assert!(c.get(isize::MAX).is_err());
    assert!(c
        .slice(Some(isize::MIN), Some(isize::MAX), Some(isize::MAX))
        .is_ok());
    assert!(c.slice(None, None, Some(0)).is_err());
    let mut c2 = c.clone();
    assert!(c2.set(isize::MIN, "H").is_err());
    assert_eq!(c2, c);

    let t = Tableau::new(2).unwrap();
    assert!(t.x_output(usize::MAX).is_err());
    assert!(t.z_sign(2).is_err());
    assert!(t.x_output_pauli(0, usize::MAX).is_err());
    assert!(t.inverse_z_output_pauli(usize::MAX, 0).is_err());
    assert!(t.inverse_x_output(usize::MAX, false).is_err());
    let mut t2 = t.clone();
    let h = Tableau::from_named_gate("H").unwrap();
    assert!(t2.append(&h, &[usize::MAX]).is_err());
    assert!(t2.prepend(&h, &[2]).is_err());
    let cx = Tableau::from_named_gate("CX").unwrap();
    assert!(t2.append(&cx, &[0, 0]).is_err());
    assert!(t2.append(&cx, &[0]).is_err());
    assert_eq!(t2, t);
    assert!(PauliString::from_text("XX")
        .unwrap()
        .after_tableau(&h, &[usize::MAX])
        .is_err());
    assert!(PauliString::from_text("XX")
        .unwrap()
        .before_tableau(&cx, &[0])
        .is_err());

    let mut circuit = Circuit::from_text("H 0\nREPEAT 2 {\n X 1\n}\nM 0").unwrap();
    assert!(circuit.get(usize::MAX).is_none());
    assert!(circuit
        .slice(Some(isize::MIN), Some(isize::MAX), Some(isize::MIN))
        .is_ok());
    assert!(circuit.slice(None, None, Some(0)).is_err());
    assert!(circuit.pop(Some(isize::MIN)).is_err());
    assert!(circuit.pop(Some(isize::MAX)).is_err());
    let h0 = CircuitInstruction::from_text("H 0").unwrap();
    assert!(circuit.insert(isize::MIN, h0.clone()).is_err());
    assert!(circuit.insert(isize::MAX, h0.clone()).is_err());
    assert_eq!(circuit.len(), 3);

    let dem =
        DetectorErrorModel::from_text("error(0.1) D0\nrepeat 2 {\n error(0.1) D1\n}").unwrap();
    assert!(dem.get(usize::MAX).is_err());
    assert!(dem
        .slice(Some(isize::MIN), Some(isize::MAX), Some(isize::MIN))
        .is_ok());
    assert!(dem.get_detector_coordinates(Some(&[u64::MAX])).is_err());
    // Python parses a lookback with no measurements; using it is what fails.
    let dangling = Circuit::from_text("DETECTOR(1) rec[-1]").unwrap();
    assert!(dangling
        .compile_detector_sampler(Some(0))
        .and_then(|mut s| s.sample(1, Default::default()))
        .is_err());
    assert!(DetectorErrorModel::from_circuit(&dangling, Default::default()).is_err());
    let det = Circuit::from_text("M 0\nDETECTOR(1, 2) rec[-1]").unwrap();
    assert!(det.get_detector_coordinates(Some(&[u64::MAX])).is_err());

    let mut f = FlipSimulator::new(2, Default::default()).unwrap();
    assert!(f.set_pauli_flip('X', 0, usize::MAX).is_err());
    assert!(f.set_pauli_flip('X', usize::MAX, 0).is_err());
    assert!(f.set_pauli_flip('Q', 0, 0).is_err());
    assert!(f.peek_pauli_flip(usize::MAX).is_err());
    assert!(f.peek_pauli_flip(2).is_err());
}

#[test]
fn gate_and_dem_targets_at_their_limits() {
    // Python: stim.GateTarget limits are 2^24 - 1 for qubits and lookbacks.
    assert!(GateTarget::qubit(16_777_215).is_ok());
    assert!(GateTarget::qubit(16_777_216).is_err());
    assert!(GateTarget::qubit(u32::MAX).is_err());
    assert!(GateTarget::x(u32::MAX).is_err());
    assert!(GateTarget::rec(0).is_err());
    assert!(GateTarget::rec(1).is_err());
    assert!(GateTarget::rec(i32::MIN).is_err());
    assert!(GateTarget::rec(-16_777_215).is_ok());
    assert!(GateTarget::rec(-16_777_216).is_err());
    assert!(GateTarget::sweep_bit(1 << 24).is_err());
    assert!(target_inv(u32::MAX).is_err());
    assert!(target_x(1u32 << 24, false).is_err());
    assert!(target_combined_paulis(PauliString::new(0).unwrap(), false).is_err());

    // Python: DemTarget.relative_detector_id(2**62) raises "Relative detector id too large."
    assert!(DemTarget::relative_detector_id(1 << 62).is_err());
    assert!(DemTarget::relative_detector_id(u64::MAX).is_err());
    assert!(DemTarget::logical_observable_id(1 << 32).is_err());
    assert!(DemTarget::logical_observable_id(u64::MAX).is_err());
    let d = DemTarget::relative_detector_id(5).unwrap();
    assert!(d.checked_shift(i64::MIN).is_err());
    assert!(d.checked_shift(i64::MAX).is_err());
    assert!(d.checked_shift(-6).is_err());
    assert_eq!(
        d.checked_shift(-5).unwrap(),
        DemTarget::relative_detector_id(0).unwrap()
    );
    let top = DemTarget::relative_detector_id((1 << 62) - 1).unwrap();
    assert!(top.checked_shift(1).is_err());
    assert!(DemTarget::from_text("D99999999999999999999999").is_err());
    assert!(DemTarget::from_text("L99999999999").is_err());
    let mut dem = DetectorErrorModel::new();
    assert!(dem
        .append_shift_detectors(&[], u64::MAX, "")
        .and_then(|_| dem.append_shift_detectors(&[], u64::MAX, ""))
        .and_then(|_| dem.try_flattened().map(|_| ()))
        .is_err());
}

// ------------------------------------------------------------------------------------------------
// Repeat counts and empty / zero-sized inputs.
// ------------------------------------------------------------------------------------------------

#[test]
fn repeat_counts_at_the_edges() {
    let c = Circuit::from_text("H 0").unwrap();
    // Python: stim.CircuitRepeatBlock(0, ...) raises.
    assert!(CircuitRepeatBlock::new(0, c.clone(), "").is_err());
    assert!(Circuit::from_text("REPEAT 0 {\n H 0\n}").is_err());
    assert!(Circuit::from_text("REPEAT 18446744073709551616 {\n H 0\n}").is_err());
    assert!(c.repeated(0).unwrap().is_empty());
    assert_eq!(c.repeated(1).unwrap(), c);
    let big = c.repeated(u64::MAX >> 4);
    if let Ok(big) = big {
        assert_eq!(big.len(), 1);
        assert!(big.count_qubits().unwrap() == 1);
    }
    let mut d = c.clone();
    d.repeat_in_place(0).unwrap();
    assert!(d.is_empty());

    let dem = DetectorErrorModel::from_text("error(0.1) D0").unwrap();
    assert!(dem.try_repeated(0).unwrap().is_empty());
    // Python accepts a DEM `repeat 0` block (unlike a circuit REPEAT 0).
    let zero = DetectorErrorModel::from_text("repeat 0 {\n error(0.1) D0\n}").unwrap();
    assert_eq!(zero.num_errors(), 0);
    assert!(zero.compile_sampler(Some(0)).is_ok());
}

#[test]
fn empty_and_zero_sized_objects_work() {
    let p = PauliString::new(0).unwrap();
    assert_eq!(p.to_string(), "+");
    assert_eq!(p.weight(), 0);
    assert!(p.commutes(&p));
    assert_eq!(p.to_tableau().len(), 0);
    assert_eq!(
        p.to_unitary_matrix("little").unwrap(),
        vec![vec![(1.0, 0.0)]]
    );
    assert_eq!(p.repeat(1000).unwrap().len(), 0);
    assert_eq!(p.repeat(usize::MAX).unwrap().len(), 0);
    assert!(PauliString::from_text("").unwrap().is_empty());
    assert!(PauliString::from_text("+").unwrap().is_empty());
    assert!(PauliString::from_text("-i").unwrap().is_empty());
    assert!(PauliString::from_text("-").unwrap().is_empty());
    assert!(PauliString::from_paulis(&[]).unwrap().is_empty());
    assert!(PauliString::from_numpy(&[], &[], PauliSign::PlusOne)
        .unwrap()
        .is_empty());
    assert!(
        PauliString::from_numpy_bit_packed(&[], &[], 0, PauliSign::PlusOne)
            .unwrap()
            .is_empty()
    );
    assert!(PauliString::from_numpy_bit_packed(&[], &[], 1, PauliSign::PlusOne).is_err());
    assert!(PauliString::from_numpy_bit_packed(&[0], &[0], 9, PauliSign::PlusOne).is_err());
    assert!(PauliString::from_numpy(&[true], &[], PauliSign::PlusOne).is_err());

    let t = Tableau::new(0).unwrap();
    assert_eq!(t.inverse(false), t);
    assert_eq!(t.pow(i64::MIN), t);
    assert_eq!(t.then(&t).unwrap(), t);
    assert_eq!(t.to_circuit("elimination").unwrap().len(), 0);
    assert_eq!(t.to_state_vector("little").unwrap(), vec![(1.0, 0.0)]);
    assert!(t.to_stabilizers(true).is_empty());
    assert!(Tableau::from_stabilizers(&[], false, false)
        .unwrap()
        .is_empty());

    let c = CliffordString::new(0).unwrap();
    assert!(c.is_empty());
    assert_eq!(c.pow(i64::MIN), c);
    assert_eq!(c.repeat(usize::MAX).unwrap(), c);
    assert!(CliffordString::from_text("").unwrap().is_empty());

    let empty = Circuit::new();
    assert_eq!(empty.reference_sample().unwrap(), Vec::<bool>::new());
    let mut s = empty.compile_sampler(Default::default()).unwrap();
    assert_eq!(s.sample(0).unwrap().rows(), 0);
    assert_eq!(s.sample(5).unwrap().rows(), 5);
    let mut ds = empty.compile_detector_sampler(None).unwrap();
    assert_eq!(ds.sample(0, Default::default()).unwrap().rows(), 0);
    assert!(DetectorErrorModel::from_circuit(&empty, Default::default())
        .unwrap()
        .is_empty());
    assert!(empty
        .diagram(DiagramType::TimelineText, Default::default())
        .is_ok());
    assert!(empty
        .diagram(DiagramType::TimelineSvg, Default::default())
        .is_ok());
    assert_eq!(empty.flattened(), empty);
    assert!(empty.inverse().unwrap().is_empty());
    let m2d = empty.compile_m2d_converter(true).unwrap();
    assert_eq!(
        m2d.convert(&BitTable::new(3, 0), None, true)
            .unwrap()
            .rows(),
        3
    );

    let dem = DetectorErrorModel::new();
    let mut dsamp = dem.compile_sampler(Some(0)).unwrap();
    assert_eq!(
        dsamp.sample(0, Default::default()).unwrap().det_data.rows(),
        0
    );
    assert_eq!(
        dsamp.sample(3, Default::default()).unwrap().det_data.rows(),
        3
    );
    assert!(dem.shortest_graphlike_error(false).is_err());

    let mut f = FlipSimulator::new(0, Default::default()).unwrap();
    f.do_circuit(&Circuit::from_text("H 0\nM 0").unwrap())
        .unwrap();
    assert_eq!(f.num_measurements(), 1);
    let mut f = FlipSimulator::new(1, Default::default()).unwrap();
    assert!(f.append_measurement_flips(&BitTable::new(0, 1)).is_ok());
    assert!(f
        .append_measurement_flips(&BitTable::new(1 << 40, 0))
        .is_err());

    let mut sim = TableauSimulator::new(Some(1));
    assert!(sim.canonical_stabilizers().unwrap().is_empty());
    assert_eq!(sim.state_vector("little").unwrap(), vec![(1.0, 0.0)]);
    assert!(sim.measure_many(&[]).unwrap().is_empty());
    sim.do_pauli_string(&PauliString::new(0).unwrap()).unwrap();
    assert_eq!(sim.peek_bloch(1_000_000).to_string(), "+Z");
    assert_eq!(sim.peek_z(usize::MAX), 1);
    assert_eq!(sim.peek_x(usize::MAX), 0);
    assert!(sim.set_state_from_stabilizers(&[], false, false).is_ok());
}

// ------------------------------------------------------------------------------------------------
// Text with embedded NULs, odd unicode and garbage.
// ------------------------------------------------------------------------------------------------

#[test]
fn hostile_text_is_rejected_cleanly() {
    for text in [
        "H 0\0X 1",
        "\0",
        "H\0 0",
        "H 0 # \u{1F600}",
        "H[\u{1F600}] 0",
        "H[\0] 0",
        "REPEAT 2 {",
        "}",
        "REPEAT 2 {\n}\n}",
        "H -1",
        "M rec[-1]",
        "DETECTOR rec[-1]",
        "H 99999999999999999999",
        "MPP X0*",
        "MPP *X0",
        "MPP X0**Y1",
        "CX 0",
        "CX 0 0",
        "SPP X0*Z0",
        "\u{1F600} 0",
        "H 0\r\nX 1",
    ] {
        // Either outcome is fine; it just must not crash. Round-trip what parses.
        if let Ok(c) = Circuit::from_text(text) {
            let again = Circuit::from_text(&c.to_string()).unwrap();
            assert_eq!(again, c, "{text:?}");
        }
        let _ = CircuitInstruction::from_text(text);
        let _ = DetectorErrorModel::from_text(text);
        let _ = PauliString::from_text(text);
        let _ = CliffordString::from_text(text);
        let _ = Flow::from_text(text);
        let _ = DemTarget::from_text(text);
        let _ = DemInstruction::from_text(text);
        let _ = GateData::new(text);
        let _ = Tableau::from_named_gate(text);
        let _ = text.parse::<DiagramType>();
        let _ = text.parse::<CoordFilter>();
    }
    assert!(PauliString::from_text("+X\0Y").is_err());
    assert!(GateData::new("H\0").is_err());
    assert!(GateData::new("").is_err());
    assert!(Tableau::from_named_gate("H\0").is_err());
    assert!(Flow::from_text("X -> \0").is_err());
    assert!(Circuit::from_text("H[tag] 0").unwrap().to_string() == "H[tag] 0");
}

#[test]
fn tags_survive_round_trips_without_dangling() {
    // Instructions hold spans into the circuit's buffers; tags and args must be copied whenever an
    // instruction moves between circuits.
    let source = Circuit::from_text(
        "X_ERROR[long tag text here](0.25) 0 1 2\nREPEAT[rt] 3 {\n H[inner] 0\n}",
    )
    .unwrap();
    let mut dest = Circuit::new();
    for item in source.iter() {
        dest.append_item(&item).unwrap();
    }
    dest.insert(0, source.get(1).unwrap()).unwrap();
    drop(source);
    let text = dest.to_string();
    assert!(text.contains("long tag text here"));
    assert!(text.contains("REPEAT[rt] 3"));
    assert!(text.contains("H[inner] 0"));
    let inst = CircuitInstruction::new("H", &[GateTarget::qubit(0).unwrap()], &[], "temp").unwrap();
    let mut c = Circuit::new();
    c.append_instruction(&inst).unwrap();
    drop(inst);
    assert_eq!(c.to_string(), "H[temp] 0");
}

// ------------------------------------------------------------------------------------------------
// Aliasing: an object combined with (a copy of) itself.
// ------------------------------------------------------------------------------------------------

#[test]
fn self_combination_works() {
    let mut p = PauliString::from_text("iXYZ").unwrap();
    let copy = p.clone();
    p *= &p.clone();
    assert_eq!(p, copy.mul_pauli_string(&copy));
    let mut p2 = copy.clone();
    p2.tensor_assign(&copy.clone()).unwrap();
    assert_eq!(p2.len(), 6);

    let mut c = Circuit::from_text("H 0\nM 0").unwrap();
    c += &c.clone();
    assert_eq!(c.to_string(), "H 0\nM 0\nH 0\nM 0");
    let snapshot = c.clone();
    c.append_circuit(&snapshot);
    assert_eq!(c.len(), 8);
    c *= 2;
    assert_eq!(c.len(), 1);

    let mut t = Tableau::from_named_gate("S").unwrap();
    t.checked_add_assign(&t.clone()).unwrap();
    assert_eq!(t.len(), 2);
    let tt = t.clone();
    t.append(&tt, &[1, 0]).unwrap();
    t.prepend(&tt, &[0, 1]).unwrap();

    let mut s = CliffordString::from_text("H,S").unwrap();
    s *= &s.clone();
    s += &s.clone();
    assert_eq!(s.len(), 4);

    let mut d = DetectorErrorModel::from_text("error(0.1) D0").unwrap();
    d.add_assign_model(&d.clone()).unwrap();
    assert_eq!(d.len(), 2);
    let body = d.clone();
    d.append_repeat_block(3, &body, "").unwrap();
    assert_eq!(d.len(), 3);
}

// ------------------------------------------------------------------------------------------------
// Files: missing, directories, unwritable, NUL bytes, non-UTF-8 content, truncated data.
// ------------------------------------------------------------------------------------------------

#[test]
fn hostile_paths_are_errors() {
    let dir = scratch_dir("paths");
    let missing = dir.join("does_not_exist.stim");
    assert_no_open_files(&dir, "step 1");
    let unwritable = dir.join("no_such_dir").join("out.b8");
    assert_no_open_files(&dir, "step 2");
    let nul = "a\0b";
    assert_no_open_files(&dir, "step 3");

    assert!(Circuit::from_file(&missing).is_err());
    assert_no_open_files(&dir, "step 4");
    assert!(Circuit::from_file(&dir).is_err());
    assert_no_open_files(&dir, "step 5");
    assert!(Circuit::from_file(nul).is_err());
    assert_no_open_files(&dir, "step 6");
    assert!(Circuit::new().to_file(&unwritable).is_err());
    assert_no_open_files(&dir, "step 7");
    assert!(Circuit::new().to_file(nul).is_err());
    assert_no_open_files(&dir, "step 8");
    assert!(DetectorErrorModel::from_file(&missing).is_err());
    assert_no_open_files(&dir, "step 9");
    assert!(DetectorErrorModel::from_file(&dir).is_err());
    assert_no_open_files(&dir, "step 10");
    assert!(DetectorErrorModel::from_file(nul).is_err());
    assert_no_open_files(&dir, "step 11");
    let mut dem = DetectorErrorModel::new();
    assert_no_open_files(&dir, "step 12");
    assert!(dem.append_from_file(nul).is_err());
    assert_no_open_files(&dir, "step 13");
    assert!(dem.append_from_file("").is_err());
    assert_no_open_files(&dir, "step 14");
    assert!(dem.append_from_file(missing.to_str().unwrap()).is_err());
    assert_no_open_files(&dir, "step 15");
    assert!(DetectorErrorModel::new().to_file(&unwritable).is_err());
    assert_no_open_files(&dir, "step 16");

    let counts = ShotDataCounts::measurements(4);
    assert_no_open_files(&dir, "step 17");
    assert!(read_shot_data_file(&missing, "01", counts).is_err());
    assert_no_open_files(&dir, "step 18");
    assert!(read_shot_data_file(nul, "01", counts).is_err());
    assert_no_open_files(&dir, "step 19");
    assert!(read_shot_data_file("", "01", counts).is_err());
    assert_no_open_files(&dir, "step 20");
    assert!(read_shot_data_file(&missing, "nope", counts).is_err());
    assert_no_open_files(&dir, "step 21");
    let table = BitTable::new(2, 4);
    assert_no_open_files(&dir, "step 22");
    assert!(write_shot_data_file(&table, &unwritable, "01", counts).is_err());
    assert_no_open_files(&dir, "step 23");
    assert!(write_shot_data_file(&table, nul, "01", counts).is_err());
    assert_no_open_files(&dir, "step 24");
    assert!(write_shot_data_file(&table, dir.join("x"), "nope", counts).is_err());
    assert_no_open_files(&dir, "step 25");
    assert!(
        write_shot_data_file(&table, dir.join("x"), "01", ShotDataCounts::measurements(5)).is_err()
    );
    assert_no_open_files(&dir, "step 26");

    let circuit =
        Circuit::from_text("X_ERROR(0.5) 0\nM 0\nDETECTOR rec[-1]\nOBSERVABLE_INCLUDE(0) rec[-1]")
            .unwrap();
    let mut sampler = circuit.compile_sampler(Default::default()).unwrap();
    assert_no_open_files(&dir, "step 27");
    assert!(sampler.sample_write(3, &unwritable, "01").is_err());
    assert_no_open_files(&dir, "step 28");
    assert!(sampler.sample_write(3, nul, "01").is_err());
    assert_no_open_files(&dir, "step 29");
    assert!(sampler.sample_write(3, dir.join("m.01"), "bogus").is_err());
    assert_no_open_files(&dir, "step 30");
    let mut detector_sampler = circuit.compile_detector_sampler(Some(0)).unwrap();
    assert_no_open_files(&dir, "step 31");
    assert!(detector_sampler
        .sample_write(3, &unwritable, Default::default())
        .is_err());
    assert!(detector_sampler
        .sample_write(3, nul, Default::default())
        .is_err());
    let with_nul_obs = DetectorSampleWriteOptions {
        obs_out_filepath: Some(PathBuf::from(nul)),
        ..Default::default()
    };
    assert_no_open_files(&dir, "step 32");
    assert!(detector_sampler
        .sample_write(3, dir.join("d.01"), with_nul_obs)
        .is_err());

    let dem = DetectorErrorModel::from_circuit(&circuit, Default::default()).unwrap();
    assert_no_open_files(&dir, "step 33");
    let mut dem_sampler = dem.compile_sampler(Some(0)).unwrap();
    assert_no_open_files(&dir, "step 34");
    let nul_path = std::path::Path::new(nul);
    assert_no_open_files(&dir, "step 35");
    for options in [
        DemSampleWriteOptions {
            det_out_file: Some(nul_path.to_path_buf()),
            ..Default::default()
        },
        DemSampleWriteOptions {
            obs_out_file: Some(std::path::Path::new("").to_path_buf()),
            ..Default::default()
        },
        DemSampleWriteOptions {
            err_out_file: Some(unwritable.clone()),
            ..Default::default()
        },
        DemSampleWriteOptions {
            replay_err_in_file: Some(missing.clone()),
            ..Default::default()
        },
        DemSampleWriteOptions {
            det_out_file: Some(dir.clone()),
            ..Default::default()
        },
    ] {
        assert!(dem_sampler.sample_write(2, options).is_err());
    }
    assert_no_open_files(&dir, "step 36");

    let m2d = circuit.compile_m2d_converter(false).unwrap();
    assert_no_open_files(&dir, "step 37");
    assert!(m2d
        .convert_file(&missing, dir.join("out.01"), Default::default())
        .is_err());
    assert!(m2d
        .convert_file(nul, dir.join("out.01"), Default::default())
        .is_err());
    let meas = dir.join("meas.01");
    assert_no_open_files(&dir, "step 38");
    std::fs::write(&meas, "0\n1\n").unwrap();
    assert_no_open_files(&dir, "step 39");
    assert!(m2d
        .convert_file(&meas, &unwritable, Default::default())
        .is_err());
    assert!(m2d.convert_file(&meas, nul, Default::default()).is_err());
    assert_no_open_files(&dir, "step 40");

    let diagram = circuit
        .diagram(DiagramType::TimelineText, Default::default())
        .unwrap();
    assert!(diagram.write_to_file(&unwritable).is_err());
    assert_no_open_files(&dir, "step 41");
    assert!(diagram.write_to_file(nul).is_err());
    assert_no_open_files(&dir, "step 42");

    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn hostile_file_contents_are_errors() {
    let dir = scratch_dir("contents");

    // A DEM tag with invalid UTF-8 used to load fine and then abort the process in to_string().
    let bad_tag = dir.join("bad_tag.dem");
    assert_no_open_files(&dir, "step 1");
    std::fs::write(&bad_tag, b"error[\xff\xfe](0.1) D0\n").unwrap();
    assert_no_open_files(&dir, "step 2");
    assert!(DetectorErrorModel::from_file(&bad_tag).is_err());
    assert_no_open_files(&dir, "step 3");
    let mut dem = DetectorErrorModel::from_text("error(0.2) D1").unwrap();
    assert_no_open_files(&dir, "step 4");
    assert!(dem.append_from_file(bad_tag.to_str().unwrap()).is_err());
    assert_no_open_files(&dir, "step 5");
    assert_eq!(dem, DetectorErrorModel::from_text("error(0.2) D1").unwrap());
    assert_no_open_files(&dir, "step 6");
    let bad_circuit = dir.join("bad.stim");
    assert_no_open_files(&dir, "step 7");
    std::fs::write(&bad_circuit, b"H[\xff] 0\n").unwrap();
    assert_no_open_files(&dir, "step 8");
    assert!(Circuit::from_file(&bad_circuit).is_err());
    assert_no_open_files(&dir, "step 9");
    let deep = dir.join("deep.dem");
    assert_no_open_files(&dir, "step 10");
    std::fs::write(&deep, nested_text(50_000, "repeat 2", "error(0.1) D0")).unwrap();
    assert_no_open_files(&dir, "step 11");
    assert!(DetectorErrorModel::from_file(&deep).is_err());
    assert_no_open_files(&dir, "step 12");
    let ok = dir.join("ok.dem");
    assert_no_open_files(&dir, "step 13");
    std::fs::write(&ok, "error(0.125) D0 L0\n").unwrap();
    assert_no_open_files(&dir, "step 14");
    assert_eq!(
        DetectorErrorModel::from_file(&ok).unwrap().to_string(),
        "error(0.125) D0 L0"
    );
    assert_no_open_files(&dir, "step 15");

    // Truncated or malformed shot data.
    let counts = ShotDataCounts::measurements(10);
    assert_no_open_files(&dir, "step 16");
    let cases: [(&str, &[u8]); 8] = [
        ("b8", &[0xFF]),
        ("01", b"0101\n"),
        ("01", b"01010101012\n"),
        ("r8", &[200]),
        ("hits", b"99\n"),
        ("hits", b"-1\n"),
        ("dets", b"shot M99\n"),
        ("ptb64", &[1, 2, 3]),
    ];
    assert_no_open_files(&dir, "step 17");
    for (format, bytes) in cases {
        let path = dir.join(format!("bad.{format}"));
        std::fs::write(&path, bytes).unwrap();
        assert!(
            read_shot_data_file(&path, format, counts).is_err(),
            "{format} {bytes:?}"
        );
    }
    assert_no_open_files(&dir, "step 18");
    // Reading a directory finds no shots rather than failing.
    if let Ok(t) = read_shot_data_file(&dir, "01", counts) {
        assert_eq!(t.rows(), 0);
    }
    assert_no_open_files(&dir, "step 19");

    // m2d on a measurement file whose width doesn't match the circuit.
    let circuit = Circuit::from_text("M 0 1\nDETECTOR rec[-1]").unwrap();
    assert_no_open_files(&dir, "step 20");
    let m2d = circuit.compile_m2d_converter(false).unwrap();
    assert_no_open_files(&dir, "step 21");
    let meas = dir.join("short.01");
    assert_no_open_files(&dir, "step 22");
    std::fs::write(&meas, "0\n").unwrap();
    assert_no_open_files(&dir, "step 23");
    assert!(m2d
        .convert_file(&meas, dir.join("out.01"), Default::default())
        .is_err());

    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn shape_mismatches_between_buffers_and_circuits_are_errors() {
    let circuit =
        Circuit::from_text("M 0 1 2\nDETECTOR rec[-1]\nOBSERVABLE_INCLUDE(0) rec[-2]").unwrap();
    let m2d = circuit.compile_m2d_converter(false).unwrap();
    assert!(m2d.convert(&BitTable::new(4, 2), None, false).is_err());
    assert!(m2d.convert(&BitTable::new(4, 4), None, false).is_err());
    assert!(m2d
        .convert(&BitTable::new(4, 3), Some(&BitTable::new(5, 0)), false)
        .is_err());
    assert_eq!(
        m2d.convert(&BitTable::new(4, 3), None, true)
            .unwrap()
            .cols(),
        2
    );

    let mut f = FlipSimulator::new(10, Default::default()).unwrap();
    assert!(f.append_measurement_flip(&[true; 9]).is_err());
    assert!(f.append_measurement_flips(&BitTable::new(2, 11)).is_err());
    assert!(f
        .broadcast_pauli_errors('X', &BitTable::new(3, 9), 0.5)
        .is_err());
    assert!(f
        .broadcast_pauli_errors('X', &BitTable::new(3, 10), 2.0)
        .is_err());
    f.broadcast_pauli_errors('X', &BitTable::new(3, 10), 1.0)
        .unwrap();

    let mut sampler = circuit.compile_detector_sampler(Some(0)).unwrap();
    let mut wrong = BitTable::new(3, 5);
    assert!(sampler
        .sample_into(3, Default::default(), &mut wrong, None)
        .is_err());

    assert!(Tableau::from_conjugated_generators(
        &[PauliString::from_text("X").unwrap()],
        &[PauliString::from_text("XX").unwrap()]
    )
    .is_err());
    assert!(Tableau::from_conjugated_generators(
        &[PauliString::from_text("X").unwrap()],
        &[PauliString::from_text("X").unwrap()]
    )
    .is_err());
    let two = Tableau::new(2).unwrap();
    let three = Tableau::new(3).unwrap();
    assert!(two.then(&three).is_err());
    assert!(two.checked_mul(&three).is_err());
    assert!(two.call(&PauliString::new(3).unwrap()).is_err());
    let mut sim = TableauSimulator::new(Some(0));
    assert!(sim.do_tableau(&two, &[0]).is_err());
    assert!(sim.do_tableau(&two, &[0, 0]).is_err());
}

// ------------------------------------------------------------------------------------------------
// Objects reused after an operation failed partway.
// ------------------------------------------------------------------------------------------------

#[test]
fn objects_stay_usable_after_failures() {
    let mut sim = TableauSimulator::new(Some(3));
    let failing = Circuit::from_text("H 0\nM 0\nCX rec[-5] 1").unwrap();
    assert!(sim.do_circuit(&failing).is_err());
    // Python leaves the state half-updated too; the object must simply stay consistent.
    let n = sim.num_qubits();
    sim.h(&[0, 1, 2]).unwrap();
    assert!(sim.num_qubits() >= n.max(3));
    let _ = sim.measure_many(&[0, 1, 2]).unwrap();
    let stabilizers = sim.canonical_stabilizers().unwrap();
    assert_eq!(stabilizers.len(), sim.num_qubits());
    assert!(sim.postselect_z(&[0], true).is_err() || sim.peek_z(0) == -1);
    sim.reset(&[0]).unwrap();
    assert!(sim.postselect_z(&[0], true).is_err());
    assert_eq!(sim.peek_z(0), 1);

    let mut f = FlipSimulator::new(8, Default::default()).unwrap();
    assert!(f.do_circuit(&failing).is_err());
    f.do_circuit(&Circuit::from_text("M 0").unwrap()).unwrap();
    let _ = f.get_measurement_flips(None, None).unwrap();

    let mut c = Circuit::from_text("H 0").unwrap();
    assert!(c
        .append("CX", &[GateTarget::qubit(0).unwrap()], &[], "")
        .is_err());
    assert!(c.append("NOT_A_GATE", &[], &[], "").is_err());
    assert!(c.append_from_stim_program_text("H 1\nCX 0").is_err());
    assert_eq!(c.num_qubits(), c.count_qubits().unwrap());
    let _ = c.to_string();
    assert!(Circuit::from_text(&c.to_string()).is_ok());

    let mut d = DetectorErrorModel::from_text("error(0.1) D0").unwrap();
    assert!(d.append_from_text("error(0.1) D1\nerror(2) D2").is_err());
    let text = d.to_string();
    assert_eq!(DetectorErrorModel::from_text(&text).unwrap(), d);
}

// ------------------------------------------------------------------------------------------------
// Threads: the handles are Send + Sync, so concurrent shared use must be race-free.
// ------------------------------------------------------------------------------------------------

#[test]
fn shared_handles_across_threads() {
    let circuit = Arc::new(
        Circuit::generated(
            "repetition_code:memory",
            3,
            3,
            CircuitGeneratedOptions {
                after_clifford_depolarization: 0.01,
                ..Default::default()
            },
        )
        .unwrap(),
    );
    let dem = Arc::new(DetectorErrorModel::from_circuit(&circuit, Default::default()).unwrap());
    let tableau = Arc::new(Tableau::random(8, Some(2)).unwrap());
    let pauli = Arc::new(PauliString::random(64, true, Some(3)).unwrap());
    let m2d = Arc::new(circuit.compile_m2d_converter(false).unwrap());
    let expected = (circuit.to_string(), dem.to_string(), tableau.to_string());
    let threads: Vec<_> = (0..8)
        .map(|k| {
            let circuit = Arc::clone(&circuit);
            let dem = Arc::clone(&dem);
            let tableau = Arc::clone(&tableau);
            let pauli = Arc::clone(&pauli);
            let m2d = Arc::clone(&m2d);
            let expected = expected.clone();
            std::thread::spawn(move || {
                for _ in 0..20 {
                    assert_eq!(circuit.to_string(), expected.0);
                    assert_eq!(dem.to_string(), expected.1);
                    assert_eq!(tableau.to_string(), expected.2);
                    let _ = circuit.count_detectors().unwrap();
                    let _ = circuit.flattened();
                    let _ = tableau.inverse(false);
                    let _ = pauli.weight();
                    let _ = m2d.convert(&BitTable::new(4, m2d.num_measurements()), None, true);
                    let mut s = circuit.compile_detector_sampler(Some(k)).unwrap();
                    let _ = s.sample(64, Default::default()).unwrap();
                }
                // Each thread also moves its own mutable simulator around.
                let mut sim = TableauSimulator::new(Some(k));
                sim.do_circuit(&circuit.without_noise()).unwrap();
                sim
            })
        })
        .collect();
    for t in threads {
        let sim = t.join().unwrap();
        assert!(sim.num_qubits() > 0);
    }
}

// ------------------------------------------------------------------------------------------------
// Diagrams and the CLI.
// ------------------------------------------------------------------------------------------------

#[test]
fn diagram_tick_ranges_past_the_end_finish_quickly() {
    let c = Circuit::from_text("H 0\nTICK\nCX 0 1\nTICK\nM 0 1\nDETECTOR rec[-1]").unwrap();
    for diagram_type in [
        DiagramType::TimelineSvg,
        DiagramType::DetsliceText,
        DiagramType::DetsliceSvg,
        DiagramType::TimesliceSvg,
        DiagramType::DetsliceWithOpsSvg,
        DiagramType::Timeline3d,
    ] {
        for tick in [
            DiagramTick::Range(0, u64::MAX),
            DiagramTick::Range(1 << 40, u64::MAX),
            DiagramTick::Single(1 << 40),
            DiagramTick::Single(u64::MAX),
            DiagramTick::Range(5, 1 << 20),
        ] {
            let options = DiagramOptions {
                tick: Some(tick),
                ..Default::default()
            };
            let _ = c.diagram(diagram_type, options);
        }
    }
    let options = DiagramOptions {
        tick: Some(DiagramTick::Range(3, 3)),
        ..Default::default()
    };
    assert!(c.diagram(DiagramType::TimelineSvg, options).is_err());
    let options = DiagramOptions {
        rows: Some(usize::MAX),
        ..Default::default()
    };
    assert!(c.diagram(DiagramType::TimesliceSvg, options).is_err());
}

#[test]
fn cli_rejects_garbage_without_exiting() {
    let dir = scratch_dir("cli");
    let out = dir.join("out.txt");
    let out = out.to_str().unwrap();
    for args in [
        vec!["--not-a-command"],
        vec!["gen"],
        vec![
            "gen",
            "--code",
            "nope",
            "--task",
            "x",
            "--distance",
            "3",
            "--rounds",
            "3",
            "--out",
            out,
        ],
        vec![
            "gen",
            "--code",
            "repetition_code",
            "--task",
            "memory",
            "--distance",
            "-3",
            "--rounds",
            "3",
            "--out",
            out,
        ],
        vec![
            "sample",
            "--shots",
            "-1",
            "--in",
            "/nonexistent/file",
            "--out",
            out,
        ],
        vec!["sample", "--in", "\u{1F600}", "--out", out],
        vec!["m2d"],
        vec!["convert", "--in_format", "nope"],
    ] {
        let mut argv: Vec<&str> = vec![];
        argv.extend(args.iter().copied());
        if let Ok(code) = stim_rs::main(argv.iter()) {
            assert_ne!(code, 0, "{args:?}");
        }
    }
    let nul_arg = ["gen", "--out", "a\0b"];
    assert!(!matches!(stim_rs::main(nul_arg.iter()), Ok(0)));
    std::fs::remove_dir_all(dir).unwrap();
}
