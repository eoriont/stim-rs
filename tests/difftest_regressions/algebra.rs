use stim_rs::*;

#[test]
fn clifford_string_set_slice_empty_with_non_1q_clifford_gate() -> Result<(), StimError> {
    // Python stim:
    //   cs = stim.CliffordString("Y,H_NXY,H,H_NXZ,H_XZ")
    //   cs[5:-5:3] = stim.gate_data("M")
    //   str(cs) == "Y,H_NXY,H,H_NXZ,H"
    let mut cs = CliffordString::from_text("Y,H_NXY,H,H_NXZ,H_XZ")?;
    cs.set_slice(Some(5), Some(-5), Some(3), gate_data("M")?)?;
    assert_eq!(cs.to_string(), "Y,H_NXY,H,H_NXZ,H");

    // Python stim:
    //   cs = stim.CliffordString("H,S")
    //   cs[2:2] = stim.gate_data("M")  # -> "H,S"
    //   cs[2:2] = "CX"                 # -> "H,S"
    let mut cs2 = CliffordString::from_text("H,S")?;
    cs2.set_slice(Some(2), Some(2), None, gate_data("M")?)?;
    assert_eq!(cs2.to_string(), "H,S");
    cs2.set_slice(Some(2), Some(2), None, "CX")?;
    assert_eq!(cs2.to_string(), "H,S");

    // Python stim still errors for unknown gate names and multi-qubit Tableaus on empty slices:
    //   cs[2:2] = "NOPE"                                # -> ValueError/KeyError: Gate not found: 'NOPE'
    //   cs[2:2] = stim.Tableau.from_named_gate("CNOT")  # -> ValueError
    assert!(cs2.set_slice(Some(2), Some(2), None, "NOPE").is_err());
    let cnot = Tableau::from_named_gate("CNOT")?;
    assert!(cs2.set_slice(Some(2), Some(2), None, &cnot).is_err());

    // Non-empty slice still rejects non-1q-Clifford gates:
    assert!(cs2
        .set_slice(Some(0), Some(1), None, gate_data("M")?)
        .is_err());
    assert!(cs2.set_slice(Some(0), Some(1), None, "CX").is_err());
    Ok(())
}

#[test]
fn pauli_string_from_pauli_groups_empty_index_list_with_out_of_range_key() -> Result<(), StimError>
{
    // Python stim:
    //   str(stim.PauliString({4: []})) == "+"
    //   stim.PauliString({4: [0]})     # raises ValueError
    assert_eq!(
        PauliString::from_pauli_groups([(4u8, Vec::<usize>::new())])?.to_string(),
        "+"
    );
    assert!(PauliString::from_pauli_groups([(4u8, vec![0])]).is_err());
    Ok(())
}
