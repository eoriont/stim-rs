use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::PathBuf;
use stim_rs::*;

fn q(i: u32) -> GateTarget {
    GateTarget::qubit(i).unwrap()
}

// ============================================================================
// CircuitInstruction tests (ported from circuit_instruction_pybind_test.py & stim.pyi)
// ============================================================================

#[test]
fn circuit_instruction_init_and_equality() -> Result<(), StimError> {
    let i = CircuitInstruction::new("X_ERROR", &[q(5)], &[0.5], "")?;
    assert_eq!(i.name(), "X_ERROR");
    assert_eq!(i.tag(), "");
    assert_eq!(i.targets_copy(), vec![q(5)]);
    assert_eq!(i.targets(), &[q(5)]);
    assert_eq!(i.gate_args_copy(), vec![0.5]);
    assert_eq!(i.gate_args(), &[0.5]);

    assert_eq!(i, CircuitInstruction::new("X_ERROR", &[q(5)], &[0.5], "")?);
    assert_ne!(i, CircuitInstruction::new("Z_ERROR", &[q(5)], &[0.5], "")?);
    assert_ne!(
        i,
        CircuitInstruction::new("X_ERROR", &[q(5), q(6)], &[0.5], "")?
    );
    assert_ne!(i, CircuitInstruction::new("X_ERROR", &[q(5)], &[0.25], "")?);
    assert_ne!(
        i,
        CircuitInstruction::new("X_ERROR", &[q(5)], &[0.5], "tag")?
    );

    // Gate alias normalization ("CNOT" -> "CX")
    let cnot = CircuitInstruction::new("CNOT", &[q(0), q(1)], &[], "")?;
    assert_eq!(cnot.name(), "CX");
    assert_eq!(cnot, CircuitInstruction::new("CX", &[q(0), q(1)], &[], "")?);
    assert_eq!(cnot.to_string(), "CX 0 1");
    Ok(())
}

#[test]
fn circuit_instruction_str_and_tags() -> Result<(), StimError> {
    let inst = CircuitInstruction::new("X_ERROR", &[q(5)], &[0.5], "")?;
    assert_eq!(inst.to_string(), "X_ERROR(0.5) 5");
    assert!(!format!("{inst:?}").is_empty());

    let tagged = CircuitInstruction::new("I", &[q(2)], &[], "100ns")?;
    assert_eq!(tagged.tag(), "100ns");
    assert_eq!(tagged.to_string(), "I[100ns] 2");

    // Tag escaping roundtrip (\n, \r, \, ])
    let escaped = CircuitInstruction::new("H", &[q(0)], &[], "a]b\\c\nd\re")?;
    let text = escaped.to_string();
    assert_eq!(text, r"H[a\Cb\Bc\nd\re] 0");
    let reparsed: CircuitInstruction = text.parse()?;
    assert_eq!(reparsed, escaped);
    assert_eq!(reparsed.tag(), "a]b\\c\nd\re");
    Ok(())
}

#[test]
fn circuit_instruction_num_measurements() -> Result<(), StimError> {
    assert_eq!(
        CircuitInstruction::new("H", &[q(0)], &[], "")?.num_measurements(),
        0
    );
    assert_eq!(
        CircuitInstruction::new("X", &[q(1), q(2), q(3)], &[], "")?.num_measurements(),
        0
    );
    assert_eq!(
        CircuitInstruction::new("M", &[q(0)], &[], "")?.num_measurements(),
        1
    );
    assert_eq!(
        CircuitInstruction::new("M", &[q(2), q(3), q(5), q(7), q(11)], &[], "")?.num_measurements(),
        5
    );
    assert_eq!(
        CircuitInstruction::new("MXX", &[q(1), q(2)], &[], "")?.num_measurements(),
        1
    );
    assert_eq!(
        CircuitInstruction::new("MXX", &[q(0), q(1), q(4), q(5), q(11), q(13)], &[], "")?
            .num_measurements(),
        3
    );
    assert_eq!(
        CircuitInstruction::new("MPAD", &[q(0), q(1), q(0)], &[], "")?.num_measurements(),
        3
    );
    assert_eq!(
        CircuitInstruction::from_text("MPP X0*X1 X0*Z1*Y2")?.num_measurements(),
        2
    );
    assert_eq!(
        CircuitInstruction::new("HERALDED_ERASE", &[q(0)], &[0.25], "")?.num_measurements(),
        1
    );
    Ok(())
}

#[test]
fn circuit_instruction_target_groups() -> Result<(), StimError> {
    assert_eq!(
        CircuitInstruction::new("MPAD", &[q(0), q(1), q(0)], &[], "")?.target_groups(),
        vec![vec![q(0)], vec![q(1)], vec![q(0)]]
    );
    assert_eq!(
        CircuitInstruction::new("H", &[], &[], "")?.target_groups(),
        Vec::<Vec<GateTarget>>::new()
    );
    assert_eq!(
        CircuitInstruction::new("H", &[q(1)], &[], "")?.target_groups(),
        vec![vec![q(1)]]
    );
    assert_eq!(
        CircuitInstruction::new("H", &[q(2), q(3)], &[], "")?.target_groups(),
        vec![vec![q(2)], vec![q(3)]]
    );
    assert_eq!(
        CircuitInstruction::new("CX", &[], &[], "")?.target_groups(),
        Vec::<Vec<GateTarget>>::new()
    );
    assert_eq!(
        CircuitInstruction::new("CX", &[q(0), q(1)], &[], "")?.target_groups(),
        vec![vec![q(0), q(1)]]
    );
    assert_eq!(
        CircuitInstruction::new("CX", &[q(2), q(3), q(5), q(7)], &[], "")?.target_groups(),
        vec![vec![q(2), q(3)], vec![q(5), q(7)]]
    );
    assert_eq!(
        CircuitInstruction::new("DETECTOR", &[], &[], "")?.target_groups(),
        Vec::<Vec<GateTarget>>::new()
    );
    assert_eq!(
        CircuitInstruction::from_text("DETECTOR rec[-1] rec[-2]")?.target_groups(),
        vec![vec![GateTarget::rec(-1)?], vec![GateTarget::rec(-2)?]]
    );
    assert_eq!(
        CircuitInstruction::new("CORRELATED_ERROR", &[], &[0.001], "")?.target_groups(),
        Vec::<Vec<GateTarget>>::new()
    );
    assert_eq!(
        CircuitInstruction::from_text("CORRELATED_ERROR(0.1) X0 Y1")?.target_groups(),
        vec![vec![GateTarget::x(0)?, GateTarget::y(1)?]]
    );
    assert_eq!(
        CircuitInstruction::new("MPP", &[], &[], "")?.target_groups(),
        Vec::<Vec<GateTarget>>::new()
    );
    assert_eq!(
        CircuitInstruction::from_text("MPP X0*Y1*Z2 X5*X6")?.target_groups(),
        vec![
            vec![GateTarget::x(0)?, GateTarget::y(1)?, GateTarget::z(2)?],
            vec![GateTarget::x(5)?, GateTarget::x(6)?],
        ]
    );
    assert_eq!(
        CircuitInstruction::new("MPAD", &[], &[], "")?.target_groups(),
        Vec::<Vec<GateTarget>>::new()
    );
    assert_eq!(
        CircuitInstruction::new("QUBIT_COORDS", &[q(1), q(2)], &[], "")?.target_groups(),
        vec![vec![q(1)], vec![q(2)]]
    );
    assert_eq!(
        CircuitInstruction::new("TICK", &[], &[], "")?.target_groups(),
        Vec::<Vec<GateTarget>>::new()
    );
    Ok(())
}

#[test]
fn circuit_instruction_validation_and_from_str() -> Result<(), StimError> {
    assert_eq!(
        CircuitInstruction::new("CX", &[q(0), q(1)], &[], "")?,
        "CX 0 1".parse::<CircuitInstruction>()?
    );
    let parsed = CircuitInstruction::from_text("CX rec[-1] 5  # comment")?;
    assert_eq!(parsed.name(), "CX");
    assert_eq!(parsed.targets_copy(), vec![GateTarget::rec(-1)?, q(5)]);

    // Eager validation errors
    assert!(CircuitInstruction::new("CX", &[q(0), q(1), q(2)], &[], "").is_err());
    assert!(CircuitInstruction::new("NOT_A_GATE", &[q(0)], &[], "").is_err());
    assert!(CircuitInstruction::new("REPEAT", &[], &[], "").is_err());
    assert!(CircuitInstruction::new("X_ERROR", &[q(0)], &[1.5], "").is_err());
    assert!(CircuitInstruction::new("X_ERROR", &[q(0)], &[f64::NAN], "").is_err());
    assert!(CircuitInstruction::new("OBSERVABLE_INCLUDE", &[], &[f64::INFINITY], "").is_err());
    assert!(CircuitInstruction::new("OBSERVABLE_INCLUDE", &[], &[-1.0], "").is_err());
    assert!(CircuitInstruction::new("OBSERVABLE_INCLUDE", &[], &[f64::NAN], "").is_err());

    // from_str error cases
    assert!(CircuitInstruction::from_text("").is_err());
    assert!(CircuitInstruction::from_text("REPEAT 5 {\n H 0\n X 1\n}").is_err());
    assert!(CircuitInstruction::from_text("H 0\nX 1").is_err());
    Ok(())
}

#[test]
fn circuit_instruction_targets_from_pauli_string() -> Result<(), StimError> {
    let ps1: PauliString = "X1*Y2*Z3".parse()?;
    let ps2: PauliString = "Z5".parse()?;
    let mut targets = CircuitInstruction::targets_from_pauli_string(&ps1)?;
    targets.push(GateTarget::y(4)?);
    targets.extend(CircuitInstruction::targets_from_pauli_string(&ps2)?);
    let mut c = Circuit::new();
    c.append("MPP", &targets, &[], "")?;
    assert_eq!(c, Circuit::from_text("MPP X1*Y2*Z3 Y4 Z5")?);

    let ps3: PauliString = "X1*X2".parse()?;
    let t3 = CircuitInstruction::targets_from_pauli_string(&ps3)?;
    c.append("MPP", &t3, &[], "")?;
    assert_eq!(c, Circuit::from_text("MPP X1*Y2*Z3 Y4 Z5 X1*X2")?);

    // Empty / identity PauliString must error
    let empty: PauliString = "".parse()?;
    assert!(CircuitInstruction::targets_from_pauli_string(&empty).is_err());
    let id: PauliString = "___".parse()?;
    assert!(CircuitInstruction::targets_from_pauli_string(&id).is_err());
    Ok(())
}

// ============================================================================
// CircuitRepeatBlock tests (ported from circuit_repeat_block_test.py & stim.pyi)
// ============================================================================

#[test]
fn circuit_repeat_block_init_equality_and_properties() -> Result<(), StimError> {
    let r = CircuitRepeatBlock::new(500, Circuit::from_text("X 0")?, "")?;
    assert_eq!(r.repeat_count(), 500);
    assert_eq!(r.name(), "REPEAT");
    assert_eq!(r.tag(), "");
    assert_eq!(r.body_copy(), Circuit::from_text("X 0")?);
    assert_eq!(r.body(), &Circuit::from_text("X 0")?);
    assert_eq!(r.num_measurements(), 0);

    assert_eq!(
        r,
        CircuitRepeatBlock::new(500, Circuit::from_text("X 0")?, "")?
    );
    assert_ne!(r, CircuitRepeatBlock::new(500, Circuit::new(), "")?);
    assert_ne!(
        r,
        CircuitRepeatBlock::new(101, Circuit::from_text("X 0")?, "")?
    );
    assert_ne!(
        r,
        CircuitRepeatBlock::new(500, Circuit::from_text("X 0")?, "tag")?
    );

    assert!(CircuitRepeatBlock::new(0, Circuit::new(), "").is_err());

    let meas_block = CircuitRepeatBlock::new(25, Circuit::from_text("M 0 1")?, "mtag")?;
    assert_eq!(meas_block.num_measurements(), 50);
    assert_eq!(meas_block.tag(), "mtag");
    assert_eq!(meas_block.to_string(), "REPEAT[mtag] 25 {\n    M 0 1\n}");
    assert!(!format!("{meas_block:?}").is_empty());

    // Duck-typing .name() across CircuitItem
    let c = Circuit::from_text("H 0\nREPEAT 5 {\n CX 1 2\n}\nS 1")?;
    let names: Vec<String> = c.iter().map(|e| e.name().to_string()).collect();
    assert_eq!(names, vec!["H", "REPEAT", "S"]);
    Ok(())
}

// ============================================================================
// Circuit tests (ported from circuit_pybind_test.py & stim.pyi)
// ============================================================================

#[test]
fn circuit_counts_and_stats() -> Result<(), StimError> {
    let empty = Circuit::new();
    assert_eq!(empty.len(), 0);
    assert!(empty.is_empty());
    assert_eq!(empty.num_qubits(), 0);
    assert_eq!(empty.num_measurements(), 0);
    assert_eq!(empty.num_detectors(), 0);
    assert_eq!(empty.num_observables(), 0);
    assert_eq!(empty.num_sweep_bits(), 0);
    assert_eq!(empty.num_ticks(), 0);
    assert_eq!(empty.to_string(), "");

    let c = Circuit::from_text("M 0\nREPEAT 100 {\n M 0 1\n}")?;
    assert_eq!(c.num_measurements(), 201);

    // Large nested repeat detector count
    let det_c = Circuit::from_text(
        "DETECTOR\nREPEAT 1000000 {\n REPEAT 1000000 {\n M 0\n DETECTOR rec[-1]\n }\n}",
    )?;
    assert_eq!(det_c.num_detectors(), 1_000_000_000_001);

    // Observables
    assert_eq!(
        Circuit::from_text("OBSERVABLE_INCLUDE(0)")?.num_observables(),
        1
    );
    assert_eq!(
        Circuit::from_text("OBSERVABLE_INCLUDE(1)")?.num_observables(),
        2
    );
    let obs_c = Circuit::from_text(
        "M 0\nOBSERVABLE_INCLUDE(2)\nREPEAT 1000000 {\n REPEAT 1000000 {\n M 0\n OBSERVABLE_INCLUDE(3) rec[-1]\n }\n OBSERVABLE_INCLUDE(4)\n}",
    )?;
    assert_eq!(obs_c.num_observables(), 5);

    // Qubits
    assert_eq!(Circuit::from_text("X 0\nM 0 1")?.num_qubits(), 2);
    assert_eq!(Circuit::from_text("X 0\nM 0 1\nH 100")?.num_qubits(), 101);

    // Sweep bits
    assert_eq!(Circuit::from_text("CX sweep[2] 0")?.num_sweep_bits(), 3);
    assert_eq!(
        Circuit::from_text("CZ sweep[5] 0\nCX sweep[2] 0")?.num_sweep_bits(),
        6
    );

    // Ticks
    assert_eq!(Circuit::from_text("TICK")?.num_ticks(), 1);
    let tick_c =
        Circuit::from_text("TICK\nREPEAT 100 {\n TICK\n TICK\n REPEAT 10 {\n TICK\n }\n}")?;
    assert_eq!(tick_c.num_ticks(), 1201);
    assert_eq!(
        Circuit::from_text("H 0\nTICK\nCX 0 1\nTICK")?.num_ticks(),
        2
    );
    Ok(())
}

#[test]
fn circuit_indexing_iteration_and_slicing() -> Result<(), StimError> {
    let empty = Circuit::new();
    assert_eq!(empty.len(), 0);
    assert!(empty.get(0).is_none());
    assert_eq!(empty.iter().collect::<Vec<_>>(), vec![]);
    assert_eq!(empty.slice(None, None, Some(-1))?, Circuit::new());

    let c = Circuit::from_text("X 5 6\nREPEAT[rtag] 1000 {\n H 5\n}\nM[mtag] !0")?;
    assert_eq!(c.len(), 3);
    assert!(c.get(3).is_none());

    let items: Vec<CircuitItem> = c.iter().collect();
    assert_eq!(
        items,
        vec![
            CircuitItem::Instruction(CircuitInstruction::new("X", &[q(5), q(6)], &[], "")?),
            CircuitItem::RepeatBlock(CircuitRepeatBlock::new(
                1000,
                Circuit::from_text("H 5")?,
                "rtag",
            )?),
            CircuitItem::Instruction(CircuitInstruction::from_text("M[mtag] !0")?),
        ]
    );
    assert_eq!(c.get(0), Some(items[0].clone()));
    assert_eq!(c.get(1), Some(items[1].clone()));
    assert_eq!(c.get(2), Some(items[2].clone()));

    // DoubleEndedIterator & owning IntoIterator
    let rev_items: Vec<CircuitItem> = c.iter().rev().collect();
    assert_eq!(
        rev_items,
        vec![items[2].clone(), items[1].clone(), items[0].clone()]
    );
    let owned_items: Vec<CircuitItem> = c.clone().into_iter().collect();
    assert_eq!(owned_items, items);

    // Slicing
    let sc = Circuit::from_text("H 0\nREPEAT 5 {\n X 1\n}\nY 2\nZ 3")?;
    assert_eq!(sc.slice(None, None, None)?, sc);
    assert_eq!(
        sc.slice(Some(1), Some(-1), None)?,
        Circuit::from_text("REPEAT 5 {\n X 1\n}\nY 2")?
    );
    assert_eq!(
        sc.slice(None, None, Some(2))?,
        Circuit::from_text("H 0\nY 2")?
    );
    assert_eq!(
        sc.slice(Some(1), None, Some(2))?,
        Circuit::from_text("REPEAT 5 {\n X 1\n}\nZ 3")?
    );
    let rev_c = Circuit::from_text("X 1\nY 2\nZ 3")?;
    assert_eq!(
        rev_c.slice(None, None, Some(-1))?,
        Circuit::from_text("Z 3\nY 2\nX 1")?
    );
    // Out-of-bounds slices clamp cleanly like Python
    assert_eq!(rev_c.slice(Some(10), Some(20), None)?, Circuit::new());
    assert_eq!(rev_c.slice(Some(-100), Some(100), None)?, rev_c);
    assert_eq!(
        rev_c.slice(Some(2), Some(0), Some(-1))?,
        Circuit::from_text("Z 3\nY 2")?
    );
    // Zero step errors
    assert!(rev_c.slice(None, None, Some(0)).is_err());

    // Slice preserves tags
    let tagged = Circuit::from_text("H[t1] 0\nCX[t2] 1 2\nREPEAT[t3] 3 {\n M[t4](0.25) 4\n}")?;
    assert_eq!(
        tagged.slice(Some(1), Some(3), None)?,
        Circuit::from_text("CX[t2] 1 2\nREPEAT[t3] 3 {\n M[t4](0.25) 4\n}")?
    );
    Ok(())
}

#[test]
fn circuit_append_and_validation() -> Result<(), StimError> {
    let mut c = Circuit::new();

    // Validation errors
    assert!(c.append("NOT_A_GATE", &[q(0)], &[], "").is_err());
    assert!(c.append("CNOT", &[q(0)], &[], "").is_err());
    assert!(c.append("X", &[q(0)], &[0.5], "").is_err());
    assert!(c.append("X", &[GateTarget::x(0)?], &[], "").is_err());
    assert!(c.append("TICK", &[q(1), q(2)], &[], "").is_err());
    assert!(c.append("X_ERROR", &[q(5)], &[], "").is_err());
    assert!(c.append("OBSERVABLE_INCLUDE", &[], &[], "").is_err());
    assert!(c
        .append("OBSERVABLE_INCLUDE", &[], &[f64::INFINITY], "")
        .is_err());
    assert!(c.append("REPEAT", &[], &[], "").is_err());
    assert!(c.is_empty());

    c.append("X", &[q(0)], &[], "")?;
    c.append("X", &[q(1), q(2)], &[], "")?;
    c.append("X", &[q(3)], &[], "")?;
    c.append("CNOT", &[q(0), q(1)], &[], "")?;
    c.append_instruction(&CircuitInstruction::from_text("M 0 !1")?)?;
    c.append("X_ERROR", &[q(0)], &[0.25], "")?;
    c.append(
        "CORRELATED_ERROR",
        &[GateTarget::x(0)?, GateTarget::y(1)?],
        &[0.5],
        "",
    )?;
    c.append("DETECTOR", &[GateTarget::rec(-1)?], &[], "")?;
    c.append(
        "OBSERVABLE_INCLUDE",
        &[GateTarget::rec(-1)?, GateTarget::rec(-2)?],
        &[5.0],
        "",
    )?;
    assert_eq!(
        c.to_string(),
        "X 0 1 2 3\nCX 0 1\nM 0 !1\nX_ERROR(0.25) 0\nE(0.5) X0 Y1\nDETECTOR rec[-1]\nOBSERVABLE_INCLUDE(5) rec[-1] rec[-2]"
    );

    // Tags and tag fusion behavior
    let mut tc = Circuit::new();
    tc.append("H", &[q(0)], &[], "test1")?;
    tc.append("H", &[q(0)], &[], "test1")?;
    tc.append("H", &[q(0)], &[], "test2")?;
    tc.append("H", &[q(0)], &[], "test1")?;
    assert_eq!(tc.len(), 3);
    assert_eq!(tc.get(0).unwrap().tag(), "test1");
    assert_eq!(tc.get(1).unwrap().tag(), "test2");
    assert_eq!(tc.get(2).unwrap().tag(), "test1");

    // append_repeat_block, append_item, append_from_stim_program_text
    let mut c2 = Circuit::new();
    c2.append_from_stim_program_text("H[test] 0\nCX[test2] 1 2")?;
    let rb = CircuitRepeatBlock::new(3, Circuit::from_text("M[test4](0.25) 4")?, "test3")?;
    c2.append_repeat_block(&rb)?;
    assert_eq!(
        c2,
        Circuit::from_text("H[test] 0\nCX[test2] 1 2\nREPEAT[test3] 3 {\n M[test4](0.25) 4\n}")?
    );

    let mut c3 = Circuit::new();
    for item in &c2 {
        c3.append_item(&item)?;
    }
    assert_eq!(c3, c2);
    Ok(())
}

#[test]
fn circuit_arithmetic_add_and_mul() -> Result<(), StimError> {
    let c1 = Circuit::from_text("X 1 2")?;
    let c2 = Circuit::from_text("Y 3\nM 4")?;
    assert_eq!((&c1 + &c2).to_string(), "X 1 2\nY 3\nM 4");
    assert_eq!((&c2 + &c2).to_string(), "Y 3\nM 4\nY 3\nM 4");

    let mut acc = c1.clone();
    acc += &c2;
    assert_eq!(acc.to_string(), "X 1 2\nY 3\nM 4");
    let copy_acc = acc.clone();
    acc += copy_acc;
    assert_eq!(acc.to_string(), "X 1 2\nY 3\nM 4\nX 1 2\nY 3\nM 4");

    // Multiplication & reversed multiplication
    let expected2 = "REPEAT 2 {\n    Y 3\n    M 4\n}";
    assert_eq!((&c2 * 2).to_string(), expected2);
    assert_eq!((2 * &c2).to_string(), expected2);
    assert_eq!(
        ((&c2 * 2) * 3).to_string(),
        "REPEAT 6 {\n    Y 3\n    M 4\n}"
    );
    assert_eq!((&c2 * 1), c2);
    let zero = 0u64;
    assert_eq!(&c2 * zero, Circuit::new());
    assert_eq!(zero * &c2, Circuit::new());

    let mut m = c2.clone();
    m *= 3;
    assert_eq!(m.to_string(), "REPEAT 3 {\n    Y 3\n    M 4\n}");
    m *= 1;
    assert_eq!(m.to_string(), "REPEAT 3 {\n    Y 3\n    M 4\n}");
    m *= 0;
    assert_eq!(m, Circuit::new());

    // Overflow in fused repetition count returns Err via repeated/repeat_in_place
    let mut big = Circuit::new();
    big.append_repeat_block(&CircuitRepeatBlock::new(
        u64::MAX / 2,
        Circuit::from_text("H 0")?,
        "",
    )?)?;
    assert!(big.repeated(3).is_err());
    assert!(big.repeat_in_place(3).is_err());

    // Tags preserved across add & mul
    let t1 = Circuit::from_text("H[test] 0\nCX[test2] 1 2")?;
    assert_eq!(
        &t1 * 2,
        Circuit::from_text("REPEAT 2 {\n H[test] 0\n CX[test2] 1 2\n}")?
    );
    Ok(())
}

#[test]
fn circuit_insert_and_pop() -> Result<(), StimError> {
    let mut c = Circuit::new();
    assert!(c.insert(1, CircuitInstruction::from_text("H 1")?).is_err());
    assert!(c.insert(-1, CircuitInstruction::from_text("H 1")?).is_err());

    c.insert(0, CircuitInstruction::from_text("H 1")?)?;
    assert_eq!(c, Circuit::from_text("H 1")?);
    assert!(c.insert(2, CircuitInstruction::from_text("S 2")?).is_err());
    assert!(c.insert(-2, CircuitInstruction::from_text("S 2")?).is_err());

    c.insert(0, CircuitInstruction::from_text("S 2 3")?)?;
    assert_eq!(c, Circuit::from_text("S 2 3\nH 1")?);

    c.insert(-1, Circuit::from_text("H 5\nM 2")?)?;
    assert_eq!(c, Circuit::from_text("S 2 3\nH 5\nM 2\nH 1")?);

    c.insert(2, Circuit::from_text("REPEAT 100 {\n M 3\n}")?)?;
    assert_eq!(
        c,
        Circuit::from_text("S 2 3\nH 5\nREPEAT 100 {\n M 3\n}\nM 2\nH 1")?
    );

    // Insert a tagged CircuitRepeatBlock (verifies tag is safely copied into tag_buf)
    {
        let owned_tag = String::from("inserted_tag_value");
        let rb = CircuitRepeatBlock::new(7, Circuit::from_text("M 3")?, &owned_tag)?;
        c.insert(2, rb)?;
    }
    assert_eq!(c.get(2).unwrap().tag(), "inserted_tag_value");
    assert_eq!(
        c,
        Circuit::from_text(
            "S 2 3\nH 5\nREPEAT[inserted_tag_value] 7 {\n M 3\n}\nREPEAT 100 {\n M 3\n}\nM 2\nH 1"
        )?
    );

    // Boundary fusion on insert
    let mut f = Circuit::from_text("H 0\nS 1\nX 2")?;
    f.insert(1, CircuitInstruction::from_text("Y 3 4 5")?)?;
    f.insert(-1, Circuit::from_text("S 999\nCX 0 1\nCZ 2 3")?)?;
    assert_eq!(
        f,
        Circuit::from_text("H 0\nY 3 4 5\nS 1 999\nCX 0 1\nCZ 2 3\nX 2")?
    );

    // Pop tests
    assert!(Circuit::new().pop(None).is_err());
    assert!(Circuit::new().pop(Some(-1)).is_err());
    assert!(Circuit::new().pop(Some(0)).is_err());

    let mut p = Circuit::from_text("H 0")?;
    assert!(p.pop(Some(1)).is_err());
    assert!(p.pop(Some(-2)).is_err());
    assert_eq!(
        p.pop(Some(0))?,
        CircuitItem::Instruction(CircuitInstruction::from_text("H 0")?)
    );
    assert!(p.is_empty());

    let mut p2 = Circuit::from_text("H 0\nS 1\nX 2\nY 3")?;
    assert_eq!(
        p2.pop(None)?,
        CircuitItem::Instruction(CircuitInstruction::from_text("Y 3")?)
    );
    assert_eq!(
        p2.pop(Some(1))?,
        CircuitItem::Instruction(CircuitInstruction::from_text("S 1")?)
    );
    assert_eq!(p2, Circuit::from_text("H 0\nX 2")?);
    assert_eq!(
        p2.pop(Some(-2))?,
        CircuitItem::Instruction(CircuitInstruction::from_text("H 0")?)
    );
    assert_eq!(p2, Circuit::from_text("X 2")?);
    Ok(())
}

#[test]
fn circuit_clear_copy_approx_equals() -> Result<(), StimError> {
    let mut c = Circuit::from_text("H[test] 0\nM 0")?;
    let c2 = c.copy();
    assert_eq!(c, c2);
    c.clear();
    assert_eq!(c, Circuit::new());
    assert_eq!(c2, Circuit::from_text("H[test] 0\nM 0")?);

    let base = Circuit::from_text("X_ERROR(0.099) 0 1 2\nM 0 1 2")?;
    let near = Circuit::from_text("X_ERROR(0.101) 0 1 2\nM 0 1 2")?;
    assert!(base.approx_equals(&base, 0.0));
    assert!(!base.approx_equals(&near, 0.0));
    assert!(!base.approx_equals(&near, 0.0001));
    assert!(base.approx_equals(&near, 0.01));
    assert!(!base.approx_equals(
        &Circuit::from_text("DEPOLARIZE1(0.099) 0 1 2\nMRX 0 1 2")?,
        9999.0
    ));

    // Tag differences break approx_equals
    assert!(
        !Circuit::from_text("H[test] 0")?.approx_equals(&Circuit::from_text("H[test2] 0")?, 3.0)
    );
    assert!(Circuit::from_text("H[test] 0")?.approx_equals(&Circuit::from_text("H[test] 0")?, 3.0));
    Ok(())
}

#[test]
fn circuit_transforms_decomposed_flattened_noise_tags_feedback() -> Result<(), StimError> {
    // without_noise
    assert_eq!(
        Circuit::from_text(
            "X_ERROR(0.25) 0\nCNOT 0 1\nM(0.125) 0\nREPEAT 50 {\n DEPOLARIZE1(0.25) 0 1 2\n X 0 1 2\n}"
        )?
        .without_noise(),
        Circuit::from_text("CNOT 0 1\nM 0\nREPEAT 50 {\n X 0 1 2\n}")?
    );
    assert_eq!(
        Circuit::from_text("I_ERROR 0\nI_ERROR(0.25) 1\nII_ERROR 2 3\nII_ERROR(0.125) 3 4\nH 0")?
            .without_noise(),
        Circuit::from_text("H 0")?
    );
    assert_eq!(
        Circuit::from_text("R[t1] 0\nX_ERROR[t2](0.25) 0 1\nM[t3](0.25) 0\nDETECTOR[t4] rec[-1]")?
            .without_noise(),
        Circuit::from_text("R[t1] 0\nM[t3] 0\nDETECTOR[t4] rec[-1]")?
    );

    // without_tags
    assert_eq!(
        Circuit::from_text("X[tag] 0\nM[tag2](0.125) 0\nREPEAT[rtag] 2 {\n H[htag] 0\n}")?
            .without_tags(),
        Circuit::from_text("X 0\nM(0.125) 0\nREPEAT 2 {\n H 0\n}")?
    );

    // flattened
    assert_eq!(
        Circuit::from_text(
            "SHIFT_COORDS(5, 0)\nQUBIT_COORDS(1, 2, 3) 0\nREPEAT 2 {\n MR 0 1\n DETECTOR(0, 0) rec[-2]\n DETECTOR(1, 0) rec[-1]\n SHIFT_COORDS(0, 1)\n}"
        )?
        .flattened(),
        Circuit::from_text(
            "QUBIT_COORDS(6, 2, 3) 0\nMR 0 1\nDETECTOR(5, 0) rec[-2]\nDETECTOR(6, 0) rec[-1]\nMR 0 1\nDETECTOR(5, 1) rec[-2]\nDETECTOR(6, 1) rec[-1]"
        )?
    );

    // decomposed
    assert_eq!(
        Circuit::from_text("SWAP 0 1")?.decomposed()?,
        Circuit::from_text("CX 0 1 1 0 0 1")?
    );
    assert_eq!(
        Circuit::from_text("ISWAP 0 1 2 1\nTICK\nMPP X1*Z2*Y3")?.decomposed()?,
        Circuit::from_text(
            "H 0\nCX 0 1 1 0\nH 1\nS 1 0\nH 2\nCX 2 1 1 2\nH 1\nS 1 2\nTICK\nH 1 3\nS 3\nH 3\nS 3 3\nCX 2 1 3 1\nM 1\nCX 2 1 3 1\nH 3\nS 3\nH 3\nS 3 3\nH 1"
        )?
    );
    assert_eq!(
        Circuit::from_text(
            "RX[test1] 0\nX_ERROR[test2](0.25) 0\nMPP[test3](0.25) X0*Z1\nDETECTOR[test4](1, 2) rec[-1]\nSPP[test5] Y0"
        )?
        .decomposed()?,
        Circuit::from_text(
            "R[test1] 0\nH[test1] 0\nX_ERROR[test2](0.25) 0\nH[test3] 0\nCX[test3] 1 0\nM[test3] 0\nCX[test3] 1 0\nH[test3] 0\nDETECTOR[test4](1, 2) rec[-1]\nH[test5] 0\nS[test5] 0\nH[test5] 0\nS[test5] 0 0 0\nH[test5] 0\nS[test5] 0\nH[test5] 0\nS[test5] 0 0"
        )?
    );

    // with_inlined_feedback
    assert_eq!(
        Circuit::from_text(
            "CX 0 1\nM 1\nCX rec[-1] 1\nCX 0 1\nM 1\nDETECTOR rec[-1] rec[-2]\nOBSERVABLE_INCLUDE(0) rec[-1]"
        )?
        .with_inlined_feedback()?,
        Circuit::from_text(
            "CX 0 1\nM 1\nOBSERVABLE_INCLUDE(0) rec[-1]\nCX 0 1\nM 1\nDETECTOR rec[-1]\nOBSERVABLE_INCLUDE(0) rec[-1]"
        )?
    );
    assert_eq!(
        Circuit::from_text(
            "R[test1] 0\nX_ERROR[test2](0.25) 0 1\nMR[test3] 0\nCX[test4] rec[-1] 1\nM[test5] 1\nDETECTOR[test6] rec[-1]"
        )?
        .with_inlined_feedback()?,
        Circuit::from_text(
            "R[test1] 0\nX_ERROR[test2](0.25) 0 1\nMR[test3] 0\nM[test5] 1\nDETECTOR[test6] rec[-2] rec[-1]"
        )?
    );
    Ok(())
}

#[test]
fn circuit_count_determined_measurements() -> Result<(), StimError> {
    assert_eq!(
        Circuit::from_text("R 0\nM 0")?.count_determined_measurements(false)?,
        1
    );
    assert_eq!(
        Circuit::from_text("R 0\nH 0\nM 0")?.count_determined_measurements(false)?,
        0
    );
    assert_eq!(
        Circuit::from_text("M 0")?.count_determined_measurements(false)?,
        1
    );
    assert_eq!(
        Circuit::from_text("M 0")?.count_determined_measurements(true)?,
        0
    );
    assert_eq!(
        Circuit::from_text("M 0\nM 0 1\nM 0 1 2\nM 0 1 2 3")?
            .count_determined_measurements(true)?,
        6
    );
    assert_eq!(
        Circuit::from_text("R 0 1\nMZZ 0 1\nMYY 0 1\nMXX 0 1")?
            .count_determined_measurements(false)?,
        2
    );
    let surf = Circuit::generated(
        "surface_code:rotated_memory_x",
        5,
        9,
        CircuitGeneratedOptions::default(),
    )?;
    assert_eq!(surf.count_determined_measurements(false)?, 217);
    assert_eq!(surf.num_detectors() + surf.num_observables(), 217);

    // Unhandled measurement type (MPAD) returns Err instead of aborting
    assert!(Circuit::from_text("MPAD 0")?
        .count_determined_measurements(false)
        .is_err());
    Ok(())
}

#[test]
fn circuit_coordinates() -> Result<(), StimError> {
    let det_c = Circuit::from_text(
        "M 0\nDETECTOR rec[-1]\nDETECTOR(1, 2, 3) rec[-1]\nREPEAT 3 {\n DETECTOR(42) rec[-1]\n SHIFT_COORDS(100)\n}",
    )?;
    let all = det_c.get_detector_coordinates(None)?;
    let expected: BTreeMap<u64, Vec<f64>> = BTreeMap::from([
        (0, vec![]),
        (1, vec![1.0, 2.0, 3.0]),
        (2, vec![42.0]),
        (3, vec![142.0]),
        (4, vec![242.0]),
    ]);
    assert_eq!(all, expected);

    let sub = det_c.get_detector_coordinates(Some(&[1, 4]))?;
    assert_eq!(
        sub,
        BTreeMap::from([(1, vec![1.0, 2.0, 3.0]), (4, vec![242.0])])
    );

    // Explicitly passing an empty slice must return an empty map (NOT all detectors)
    let empty_sub = det_c.get_detector_coordinates(Some(&[]))?;
    assert!(empty_sub.is_empty());

    // Out-of-range detector index errors
    assert!(det_c.get_detector_coordinates(Some(&[5])).is_err());

    let qc = Circuit::from_text(
        "QUBIT_COORDS(1, 2, 3) 0\nQUBIT_COORDS(2) 1\nSHIFT_COORDS(5)\nQUBIT_COORDS(3) 4",
    )?;
    assert_eq!(
        qc.get_final_qubit_coordinates(),
        BTreeMap::from([(0, vec![1.0, 2.0, 3.0]), (1, vec![2.0]), (4, vec![8.0]),])
    );
    Ok(())
}

#[test]
fn circuit_file_and_stream_io() -> Result<(), StimError> {
    let c = Circuit::from_text("H 5\ncnot 0 1")?;

    // Stream roundtrip
    let mut buf = Vec::new();
    c.to_writer(&mut buf)?;
    assert_eq!(String::from_utf8(buf.clone()).unwrap(), "H 5\nCX 0 1\n");
    let loaded = Circuit::from_reader(Cursor::new(buf))?;
    assert_eq!(loaded, c);

    // Empty circuit writes "\n" (matches Python stim)
    let mut empty_buf = Vec::new();
    Circuit::new().to_writer(&mut empty_buf)?;
    assert_eq!(String::from_utf8(empty_buf).unwrap(), "\n");

    // File roundtrip in workspace-allowed tmp dir
    let dir = PathBuf::from("/home/tarr/stim-rs/tmp");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("circuit_ops_test_{}.stim", std::process::id()));
    c.to_file(&path)?;
    let contents = std::fs::read_to_string(&path).unwrap();
    assert_eq!(contents, "H 5\nCX 0 1\n");
    let from_file = Circuit::from_file(&path)?;
    assert_eq!(from_file, c);
    let _ = std::fs::remove_file(&path);

    // Non-existent file returns Err
    assert!(Circuit::from_file("/home/tarr/stim-rs/tmp/does_not_exist_circuit_ops.stim").is_err());
    Ok(())
}

#[test]
fn circuit_generated_all_code_tasks() -> Result<(), StimError> {
    let noisy = CircuitGeneratedOptions {
        after_clifford_depolarization: 0.001,
        before_round_data_depolarization: 0.002,
        before_measure_flip_probability: 0.003,
        after_reset_flip_probability: 0.004,
    };

    // Exact metrics verified against official Python stim (pyref)
    let cases = [
        (
            "repetition_code:memory",
            3u32,
            4u64,
            5usize,
            11u64,
            10u64,
            1u64,
            12u64,
            11u64,
            21usize,
        ),
        (
            "surface_code:rotated_memory_x",
            3,
            3,
            26,
            33,
            24,
            1,
            21,
            25,
            56,
        ),
        (
            "surface_code:rotated_memory_z",
            3,
            3,
            26,
            33,
            24,
            1,
            21,
            25,
            56,
        ),
        (
            "surface_code:unrotated_memory_x",
            3,
            3,
            25,
            49,
            36,
            1,
            21,
            37,
            68,
        ),
        (
            "surface_code:unrotated_memory_z",
            3,
            3,
            25,
            49,
            36,
            1,
            21,
            37,
            68,
        ),
        ("color_code:memory_xyz", 3, 3, 10, 16, 9, 1, 24, 10, 52),
    ];

    for (task, d, r, exp_q, exp_m, exp_d, exp_o, exp_t, exp_det_m, exp_len) in cases {
        let c = Circuit::generated(task, d, r, noisy)?;
        assert_eq!(c.num_qubits(), exp_q, "{task} num_qubits");
        assert_eq!(c.num_measurements(), exp_m, "{task} num_measurements");
        assert_eq!(c.num_detectors(), exp_d, "{task} num_detectors");
        assert_eq!(c.num_observables(), exp_o, "{task} num_observables");
        assert_eq!(c.num_ticks(), exp_t, "{task} num_ticks");
        assert_eq!(
            c.count_determined_measurements(false)?,
            exp_det_m,
            "{task} count_determined_measurements"
        );
        assert_eq!(c.len(), exp_len, "{task} len");
    }

    // Exact text match for color_code:memory_xyz (verified against Python stim)
    let cc = Circuit::generated(
        "color_code:memory_xyz",
        3,
        2,
        CircuitGeneratedOptions::default(),
    )?;
    assert_eq!(
        cc.to_string(),
        concat!(
            "QUBIT_COORDS(0, 0) 0\n",
            "QUBIT_COORDS(1, 0) 1\n",
            "QUBIT_COORDS(2, 0) 2\n",
            "QUBIT_COORDS(3, 0) 3\n",
            "QUBIT_COORDS(0.5, 1) 4\n",
            "QUBIT_COORDS(1.5, 1) 5\n",
            "QUBIT_COORDS(2.5, 1) 6\n",
            "QUBIT_COORDS(1, 2) 7\n",
            "QUBIT_COORDS(2, 2) 8\n",
            "QUBIT_COORDS(1.5, 3) 9\n",
            "R 0 1 2 3 4 5 6 7 8 9\n",
            "REPEAT 2 {\n",
            "    TICK\n",
            "    C_XYZ 0 1 3 5 6 7 9\n",
            "    TICK\n",
            "    CX 5 4 3 2\n",
            "    TICK\n",
            "    CX 7 4 6 2\n",
            "    TICK\n",
            "    CX 1 4 6 8\n",
            "    TICK\n",
            "    CX 1 2 7 8\n",
            "    TICK\n",
            "    CX 5 2 9 8\n",
            "    TICK\n",
            "    CX 0 4 5 8\n",
            "    TICK\n",
            "    MR 2 4 8\n",
            "}\n",
            "DETECTOR(2, 0, 0) rec[-3] rec[-6]\n",
            "DETECTOR(0.5, 1, 0) rec[-2] rec[-5]\n",
            "DETECTOR(2, 2, 0) rec[-1] rec[-4]\n",
            "MY 0 1 3 5 6 7 9\n",
            "DETECTOR(2, 0, 1) rec[-3] rec[-4] rec[-5] rec[-6] rec[-10] rec[-13]\n",
            "DETECTOR(0.5, 1, 1) rec[-2] rec[-4] rec[-6] rec[-7] rec[-9] rec[-12]\n",
            "DETECTOR(2, 2, 1) rec[-1] rec[-2] rec[-3] rec[-4] rec[-8] rec[-11]\n",
            "OBSERVABLE_INCLUDE(0) rec[-5] rec[-6] rec[-7]"
        )
    );

    // Error cases (ported from test_circuit_generation_errors)
    let def = CircuitGeneratedOptions::default();
    assert!(Circuit::generated("repetition_code:UNKNOWN", 3, 1000, def).is_err());
    assert!(Circuit::generated("UNKNOWN:memory", 3, 1000, def).is_err());
    assert!(Circuit::generated("no_colon", 3, 1000, def).is_err());
    assert!(Circuit::generated("repetition_code:memory", 1, 1000, def).is_err());
    assert!(Circuit::generated(
        "repetition_code:memory",
        3,
        10,
        CircuitGeneratedOptions {
            after_clifford_depolarization: -1.0,
            ..def
        }
    )
    .is_err());
    assert!(Circuit::generated(
        "repetition_code:memory",
        3,
        10,
        CircuitGeneratedOptions {
            before_round_data_depolarization: 1.5,
            ..def
        }
    )
    .is_err());
    assert!(Circuit::generated(
        "repetition_code:memory",
        3,
        10,
        CircuitGeneratedOptions {
            after_reset_flip_probability: f64::NAN,
            ..def
        }
    )
    .is_err());
    assert!(Circuit::generated(
        "repetition_code:memory",
        3,
        10,
        CircuitGeneratedOptions {
            before_measure_flip_probability: -0.1,
            ..def
        }
    )
    .is_err());
    Ok(())
}

#[test]
fn circuit_reference_sample_and_signs() -> Result<(), StimError> {
    assert_eq!(
        Circuit::from_text("H 0\nCNOT 0 1")?.reference_sample()?,
        vec![]
    );

    let mut bell = Circuit::from_text("H 0 1\nCX 0 2 1 3\nMPP X0*X1 Y0*Y1 Z0*Z1")?;
    let s1 = bell.reference_sample()?;
    let s2 = bell.reference_sample()?;
    assert_eq!(s1, s2);
    assert_eq!(s1.iter().filter(|&&b| b).count() % 2, 1);

    let even_qs: Vec<GateTarget> = (0..100).step_by(2).map(q).collect();
    let all_qs: Vec<GateTarget> = (0..100).map(q).collect();
    bell.append("X", &even_qs, &[], "")?;
    bell.append("M", &all_qs, &[], "")?;
    let unpacked = bell.reference_sample()?;
    let packed = bell.reference_sample_bit_packed()?;
    assert_eq!(packed.len(), unpacked.len().div_ceil(8));
    for (idx, &bit) in unpacked.iter().enumerate() {
        assert_eq!((packed[idx / 8] >> (idx % 8)) & 1 != 0, bit);
    }

    // Reference detector and observable signs
    let c = Circuit::from_text(
        "X 1\nM 0 1\nDETECTOR rec[-1]\nDETECTOR rec[-2]\nOBSERVABLE_INCLUDE(3) rec[-1] rec[-2]",
    )?;
    let (det, obs) = c.reference_detector_and_observable_signs()?;
    assert_eq!(det, vec![true, false]);
    assert_eq!(obs, vec![false, false, false, true]);

    let (det_p, obs_p) = c.reference_detector_and_observable_signs_bit_packed()?;
    assert_eq!(det_p, vec![0b01]);
    assert_eq!(obs_p, vec![0b1000]);

    let signs = c.reference_signs()?;
    assert_eq!(signs.detectors, det);
    assert_eq!(signs.observables, obs);

    let surf = Circuit::generated(
        "surface_code:rotated_memory_x",
        3,
        3,
        CircuitGeneratedOptions::default(),
    )?;
    let (s_det, s_obs) = surf.reference_detector_and_observable_signs_bit_packed()?;
    assert!(s_det.iter().all(|&b| b == 0));
    assert!(s_obs.iter().all(|&b| b == 0));
    assert_eq!(s_det.len(), (surf.num_detectors() as usize).div_ceil(8));
    assert_eq!(s_obs.len(), 1);

    // Safety check: out-of-range rec[-k] in DETECTOR / OBSERVABLE_INCLUDE / CX returns Err instead of UB/segfault
    assert!(Circuit::from_text("DETECTOR rec[-1]")?
        .reference_detector_and_observable_signs()
        .is_err());
    assert!(Circuit::from_text("M 0\nDETECTOR rec[-2]")?
        .reference_detector_and_observable_signs()
        .is_err());
    assert!(Circuit::from_text("OBSERVABLE_INCLUDE(0) rec[-1]")?
        .reference_detector_and_observable_signs()
        .is_err());
    assert!(Circuit::from_text("CX rec[-1] 0")?
        .reference_sample()
        .is_err());
    Ok(())
}
