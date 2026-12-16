use std::collections::HashSet;
use std::str::FromStr;
use stim_rs::*;

// ======================== GateData tests ========================

#[test]
fn gate_data_eq_and_lookup() -> Result<(), StimError> {
    assert_eq!(gate_data("H")?, GateData::new("H")?);
    assert_eq!(gate_data("H")?, gate_data("h")?);
    assert_eq!(gate_data("H")?, gate_data("H_XZ")?);
    assert_eq!(gate_data("cnot")?, gate_data("CX")?);
    assert_eq!(GateData::from_str("cnot")?, gate_data("ZCX")?);
    assert_ne!(gate_data("H")?, GateData::new("X_ERROR")?);
    assert_ne!(gate_data("X")?, GateData::new("H")?);

    // Invalid names rejected
    assert!(GateData::new("").is_err());
    assert!(GateData::new("NOT_A_GATE").is_err());
    assert!(GateData::new("UNKNOWN_GATE").is_err());
    assert!(GateData::new(" H").is_err());
    Ok(())
}

#[test]
fn gate_data_all_counts_and_keys() {
    let all = all_gate_data();
    assert_eq!(all, GateData::all());
    assert_eq!(all.len(), 81);
    assert_eq!(all["CX"].name(), "CX");
    assert_eq!(all["CX"].aliases(), vec!["CNOT", "CX", "ZCX"]);
    assert!(all["X"].is_unitary());
    assert!(!all.contains_key("CNOT"));
    assert!(all["MX"].produces_measurements());

    // Exact counts verified against official Python stim v1.16
    assert_eq!(all.values().filter(|g| g.is_unitary()).count(), 48);
    assert_eq!(
        all.values()
            .filter(|g| g.is_unitary() && g.is_single_qubit_gate())
            .count(),
        24
    );
    assert_eq!(
        all.values()
            .filter(|g| g.is_unitary() && g.is_two_qubit_gate())
            .count(),
        22
    );
    assert_eq!(all.values().filter(|g| g.is_noisy_gate()).count(), 23);
    assert_eq!(all.values().filter(|g| g.is_reset()).count(), 6);
    assert_eq!(
        all.values().filter(|g| g.produces_measurements()).count(),
        13
    );
    assert_eq!(all.values().filter(|g| g.is_symmetric_gate()).count(), 60);
    assert_eq!(
        all.values()
            .filter(|g| g.takes_measurement_record_targets())
            .count(),
        7
    );
    assert_eq!(all.values().filter(|g| g.takes_pauli_targets()).count(), 6);
}

#[test]
fn gate_data_properties() -> Result<(), StimError> {
    assert_eq!(gate_data("H")?.name(), "H");
    assert_eq!(gate_data("cnot")?.name(), "CX");
    assert_eq!(gate_data("H")?.aliases(), vec!["H", "H_XZ"]);
    assert_eq!(gate_data("CX")?.aliases(), vec!["CNOT", "CX", "ZCX"]);

    // num_parens_arguments_range
    assert_eq!(gate_data("H")?.num_parens_arguments_range(), 0..1);
    assert_eq!(gate_data("R")?.num_parens_arguments_range(), 0..1);
    assert_eq!(gate_data("M")?.num_parens_arguments_range(), 0..2);
    assert_eq!(gate_data("X_ERROR")?.num_parens_arguments_range(), 1..2);
    assert_eq!(
        gate_data("PAULI_CHANNEL_1")?.num_parens_arguments_range(),
        3..4
    );
    assert_eq!(
        gate_data("PAULI_CHANNEL_2")?.num_parens_arguments_range(),
        15..16
    );
    assert_eq!(gate_data("DETECTOR")?.num_parens_arguments_range(), 0..256);
    assert_eq!(
        gate_data("OBSERVABLE_INCLUDE")?.num_parens_arguments_range(),
        1..2
    );

    // is_unitary
    assert!(gate_data("H")?.is_unitary());
    assert!(gate_data("CX")?.is_unitary());
    assert!(gate_data("SPP")?.is_unitary());
    assert!(!gate_data("R")?.is_unitary());
    assert!(!gate_data("M")?.is_unitary());
    assert!(!gate_data("MXX")?.is_unitary());
    assert!(!gate_data("X_ERROR")?.is_unitary());
    assert!(!gate_data("CORRELATED_ERROR")?.is_unitary());
    assert!(!gate_data("MPP")?.is_unitary());
    assert!(!gate_data("DETECTOR")?.is_unitary());

    // is_reset
    assert!(gate_data("R")?.is_reset());
    assert!(gate_data("RX")?.is_reset());
    assert!(gate_data("MR")?.is_reset());
    assert!(!gate_data("M")?.is_reset());
    assert!(!gate_data("MXX")?.is_reset());
    assert!(!gate_data("MPP")?.is_reset());
    assert!(!gate_data("H")?.is_reset());
    assert!(!gate_data("CX")?.is_reset());
    assert!(!gate_data("HERALDED_ERASE")?.is_reset());
    assert!(!gate_data("DEPOLARIZE2")?.is_reset());
    assert!(!gate_data("X_ERROR")?.is_reset());
    assert!(!gate_data("CORRELATED_ERROR")?.is_reset());
    assert!(!gate_data("DETECTOR")?.is_reset());

    // is_single_qubit_gate
    assert!(gate_data("H")?.is_single_qubit_gate());
    assert!(gate_data("R")?.is_single_qubit_gate());
    assert!(gate_data("M")?.is_single_qubit_gate());
    assert!(gate_data("X_ERROR")?.is_single_qubit_gate());
    assert!(!gate_data("CX")?.is_single_qubit_gate());
    assert!(!gate_data("MXX")?.is_single_qubit_gate());
    assert!(!gate_data("CORRELATED_ERROR")?.is_single_qubit_gate());
    assert!(!gate_data("MPP")?.is_single_qubit_gate());
    assert!(!gate_data("DETECTOR")?.is_single_qubit_gate());
    assert!(!gate_data("TICK")?.is_single_qubit_gate());
    assert!(!gate_data("REPEAT")?.is_single_qubit_gate());

    // is_two_qubit_gate
    assert!(gate_data("CX")?.is_two_qubit_gate());
    assert!(gate_data("MXX")?.is_two_qubit_gate());
    assert!(!gate_data("H")?.is_two_qubit_gate());
    assert!(!gate_data("R")?.is_two_qubit_gate());
    assert!(!gate_data("M")?.is_two_qubit_gate());
    assert!(!gate_data("X_ERROR")?.is_two_qubit_gate());
    assert!(!gate_data("CORRELATED_ERROR")?.is_two_qubit_gate());
    assert!(!gate_data("MPP")?.is_two_qubit_gate());
    assert!(!gate_data("DETECTOR")?.is_two_qubit_gate());

    // is_noisy_gate
    assert!(gate_data("M")?.is_noisy_gate());
    assert!(gate_data("MXX")?.is_noisy_gate());
    assert!(gate_data("X_ERROR")?.is_noisy_gate());
    assert!(gate_data("CORRELATED_ERROR")?.is_noisy_gate());
    assert!(gate_data("MPP")?.is_noisy_gate());
    assert!(!gate_data("H")?.is_noisy_gate());
    assert!(!gate_data("CX")?.is_noisy_gate());
    assert!(!gate_data("R")?.is_noisy_gate());
    assert!(!gate_data("DETECTOR")?.is_noisy_gate());

    // produces_measurements
    assert!(gate_data("M")?.produces_measurements());
    assert!(gate_data("MR")?.produces_measurements());
    assert!(gate_data("MRY")?.produces_measurements());
    assert!(gate_data("MXX")?.produces_measurements());
    assert!(gate_data("MPP")?.produces_measurements());
    assert!(gate_data("HERALDED_ERASE")?.produces_measurements());
    assert!(!gate_data("H")?.produces_measurements());
    assert!(!gate_data("CX")?.produces_measurements());
    assert!(!gate_data("R")?.produces_measurements());
    assert!(!gate_data("X_ERROR")?.produces_measurements());
    assert!(!gate_data("CORRELATED_ERROR")?.produces_measurements());
    assert!(!gate_data("DETECTOR")?.produces_measurements());

    // takes_pauli_targets
    assert!(gate_data("CORRELATED_ERROR")?.takes_pauli_targets());
    assert!(gate_data("MPP")?.takes_pauli_targets());
    assert!(!gate_data("H")?.takes_pauli_targets());
    assert!(!gate_data("CX")?.takes_pauli_targets());
    assert!(!gate_data("R")?.takes_pauli_targets());
    assert!(!gate_data("M")?.takes_pauli_targets());
    assert!(!gate_data("MRY")?.takes_pauli_targets());
    assert!(!gate_data("MXX")?.takes_pauli_targets());
    assert!(!gate_data("X_ERROR")?.takes_pauli_targets());
    assert!(!gate_data("DETECTOR")?.takes_pauli_targets());

    // takes_measurement_record_targets
    assert!(gate_data("CX")?.takes_measurement_record_targets());
    assert!(gate_data("DETECTOR")?.takes_measurement_record_targets());
    assert!(!gate_data("H")?.takes_measurement_record_targets());
    assert!(!gate_data("SWAP")?.takes_measurement_record_targets());
    assert!(!gate_data("R")?.takes_measurement_record_targets());
    assert!(!gate_data("M")?.takes_measurement_record_targets());
    assert!(!gate_data("MRY")?.takes_measurement_record_targets());
    assert!(!gate_data("MXX")?.takes_measurement_record_targets());
    assert!(!gate_data("X_ERROR")?.takes_measurement_record_targets());
    assert!(!gate_data("CORRELATED_ERROR")?.takes_measurement_record_targets());
    assert!(!gate_data("MPP")?.takes_measurement_record_targets());

    // is_symmetric_gate
    assert!(gate_data("SWAP")?.is_symmetric_gate());
    assert!(gate_data("H")?.is_symmetric_gate());
    assert!(gate_data("CZ")?.is_symmetric_gate());
    assert!(gate_data("ISWAP")?.is_symmetric_gate());
    assert!(gate_data("MXX")?.is_symmetric_gate());
    assert!(gate_data("MYY")?.is_symmetric_gate());
    assert!(gate_data("DEPOLARIZE2")?.is_symmetric_gate());
    assert!(gate_data("R")?.is_symmetric_gate());
    assert!(gate_data("X_ERROR")?.is_symmetric_gate());
    assert!(!gate_data("CX")?.is_symmetric_gate());
    assert!(!gate_data("CXSWAP")?.is_symmetric_gate());
    assert!(!gate_data("PAULI_CHANNEL_2")?.is_symmetric_gate());
    assert!(!gate_data("CORRELATED_ERROR")?.is_symmetric_gate());
    assert!(!gate_data("MPP")?.is_symmetric_gate());
    assert!(!gate_data("DETECTOR")?.is_symmetric_gate());
    assert!(!gate_data("TICK")?.is_symmetric_gate());
    Ok(())
}

#[test]
fn gate_data_inverses_and_unitary_matrices() -> Result<(), StimError> {
    for v in all_gate_data().values() {
        assert_eq!(v.is_unitary(), v.inverse().is_some());
        if let Some(matrix) = v.unitary_matrix() {
            assert!(v.is_unitary());
            let inv = v.inverse().unwrap();
            assert_eq!(inv, v.generalized_inverse());
            let inv_matrix = inv.unitary_matrix().unwrap();
            let n = matrix.len();
            assert_eq!(inv_matrix.len(), n);
            for r in 0..n {
                for c in 0..n {
                    let (re, im) = matrix[c][r];
                    let (ire, iim) = inv_matrix[r][c];
                    assert!(
                        (re - ire).abs() < 1e-6 && (-im - iim).abs() < 1e-6,
                        "adjoint mismatch for {} vs {} at ({r},{c}): ({re},{im}) vs ({ire},{iim})",
                        v.name(),
                        inv.name()
                    );
                }
            }
            // Tableau * inv.tableau == identity
            let t = v.tableau().unwrap();
            let t_inv = inv.tableau().unwrap();
            assert_eq!(t.then(&t_inv)?, Tableau::new(t.len())?);
        }
    }

    assert_eq!(gate_data("H")?.inverse(), Some(gate_data("H")?));
    assert_eq!(gate_data("CX")?.inverse(), Some(gate_data("CX")?));
    assert_eq!(gate_data("S")?.inverse(), Some(gate_data("S_DAG")?));
    assert_eq!(gate_data("CXSWAP")?.inverse(), Some(gate_data("SWAPCX")?));
    assert_eq!(gate_data("SPP")?.inverse(), Some(gate_data("SPP_DAG")?));
    assert_eq!(gate_data("M")?.inverse(), None);
    assert_eq!(gate_data("R")?.inverse(), None);
    assert_eq!(gate_data("X_ERROR")?.inverse(), None);
    assert_eq!(gate_data("DETECTOR")?.inverse(), None);
    assert_eq!(gate_data("TICK")?.inverse(), None);

    // SPP/SPP_DAG are variable-qubit unitary gates: no fixed 1q/2q tableau or unitary_matrix
    assert!(gate_data("SPP")?.tableau().is_none());
    assert!(gate_data("SPP")?.unitary_matrix().is_none());
    assert!(gate_data("SPP_DAG")?.tableau().is_none());
    assert!(gate_data("SPP_DAG")?.unitary_matrix().is_none());

    assert_eq!(gate_data("H")?.generalized_inverse(), gate_data("H")?);
    assert_eq!(gate_data("S")?.generalized_inverse(), gate_data("S_DAG")?);
    assert_eq!(
        gate_data("CXSWAP")?.generalized_inverse(),
        gate_data("SWAPCX")?
    );
    assert_eq!(
        gate_data("X_ERROR")?.generalized_inverse(),
        gate_data("X_ERROR")?
    );
    assert_eq!(gate_data("M")?.generalized_inverse(), gate_data("M")?);
    assert_eq!(gate_data("MX")?.generalized_inverse(), gate_data("MX")?);
    assert_eq!(gate_data("MRY")?.generalized_inverse(), gate_data("MRY")?);
    assert_eq!(gate_data("R")?.generalized_inverse(), gate_data("M")?);
    assert_eq!(gate_data("MR")?.generalized_inverse(), gate_data("MR")?);
    assert_eq!(gate_data("MPP")?.generalized_inverse(), gate_data("MPP")?);
    assert_eq!(
        gate_data("ELSE_CORRELATED_ERROR")?.generalized_inverse(),
        gate_data("ELSE_CORRELATED_ERROR")?
    );
    assert_eq!(
        gate_data("DETECTOR")?.generalized_inverse(),
        gate_data("DETECTOR")?
    );
    assert_eq!(gate_data("TICK")?.generalized_inverse(), gate_data("TICK")?);

    // Specific unitary matrices matching Python
    assert_eq!(gate_data("M")?.unitary_matrix(), None);
    assert_eq!(
        gate_data("X")?.unitary_matrix().unwrap(),
        vec![vec![(0.0, 0.0), (1.0, 0.0)], vec![(1.0, 0.0), (0.0, 0.0)]]
    );
    assert_eq!(
        gate_data("ISWAP")?.unitary_matrix().unwrap(),
        vec![
            vec![(1.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0)],
            vec![(0.0, 0.0), (0.0, 0.0), (0.0, 1.0), (0.0, 0.0)],
            vec![(0.0, 0.0), (0.0, 1.0), (0.0, 0.0), (0.0, 0.0)],
            vec![(0.0, 0.0), (0.0, 0.0), (0.0, 0.0), (1.0, 0.0)],
        ]
    );
    Ok(())
}

#[test]
fn gate_data_flows_and_hadamard_conjugated() -> Result<(), StimError> {
    assert_eq!(
        gate_data("H")?.flows(),
        Some(vec!["X -> Z".parse()?, "Z -> X".parse()?])
    );
    assert_eq!(
        gate_data("ISWAP")?.flows(),
        Some(vec![
            "X_ -> ZY".parse()?,
            "Z_ -> _Z".parse()?,
            "_X -> YZ".parse()?,
            "_Z -> Z_".parse()?,
        ])
    );
    assert_eq!(
        gate_data("MXX")?.flows(),
        Some(vec![
            "X_ -> X_".parse()?,
            "_X -> _X".parse()?,
            "ZZ -> ZZ".parse()?,
            "XX -> rec[-1]".parse()?,
        ])
    );
    assert!(gate_data("TICK")?.flows().is_none());
    assert!(gate_data("X_ERROR")?.flows().is_none());
    assert!(gate_data("MPP")?.flows().is_some());

    // hadamard_conjugated
    assert_eq!(
        gate_data("X")?.hadamard_conjugated(false),
        Some(gate_data("Z")?)
    );
    assert_eq!(
        gate_data("CX")?.hadamard_conjugated(false),
        Some(gate_data("XCZ")?)
    );
    assert_eq!(
        gate_data("XCZ")?.hadamard_conjugated(false),
        Some(gate_data("CX")?)
    );
    assert_eq!(gate_data("RY")?.hadamard_conjugated(false), None);
    assert_eq!(
        gate_data("RY")?.hadamard_conjugated(true),
        Some(gate_data("RY")?)
    );
    assert_eq!(gate_data("ISWAP")?.hadamard_conjugated(true), None);
    assert_eq!(gate_data("CZSWAP")?.hadamard_conjugated(true), None);
    assert_eq!(
        gate_data("SWAP")?.hadamard_conjugated(false),
        Some(gate_data("SWAP")?)
    );
    assert_eq!(
        gate_data("CXSWAP")?.hadamard_conjugated(false),
        Some(gate_data("SWAPCX")?)
    );
    assert_eq!(
        gate_data("MXX")?.hadamard_conjugated(false),
        Some(gate_data("MZZ")?)
    );
    assert_eq!(
        gate_data("MYY")?.hadamard_conjugated(false),
        Some(gate_data("MYY")?)
    );
    assert_eq!(
        gate_data("DEPOLARIZE1")?.hadamard_conjugated(false),
        Some(gate_data("DEPOLARIZE1")?)
    );
    assert_eq!(
        gate_data("X_ERROR")?.hadamard_conjugated(false),
        Some(gate_data("Z_ERROR")?)
    );
    assert_eq!(
        gate_data("Y_ERROR")?.hadamard_conjugated(false),
        Some(gate_data("Y_ERROR")?)
    );
    assert_eq!(
        gate_data("Z_ERROR")?.hadamard_conjugated(false),
        Some(gate_data("X_ERROR")?)
    );
    assert_eq!(
        gate_data("I_ERROR")?.hadamard_conjugated(false),
        Some(gate_data("I_ERROR")?)
    );
    assert_eq!(
        gate_data("II_ERROR")?.hadamard_conjugated(false),
        Some(gate_data("II_ERROR")?)
    );
    assert_eq!(
        gate_data("H_XY")?.hadamard_conjugated(false),
        Some(gate_data("H_NYZ")?)
    );
    assert_eq!(
        gate_data("TICK")?.hadamard_conjugated(false),
        Some(gate_data("TICK")?)
    );
    assert_eq!(
        gate_data("DETECTOR")?.hadamard_conjugated(true),
        Some(gate_data("DETECTOR")?)
    );
    Ok(())
}

#[test]
fn gate_data_display_and_debug() -> Result<(), StimError> {
    let h = gate_data("H")?;
    assert_eq!(format!("{h:?}"), "GateData(\"H\")");
    let h_str = h.to_string();
    assert!(h_str.contains(".name = \"H\""));
    assert!(h_str.contains(".is_unitary = true"));
    assert!(h_str.contains(".tableau = "));
    assert!(h_str.contains(".unitary_matrix = "));

    let mxx = gate_data("MXX")?;
    let mxx_str = mxx.to_string();
    assert!(mxx_str.contains(".name = \"MXX\""));
    assert!(mxx_str.contains(".is_unitary = false"));
    assert!(!mxx_str.contains(".tableau = "));

    // Ensure Display works without panicking on EVERY gate (including SPP / SPP_DAG).
    for g in all_gate_data().values() {
        assert!(!g.to_string().is_empty());
        assert!(!format!("{g:?}").is_empty());
    }
    Ok(())
}

// ======================== GateTarget & target_* tests ========================

#[test]
fn gate_target_init_equality_and_hash() -> Result<(), StimError> {
    assert_eq!(GateTarget::new(5)?, GateTarget::qubit(5)?);
    assert_ne!(GateTarget::new(4)?, GateTarget::new(5)?);
    assert_ne!(GateTarget::new(target_x(5, false)?)?, GateTarget::new(5)?);
    assert_eq!(GateTarget::new(5)?, GateTarget::new(GateTarget::new(5)?)?);

    // String parsing
    assert_eq!(GateTarget::new("5")?, GateTarget::qubit(5)?);
    assert_eq!(GateTarget::new("!5")?, target_inv(5)?);
    assert_eq!(GateTarget::new("X7")?, target_x(7, false)?);
    assert_eq!(GateTarget::new("x7")?, target_x(7, false)?);
    assert_eq!(GateTarget::new("!Y7")?, target_y(7, true)?);
    assert_eq!(GateTarget::new("!y7")?, target_y(7, true)?);
    assert_eq!(GateTarget::new("!Z7")?, target_z(7, true)?);
    assert_eq!(GateTarget::new("rec[-3]")?, target_rec(-3)?);
    assert_eq!(GateTarget::new("sweep[4]")?, target_sweep_bit(4)?);
    assert_eq!(GateTarget::new("*")?, target_combiner());

    // Error cases
    for bad in [
        "",
        " ",
        "X",
        "X 1",
        "5 ",
        " 5",
        "rec[0]",
        "rec[-16777216]",
        "sweep[16777216]",
        "!",
        "!rec[-1]",
        "!sweep[0]",
        "!*",
    ] {
        assert!(
            GateTarget::from_str(bad).is_err(),
            "expected error parsing GateTarget({bad:?})"
        );
    }

    // Hashability
    let a = GateTarget::new(5)?;
    let b = GateTarget::new(6)?;
    let c = GateTarget::new(5)?;
    let mut set = HashSet::new();
    set.insert(a);
    set.insert(b);
    set.insert(c);
    assert_eq!(set.len(), 2);
    Ok(())
}

#[test]
fn gate_target_properties_all_variants() -> Result<(), StimError> {
    let g = GateTarget::new(5)?;
    assert_eq!(g.value(), 5);
    assert_eq!(g.qubit_value(), Some(5));
    assert_eq!(g.pauli_type(), 'I');
    assert!(g.is_qubit_target());
    assert!(!g.is_x_target());
    assert!(!g.is_y_target());
    assert!(!g.is_z_target());
    assert!(!g.is_inverted_result_target());
    assert!(!g.is_measurement_record_target());
    assert!(!g.is_sweep_bit_target());
    assert!(!g.is_combiner());

    let g = target_rec(-4)?;
    assert_eq!(g.value(), -4);
    assert_eq!(g.qubit_value(), None);
    assert_eq!(g.pauli_type(), 'I');
    assert!(!g.is_qubit_target());
    assert!(!g.is_x_target());
    assert!(!g.is_y_target());
    assert!(!g.is_z_target());
    assert!(!g.is_inverted_result_target());
    assert!(g.is_measurement_record_target());
    assert!(!g.is_sweep_bit_target());
    assert!(!g.is_combiner());

    let g = target_x(3, false)?;
    assert_eq!(g.value(), 3);
    assert_eq!(g.qubit_value(), Some(3));
    assert_eq!(g.pauli_type(), 'X');
    assert!(!g.is_qubit_target());
    assert!(g.is_x_target());
    assert!(!g.is_y_target());
    assert!(!g.is_z_target());
    assert!(!g.is_inverted_result_target());
    assert!(!g.is_measurement_record_target());
    assert!(!g.is_sweep_bit_target());
    assert!(!g.is_combiner());

    let g = target_y(3, false)?;
    assert_eq!(g.value(), 3);
    assert_eq!(g.qubit_value(), Some(3));
    assert_eq!(g.pauli_type(), 'Y');
    assert!(!g.is_qubit_target());
    assert!(!g.is_x_target());
    assert!(g.is_y_target());
    assert!(!g.is_z_target());
    assert!(!g.is_inverted_result_target());
    assert!(!g.is_measurement_record_target());
    assert!(!g.is_sweep_bit_target());
    assert!(!g.is_combiner());

    let g = target_z(3, false)?;
    assert_eq!(g.value(), 3);
    assert_eq!(g.qubit_value(), Some(3));
    assert_eq!(g.pauli_type(), 'Z');
    assert!(!g.is_qubit_target());
    assert!(!g.is_x_target());
    assert!(!g.is_y_target());
    assert!(g.is_z_target());
    assert!(!g.is_inverted_result_target());
    assert!(!g.is_measurement_record_target());
    assert!(!g.is_sweep_bit_target());
    assert!(!g.is_combiner());

    let g = target_z(3, true)?;
    assert_eq!(g.value(), 3);
    assert_eq!(g.qubit_value(), Some(3));
    assert_eq!(g.pauli_type(), 'Z');
    assert!(!g.is_qubit_target());
    assert!(!g.is_x_target());
    assert!(!g.is_y_target());
    assert!(g.is_z_target());
    assert!(g.is_inverted_result_target());
    assert!(!g.is_measurement_record_target());
    assert!(!g.is_sweep_bit_target());
    assert!(!g.is_combiner());

    let g = target_inv(3)?;
    assert_eq!(g.value(), 3);
    assert_eq!(g.qubit_value(), Some(3));
    assert_eq!(g.pauli_type(), 'I');
    assert!(g.is_qubit_target());
    assert!(!g.is_x_target());
    assert!(!g.is_y_target());
    assert!(!g.is_z_target());
    assert!(g.is_inverted_result_target());
    assert!(!g.is_measurement_record_target());
    assert!(!g.is_sweep_bit_target());
    assert!(!g.is_combiner());

    let g = target_sweep_bit(9)?;
    assert_eq!(g.value(), 9);
    assert_eq!(g.qubit_value(), None);
    assert_eq!(g.pauli_type(), 'I');
    assert!(!g.is_qubit_target());
    assert!(!g.is_x_target());
    assert!(!g.is_y_target());
    assert!(!g.is_z_target());
    assert!(!g.is_inverted_result_target());
    assert!(!g.is_measurement_record_target());
    assert!(g.is_sweep_bit_target());
    assert!(!g.is_combiner());

    let g = target_combiner();
    assert_eq!(g.qubit_value(), None);
    assert_eq!(g.pauli_type(), 'I');
    assert!(!g.is_qubit_target());
    assert!(!g.is_x_target());
    assert!(!g.is_y_target());
    assert!(!g.is_z_target());
    assert!(!g.is_inverted_result_target());
    assert!(!g.is_measurement_record_target());
    assert!(!g.is_sweep_bit_target());
    assert!(g.is_combiner());

    // Display round-trip and Debug formatting
    for t in [
        GateTarget::new(5)?,
        target_rec(-5)?,
        target_x(5, false)?,
        target_x(5, true)?,
        target_y(5, false)?,
        target_y(5, true)?,
        target_z(5, false)?,
        target_z(5, true)?,
        target_inv(5)?,
        target_sweep_bit(5)?,
        target_combiner(),
    ] {
        let s = t.to_string();
        assert_eq!(GateTarget::from_str(&s)?, t);
        assert!(!format!("{t:?}").is_empty());
    }
    Ok(())
}

#[test]
fn target_methods_accept_gate_targets() -> Result<(), StimError> {
    assert_eq!(target_inv(GateTarget::new(5)?)?, target_inv(5)?);
    assert_eq!(target_inv(target_inv(5)?)?, GateTarget::new(5)?);
    assert_eq!(target_inv(target_x(5, false)?)?, target_x(5, true)?);
    assert_eq!(target_inv(target_y(5, false)?)?, target_y(5, true)?);
    assert_eq!(target_inv(target_z(5, false)?)?, target_z(5, true)?);

    assert_eq!(target_x(GateTarget::new(5)?, false)?, target_x(5, false)?);
    assert_eq!(
        target_x(target_inv(GateTarget::new(5)?)?, false)?,
        target_x(5, true)?
    );
    assert_eq!(target_x(GateTarget::new(5)?, true)?, target_x(5, true)?);
    assert_eq!(
        target_x(target_inv(GateTarget::new(5)?)?, true)?,
        target_x(5, false)?
    );

    assert_eq!(target_y(GateTarget::new(5)?, false)?, target_y(5, false)?);
    assert_eq!(
        target_y(target_inv(GateTarget::new(5)?)?, false)?,
        target_y(5, true)?
    );
    assert_eq!(target_y(GateTarget::new(5)?, true)?, target_y(5, true)?);
    assert_eq!(
        target_y(target_inv(GateTarget::new(5)?)?, true)?,
        target_y(5, false)?
    );

    assert_eq!(target_z(GateTarget::new(5)?, false)?, target_z(5, false)?);
    assert_eq!(
        target_z(target_inv(GateTarget::new(5)?)?, false)?,
        target_z(5, true)?
    );
    assert_eq!(target_z(GateTarget::new(5)?, true)?, target_z(5, true)?);
    assert_eq!(
        target_z(target_inv(GateTarget::new(5)?)?, true)?,
        target_z(5, false)?
    );

    // Error cases
    assert!(target_inv(target_sweep_bit(4)?).is_err());
    assert!(target_inv(target_rec(-4)?).is_err());
    assert!(target_inv(target_combiner()).is_err());
    assert!(target_x(target_sweep_bit(4)?, false).is_err());
    assert!(target_y(target_sweep_bit(4)?, false).is_err());
    assert!(target_z(target_sweep_bit(4)?, false).is_err());
    assert!(target_x(target_y(4, false)?, false).is_err());
    assert!(target_rec(0).is_err());
    assert!(target_rec(1).is_err());
    assert!(target_rec(-(1 << 24)).is_err());
    assert!(target_sweep_bit(1 << 24).is_err());
    assert!(target_x(1 << 24, false).is_err());
    Ok(())
}

#[test]
fn target_pauli_cases() -> Result<(), StimError> {
    assert_eq!(target_pauli(2, "I", false)?, GateTarget::qubit(2)?);
    assert_eq!(target_pauli(2, "X", false)?, target_x(2, false)?);
    assert_eq!(target_pauli(2, "Y", false)?, target_y(2, false)?);
    assert_eq!(target_pauli(2, "Z", false)?, target_z(2, false)?);
    assert_eq!(target_pauli(5, "x", false)?, target_x(5, false)?);
    assert_eq!(target_pauli(2, "y", false)?, target_y(2, false)?);
    assert_eq!(target_pauli(2, "z", false)?, target_z(2, false)?);
    assert_eq!(target_pauli(2, 'I', false)?, GateTarget::qubit(2)?);
    assert_eq!(target_pauli(2, 'X', true)?, target_x(2, true)?);
    assert_eq!(target_pauli(2, 0, false)?, GateTarget::qubit(2)?);
    assert_eq!(target_pauli(2, 1, false)?, target_x(2, false)?);
    assert_eq!(target_pauli(2, 2, false)?, target_y(2, false)?);
    assert_eq!(target_pauli(2, 3, false)?, target_z(2, false)?);
    assert_eq!(target_pauli(2, 3, true)?, target_z(2, true)?);

    assert!(target_pauli(1 << 31, "X", false).is_err());
    assert!(target_pauli(5, "F", false).is_err());
    assert!(target_pauli(5, "i", false).is_err());
    assert!(target_pauli(5, 257, false).is_err());
    assert!(target_pauli(5, -1, false).is_err());
    Ok(())
}

#[test]
fn target_combined_paulis_cases() -> Result<(), StimError> {
    assert_eq!(
        target_combined_paulis(&PauliString::from_str("XYZ")?, false)?,
        vec![
            target_x(0, false)?,
            target_combiner(),
            target_y(1, false)?,
            target_combiner(),
            target_z(2, false)?,
        ]
    );
    assert_eq!(
        target_combined_paulis(&PauliString::from_str("X")?, true)?,
        vec![target_x(0, true)?]
    );
    assert_eq!(
        target_combined_paulis(&PauliString::from_str("-XY_Z")?, false)?,
        vec![
            target_x(0, true)?,
            target_combiner(),
            target_y(1, false)?,
            target_combiner(),
            target_z(3, false)?,
        ]
    );
    assert_eq!(
        target_combined_paulis(&PauliString::from_str("-XY_Z")?, true)?,
        vec![
            target_x(0, false)?,
            target_combiner(),
            target_y(1, false)?,
            target_combiner(),
            target_z(3, false)?,
        ]
    );

    assert_eq!(
        target_combined_paulis([target_x(5, false)?, target_z(9, false)?], false)?,
        vec![target_x(5, false)?, target_combiner(), target_z(9, false)?]
    );
    assert_eq!(
        target_combined_paulis([target_x(5, true)?, target_z(9, false)?], false)?,
        vec![target_x(5, true)?, target_combiner(), target_z(9, false)?]
    );
    assert_eq!(
        target_combined_paulis([target_x(5, false)?, target_z(9, true)?], false)?,
        vec![target_x(5, true)?, target_combiner(), target_z(9, false)?]
    );
    assert_eq!(
        target_combined_paulis([target_x(5, false)?, target_z(9, false)?], true)?,
        vec![target_x(5, true)?, target_combiner(), target_z(9, false)?]
    );
    assert_eq!(
        target_combined_paulis([target_y(4, false)?], false)?,
        vec![target_y(4, false)?]
    );

    // Error cases
    assert!(target_combined_paulis([target_rec(-2)?], false).is_err());
    assert!(target_combined_paulis([GateTarget::qubit(0)?], false).is_err());
    assert!(target_combined_paulis(&[] as &[GateTarget], false).is_err());
    assert!(target_combined_paulis(&PauliString::new(0)?, false).is_err());
    assert!(target_combined_paulis(&PauliString::new(10)?, false).is_err());
    assert!(target_combined_paulis(&PauliString::from_str("iX")?, false).is_err());
    Ok(())
}
