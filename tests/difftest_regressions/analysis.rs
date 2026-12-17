use stim_rs::*;

#[test]
fn heralded_erase_explain_flipped_measurement_is_none_while_str_preserves_record_index(
) -> Result<(), StimError> {
    // Reference from python stim:
    //   c = stim.Circuit("R 0 1\nTICK\nHERALDED_ERASE(0.1) 0\nTICK\nM 0 1\nDETECTOR rec[-3]\nDETECTOR rec[-2]\nOBSERVABLE_INCLUDE(0) rec[-2]")
    //   e = c.explain_detector_error_model_errors()
    //   # len(e) == 2, every loc.flipped_measurement is None, while str(err) prints measurement_record_index: 0
    let c = Circuit::from_text(
        "
        R 0 1
        TICK
        HERALDED_ERASE(0.1) 0
        TICK
        M 0 1
        DETECTOR rec[-3]
        DETECTOR rec[-2]
        OBSERVABLE_INCLUDE(0) rec[-2]
        ",
    )?;
    let explained = c.explain_detector_error_model_errors(None, false)?;
    assert_eq!(explained.len(), 2);
    for err in &explained {
        for loc in err.circuit_error_locations() {
            assert_eq!(loc.flipped_measurement(), None);
        }
    }
    assert_eq!(
        explained[0].to_string(),
        "\
ExplainedError {
    dem_error_terms: D0
    CircuitErrorLocation {
        flipped_measurement.measurement_record_index: 0
        Circuit location stack trace:
            (after 1 TICKs)
            at instruction #3 (HERALDED_ERASE) in the circuit
            at target #1 of the instruction
            resolving to HERALDED_ERASE(0.1) 0
    }
    CircuitErrorLocation {
        flipped_pauli_product: Z0
        flipped_measurement.measurement_record_index: 0
        Circuit location stack trace:
            (after 1 TICKs)
            at instruction #3 (HERALDED_ERASE) in the circuit
            at target #1 of the instruction
            resolving to HERALDED_ERASE(0.1) 0
    }
}"
    );
    assert_eq!(
        explained[1].to_string(),
        "\
ExplainedError {
    dem_error_terms: D0 D1 L0
    CircuitErrorLocation {
        flipped_pauli_product: X0
        flipped_measurement.measurement_record_index: 0
        Circuit location stack trace:
            (after 1 TICKs)
            at instruction #3 (HERALDED_ERASE) in the circuit
            at target #1 of the instruction
            resolving to HERALDED_ERASE(0.1) 0
    }
    CircuitErrorLocation {
        flipped_pauli_product: Y0
        flipped_measurement.measurement_record_index: 0
        Circuit location stack trace:
            (after 1 TICKs)
            at instruction #3 (HERALDED_ERASE) in the circuit
            at target #1 of the instruction
            resolving to HERALDED_ERASE(0.1) 0
    }
}"
    );
    Ok(())
}

#[test]
fn heralded_pauli_channel_shortest_graphlike_flipped_measurement_is_none() -> Result<(), StimError>
{
    // Reference from python stim:
    //   c = stim.Circuit("R 0\nTICK\nHERALDED_PAULI_CHANNEL_1(0.01, 0.02, 0.03, 0.04) 0\nM 0\nOBSERVABLE_INCLUDE(0) rec[-1]")
    //   e = c.shortest_graphlike_error()
    //   # len(e) == 1, loc[0].flipped_measurement is None, loc[1].flipped_measurement is None
    let c = Circuit::from_text(
        "
        R 0
        TICK
        HERALDED_PAULI_CHANNEL_1(0.01, 0.02, 0.03, 0.04) 0
        M 0
        OBSERVABLE_INCLUDE(0) rec[-1]
        ",
    )?;
    let errs = c.shortest_graphlike_error(true, false)?;
    assert_eq!(errs.len(), 1);
    for loc in errs[0].circuit_error_locations() {
        assert_eq!(loc.flipped_measurement(), None);
    }
    assert_eq!(
        errs[0].to_string(),
        "\
ExplainedError {
    dem_error_terms: L0
    CircuitErrorLocation {
        flipped_pauli_product: X0
        flipped_measurement.measurement_record_index: 0
        Circuit location stack trace:
            (after 1 TICKs)
            at instruction #3 (HERALDED_PAULI_CHANNEL_1) in the circuit
            at target #1 of the instruction
            resolving to HERALDED_PAULI_CHANNEL_1(0.01, 0.02, 0.03, 0.04) 0
    }
    CircuitErrorLocation {
        flipped_pauli_product: Y0
        flipped_measurement.measurement_record_index: 0
        Circuit location stack trace:
            (after 1 TICKs)
            at instruction #3 (HERALDED_PAULI_CHANNEL_1) in the circuit
            at target #1 of the instruction
            resolving to HERALDED_PAULI_CHANNEL_1(0.01, 0.02, 0.03, 0.04) 0
    }
}"
    );
    Ok(())
}

#[test]
fn constructed_error_location_with_empty_observable_returns_none_flipped_measurement(
) -> Result<(), StimError> {
    // Reference from python stim:
    //   loc = stim.CircuitErrorLocation(
    //       tick_offset=2,
    //       flipped_pauli_product=[],
    //       flipped_measurement=stim.FlippedMeasurement(record_index=7, observable=[]),
    //       instruction_targets=stim.CircuitTargetsInsideInstruction(
    //           gate="HERALDED_ERASE", args=[0.1], target_range_start=0, target_range_end=1,
    //           targets_in_range=[stim.GateTargetWithCoords(0, [])]),
    //       stack_frames=[stim.CircuitErrorLocationStackFrame(
    //           instruction_offset=1, iteration_index=0, instruction_repetitions_arg=0)],
    //   )
    //   # loc.flipped_measurement is None
    //   # str(loc) includes "flipped_measurement.measurement_record_index: 7"
    let loc = CircuitErrorLocation::new(
        2,
        vec![],
        Some(FlippedMeasurement::new(Some(7), vec![])),
        CircuitTargetsInsideInstruction::new(
            "HERALDED_ERASE",
            "",
            vec![0.1],
            0,
            1,
            vec![GateTargetWithCoords::new(GateTarget::qubit(0)?, vec![])],
        )?,
        vec![CircuitErrorLocationStackFrame::new(1, 0, 0)],
        "",
    );
    assert_eq!(loc.flipped_measurement(), None);
    assert_eq!(
        loc.to_string(),
        "\
CircuitErrorLocation {
    flipped_measurement.measurement_record_index: 7
    Circuit location stack trace:
        (after 2 TICKs)
        at instruction #2 (HERALDED_ERASE) in the circuit
        at target #1 of the instruction
        resolving to HERALDED_ERASE(0.1) 0
}"
    );
    Ok(())
}
