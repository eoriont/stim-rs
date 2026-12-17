use std::str::FromStr;
use stim_rs::*;

fn flow(text: &str) -> Flow {
    text.parse().expect("valid flow")
}

// ============================================================================
// Circuit::inverse
// ============================================================================

#[test]
fn inverse_doc_examples_and_upstream_tests() -> Result<(), StimError> {
    assert_eq!(
        Circuit::from_text("S 0 1\nISWAP 0 1 1 2")?.inverse()?,
        Circuit::from_text("ISWAP_DAG 1 2 0 1\nS_DAG 1 0")?,
    );

    assert_eq!(
        Circuit::from_text(
            "QUBIT_COORDS(1, 2) 0
             QUBIT_COORDS(4, 3) 1
             QUBIT_COORDS(9, 5) 2
             H 0 1
             REPEAT 100 {
                 CX 0 1 1 2
                 TICK
                 S 1 2
             }"
        )?
        .inverse()?,
        Circuit::from_text(
            "QUBIT_COORDS(1, 2) 0
             QUBIT_COORDS(4, 3) 1
             QUBIT_COORDS(9, 5) 2
             REPEAT 100 {
                 S_DAG 2 1
                 TICK
                 CX 1 2 0 1
             }
             H 1 0"
        )?,
    );

    // From circuit_pybind_test.py::test_circuit_inverse
    assert_eq!(
        Circuit::from_text("S 0 1\nCX 0 1 0 2")?.inverse()?,
        Circuit::from_text("CX 0 2 0 1\nS_DAG 1 0")?,
    );

    // From circuit_pybind_test.py::test_tag_inverse
    assert_eq!(
        Circuit::from_text(
            "S[test1] 0
             CX[test2] 0 1
             SPP[test3] X0*Y1
             REPEAT[test4] 2 {
                 H[test5] 0
             }"
        )?
        .inverse()?,
        Circuit::from_text(
            "REPEAT[test4] 2 {
                 H[test5] 0
             }
             SPP_DAG[test3] Y1*X0
             CX[test2] 0 1
             S_DAG[test1] 0"
        )?,
    );

    assert_eq!(
        Circuit::from_text("H 0\nSHIFT_COORDS(1, 2)")?.inverse()?,
        Circuit::from_text("SHIFT_COORDS(-1, -2)\nH 0")?,
    );
    assert_eq!(Circuit::new().inverse()?, Circuit::new());
    Ok(())
}

#[test]
fn inverse_error_cases() -> Result<(), StimError> {
    assert!(Circuit::from_text("M 0")?.inverse().is_err());
    assert!(Circuit::from_text("R 0")?.inverse().is_err());
    assert!(Circuit::from_text("X_ERROR(0.1) 0")?.inverse().is_err());
    assert!(Circuit::from_text("DETECTOR rec[-1]")?.inverse().is_err());
    assert!(Circuit::from_text("H 0\nQUBIT_COORDS(1, 2) 0")?
        .inverse()
        .is_err());
    Ok(())
}

// ============================================================================
// Circuit::to_tableau
// ============================================================================

#[test]
fn to_tableau_upstream_tests() -> Result<(), StimError> {
    let default = ToTableauOptions::default();
    assert_eq!(Circuit::new().to_tableau(default)?, Tableau::new(0)?);
    assert_eq!(
        Circuit::from_text("QUBIT_COORDS 0")?.to_tableau(default)?,
        Tableau::new(1)?
    );
    assert_eq!(
        Circuit::from_text("I 0")?.to_tableau(default)?,
        Tableau::new(1)?
    );

    // Exact representations verified against official Python stim
    assert_eq!(
        Circuit::from_text("H 0\nCNOT 0 1")?
            .to_tableau(default)?
            .to_string(),
        "+-xz-xz-\n| ++ ++\n| ZX _Z\n| _X XZ",
    );
    assert_eq!(
        Circuit::from_text("H 0")?.to_tableau(default)?.to_string(),
        "+-xz-\n| ++\n| ZX",
    );
    assert_eq!(
        Circuit::from_text("CX 0 1")?
            .to_tableau(default)?
            .to_string(),
        "+-xz-xz-\n| ++ ++\n| XZ _Z\n| X_ XZ",
    );
    assert_eq!(
        Circuit::from_text("SPP Z0")?
            .to_tableau(default)?
            .to_string(),
        "+-xz-\n| ++\n| YZ",
    );
    assert_eq!(
        Circuit::from_text("SPP X0")?
            .to_tableau(default)?
            .to_string(),
        "+-xz-\n| +-\n| XY",
    );
    assert_eq!(
        Circuit::from_text("SPP_DAG Y0*Y1")?
            .to_tableau(default)?
            .to_string(),
        "+-xz-xz-\n| +- +-\n| ZX YY\n| YY ZX",
    );

    // Composition consistency: c.to_tableau().then(c.inverse().to_tableau()) == identity
    let c = Circuit::from_text("H 0\nS 0\nCX 0 1\nISWAP 1 2")?;
    let t = c.to_tableau(default)?;
    let t_inv = c.inverse()?.to_tableau(default)?;
    assert_eq!(t.then(&t_inv)?, Tableau::new(3)?);
    Ok(())
}

#[test]
fn to_tableau_ignore_options_and_errors() -> Result<(), StimError> {
    let default = ToTableauOptions::default();

    let noisy = Circuit::from_text("H 0\nX_ERROR(0.1) 0")?;
    assert!(noisy.to_tableau(default).is_err());
    let t_noisy = noisy.to_tableau(ToTableauOptions {
        ignore_noise: true,
        ..default
    })?;
    assert_eq!(t_noisy, Circuit::from_text("H 0")?.to_tableau(default)?);

    let measured = Circuit::from_text("H 0\nM 0")?;
    assert!(measured.to_tableau(default).is_err());
    let t_meas = measured.to_tableau(ToTableauOptions {
        ignore_measurement: true,
        ..default
    })?;
    assert_eq!(t_meas, Circuit::from_text("H 0")?.to_tableau(default)?);

    let reset = Circuit::from_text("R 0\nH 0")?;
    assert!(reset.to_tableau(default).is_err());
    let t_reset = reset.to_tableau(ToTableauOptions {
        ignore_reset: true,
        ..default
    })?;
    assert_eq!(t_reset, Circuit::from_text("H 0")?.to_tableau(default)?);

    let all_three = Circuit::from_text("R 0\nH 0\nDEPOLARIZE1(0.05) 0\nM 0")?;
    assert!(all_three
        .to_tableau(ToTableauOptions {
            ignore_noise: true,
            ignore_measurement: true,
            ignore_reset: false,
        })
        .is_err());
    assert_eq!(
        all_three.to_tableau(ToTableauOptions {
            ignore_noise: true,
            ignore_measurement: true,
            ignore_reset: true,
        })?,
        Circuit::from_text("H 0")?.to_tableau(default)?,
    );
    Ok(())
}

// ============================================================================
// Circuit::to_qasm
// ============================================================================

#[test]
fn to_qasm_doc_example_and_upstream_tests() -> Result<(), StimError> {
    // From stim.pyi
    let c = Circuit::from_text(
        "R 0 1
         X 1
         H 0
         CX 0 1
         M 0 1
         DETECTOR rec[-1] rec[-2]",
    )?;
    let qasm = c.to_qasm(3, false)?;
    assert_eq!(
        qasm.trim().replace("\n\n", "\n"),
        "OPENQASM 3.0;\n\
         include \"stdgates.inc\";\n\
         qreg q[2];\n\
         creg rec[2];\n\
         creg dets[1];\n\
         reset q[0];\n\
         reset q[1];\n\
         x q[1];\n\
         h q[0];\n\
         cx q[0], q[1];\n\
         measure q[0] -> rec[0];\n\
         measure q[1] -> rec[1];\n\
         dets[0] = rec[1] ^ rec[0] ^ 1;",
    );

    // From export_qasm_pybind_test.py::test_to_qasm_exact_strings
    let c2 = Circuit::from_text(
        "RX 0 1
         TICK
         H 1
         CX 0 1
         TICK
         M 0 1
         DETECTOR rec[-1] rec[-2]
         C_XYZ 0",
    )?;
    assert_eq!(
        c2.to_qasm(3, false)?.trim(),
        "OPENQASM 3.0;\n\
         include \"stdgates.inc\";\n\
         gate cxyz q0 { U(pi/2, 0, pi/2) q0; }\n\
         def rx(qubit q0) { reset q0; h q0; }\n\
         \n\
         qreg q[2];\n\
         creg rec[2];\n\
         creg dets[1];\n\
         \n\
         rx(q[0]);\n\
         rx(q[1]);\n\
         barrier q;\n\
         \n\
         h q[1];\n\
         cx q[0], q[1];\n\
         barrier q;\n\
         \n\
         measure q[0] -> rec[0];\n\
         measure q[1] -> rec[1];\n\
         dets[0] = rec[1] ^ rec[0] ^ 0;\n\
         cxyz q[0];",
    );

    assert_eq!(
        c2.to_qasm(2, true)?.trim(),
        "OPENQASM 2.0;\n\
         include \"qelib1.inc\";\n\
         gate cxyz q0 { U(pi/2, 0, pi/2) q0; }\n\
         \n\
         qreg q[2];\n\
         creg rec[2];\n\
         \n\
         reset q[0]; h q[0]; // decomposed RX\n\
         reset q[1]; h q[1]; // decomposed RX\n\
         barrier q;\n\
         \n\
         h q[1];\n\
         cx q[0], q[1];\n\
         barrier q;\n\
         \n\
         measure q[0] -> rec[0];\n\
         measure q[1] -> rec[1];\n\
         cxyz q[0];",
    );
    Ok(())
}

#[test]
fn to_qasm_error_cases() -> Result<(), StimError> {
    let simple = Circuit::from_text("H 0")?;
    assert!(simple.to_qasm(0, false).is_err());
    assert!(simple.to_qasm(1, false).is_err());
    assert!(simple.to_qasm(4, false).is_err());
    assert!(simple.to_qasm(u32::MAX, false).is_err());

    // Detectors in OpenQASM 2 require skip_dets_and_obs=true
    let with_det = Circuit::from_text("M 0\nDETECTOR rec[-1]")?;
    assert!(with_det.to_qasm(2, false).is_err());
    assert!(with_det.to_qasm(2, true).is_ok());

    // Noise is not supported in OpenQASM
    let noisy = Circuit::from_text("X_ERROR(0.1) 0")?;
    assert!(noisy.to_qasm(3, false).is_err());

    // Feedback is not supported in OpenQASM 2
    let feedback = Circuit::from_text("M 0\nCX rec[-1] 1")?;
    assert!(feedback.to_qasm(2, false).is_err());
    assert!(feedback.to_qasm(3, false).is_ok());
    Ok(())
}

// ============================================================================
// Circuit::to_quirk_url
// ============================================================================

#[test]
fn to_quirk_url_doc_and_upstream_tests() -> Result<(), StimError> {
    // From stim.pyi
    assert_eq!(
        Circuit::from_text("H 0\nCNOT 0 1\nS 1")?.to_quirk_url()?,
        r#"https://algassert.com/quirk#circuit={"cols":[["H"],["•","X"],[1,"Z^½"]]}"#,
    );

    // From export_quirk_url_pybind_test.py::test_to_quirk_url_simple
    let c = Circuit::from_text(
        "QUBIT_COORDS(2, 1) 0
         QUBIT_COORDS(2, 2) 1
         H 0
         TICK
         CX 0 1
         TICK
         C_XYZ 0
         S 1
         TICK
         MZZ 1 0",
    )?;
    assert_eq!(
        c.to_quirk_url()?,
        r#"https://algassert.com/quirk#circuit={"cols":[["H"],["•","X"],["~Cxyz","Z^½"],["xpar","xpar","X"],[1,1,"ZDetectControlReset"]],"gates":[{"id":"~Cxyz","name":"Cxyz","matrix":"{{½-½i,-½-½i},{½-½i,½+½i}}"}]}"#,
    );

    // From export_quirk_url_pybind_test.py::test_to_quirk_url_complex
    let sc = Circuit::surface_code(SurfaceCodeConfig {
        rounds: 2,
        distance: 2,
        task: "rotated_memory_x".to_string(),
        after_clifford_depolarization: 0.001,
        ..Default::default()
    })?;
    assert!(sc.to_quirk_url()?.contains(r#""H""#));
    Ok(())
}

// ============================================================================
// Circuit::to_crumble_url
// ============================================================================

#[test]
fn to_crumble_url_doc_and_upstream_tests() -> Result<(), StimError> {
    // From stim.pyi
    assert_eq!(
        Circuit::from_text("H 0\nCNOT 0 1\nS 1")?.to_crumble_url(false, &[])?,
        "https://algassert.com/crumble#circuit=H_0;CX_0_1;S_1_",
    );

    // From export_crumble_url_pybind_test.py::test_to_crumble_url_simple
    let c = Circuit::from_text(
        "QUBIT_COORDS(2, 1) 0
         QUBIT_COORDS(2, 2) 1
         H 0
         TICK
         CX 0 1
         TICK
         C_XYZ 0
         S 1
         TICK
         MZZ 1 0",
    )?;
    assert_eq!(
        c.to_crumble_url(false, &[])?,
        "https://algassert.com/crumble#circuit=Q(2,1)0;Q(2,2)1;H_0;TICK;CX_0_1;TICK;C_XYZ_0;S_1;TICK;MZZ_1_0_",
    );

    // From export_crumble_url_pybind_test.py::test_to_crumble_url_complex
    let sc = Circuit::surface_code(SurfaceCodeConfig {
        rounds: 2,
        distance: 3,
        task: "rotated_memory_x".to_string(),
        after_clifford_depolarization: 0.001,
        ..Default::default()
    })?;
    let url = sc.to_crumble_url(false, &[])?;
    assert!(url.contains("DEPOLARIZE1"));
    assert!(url.contains("DT("));
    let url_no_det = sc.to_crumble_url(true, &[])?;
    assert!(!url_no_det.contains("DT("));

    // Exact match with stim.pyi mark example
    let marked_circuit = Circuit::from_text(
        "M(0.25) 0 1 2
         DETECTOR rec[-1] rec[-2]
         DETECTOR rec[-2] rec[-3]
         OBSERVABLE_INCLUDE(0) rec[-1]",
    )?;
    let marks = vec![
        CrumbleMark {
            mark_index: 1,
            flipped_pauli_product: vec![],
            measured_observable: vec![GateTarget::z(1)?],
            stack_frames: vec![CrumbleStackFrame {
                instruction_offset: 0,
                iteration_index: 0,
            }],
        },
        CrumbleMark {
            mark_index: 1,
            flipped_pauli_product: vec![],
            measured_observable: vec![GateTarget::z(2)?],
            stack_frames: vec![CrumbleStackFrame {
                instruction_offset: 0,
                iteration_index: 0,
            }],
        },
        CrumbleMark {
            mark_index: 1,
            flipped_pauli_product: vec![],
            measured_observable: vec![GateTarget::z(0)?],
            stack_frames: vec![CrumbleStackFrame {
                instruction_offset: 0,
                iteration_index: 0,
            }],
        },
    ];
    assert_eq!(
        marked_circuit.to_crumble_url(true, &marks)?,
        "https://algassert.com/crumble#circuit=;TICK;MARKX(1)1;MARKX(1)2;MARKX(1)0;TICK;M(0.25)0_1_2;OI(0)rec[-1]_",
    );

    // Non-Pauli target in CrumbleMark must return InvalidArgument
    let bad_mark = CrumbleMark {
        mark_index: 1,
        flipped_pauli_product: vec![GateTarget::qubit(0)?],
        measured_observable: vec![],
        stack_frames: vec![CrumbleStackFrame {
            instruction_offset: 0,
            iteration_index: 0,
        }],
    };
    assert!(matches!(
        marked_circuit.to_crumble_url(false, &[bad_mark]),
        Err(StimError::InvalidArgument(_))
    ));
    Ok(())
}

#[test]
fn to_crumble_url_explained_error_matches_python() -> Result<(), StimError> {
    use std::collections::{BTreeMap, HashMap};

    // 1. stim.pyi example using shortest_graphlike_error directly (verified against official Python stim)
    let c1 = Circuit::from_text(
        "M(0.25) 0 1 2
         DETECTOR rec[-1] rec[-2]
         DETECTOR rec[-2] rec[-3]
         OBSERVABLE_INCLUDE(0) rec[-1]",
    )?;
    let err1 = c1.shortest_graphlike_error(true, false)?;
    let expected_c1 =
        "https://algassert.com/crumble#circuit=;TICK;MARKX(1)1;MARKX(1)2;MARKX(1)0;TICK;M(0.25)0_1_2;OI(0)rec[-1]_";
    assert_eq!(
        c1.to_crumble_url(true, BTreeMap::from([(1, err1.clone())]))?,
        expected_c1
    );
    assert_eq!(
        c1.to_crumble_url(true, HashMap::from([(1, err1.clone())]))?,
        expected_c1
    );
    assert_eq!(c1.to_crumble_url(true, (1, &err1))?, expected_c1);
    let converted_marks: Vec<CrumbleMark> = err1.iter().map(|e| (1, e).into()).collect();
    assert_eq!(c1.to_crumble_url(true, &converted_marks)?, expected_c1);

    // 2. Inverted measurement target and MPP observable (verified against official Python stim)
    let c_inv = Circuit::from_text(
        "M(0.25) !0 1
         DETECTOR rec[-1] rec[-2]
         OBSERVABLE_INCLUDE(0) rec[-1]",
    )?;
    let errs_inv = c_inv.explain_detector_error_model_errors(None, false)?;
    assert_eq!(
        c_inv.to_crumble_url(true, BTreeMap::from([(1, errs_inv)]))?,
        "https://algassert.com/crumble#circuit=;TICK;MARKX(1)0;MARKX(1)1;TICK;M(0.25)!0_1;OI(0)rec[-1]_"
    );

    let c_mpp = Circuit::from_text(
        "MPP(0.25) X0*Z1
         DETECTOR rec[-1]
         OBSERVABLE_INCLUDE(0) rec[-1]",
    )?;
    let errs_mpp = c_mpp.explain_detector_error_model_errors(None, false)?;
    assert_eq!(
        c_mpp.to_crumble_url(true, (1, errs_mpp.as_slice()))?,
        "https://algassert.com/crumble#circuit=;TICK;MARKZ(1)0;TICK;MPP(0.25)X0*Z1;OI(0)rec[-1]_"
    );

    // 3. Multiple mark indices in repetition code (verified against official Python stim)
    let c3 = Circuit::generated(
        "repetition_code:memory",
        3,
        3,
        CircuitGeneratedOptions {
            after_clifford_depolarization: 0.01,
            ..Default::default()
        },
    )?;
    let err3 = c3.shortest_graphlike_error(true, false)?;
    let expected_c3 = "https://algassert.com/crumble#circuit=R_0_1_2_3_4;TICK;CX_0_1_2_3;TICK;MARKX(1)0;MARKX(1)1;MARKX(2)0;MARKX(2)1;MARKX(2)2;MARKX(2)3;TICK;DEPOLARIZE2(0.01)0_1_2_3;TICK;CX_2_1_4_3;TICK;MARKX(2)4;MARKX(2)3;TICK;DEPOLARIZE2(0.01)2_1_4_3;TICK;MR_1_3;REPEAT_2_{;TICK;CX_0_1_2_3;DEPOLARIZE2(0.01)0_1_2_3;TICK;CX_2_1_4_3;DEPOLARIZE2(0.01)2_1_4_3;TICK;MR_1_3;SHIFT_COORDS(0,1);};M_0_2_4;OI(0)rec[-1]_";
    let mut map3 = HashMap::new();
    map3.insert(2, err3.clone());
    map3.insert(1, err3[..1].to_vec());
    assert_eq!(c3.to_crumble_url(true, &map3)?, expected_c3);

    // 4. Empty ExplainedError (no circuit_error_locations) is ignored cleanly
    let empty_err = ExplainedError::new(vec![], vec![]);
    assert!(CrumbleMark::from_explained_error(1, &empty_err).is_none());
    assert_eq!(
        c1.to_crumble_url(true, (1, &empty_err))?,
        c1.to_crumble_url(true, ())?
    );
    Ok(())
}

// ============================================================================
// Circuit::has_flow and Circuit::has_all_flows
// ============================================================================

#[test]
fn has_flow_and_has_all_flows_upstream_tests() -> Result<(), StimError> {
    // From stim.pyi
    let m = Circuit::from_text("M 0")?;
    assert!(m.has_flow(&flow("Z -> Z"), false)?);
    assert!(!m.has_flow(&flow("X -> X"), false)?);
    assert!(!m.has_flow(&flow("Z -> I"), false)?);
    assert!(m.has_flow(&flow("Z -> I xor rec[-1]"), false)?);
    assert!(m.has_flow(&flow("Z -> rec[-1]"), false)?);

    let cx58 = Circuit::from_text("CX 5 8")?;
    assert!(cx58.has_flow(&flow("X5 -> X5*X8"), false)?);
    assert!(!cx58.has_flow(&flow("X_ -> XX"), false)?);
    assert!(cx58.has_flow(&flow("_____X___ -> _____X__X"), false)?);

    let h = Circuit::from_text("H 0")?;
    assert!(h.has_flow(&flow("Y -> Y"), true)?);
    assert!(!h.has_flow(&flow("Y -> Y"), false)?);
    assert!(!h.has_all_flows(&[flow("X -> Z"), flow("Y -> Y"), flow("Z -> X")], false)?);
    assert!(h.has_all_flows(&[flow("X -> Z"), flow("Y -> -Y"), flow("Z -> X")], false)?);
    assert!(h.has_all_flows(&[flow("X -> Z"), flow("Y -> Y"), flow("Z -> X")], true)?);

    // test_has_flow_ry (and noise ignoring)
    let ry = Circuit::from_text("RY 0")?;
    assert!(ry.has_flow(&flow("1 -> Y"), false)?);
    assert!(!ry.has_flow(&flow("1 -> -Y"), false)?);
    assert!(!ry.has_flow(&flow("1 -> X"), false)?);
    assert!(ry.has_flow(&flow("1 -> Y"), true)?);
    assert!(!ry.has_flow(&flow("1 -> X"), true)?);
    assert!(ry.has_flow(&flow("1 -> -Y"), true)?);
    assert!(Circuit::from_text("RY 0\nX_ERROR(0.1) 0")?.has_flow(&flow("1 -> Y"), false)?);

    // test_has_flow_cxs
    let cxs = Circuit::from_text("CX 0 1\nS 0")?;
    assert!(cxs.has_flow(&flow("X_ -> YX"), false)?);
    assert!(cxs.has_flow(&flow("Y_ -> -XX"), false)?);
    assert!(!cxs.has_flow(&flow("X_ -> XX"), false)?);
    assert!(!cxs.has_flow(&flow("X_ -> -XX"), false)?);
    assert!(cxs.has_flow(&flow("X_ -> YX"), true)?);
    assert!(cxs.has_flow(&flow("Y_ -> -XX"), true)?);
    assert!(!cxs.has_flow(&flow("X_ -> XX"), true)?);
    assert!(!cxs.has_flow(&flow("X_ -> -XX"), true)?);

    // test_has_flow_cxm
    let cxm = Circuit::from_text("CX 0 1\nM 1")?;
    for f in ["1 -> _Z xor rec[0]", "ZZ -> rec[0]", "ZZ -> _Z", "XX -> X_"] {
        assert!(cxm.has_flow(&flow(f), false)?);
        assert!(cxm.has_flow(&flow(f), true)?);
    }

    // test_has_flow_lattice_surgery
    let ls = Circuit::from_text(
        "RX 2
         MZZ 2 0
         MXX 2 1
         MZ 2
         CX rec[-1] 1 rec[-3] 1
         CZ rec[-2] 0
         S 0",
    )?;
    assert!(ls.has_flow(&flow("X_ -> YX"), false)?);
    assert!(ls.has_flow(&flow("Z_ -> Z_"), false)?);
    assert!(ls.has_flow(&flow("_X -> _X"), false)?);
    assert!(ls.has_flow(&flow("_Z -> ZZ"), false)?);
    assert!(!ls.has_flow(&flow("X_ -> XX"), false)?);
    assert!(!ls.has_flow(&flow("X_ -> -YX"), false)?);
    assert!(!ls.has_flow(&flow("X_ -> XX"), true)?);
    assert!(ls.has_flow(&flow("X_ -> -YX"), true)?);

    // test_has_flow_lattice_surgery_without_feedback
    let ls_nf = Circuit::from_text(
        "RX 2
         MZZ 2 0
         MXX 2 1
         MZ 2
         S 0",
    )?;
    assert!(ls_nf.has_flow(&flow("X_ -> YX xor rec[1]"), false)?);
    assert!(ls_nf.has_flow(&flow("Z_ -> Z_"), false)?);
    assert!(ls_nf.has_flow(&flow("_X -> _X"), false)?);
    assert!(ls_nf.has_flow(&flow("_Z -> ZZ xor rec[0] xor rec[2]"), false)?);
    assert!(!ls_nf.has_flow(&flow("X_ -> XX"), false)?);
    assert!(ls_nf.has_all_flows(&[], false)?);
    assert!(ls_nf.has_all_flows(&[], true)?);
    assert!(ls_nf.has_all_flows(&[flow("X_ -> YX xor rec[1]"), flow("Z_ -> Z_")], false)?);
    assert!(!ls_nf.has_all_flows(
        &[
            flow("X_ -> YX xor rec[1]"),
            flow("Z_ -> Z_"),
            flow("X_ -> XX"),
        ],
        false,
    )?);
    assert!(ls_nf.has_flow(&flow("X_ -> -YX xor rec[1]"), true)?);

    // test_has_flow_shorthands
    let sh = Circuit::from_text("MZ 99\nMXX 1 99\nMZZ 0 99\nMX 99")?;
    assert!(sh.has_flow(&flow("X_ -> XX xor rec[1] xor rec[3]"), false)?);
    assert!(sh.has_flow(&flow("Z_ -> Z_"), false)?);
    assert!(sh.has_flow(&flow("_X -> _X"), false)?);
    assert!(sh.has_flow(&flow("_Z -> ZZ xor rec[0] xor rec[2]"), false)?);
    assert!(!sh.has_flow(&flow("Z_ -> -Z_"), false)?);
    assert!(!sh.has_flow(&flow("-Z_ -> Z_"), false)?);
    assert!(sh.has_flow(&flow("iX_ -> iXX xor rec[1] xor rec[3]"), false)?);
    assert!(!sh.has_flow(&flow("-iX_ -> iXX xor rec[1] xor rec[3]"), false)?);
    assert!(sh.has_flow(&flow("-iX_ -> -iXX xor rec[1] xor rec[3]"), false)?);

    // Out-of-range measurement index in flow must return Err
    assert!(m.has_flow(&flow("Z -> rec[5]"), false).is_err());
    assert!(m.has_flow(&flow("Z -> rec[-5]"), false).is_err());
    assert!(m.has_flow(&flow("Z -> rec[5]"), true).is_err());
    Ok(())
}

// ============================================================================
// Circuit::flow_generators and Circuit::solve_flow_measurements
// ============================================================================

#[test]
fn flow_generators_doc_and_upstream_tests() -> Result<(), StimError> {
    assert_eq!(
        Circuit::from_text("H 0")?.flow_generators()?,
        vec![flow("X -> Z"), flow("Z -> X")],
    );
    assert_eq!(
        Circuit::from_text("M 0")?.flow_generators()?,
        vec![flow("1 -> Z xor rec[0]"), flow("Z -> rec[0]")],
    );
    assert_eq!(
        Circuit::from_text("RX 0")?.flow_generators()?,
        vec![flow("1 -> X")],
    );
    assert_eq!(
        Circuit::from_text("MXX 0 1")?.flow_generators()?,
        vec![
            flow("1 -> XX xor rec[0]"),
            flow("_X -> _X"),
            flow("X_ -> _X xor rec[0]"),
            flow("ZZ -> ZZ"),
        ],
    );

    // From stim.pyi: repetition_code:memory rounds=2 distance=3
    let rep_d3_r2 = Circuit::from_text(
        "R 0 1 2 3 4
         TICK
         CX 0 1 2 3
         DEPOLARIZE2(0.001) 0 1 2 3
         TICK
         CX 2 1 4 3
         DEPOLARIZE2(0.001) 2 1 4 3
         TICK
         MR 1 3
         DETECTOR(1, 0) rec[-2]
         DETECTOR(3, 0) rec[-1]
         TICK
         CX 0 1 2 3
         DEPOLARIZE2(0.001) 0 1 2 3
         TICK
         CX 2 1 4 3
         DEPOLARIZE2(0.001) 2 1 4 3
         TICK
         MR 1 3
         SHIFT_COORDS(0, 1)
         DETECTOR(1, 0) rec[-2] rec[-4]
         DETECTOR(3, 0) rec[-1] rec[-3]
         M 0 2 4
         DETECTOR(1, 1) rec[-2] rec[-3] rec[-5]
         DETECTOR(3, 1) rec[-1] rec[-2] rec[-4]
         OBSERVABLE_INCLUDE(0) rec[-1]",
    )?;
    let gens: Vec<String> = rep_d3_r2
        .flow_generators()?
        .into_iter()
        .map(|f| f.to_string())
        .collect();
    assert_eq!(
        gens,
        vec![
            "1 -> rec[0]",
            "1 -> rec[1]",
            "1 -> rec[2]",
            "1 -> rec[3]",
            "1 -> rec[4]",
            "1 -> rec[5]",
            "1 -> rec[6]",
            "1 -> ____Z",
            "1 -> ___Z_",
            "1 -> __Z__",
            "1 -> _Z___",
            "1 -> Z____",
        ],
    );

    // From circuit_flow_generators_test.py::test_solve_flow_generators_measurements_multi_target
    assert_eq!(
        Circuit::from_text("M 1 2")?.flow_generators()?,
        vec![
            flow("1 -> __Z xor rec[1]"),
            flow("1 -> _Z_ xor rec[0]"),
            flow("__Z -> rec[1]"),
            flow("_Z_ -> rec[0]"),
            flow("X__ -> X__"),
            flow("Z__ -> Z__"),
        ],
    );
    assert_eq!(
        Circuit::from_text("MX 1 2")?.flow_generators()?,
        vec![
            flow("1 -> __X xor rec[1]"),
            flow("1 -> _X_ xor rec[0]"),
            flow("__X -> rec[1]"),
            flow("_X_ -> rec[0]"),
            flow("X__ -> X__"),
            flow("Z__ -> Z__"),
        ],
    );
    let expected_myy = vec![
        flow("1 -> ___YY xor rec[1]"),
        flow("1 -> _YY__ xor rec[0]"),
        flow("____Y -> ____Y"),
        flow("___XZ -> ___ZX xor rec[1]"),
        flow("___ZZ -> ___ZZ"),
        flow("__Y__ -> __Y__"),
        flow("_XZ__ -> _ZX__ xor rec[0]"),
        flow("_ZZ__ -> _ZZ__"),
        flow("X____ -> X____"),
        flow("Z____ -> Z____"),
    ];
    assert_eq!(
        Circuit::from_text("MYY 1 2 3 4")?.flow_generators()?,
        expected_myy
    );
    assert_eq!(
        Circuit::from_text("MPP Y1*Y2 Y3*Y4")?.flow_generators()?,
        expected_myy
    );
    Ok(())
}

#[test]
fn solve_flow_measurements_upstream_tests() -> Result<(), StimError> {
    assert_eq!(
        Circuit::from_text("M 2")?.solve_flow_measurements(&[flow("X2 -> X2")])?,
        vec![None],
    );
    assert_eq!(
        Circuit::from_text("M 2")?.solve_flow_measurements(&[
            flow("X2 -> X2"),
            flow("Y2 -> Y2"),
            flow("Z2 -> Z2"),
            flow("Z2 -> 1"),
        ])?,
        vec![None, None, Some(vec![]), Some(vec![0])],
    );
    assert_eq!(
        Circuit::from_text("MXX 0 1")?.solve_flow_measurements(&[
            flow("YY -> ZZ"),
            flow("YY -> YY"),
            flow("YZ -> ZY"),
        ])?,
        vec![Some(vec![0]), Some(vec![]), Some(vec![0])],
    );

    // Rep code cycle from stim.pyi
    let rep = Circuit::from_text(
        "R 1 3
         CX 0 1 2 3
         CX 4 3 2 1
         M 1 3",
    )?;
    assert_eq!(
        rep.solve_flow_measurements(&[
            flow("1 -> Z0*Z4"),
            flow("Z0 -> Z2"),
            flow("X0*X2*X4 -> X0*X2*X4"),
            flow("Y0 -> Y0"),
        ])?,
        vec![Some(vec![0, 1]), Some(vec![0]), Some(vec![]), None],
    );

    // Multi-target
    assert_eq!(
        Circuit::from_text("M 1 2")?.solve_flow_measurements(&[flow("Z1 -> 1")])?,
        vec![Some(vec![0])],
    );
    assert_eq!(
        Circuit::from_text("MX 1 2")?.solve_flow_measurements(&[flow("X1 -> 1")])?,
        vec![Some(vec![0])],
    );
    assert_eq!(
        Circuit::from_text("MYY 1 2 3 4")?.solve_flow_measurements(&[flow("Y1*Y2 -> 1")])?,
        vec![Some(vec![0])],
    );
    assert_eq!(
        Circuit::from_text("MPP Y1*Y2 Y3*Y4")?.solve_flow_measurements(&[flow("Y1*Y2 -> 1")])?,
        vec![Some(vec![0])],
    );

    // Fewer-measurements heuristic
    let c_first = Circuit::from_text("MPP Z0*Z1*Z2*Z3*Z4*Z5*Z6*Z7*Z8\nM 0 1 2 3 4 5 6 7 8")?;
    assert_eq!(
        c_first.solve_flow_measurements(&[flow("1 -> Z0*Z1*Z2*Z3*Z4*Z5*Z6*Z7*Z8")])?,
        vec![Some(vec![0])],
    );
    assert_eq!(
        c_first.solve_flow_measurements(&[flow("Z0*Z1*Z2*Z3*Z4*Z5*Z6*Z7*Z8 -> 1")])?,
        vec![Some(vec![0])],
    );
    let c_last = Circuit::from_text("M 0 1 2 3 4 5 6 7 8\nMPP Z0*Z1*Z2*Z3*Z4*Z5*Z6*Z7*Z8")?;
    assert_eq!(
        c_last.solve_flow_measurements(&[flow("1 -> Z0*Z1*Z2*Z3*Z4*Z5*Z6*Z7*Z8")])?,
        vec![Some(vec![9])],
    );
    assert_eq!(
        c_last.solve_flow_measurements(&[flow("Z0*Z1*Z2*Z3*Z4*Z5*Z6*Z7*Z8 -> 1")])?,
        vec![Some(vec![9])],
    );

    // Error case: empty 1 -> 1 flow
    assert!(Circuit::from_text("M 0")?
        .solve_flow_measurements(&[flow("1 -> 1")])
        .is_err());
    Ok(())
}

// ============================================================================
// Circuit::time_reversed_for_flows
// ============================================================================

#[test]
fn time_reversed_for_flows_upstream_tests() -> Result<(), StimError> {
    let (inv_c, inv_f) = Circuit::new().time_reversed_for_flows(&[], false)?;
    assert_eq!(inv_c, Circuit::new());
    assert!(inv_f.is_empty());

    let (inv_c, inv_f) = Circuit::from_text(
        "R 0
         H 0
         MX 0
         DETECTOR rec[-1]",
    )?
    .time_reversed_for_flows(&[], false)?;
    assert_eq!(
        inv_c,
        Circuit::from_text("RX 0\nH 0\nM 0\nDETECTOR rec[-1]")?,
    );
    assert!(inv_f.is_empty());

    let (inv_c, inv_f) =
        Circuit::from_text("M 0")?.time_reversed_for_flows(&[flow("Z -> rec[-1]")], false)?;
    assert_eq!(inv_c, Circuit::from_text("R 0")?);
    assert_eq!(inv_f, vec![flow("1 -> Z")]);
    assert!(inv_c.has_all_flows(&inv_f, true)?);

    let (inv_c, inv_f) =
        Circuit::from_text("R 0")?.time_reversed_for_flows(&[flow("1 -> Z")], false)?;
    assert_eq!(inv_c, Circuit::from_text("M 0")?);
    assert_eq!(inv_f, vec![flow("Z -> rec[-1]")]);

    let (inv_c, inv_f) =
        Circuit::from_text("M 0")?.time_reversed_for_flows(&[flow("1 -> Z xor rec[-1]")], false)?;
    assert_eq!(inv_c, Circuit::from_text("M 0")?);
    assert_eq!(inv_f, vec![flow("Z -> rec[-1]")]);

    let (inv_c, inv_f) =
        Circuit::from_text("M 0")?.time_reversed_for_flows(&[flow("Z -> rec[-1]")], true)?;
    assert_eq!(inv_c, Circuit::from_text("M 0")?);
    assert_eq!(inv_f, vec![flow("1 -> Z xor rec[-1]")]);

    let (inv_c, inv_f) = Circuit::from_text("MR(0.125) 0")?.time_reversed_for_flows(&[], false)?;
    assert_eq!(inv_c, Circuit::from_text("MR 0\nX_ERROR(0.125) 0")?);
    assert!(inv_f.is_empty());

    // MXX + H example from stim.pyi
    let (inv_c, inv_f) = Circuit::from_text("MXX 0 1\nH 0")?
        .time_reversed_for_flows(&[flow("ZZ -> YY xor rec[-1]"), flow("ZZ -> XZ")], false)?;
    assert_eq!(inv_c, Circuit::from_text("H 0\nMXX 0 1")?);
    assert_eq!(inv_f, vec![flow("YY -> ZZ xor rec[-1]"), flow("XZ -> ZZ")]);

    // test_more_flow_qubits_than_circuit_qubits
    let flows = vec![flow("X300 -> X300"), flow("X2*Z301 -> Z2*Z301")];
    let c = Circuit::from_text("H 2")?;
    assert!(c.has_flow(&flows[0], false)?);
    assert!(c.has_flow(&flows[1], false)?);
    assert!(c.has_all_flows(&flows, false)?);
    let (new_c, new_f) = c.time_reversed_for_flows(&flows, false)?;
    assert_eq!(new_c, c);
    assert_eq!(
        new_f,
        vec![flow("X300 -> X300"), flow("Z2*Z301 -> X2*Z301")]
    );

    // test_measurement_ordering 1, 2, 3
    for (src, fs) in [
        ("M 0 1", vec!["I -> Z0 xor rec[-2]", "I -> Z1 xor rec[-1]"]),
        (
            "MZZ 0 1 2 3",
            vec!["I -> Z0*Z1 xor rec[-2]", "I -> Z2*Z3 xor rec[-1]"],
        ),
        (
            "MR 0 1",
            vec!["Z0 -> rec[-2]", "Z1 -> rec[-1]", "I -> Z0", "I -> Z1"],
        ),
    ] {
        let circ = Circuit::from_text(src)?;
        let fl: Vec<Flow> = fs.into_iter().map(flow).collect();
        assert!(circ.has_all_flows(&fl, true)?);
        let (rc, rf) = circ.time_reversed_for_flows(&fl, false)?;
        assert!(rc.has_all_flows(&rf, true)?);
    }

    // test_obs_include_paulis
    let obs_c = Circuit::from_text(
        "RX 0
         OBSERVABLE_INCLUDE[test1](2) X0
         OBSERVABLE_INCLUDE[test2](3) Y1
         MY 1
         OBSERVABLE_INCLUDE(3) rec[-1]",
    )?;
    assert_eq!(
        obs_c.time_reversed_for_flows(&[], false)?,
        (
            Circuit::from_text(
                "RY 1
                 OBSERVABLE_INCLUDE[test2](3) Y1
                 OBSERVABLE_INCLUDE[test1](2) X0
                 MX 0
                 OBSERVABLE_INCLUDE(2) rec[-1]"
            )?,
            vec![]
        ),
    );

    // test_tag_time_reversed_for_flows
    let (tagged_inv, _) = Circuit::from_text(
        "R[test1] 0
         X_ERROR[test2](0.25) 0
         SQRT_X[test3] 0
         MY[test4] 0
         DETECTOR[test5] rec[-1]",
    )?
    .time_reversed_for_flows(&[], false)?;
    assert_eq!(
        tagged_inv,
        Circuit::from_text(
            "RY[test4] 0
             SQRT_X_DAG[test3] 0
             X_ERROR[test2](0.25) 0
             M[test1] 0
             DETECTOR[test5] rec[-1]"
        )?,
    );

    // Surface code example from stim.pyi
    let sc = Circuit::surface_code(SurfaceCodeConfig {
        rounds: 1,
        distance: 2,
        task: "rotated_memory_x".to_string(),
        ..Default::default()
    })?;
    let (sc_inv, sc_flows) = sc.time_reversed_for_flows(&[], false)?;
    assert!(sc_flows.is_empty());
    assert_eq!(
        sc_inv,
        Circuit::from_text(
            "QUBIT_COORDS(1, 1) 1
             QUBIT_COORDS(2, 0) 2
             QUBIT_COORDS(3, 1) 3
             QUBIT_COORDS(1, 3) 6
             QUBIT_COORDS(2, 2) 7
             QUBIT_COORDS(3, 3) 8
             QUBIT_COORDS(2, 4) 12
             RX 8 6 3 1
             MR 12 7 2
             TICK
             H 12 2
             TICK
             CX 1 7 12 6
             TICK
             CX 6 7 12 8
             TICK
             CX 3 7 2 1
             TICK
             CX 8 7 2 3
             TICK
             H 12 2
             TICK
             M 12 7 2
             DETECTOR(2, 0, 1) rec[-1]
             DETECTOR(2, 4, 1) rec[-3]
             MX 8 6 3 1
             DETECTOR(2, 0, 0) rec[-5] rec[-2] rec[-1]
             DETECTOR(2, 4, 0) rec[-7] rec[-4] rec[-3]
             OBSERVABLE_INCLUDE(0) rec[-3] rec[-1]"
        )?,
    );

    // Error cases: feedback unsupported, missing flow fails
    let fb = Circuit::from_text("R 1\nM 1\nCX rec[-1] 0")?;
    assert!(fb
        .time_reversed_for_flows(&[flow("Z0 -> Z0")], false)
        .is_err());
    assert!(Circuit::from_text("H 0")?
        .time_reversed_for_flows(&[flow("X -> X")], false)
        .is_err());
    Ok(())
}

// ============================================================================
// Circuit::diagram and DetectorErrorModel::diagram
// ============================================================================

#[test]
fn circuit_diagram_all_types_and_options() -> Result<(), StimError> {
    // Timeline text
    let c = Circuit::from_text("H 0\nCX 0 1")?;
    let d = c.diagram(DiagramType::TimelineText, DiagramOptions::default())?;
    assert_eq!(d.diagram_type(), DiagramType::TimelineText);
    assert_eq!(d.to_string().trim(), "q0: -H-@-\n       |\nq1: ---X-");

    // Tag diagram (circuit_pybind_test.py::test_tag_diagram)
    let tagged = Circuit::from_text(
        "R[test1] 0
         X_ERROR[test2](0.25) 0
         M[test3](0.25) 0
         DETECTOR[test4](1, 2) rec[-1]",
    )?;
    assert_eq!(
        tagged
            .diagram(DiagramType::TimelineText, DiagramOptions::default())?
            .to_string(),
        "q0: -R-X_ERROR(0.25)-M(0.25):rec[0]-DETECTOR(1,2):D0=rec[0]-",
    );

    // Detslice text
    let c_det = Circuit::from_text("H 0\nCNOT 0 1\nTICK\nM 0 1\nDETECTOR rec[-1] rec[-2]")?;
    let ds = c_det.diagram(
        DiagramType::DetsliceText,
        DiagramOptions {
            tick: Some(1.into()),
            ..Default::default()
        },
    )?;
    assert_eq!(ds.to_string().trim(), "q0: -Z:D0-\n     |\nq1: -Z:D0-");

    // Detslice text with filter_coords
    let c_fc = Circuit::from_text(
        "H 0
         CNOT 0 1 0 2
         TICK
         M 0 1 2
         DETECTOR(4, 5) rec[-1] rec[-2]
         DETECTOR(6) rec[-2] rec[-3]",
    )?;
    let ds_fc = c_fc.diagram(
        DiagramType::DetsliceText,
        DiagramOptions {
            tick: Some(DiagramTick::Single(1)),
            filter_coords: vec![
                CoordFilter::coordinates(vec![5.0, 6.0, 7.0]),
                CoordFilter::coordinates(vec![6.0]),
                CoordFilter::coordinates(vec![7.0, 8.0]),
            ],
            ..Default::default()
        },
    )?;
    assert_eq!(
        ds_fc.to_string().trim(),
        "q0: -Z:D1-\n     |\nq1: -Z:D1-\n\nq2: ------",
    );

    // Exercise every single DiagramType on c_fc
    for dt in [
        DiagramType::TimelineText,
        DiagramType::TimelineSvg,
        DiagramType::TimelineSvgHtml,
        DiagramType::Timeline3d,
        DiagramType::Timeline3dHtml,
        DiagramType::DetsliceText,
        DiagramType::DetsliceSvg,
        DiagramType::DetsliceSvgHtml,
        DiagramType::TimesliceSvg,
        DiagramType::TimesliceSvgHtml,
        DiagramType::DetsliceWithOpsSvg,
        DiagramType::DetsliceWithOpsSvgHtml,
        DiagramType::MatchgraphSvg,
        DiagramType::MatchgraphSvgHtml,
        DiagramType::Matchgraph3d,
        DiagramType::Matchgraph3dHtml,
        DiagramType::InteractiveHtml,
    ] {
        let diag = c_fc.diagram(dt, DiagramOptions::default())?;
        assert_eq!(diag.diagram_type(), dt);
        assert!(!diag.as_str().is_empty(), "empty output for {dt}");
        match dt {
            DiagramType::TimelineSvgHtml
            | DiagramType::DetsliceSvgHtml
            | DiagramType::TimesliceSvgHtml
            | DiagramType::DetsliceWithOpsSvgHtml
            | DiagramType::MatchgraphSvgHtml => {
                assert!(
                    diag.as_str().contains("<iframe"),
                    "expected iframe for {dt}"
                );
            }
            DiagramType::TimelineSvg
            | DiagramType::DetsliceSvg
            | DiagramType::TimesliceSvg
            | DiagramType::DetsliceWithOpsSvg
            | DiagramType::MatchgraphSvg => {
                assert!(diag.as_str().contains("<svg"), "expected svg for {dt}");
            }
            DiagramType::Timeline3d | DiagramType::Matchgraph3d => {
                assert!(
                    diag.as_str().contains("accessors"),
                    "expected gltf for {dt}"
                );
            }
            DiagramType::Timeline3dHtml
            | DiagramType::Matchgraph3dHtml
            | DiagramType::InteractiveHtml => {
                assert!(
                    diag.as_str().contains("<!DOCTYPE html>"),
                    "expected html for {dt}"
                );
            }
            DiagramType::TimelineText | DiagramType::DetsliceText => {}
        }
    }

    // Tick range and rows options
    let ranged = c_fc.diagram(
        DiagramType::DetsliceWithOpsSvg,
        DiagramOptions {
            tick: Some((1..3).into()),
            rows: Some(1),
            ..Default::default()
        },
    )?;
    assert!(ranged.as_str().contains("<svg"));

    // Timeline SVG with tick=5
    let tl5 = c_fc.diagram(
        DiagramType::TimelineSvg,
        DiagramOptions {
            tick: Some(5.into()),
            ..Default::default()
        },
    )?;
    assert!(tl5.as_str().contains("<svg"));

    // No-hang check (circuit_pybind_test.py::test_detslice_ops_diagram_no_ticks_does_not_hang)
    let sc5 = Circuit::surface_code(SurfaceCodeConfig {
        rounds: 5,
        distance: 5,
        task: "rotated_memory_x".to_string(),
        ..Default::default()
    })?;
    assert!(!sc5
        .diagram(DiagramType::DetsliceSvg, DiagramOptions::default())?
        .as_str()
        .is_empty());

    // Error cases
    assert!(c_fc
        .diagram(
            DiagramType::TimelineText,
            DiagramOptions {
                tick: Some(1.into()),
                ..Default::default()
            }
        )
        .is_err());
    assert!(c_fc
        .diagram(
            DiagramType::DetsliceWithOpsSvg,
            DiagramOptions {
                tick: Some((3..3).into()),
                ..Default::default()
            }
        )
        .is_err());
    assert!(c_fc
        .diagram(
            DiagramType::DetsliceWithOpsSvg,
            DiagramOptions {
                tick: Some(DiagramTick::Range(5, 2)),
                ..Default::default()
            }
        )
        .is_err());
    assert!(c_fc
        .diagram(
            DiagramType::DetsliceSvg,
            DiagramOptions {
                rows: Some(usize::MAX),
                ..Default::default()
            }
        )
        .is_err());
    Ok(())
}

#[test]
fn detslice_filter_coords_flexibility() -> Result<(), StimError> {
    // Ported from circuit_pybind_test.py::test_detslice_filter_coords_flexibility
    let rep_d3_r3 = Circuit::from_text(
        "R 0 1 2 3 4
         TICK
         CX 0 1 2 3
         TICK
         CX 2 1 4 3
         TICK
         MR 1 3
         DETECTOR(1, 0) rec[-2]
         DETECTOR(3, 0) rec[-1]
         REPEAT 2 {
             TICK
             CX 0 1 2 3
             TICK
             CX 2 1 4 3
             TICK
             MR 1 3
             SHIFT_COORDS(0, 1)
             DETECTOR(1, 0) rec[-2] rec[-4]
             DETECTOR(3, 0) rec[-1] rec[-3]
         }
         M 0 2 4
         DETECTOR(1, 1) rec[-2] rec[-3] rec[-5]
         DETECTOR(3, 1) rec[-1] rec[-2] rec[-4]
         OBSERVABLE_INCLUDE(0) rec[-1]",
    )?;

    let d1 = rep_d3_r3.diagram(
        DiagramType::DetsliceSvg,
        DiagramOptions {
            filter_coords: vec![CoordFilter::from(DemTarget::relative_detector(1))],
            ..Default::default()
        },
    )?;
    let d2 = rep_d3_r3.diagram(
        DiagramType::DetsliceSvg,
        DiagramOptions {
            filter_coords: vec![CoordFilter::from_str("D1")?],
            ..Default::default()
        },
    )?;
    let d3 = rep_d3_r3.diagram(
        DiagramType::DetsliceSvg,
        DiagramOptions {
            filter_coords: vec![CoordFilter::coordinates(vec![3.0, 0.0])],
            ..Default::default()
        },
    )?;
    let d_obs = rep_d3_r3.diagram(
        DiagramType::DetsliceSvg,
        DiagramOptions {
            filter_coords: vec![CoordFilter::from_str("L0")?],
            ..Default::default()
        },
    )?;
    assert_eq!(d1, d2);
    assert_eq!(d1, d3);
    assert_ne!(d1, d_obs);

    let m1 = rep_d3_r3.diagram(
        DiagramType::DetsliceSvg,
        DiagramOptions {
            filter_coords: vec![
                CoordFilter::detector(1),
                CoordFilter::detector(3),
                CoordFilter::detector(5),
                CoordFilter::from_str("D7")?,
            ],
            ..Default::default()
        },
    )?;
    let m2 = rep_d3_r3.diagram(
        DiagramType::DetsliceSvg,
        DiagramOptions {
            filter_coords: vec![CoordFilter::coordinates(vec![3.0])],
            ..Default::default()
        },
    )?;
    let m3 = rep_d3_r3.diagram(
        DiagramType::DetsliceSvg,
        DiagramOptions {
            filter_coords: vec![
                CoordFilter::coordinates(vec![3.0, 0.0]),
                CoordFilter::coordinates(vec![3.0, 1.0]),
                CoordFilter::coordinates(vec![3.0, 2.0]),
                CoordFilter::coordinates(vec![3.0, 3.0]),
            ],
            ..Default::default()
        },
    )?;
    assert_eq!(m1, m2);
    assert_eq!(m1, m3);
    Ok(())
}

#[test]
fn dem_diagram_exact_match_and_write_to_file() -> Result<(), StimError> {
    let c = Circuit::from_text(
        "QUBIT_COORDS(0, 0) 0
         QUBIT_COORDS(1, 0) 1
         R 0 1
         TICK
         X_ERROR(0.01) 0 1
         M 0 1
         DETECTOR(0, 0) rec[-2]
         DETECTOR(1, 0) rec[-1]
         OBSERVABLE_INCLUDE(0) rec[-1]",
    )?;
    let dem = DetectorErrorModel::from_circuit(&c, DemOptions::default())?;

    // Exact byte-for-byte match with official Python stim
    let expected_svg =
        "<svg viewBox=\"0 0 125 10\"  version=\"1.1\" xmlns=\"http://www.w3.org/2000/svg\">\n\
        <path d=\"M55,5 L5,5\" stroke=\"black\" fill=\"none\" stroke-width=\"0.2\"/>\n\
        <path d=\"M70,5 L120,5\" stroke=\"red\" fill=\"none\" stroke-width=\"0.2\"/>\n\
        <circle cx=\"55\" cy=\"5\" r=\"0.5\" stroke=\"none\" fill=\"black\"/>\n\
        <circle cx=\"70\" cy=\"5\" r=\"0.5\" stroke=\"none\" fill=\"black\"/>\n\
        </svg>";
    let expected_svg_html = "<iframe style=\"width: 100%; height: 300px; overflow: hidden; resize: both; border: 1px dashed gray;\" frameBorder=\"0\" srcdoc=\"&lt;img style=&quot;max-width: 100%; max-height: 100%&quot; src=&quot;data:image/svg+xml;base64,PHN2ZyB2aWV3Qm94PSIwIDAgMTI1IDEwIiAgdmVyc2lvbj0iMS4xIiB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciPgo8cGF0aCBkPSJNNTUsNSBMNSw1IiBzdHJva2U9ImJsYWNrIiBmaWxsPSJub25lIiBzdHJva2Utd2lkdGg9IjAuMiIvPgo8cGF0aCBkPSJNNzAsNSBMMTIwLDUiIHN0cm9rZT0icmVkIiBmaWxsPSJub25lIiBzdHJva2Utd2lkdGg9IjAuMiIvPgo8Y2lyY2xlIGN4PSI1NSIgY3k9IjUiIHI9IjAuNSIgc3Ryb2tlPSJub25lIiBmaWxsPSJibGFjayIvPgo8Y2lyY2xlIGN4PSI3MCIgY3k9IjUiIHI9IjAuNSIgc3Ryb2tlPSJub25lIiBmaWxsPSJibGFjayIvPgo8L3N2Zz4=&quot;/&gt;\"></iframe>";

    let svg = dem.diagram(DiagramType::MatchgraphSvg)?;
    assert_eq!(svg.as_str(), expected_svg);
    assert_eq!(
        c.diagram(DiagramType::MatchgraphSvg, DiagramOptions::default())?,
        svg
    );

    let svg_html = dem.diagram(DiagramType::MatchgraphSvgHtml)?;
    assert_eq!(svg_html.as_str(), expected_svg_html);
    assert_eq!(
        c.diagram(DiagramType::MatchgraphSvgHtml, DiagramOptions::default())?,
        svg_html
    );

    let gltf = dem.diagram(DiagramType::Matchgraph3d)?;
    assert!(gltf.as_str().contains("accessors"));
    let gltf_html = dem.diagram(DiagramType::Matchgraph3dHtml)?;
    assert!(gltf_html.as_str().contains("<!DOCTYPE html>"));

    // Unsupported types for DEM must return InvalidArgument
    assert!(matches!(
        dem.diagram(DiagramType::TimelineText),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(matches!(
        dem.diagram(DiagramType::DetsliceSvg),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(matches!(
        dem.diagram(DiagramType::InteractiveHtml),
        Err(StimError::InvalidArgument(_))
    ));

    // Test Diagram::write_to_file (using project tmp dir)
    let tmp_path = "/home/tarr/stim-rs/tmp/test_circuit_convert_matchgraph.svg";
    let _ = std::fs::create_dir_all("/home/tarr/stim-rs/tmp");
    svg.write_to_file(tmp_path).expect("write diagram to file");
    let written = std::fs::read_to_string(tmp_path).expect("read diagram back");
    assert_eq!(written, expected_svg);
    let _ = std::fs::remove_file(tmp_path);
    Ok(())
}

#[test]
fn diagram_type_and_coord_filter_parsing() -> Result<(), StimError> {
    assert_eq!(
        DiagramType::from_str("timeline-text")?,
        DiagramType::TimelineText
    );
    assert_eq!(DiagramType::from_str("timeline")?, DiagramType::TimelineSvg);
    assert_eq!(
        DiagramType::from_str("detector-slice-text")?,
        DiagramType::DetsliceText
    );
    assert_eq!(
        DiagramType::from_str("time+detector-slice-svg")?,
        DiagramType::DetsliceWithOpsSvg
    );
    assert_eq!(
        DiagramType::from_str("match-graph-svg-html")?,
        DiagramType::MatchgraphSvgHtml
    );
    assert_eq!(
        DiagramType::from_str("interactive")?,
        DiagramType::InteractiveHtml
    );
    assert_eq!(
        DiagramType::from_str("interactive-html")?,
        DiagramType::InteractiveHtml
    );
    assert!(DiagramType::from_str("not-a-diagram-type").is_err());

    assert_eq!(CoordFilter::from_str("D5")?, CoordFilter::detector(5));
    assert_eq!(CoordFilter::from_str("L2")?, CoordFilter::observable(2));
    assert_eq!(
        CoordFilter::from_str("1.5, 2")?,
        CoordFilter::coordinates(vec![1.5, 2.0])
    );
    assert_eq!(CoordFilter::from_str("")?, CoordFilter::all_detectors());
    assert!(CoordFilter::from_str("abc").is_err());
    Ok(())
}
