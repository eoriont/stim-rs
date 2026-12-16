use std::collections::BTreeMap;
use std::collections::HashSet;
use stim_rs::*;

#[test]
fn matched_error_stack_frame() {
    let v1 = CircuitErrorLocationStackFrame::new(1, 2, 3);
    assert_eq!(v1.instruction_offset(), 1);
    assert_eq!(v1.iteration_index(), 2);
    assert_eq!(v1.instruction_repetitions_arg(), 3);

    let v2 = CircuitErrorLocationStackFrame::new(2, 3, 5);
    assert_ne!(v1, v2);
    assert_eq!(v1, v1);

    let set: HashSet<_> = [v1, v1, v2].into_iter().collect();
    assert_eq!(set.len(), 2);
    assert_eq!(
        v1.to_string(),
        "CircuitErrorLocationStackFrame{instruction_offset=1, iteration_index=2, instruction_repetitions_arg=3}"
    );
}

#[test]
fn matched_error_gate_target_with_coords() -> Result<(), StimError> {
    let v1 = GateTargetWithCoords::new(GateTarget::x(5)?, vec![1.0, 2.0, 3.0]);
    assert_eq!(v1.gate_target(), GateTarget::x(5)?);
    assert_eq!(v1.coords(), &[1.0, 2.0, 3.0]);
    assert_eq!(v1.to_string(), "X5[coords 1,2,3]");

    let v2 = GateTargetWithCoords::new(GateTarget::qubit(4)?, vec![1.0, 2.0]);
    assert_ne!(v1, v2);
    assert_eq!(v1, v1.clone());
    assert_eq!(v2.to_string(), "4[coords 1,2]");

    let v3 = GateTargetWithCoords::new(GateTarget::qubit(0)?, vec![]);
    assert_eq!(v3.to_string(), "0");
    Ok(())
}

#[test]
fn matched_error_dem_target_with_coords() {
    let v1 = DemTargetWithCoords::new(DemTarget::relative_detector(5), vec![1.0, 2.0, 3.0]);
    assert_eq!(v1.dem_target(), &DemTarget::relative_detector(5));
    assert_eq!(v1.coords(), &[1.0, 2.0, 3.0]);
    assert_eq!(v1.to_string(), "D5[coords 1,2,3]");

    let v2 = DemTargetWithCoords::new(DemTarget::observable(3), vec![]);
    assert_ne!(v1, v2);
    assert_eq!(v1, v1.clone());
    assert_eq!(v2.to_string(), "L3");
}

#[test]
fn matched_error_flipped_measurement() -> Result<(), StimError> {
    let obs = vec![GateTargetWithCoords::new(
        GateTarget::x(5)?,
        vec![1.0, 2.0, 3.0],
    )];
    let v1 = FlippedMeasurement::new(Some(5), obs.clone());
    assert_eq!(v1.record_index(), Some(5));
    assert_eq!(v1.observable(), obs.as_slice());
    assert_eq!(v1.to_string(), "FlippedMeasurement{5, X5[coords 1,2,3]}");

    let v2 = FlippedMeasurement::new(Some(5), vec![]);
    assert_ne!(v1, v2);
    assert_eq!(v1, v1.clone());

    let v3 = FlippedMeasurement::new(None, vec![]);
    assert_eq!(v3.record_index(), None);
    assert_eq!(v3.to_string(), "FlippedMeasurement{none}");
    Ok(())
}

#[test]
fn matched_error_targets_inside_instruction() -> Result<(), StimError> {
    let targets = vec![
        GateTargetWithCoords::new(GateTarget::qubit(5)?, vec![1.0, 2.0]),
        GateTargetWithCoords::new(GateTarget::qubit(6)?, vec![1.0, 3.0]),
        GateTargetWithCoords::new(GateTarget::qubit(7)?, vec![]),
    ];
    let v1 =
        CircuitTargetsInsideInstruction::new("X_ERROR", "", vec![0.25], 2, 5, targets.clone())?;
    assert_eq!(v1.gate(), Some("X_ERROR"));
    assert_eq!(v1.tag(), "");
    assert_eq!(v1.args(), &[0.25]);
    assert_eq!(v1.target_range_start(), 2);
    assert_eq!(v1.target_range_end(), 5);
    assert_eq!(v1.targets_in_range(), targets.as_slice());
    assert_eq!(
        v1.to_string(),
        "X_ERROR(0.25) 5[coords 1,2] 6[coords 1,3] 7"
    );

    let v2 = CircuitTargetsInsideInstruction::new("Z_ERROR", "tag1", vec![0.125], 3, 3, vec![])?;
    assert_ne!(v1, v2);
    assert_eq!(v2.tag(), "tag1");
    assert_eq!(v2.to_string(), "Z_ERROR[tag1](0.125)");

    // Gate alias canonicalizes to canonical name.
    let cnot = CircuitTargetsInsideInstruction::new("CNOT", "", vec![], 0, 0, vec![])?;
    assert_eq!(cnot.gate(), Some("CX"));

    // Empty gate represents unset / NOT_A_GATE.
    let empty = CircuitTargetsInsideInstruction::new("", "", vec![], 0, 0, vec![])?;
    assert_eq!(empty.gate(), None);
    assert_eq!(empty.to_string(), "null");

    // Unknown gate name returns an error.
    let err = CircuitTargetsInsideInstruction::new("NOT_A_REAL_GATE", "", vec![], 0, 0, vec![])
        .unwrap_err();
    assert!(err.to_string().contains("Gate not found"));
    Ok(())
}

#[test]
fn matched_error_circuit_error_location_and_explained_error() -> Result<(), StimError> {
    let m = FlippedMeasurement::new(
        Some(5),
        vec![GateTargetWithCoords::new(
            GateTarget::x(5)?,
            vec![1.0, 2.0, 3.0],
        )],
    );
    let p = vec![GateTargetWithCoords::new(
        GateTarget::y(6)?,
        vec![1.0, 2.0, 3.0],
    )];
    let t = CircuitTargetsInsideInstruction::new(
        "X_ERROR",
        "",
        vec![0.25],
        2,
        5,
        vec![
            GateTargetWithCoords::new(GateTarget::qubit(5)?, vec![1.0, 2.0]),
            GateTargetWithCoords::new(GateTarget::qubit(6)?, vec![1.0, 3.0]),
            GateTargetWithCoords::new(GateTarget::qubit(7)?, vec![]),
        ],
    )?;
    let s = vec![
        CircuitErrorLocationStackFrame::new(1, 2, 3),
        CircuitErrorLocationStackFrame::new(1, 2, 3),
    ];
    let v1 = CircuitErrorLocation::new(5, p.clone(), Some(m.clone()), t.clone(), s.clone(), "");
    assert_eq!(v1.tick_offset(), 5);
    assert_eq!(v1.noise_tag(), "");
    assert_eq!(v1.flipped_pauli_product(), p.as_slice());
    assert_eq!(v1.flipped_measurement(), Some(&m));
    assert_eq!(v1.instruction_targets(), &t);
    assert_eq!(v1.stack_frames(), s.as_slice());

    let expected_loc_str = "\
CircuitErrorLocation {
    flipped_pauli_product: Y6[coords 1,2,3]
    flipped_measurement.measurement_record_index: 5
    flipped_measurement.measured_observable: X5[coords 1,2,3]
    Circuit location stack trace:
        (after 5 TICKs)
        at instruction #2 (a REPEAT 3 block) in the circuit
        after 2 completed iterations
        at instruction #2 (X_ERROR) in the REPEAT block
        at targets #3 to #5 of the instruction
        resolving to X_ERROR(0.25) 5[coords 1,2] 6[coords 1,3] 7
}";
    assert_eq!(v1.to_string(), expected_loc_str);

    let v2 = CircuitErrorLocation::new(5, vec![], None, t.clone(), vec![], "");
    assert!(v2.flipped_measurement().is_none());
    assert_ne!(v1, v2);

    // Passing FlippedMeasurement(None, []) normalizes to None.
    let v3 = CircuitErrorLocation::new(
        5,
        vec![],
        Some(FlippedMeasurement::new(None, vec![])),
        t,
        vec![],
        "",
    );
    assert!(v3.flipped_measurement().is_none());
    assert_eq!(v2, v3);

    let explained = ExplainedError::new(
        vec![DemTargetWithCoords::new(
            DemTarget::relative_detector(5),
            vec![1.0, 2.0, 3.0],
        )],
        vec![v1.clone()],
    );
    assert_eq!(
        explained.dem_error_terms(),
        &[DemTargetWithCoords::new(
            DemTarget::relative_detector(5),
            vec![1.0, 2.0, 3.0]
        )]
    );
    assert_eq!(explained.circuit_error_locations(), &[v1]);
    let expected_explained_str = "\
ExplainedError {
    dem_error_terms: D5[coords 1,2,3]
    CircuitErrorLocation {
        flipped_pauli_product: Y6[coords 1,2,3]
        flipped_measurement.measurement_record_index: 5
        flipped_measurement.measured_observable: X5[coords 1,2,3]
        Circuit location stack trace:
            (after 5 TICKs)
            at instruction #2 (a REPEAT 3 block) in the circuit
            after 2 completed iterations
            at instruction #2 (X_ERROR) in the REPEAT block
            at targets #3 to #5 of the instruction
            resolving to X_ERROR(0.25) 5[coords 1,2] 6[coords 1,3] 7
    }
}";
    assert_eq!(explained.to_string(), expected_explained_str);

    let empty_explained = ExplainedError::new(vec![], vec![]);
    assert_ne!(explained, empty_explained);
    Ok(())
}

#[test]
fn detector_error_model_with_basic_and_tags() -> Result<(), StimError> {
    let circuit = Circuit::from_text(
        "
        X_ERROR(0.125) 0
        X_ERROR(0.25) 1
        CORRELATED_ERROR(0.375) X0 X1
        M 0 1
        DETECTOR rec[-2]
        DETECTOR rec[-1]
        ",
    )?;
    let dem = circuit.detector_error_model_with(DetectorErrorModelOptions::default())?;
    assert_eq!(
        dem,
        DetectorErrorModel::from_text(
            "
            error(0.125) D0
            error(0.375) D0 D1
            error(0.25) D1
            "
        )?
    );

    let tagged = Circuit::from_text(
        "
        R[test1] 0
        X_ERROR[test2](0.25) 0
        M[test3](0.25) 0
        DETECTOR[test4](1, 2) rec[-1]
        ",
    )?;
    assert_eq!(
        tagged.detector_error_model_with(DetectorErrorModelOptions::default())?,
        DetectorErrorModel::from_text(
            "
            error[test2](0.25) D0
            error[test3](0.25) D0
            detector[test4](1, 2) D0
            "
        )?
    );
    Ok(())
}

#[test]
fn detector_error_model_with_all_options() -> Result<(), StimError> {
    // 1. decompose_errors, block_decomposition_from_introducing_remnant_edges, ignore_decomposition_failures
    let remnant_circuit = Circuit::from_text(
        "
        X_ERROR(0.125) 0
        CORRELATED_ERROR(0.25) X0 X1
        M 0 1
        DETECTOR rec[-1]
        DETECTOR rec[-1]
        DETECTOR rec[-2]
        DETECTOR rec[-2]
        ",
    )?;
    assert_eq!(
        remnant_circuit.detector_error_model_with(DetectorErrorModelOptions {
            decompose_errors: true,
            ..Default::default()
        })?,
        DetectorErrorModel::from_text(
            "
            error(0.125) D2 D3
            error(0.25) D2 D3 ^ D0 D1
            "
        )?
    );
    let err = remnant_circuit
        .detector_error_model_with(DetectorErrorModelOptions {
            decompose_errors: true,
            block_decomposition_from_introducing_remnant_edges: true,
            ..Default::default()
        })
        .unwrap_err();
    assert!(err.to_string().contains("Failed to decompose"));

    assert_eq!(
        remnant_circuit.detector_error_model_with(DetectorErrorModelOptions {
            decompose_errors: true,
            block_decomposition_from_introducing_remnant_edges: true,
            ignore_decomposition_failures: true,
            ..Default::default()
        })?,
        DetectorErrorModel::from_text(
            "
            error(0.25) D0 D1 D2 D3
            error(0.125) D2 D3
            "
        )?
    );

    // 2. flatten_loops = false vs true
    let loop_circuit = Circuit::from_text(
        "
        REPEAT 100 {
            R 0
            X_ERROR(0.125) 0
            M 0
            DETECTOR rec[-1]
        }
        ",
    )?;
    let folded = loop_circuit.detector_error_model_with(DetectorErrorModelOptions::default())?;
    assert_eq!(
        folded,
        DetectorErrorModel::from_text(
            "
            repeat 100 {
                error(0.125) D0
                shift_detectors 1
            }
            "
        )?
    );
    let flat = loop_circuit.detector_error_model_with(DetectorErrorModelOptions {
        flatten_loops: true,
        ..Default::default()
    })?;
    assert!(!flat.to_stim_string().contains("repeat"));
    assert_eq!(flat.to_stim_string().lines().count(), 100);

    // 3. allow_gauge_detectors
    let gauge_circuit = Circuit::from_text(
        "
        R 0
        MX 0
        DETECTOR rec[-1]
        MX 0
        DETECTOR rec[-1]
        ",
    )?;
    assert!(gauge_circuit
        .detector_error_model_with(DetectorErrorModelOptions::default())
        .is_err());
    let gauge_dem = gauge_circuit.detector_error_model_with(DetectorErrorModelOptions {
        allow_gauge_detectors: true,
        ..Default::default()
    })?;
    assert_eq!(
        gauge_dem,
        DetectorErrorModel::from_text("error(0.5) D0 D1")?
    );

    // 4. approximate_disjoint_errors threshold + validation
    let disjoint_circuit = Circuit::from_text(
        "
        PAULI_CHANNEL_1(0.1, 0.2, 0.0) 0
        M 0
        DETECTOR rec[-1]
        ",
    )?;
    assert!(disjoint_circuit
        .detector_error_model_with(DetectorErrorModelOptions::default())
        .is_err());
    assert!(disjoint_circuit
        .detector_error_model_with(DetectorErrorModelOptions {
            approximate_disjoint_errors: 0.15,
            ..Default::default()
        })
        .is_err());
    let approx_dem = disjoint_circuit.detector_error_model_with(DetectorErrorModelOptions {
        approximate_disjoint_errors: 0.25,
        ..Default::default()
    })?;
    assert!(approx_dem.approx_equals(&DetectorErrorModel::from_text("error(0.3) D0")?, 1e-12));

    // Out-of-range approximate_disjoint_errors rejected with InvalidArgument
    for bad in [-0.1, 1.5, f64::NAN, f64::INFINITY] {
        let err = disjoint_circuit
            .detector_error_model_with(DetectorErrorModelOptions {
                approximate_disjoint_errors: bad,
                ..Default::default()
            })
            .unwrap_err();
        assert!(matches!(err, StimError::InvalidArgument(_)));
    }

    // Anti-commuting MPP error message
    let bad_mpp = Circuit::from_text("MPP X0 Z0\nDETECTOR rec[-1]")?;
    let mpp_err = bad_mpp
        .detector_error_model_with(DetectorErrorModelOptions::default())
        .unwrap_err();
    assert!(mpp_err
        .to_string()
        .contains("while analyzing a Pauli product measurement"));
    Ok(())
}

#[test]
fn shortest_graphlike_error_basic_and_canonical() -> Result<(), StimError> {
    let c = Circuit::from_text(
        "
        TICK
        X_ERROR(0.125) 0
        Y_ERROR(0.125) 0
        M 0
        OBSERVABLE_INCLUDE(0) rec[-1]
        ",
    )?;

    let actual = c.shortest_graphlike_error(true, false)?;
    assert_eq!(actual.len(), 1);
    assert_eq!(
        actual[0].to_string(),
        "\
ExplainedError {
    dem_error_terms: L0
    CircuitErrorLocation {
        flipped_pauli_product: Y0
        Circuit location stack trace:
            (after 1 TICKs)
            at instruction #3 (Y_ERROR) in the circuit
            at target #1 of the instruction
            resolving to Y_ERROR(0.125) 0
    }
    CircuitErrorLocation {
        flipped_pauli_product: X0
        Circuit location stack trace:
            (after 1 TICKs)
            at instruction #2 (X_ERROR) in the circuit
            at target #1 of the instruction
            resolving to X_ERROR(0.125) 0
    }
}"
    );

    let canonical = c.shortest_graphlike_error(true, true)?;
    assert_eq!(canonical.len(), 1);
    assert_eq!(
        canonical[0].to_string(),
        "\
ExplainedError {
    dem_error_terms: L0
    CircuitErrorLocation {
        flipped_pauli_product: X0
        Circuit location stack trace:
            (after 1 TICKs)
            at instruction #2 (X_ERROR) in the circuit
            at target #1 of the instruction
            resolving to X_ERROR(0.125) 0
    }
}"
    );
    Ok(())
}

#[test]
fn shortest_graphlike_error_repeat_tags_and_measurement_error() -> Result<(), StimError> {
    let c_rep = Circuit::from_text(
        "
        REPEAT 5 {
            R 0
            Y_ERROR[my-tag](0.125) 0
            M 0
        }
        OBSERVABLE_INCLUDE(0) rec[-1]
        ",
    )?;
    let err = c_rep.shortest_graphlike_error(true, false)?;
    assert_eq!(err.len(), 1);
    let loc = &err[0].circuit_error_locations()[0];
    assert_eq!(loc.noise_tag(), "my-tag");
    assert_eq!(loc.instruction_targets().tag(), "my-tag");
    assert_eq!(
        loc.stack_frames(),
        &[
            CircuitErrorLocationStackFrame::new(0, 0, 5),
            CircuitErrorLocationStackFrame::new(1, 4, 0),
        ]
    );

    let c_meas = Circuit::from_text(
        "
        M(0.25) 1 10
        OBSERVABLE_INCLUDE(0) rec[-1]
        ",
    )?;
    let err_m = c_meas.shortest_graphlike_error(true, false)?;
    let fm = err_m[0].circuit_error_locations()[0]
        .flipped_measurement()
        .expect("expected measurement error");
    assert_eq!(fm.record_index(), Some(1));
    assert_eq!(fm.observable().len(), 1);
    assert_eq!(fm.observable()[0].to_string(), "Z10");
    assert_eq!(fm.observable()[0].gate_target(), GateTarget::z(10)?);
    Ok(())
}

#[test]
fn shortest_graphlike_error_diagnostics_and_ignore() -> Result<(), StimError> {
    let err = Circuit::new()
        .shortest_graphlike_error(true, false)
        .unwrap_err()
        .to_string();
    assert!(err.contains("Failed to find"));
    assert!(err.contains("NO OBSERVABLES"));

    let c = Circuit::from_text("M 0\nOBSERVABLE_INCLUDE(0) rec[-1]")?;
    assert!(c
        .shortest_graphlike_error(true, false)
        .unwrap_err()
        .to_string()
        .contains("NO DETECTORS"));

    let c = Circuit::from_text("X_ERROR(0.1) 0\nM 0")?;
    let msg = c
        .shortest_graphlike_error(true, false)
        .unwrap_err()
        .to_string();
    assert!(msg.contains("NO OBSERVABLES") && msg.contains("NO DETECTORS"));

    let c = Circuit::from_text("M 0\nDETECTOR rec[-1]\nOBSERVABLE_INCLUDE(0) rec[-1]")?;
    assert!(c
        .shortest_graphlike_error(true, false)
        .unwrap_err()
        .to_string()
        .contains("NO ERRORS"));

    let c = Circuit::from_text(
        "
        M(0.1) 0
        DETECTOR rec[-1]
        DETECTOR rec[-1]
        DETECTOR rec[-1]
        OBSERVABLE_INCLUDE(0) rec[-1]
        ",
    )?;
    assert!(c
        .shortest_graphlike_error(true, false)
        .unwrap_err()
        .to_string()
        .contains("NO GRAPHLIKE ERRORS"));

    let c = Circuit::from_text(
        "
        TICK
        X_ERROR(0.125) 0
        M 0
        DETECTOR rec[-1]
        DETECTOR rec[-1]
        DETECTOR rec[-1]
        ",
    )?;
    assert!(c
        .shortest_graphlike_error(false, false)
        .unwrap_err()
        .to_string()
        .contains("Failed to decompose errors"));
    assert!(c
        .shortest_graphlike_error(true, false)
        .unwrap_err()
        .to_string()
        .contains("Failed to find any graphlike logical errors"));
    Ok(())
}

#[test]
fn search_for_undetectable_logical_errors_surface_code_and_errors() -> Result<(), StimError> {
    let circuit = Circuit::surface_code(SurfaceCodeConfig {
        rounds: 5,
        distance: 5,
        task: "rotated_memory_x".to_string(),
        after_clifford_depolarization: 0.001,
        ..Default::default()
    })?;
    let found = circuit.search_for_undetectable_logical_errors(4, 4, true, false)?;
    assert_eq!(found.len(), 5);

    let found_canon = circuit.search_for_undetectable_logical_errors(4, 4, true, true)?;
    assert_eq!(found_canon.len(), 5);
    assert!(found_canon
        .iter()
        .all(|e| e.circuit_error_locations().len() <= 1));

    // Error diagnostics on empty / missing observables / detectors / errors
    let msg = Circuit::new()
        .search_for_undetectable_logical_errors(4, 4, true, false)
        .unwrap_err()
        .to_string();
    assert!(
        msg.contains("Failed to find")
            && msg.contains("NO OBSERVABLES")
            && msg.contains("NO DETECTORS")
    );

    let c = Circuit::from_text("M 0\nOBSERVABLE_INCLUDE(0) rec[-1]")?;
    let msg = c
        .search_for_undetectable_logical_errors(4, 4, true, false)
        .unwrap_err()
        .to_string();
    assert!(msg.contains("NO DETECTORS") && msg.contains("NO ERRORS"));

    let c = Circuit::from_text("X_ERROR(0.1) 0\nM 0\nDETECTOR rec[-1]")?;
    assert!(c
        .search_for_undetectable_logical_errors(4, 4, true, false)
        .unwrap_err()
        .to_string()
        .contains("NO OBSERVABLES"));
    Ok(())
}

#[test]
fn explain_detector_error_model_errors_all_and_filtered() -> Result<(), StimError> {
    let circuit = Circuit::from_text(
        "
        H 0
        CNOT 0 1
        DEPOLARIZE1(0.01) 0
        CNOT 0 1
        H 0
        M 0 1
        DETECTOR rec[-1]
        DETECTOR rec[-2]
        ",
    )?;
    let r = circuit.explain_detector_error_model_errors(None, false)?;
    assert_eq!(r.len(), 3);
    assert_eq!(
        r[0].to_string(),
        "\
ExplainedError {
    dem_error_terms: D0
    CircuitErrorLocation {
        flipped_pauli_product: X0
        Circuit location stack trace:
            (after 0 TICKs)
            at instruction #3 (DEPOLARIZE1) in the circuit
            at target #1 of the instruction
            resolving to DEPOLARIZE1(0.01) 0
    }
}"
    );
    assert_eq!(
        r[1].to_string(),
        "\
ExplainedError {
    dem_error_terms: D0 D1
    CircuitErrorLocation {
        flipped_pauli_product: Y0
        Circuit location stack trace:
            (after 0 TICKs)
            at instruction #3 (DEPOLARIZE1) in the circuit
            at target #1 of the instruction
            resolving to DEPOLARIZE1(0.01) 0
    }
}"
    );
    assert_eq!(
        r[2].to_string(),
        "\
ExplainedError {
    dem_error_terms: D1
    CircuitErrorLocation {
        flipped_pauli_product: Z0
        Circuit location stack trace:
            (after 0 TICKs)
            at instruction #3 (DEPOLARIZE1) in the circuit
            at target #1 of the instruction
            resolving to DEPOLARIZE1(0.01) 0
    }
}"
    );

    let filter = DetectorErrorModel::from_text("error(1) D0 D1")?;
    let filtered = circuit.explain_detector_error_model_errors(Some(&filter), true)?;
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].to_string(), r[1].to_string());

    // Unmatched filter error appears with empty circuit_error_locations.
    let impossible = DetectorErrorModel::from_text("error(1) D0 L0")?;
    let unmatched = circuit.explain_detector_error_model_errors(Some(&impossible), false)?;
    assert_eq!(unmatched.len(), 1);
    assert!(unmatched[0].circuit_error_locations().is_empty());
    Ok(())
}

#[test]
fn sat_problem_shortest_and_likeliest() -> Result<(), StimError> {
    let c = Circuit::from_text(
        "
        X_ERROR(0.1) 0
        M 0
        OBSERVABLE_INCLUDE(0) rec[-1]
        X_ERROR(0.4) 0
        M 0
        DETECTOR rec[-1] rec[-2]
        ",
    )?;
    assert_eq!(
        c.shortest_error_sat_problem("WDIMACS")?,
        "p wcnf 2 4 5\n1 -1 0\n1 -2 0\n5 -1 0\n5 2 0\n"
    );
    assert!(c
        .shortest_error_sat_problem("unsupported format name")
        .unwrap_err()
        .to_string()
        .contains("Unsupported format"));

    assert_eq!(
        c.likeliest_error_sat_problem(100, "WDIMACS")?,
        "p wcnf 2 4 401\n18 -1 0\n100 -2 0\n401 -1 0\n401 2 0\n"
    );
    assert_eq!(
        c.likeliest_error_sat_problem(1000, "WDIMACS")?,
        "p wcnf 2 4 4001\n185 -1 0\n1000 -2 0\n4001 -1 0\n4001 2 0\n"
    );
    assert!(c
        .likeliest_error_sat_problem(0, "WDIMACS")
        .unwrap_err()
        .to_string()
        .contains("quantization"));
    assert!(c
        .likeliest_error_sat_problem(100, "bad")
        .unwrap_err()
        .to_string()
        .contains("Unsupported format"));
    Ok(())
}

#[test]
fn detecting_regions_basic_mzz_tags_and_filters() -> Result<(), StimError> {
    let c = Circuit::from_text(
        "
        R 0
        TICK
        H 0
        TICK
        CX 0 1
        TICK
        MX 0 1
        DETECTOR rec[-1] rec[-2]
        ",
    )?;
    assert_eq!(
        c.detecting_regions(DetectingRegionsOptions::default())?,
        vec![(
            DemTarget::relative_detector(0),
            BTreeMap::from([
                (0, "Z_".parse::<PauliString>()?),
                (1, "X_".parse::<PauliString>()?),
                (2, "XX".parse::<PauliString>()?),
            ]),
        )]
    );

    // Empty targets / empty ticks / out-of-range ticks
    assert!(c
        .detecting_regions(DetectingRegionsOptions {
            targets: Some(vec![]),
            ..Default::default()
        })?
        .is_empty());
    assert!(c
        .detecting_regions(DetectingRegionsOptions {
            ticks: Some(vec![]),
            ..Default::default()
        })?
        .is_empty());
    assert!(c
        .detecting_regions(DetectingRegionsOptions {
            ticks: Some(vec![99]),
            ..Default::default()
        })?
        .is_empty());

    // MZZ test from upstream
    let c_mzz = Circuit::from_text(
        "
        TICK
        MZZ 0 1 1 2
        TICK
        M 2
        DETECTOR rec[-1]
        ",
    )?;
    assert_eq!(
        c_mzz.detecting_regions(DetectingRegionsOptions::default())?,
        vec![(
            DemTarget::relative_detector(0),
            BTreeMap::from([
                (0, "__Z".parse::<PauliString>()?),
                (1, "__Z".parse::<PauliString>()?),
            ]),
        )]
    );

    // Tagged circuit test from upstream
    let c_tag = Circuit::from_text(
        "
        R[test1] 0
        X_ERROR[test2](0.25) 0
        TICK
        M[test3](0.25) 0
        DETECTOR[test4](1, 2) rec[-1]
        ",
    )?;
    assert_eq!(
        c_tag.detecting_regions(DetectingRegionsOptions::default())?,
        vec![(
            DemTarget::relative_detector(0),
            BTreeMap::from([(0, "Z".parse::<PauliString>()?)]),
        )]
    );

    // Surface code target + coords prefix + tick filters matching Python stim.pyi example
    let sc = Circuit::surface_code(SurfaceCodeConfig {
        rounds: 5,
        distance: 4,
        task: "rotated_memory_x".to_string(),
        ..Default::default()
    })?;
    let all = sc.detecting_regions(DetectingRegionsOptions::default())?;
    let only_d = sc.detecting_regions(DetectingRegionsOptions {
        targets: Some(vec![DetectingRegionTargetFilter::AllDetectors]),
        ..Default::default()
    })?;
    let only_l = sc.detecting_regions(DetectingRegionsOptions {
        targets: Some(vec![DetectingRegionTargetFilter::AllObservables]),
        ..Default::default()
    })?;
    assert_eq!(only_d.len(), sc.count_detectors()?);
    assert_eq!(only_l.len(), sc.count_observables()?);
    assert_eq!(all.len(), sc.count_detectors()? + sc.count_observables()?);

    let filtered = sc.detecting_regions(DetectingRegionsOptions {
        targets: Some(vec![
            "L0".into(),
            vec![2.0, 4.0].into(),
            DemTarget::relative_detector(5).into(),
        ]),
        ticks: Some((5..15).collect()),
        ignore_anticommutation_errors: false,
    })?;
    let keys: Vec<(DemTarget, Vec<u64>)> = filtered
        .iter()
        .map(|(t, m)| (t.clone(), m.keys().copied().collect()))
        .collect();
    assert_eq!(
        keys,
        vec![
            (DemTarget::relative_detector(1), vec![5, 6]),
            (DemTarget::relative_detector(5), vec![5, 6]),
            (DemTarget::relative_detector(14), (5..=13).collect()),
            (DemTarget::relative_detector(29), (7..=14).collect()),
            (DemTarget::relative_detector(44), vec![14]),
            (DemTarget::observable(0), (5..=14).collect()),
        ]
    );

    // Deduplication across equivalent filters
    let dedup = sc.detecting_regions(DetectingRegionsOptions {
        targets: Some(vec![DemTarget::relative_detector(0).into(), "D0".into()]),
        ..Default::default()
    })?;
    assert_eq!(dedup.len(), 1);

    // Invalid filter strings
    assert!(c
        .detecting_regions(DetectingRegionsOptions {
            targets: Some(vec!["X0".into()]),
            ..Default::default()
        })
        .is_err());
    assert!(c
        .detecting_regions(DetectingRegionsOptions {
            targets: Some(vec!["Dabc".into()]),
            ..Default::default()
        })
        .is_err());
    Ok(())
}

#[test]
fn detecting_regions_anticommutation_errors() -> Result<(), StimError> {
    for src in [
        "TICK\nR 0\nTICK\nMX 0\nDETECTOR rec[-1]",
        "R 0\nTICK\nMX 0\nDETECTOR rec[-1]",
        "MX 0\nDETECTOR rec[-1]",
    ] {
        let c = Circuit::from_text(src)?;
        let err = c
            .detecting_regions(DetectingRegionsOptions::default())
            .unwrap_err();
        assert!(err.to_string().contains("anticommutation"));
    }

    let c = Circuit::from_text("R 0\nTICK\nMX 0\nDETECTOR rec[-1]")?;
    let ignored = c.detecting_regions(DetectingRegionsOptions {
        ignore_anticommutation_errors: true,
        ..Default::default()
    })?;
    assert_eq!(
        ignored,
        vec![(
            DemTarget::relative_detector(0),
            BTreeMap::from([(0, "X".parse::<PauliString>()?)]),
        )]
    );
    Ok(())
}

#[test]
fn missing_detectors_cases_and_bounds_check() -> Result<(), StimError> {
    assert_eq!(Circuit::new().missing_detectors(false)?, Circuit::new());

    assert_eq!(
        Circuit::from_text("R 0\nM 0\nDETECTOR rec[-1]")?.missing_detectors(false)?,
        Circuit::new()
    );

    assert_eq!(
        Circuit::from_text("R 0\nM 0")?.missing_detectors(false)?,
        Circuit::from_text("DETECTOR rec[-1]")?
    );

    assert_eq!(
        Circuit::from_text("M 0")?.missing_detectors(false)?,
        Circuit::from_text("DETECTOR rec[-1]")?
    );
    assert_eq!(
        Circuit::from_text("M 0")?.missing_detectors(true)?,
        Circuit::new()
    );

    assert_eq!(
        Circuit::from_text("R 0 1\nM 0 1\nDETECTOR rec[-1]")?.missing_detectors(false)?,
        Circuit::from_text("DETECTOR rec[-2]")?
    );

    let mpp = Circuit::from_text(
        "
        MZZ 0 1
        MYY 0 1
        MXX 0 1
        DEPOLARIZE1(0.1) 0 1
        MZZ 0 1
        MYY 0 1
        MXX 0 1
        DETECTOR rec[-1] rec[-4]
        DETECTOR rec[-2] rec[-5]
        DETECTOR rec[-3] rec[-6]
        ",
    )?;
    assert_eq!(
        mpp.missing_detectors(true)?,
        Circuit::from_text("DETECTOR rec[-3] rec[-2] rec[-1]")?
    );

    // Out-of-bounds rec lookback must return Err instead of UB/crash.
    let bad = Circuit::from_text("DETECTOR rec[-1]")?;
    let err = bad.missing_detectors(false).unwrap_err();
    assert!(err.to_string().contains("beginning of time"));
    Ok(())
}
