use std::collections::HashSet;
use std::str::FromStr;
use stim_rs::*;

#[test]
fn clifford_string_trivial_and_constructors() -> Result<(), StimError> {
    let p = CliffordString::new(3)?;
    assert_eq!(format!("{p:?}"), "CliffordString(\"I,I,I\")");
    assert_eq!(p.to_string(), "I,I,I");
    assert_eq!(p.len(), 3);
    assert!(!p.is_empty());
    assert_eq!(p.slice(Some(1), None, None)?, CliffordString::new(2)?);
    assert_eq!(p.get(0)?, gate_data("I")?);

    // Empty forms
    let empty = CliffordString::new(0)?;
    assert!(empty.is_empty());
    assert_eq!(empty.len(), 0);
    assert_eq!(empty.to_string(), "");
    assert_eq!(CliffordString::from_text("")?, empty);
    assert_eq!(CliffordString::from_text("   ")?, empty);

    // Whitespace, aliases, trailing comma
    let a = CliffordString::from_text("X,Y,Z,H,SQRT_X,C_XYZ,H_NXZ")?;
    let b = CliffordString::from_text("  X  ,   Y  ,  Z  , H_XZ , SQRT_X,C_XYZ,H_NXZ,   ")?;
    assert_eq!(a, b);
    assert_eq!(a.to_string(), "X,Y,Z,H,SQRT_X,C_XYZ,H_NXZ");
    assert_eq!(a.len(), 7);
    assert_ne!(a, CliffordString::from_text("Y,Y,Z,H,SQRT_X,C_XYZ,H_NXZ")?);

    // Invalid text forms
    assert!(CliffordString::from_text(",").is_err());
    assert!(CliffordString::from_text(" , ").is_err());
    assert!(CliffordString::from_text("H,,S").is_err());
    assert!(CliffordString::from_text(",H").is_err());
    assert!(CliffordString::from_text("CX").is_err());
    assert!(CliffordString::from_text("M").is_err());
    assert!(CliffordString::from_text("NOT_A_GATE").is_err());

    // From PauliString (ignores sign and imaginary sign)
    assert_eq!(
        CliffordString::from_pauli_string(&PauliString::from_str("XYZ_XYZ")?),
        CliffordString::from_text("X,Y,Z,I,X,Y,Z")?
    );
    assert_eq!(
        CliffordString::from(&PauliString::from_str("-iXYZ")?),
        CliffordString::from_text("X,Y,Z")?
    );

    // Copy / Clone
    let v = CliffordString::from_text("X,Y,H")?;
    let mut v2 = v.copy();
    assert_eq!(v, v2);
    v2 *= 3;
    assert_eq!(v.to_string(), "X,Y,H");
    assert_eq!(v2.to_string(), "X,Y,H,X,Y,H,X,Y,H");

    // From Circuit (including annotations)
    let circuit = Circuit::from_text("H 0 1 2\nS 2 3\nTICK\nS 3\nI 6")?;
    assert_eq!(
        CliffordString::from_circuit(&circuit)?,
        CliffordString::from_text("H,H,C_ZYX,Z,I,I,I")?
    );
    assert_eq!(
        CliffordString::try_from(&circuit)?,
        CliffordString::from_text("H,H,C_ZYX,Z,I,I,I")?
    );
    // Circuit with 2-qubit gate fails
    assert!(CliffordString::from_circuit(&Circuit::from_text("CX 0 1")?).is_err());
    assert!(CliffordString::from_circuit(&Circuit::from_text("M 0")?).is_err());

    // From gates (GateData, &str, 1q Tableau)
    assert_eq!(
        CliffordString::from_gates(["X", "Y", "Z", "H", "S"])?,
        CliffordString::from_text("X,Y,Z,H,S")?
    );
    assert_eq!(
        CliffordString::from_gates([gate_data("H")?, gate_data("S")?])?,
        CliffordString::from_text("H,S")?
    );
    let h_tab = gate_data("H")?.tableau().unwrap();
    let s_tab = gate_data("S")?.tableau().unwrap();
    assert_eq!(
        CliffordString::from_gates([&h_tab, &s_tab])?,
        CliffordString::from_text("H,S")?
    );
    assert!(CliffordString::from_gates([gate_data("CX")?]).is_err());
    assert!(CliffordString::from_gates([gate_data("CX")?.tableau().unwrap()]).is_err());
    Ok(())
}

#[test]
fn clifford_string_indexing_and_slicing() -> Result<(), StimError> {
    let s = CliffordString::from_text("I,X,Y,Z,H")?;
    assert_eq!(s.get(0)?, gate_data("I")?);
    assert_eq!(s.get(2)?, gate_data("Y")?);
    assert_eq!(s.get(-1)?, gate_data("H")?);
    assert_eq!(s.get(-5)?, gate_data("I")?);
    assert!(s.get(5).is_err());
    assert!(s.get(-6).is_err());
    assert!(CliffordString::new(0)?.get(0).is_err());

    assert_eq!(
        s.slice(None, Some(-1), None)?,
        CliffordString::from_text("I,X,Y,Z")?
    );
    assert_eq!(
        s.slice(None, None, Some(2))?,
        CliffordString::from_text("I,Y,H")?
    );
    assert_eq!(
        s.slice(None, None, Some(-1))?,
        CliffordString::from_text("H,Z,Y,X,I")?
    );
    assert_eq!(
        s.slice(Some(3), Some(1), Some(-1))?,
        CliffordString::from_text("Z,Y")?
    );
    assert_eq!(s.slice(Some(2), Some(2), None)?.len(), 0);
    assert!(s.slice(None, None, Some(0)).is_err());

    let p = CliffordString::from_text("X,Y,Z,H,SQRT_X,C_XYZ,H_NXZ")?;
    assert_eq!(
        p.slice(Some(1), None, Some(2))?,
        CliffordString::from_text("Y,H,C_XYZ")?
    );
    Ok(())
}

#[test]
fn clifford_string_set_and_set_slice() -> Result<(), StimError> {
    let mut c = CliffordString::new(5)?;
    c.set(1, "H")?;
    assert_eq!(c, CliffordString::from_text("I,H,I,I,I")?);

    c.set_slice(Some(2), Some(4), None, &CliffordString::from_text("X,Y")?)?;
    assert_eq!(c, CliffordString::from_text("I,H,X,Y,I")?);

    c.set_slice(
        None,
        None,
        Some(2),
        &CliffordString::from_text("S,Z,S_DAG")?,
    )?;
    assert_eq!(c, CliffordString::from_text("S,H,Z,Y,S_DAG")?);

    c.set_slice(None, None, None, "H")?;
    assert_eq!(c, CliffordString::from_text("H,H,H,H,H")?);

    c.set_slice(None, Some(-2), None, gate_data("S")?)?;
    assert_eq!(c, CliffordString::from_text("S,S,S,H,H")?);

    c.set(0, gate_data("X")?)?;
    assert_eq!(c, CliffordString::from_text("X,S,S,H,H")?);

    // Length mismatch leaves c unchanged
    assert!(c
        .set_slice(None, Some(2), None, &CliffordString::from_text("Y")?)
        .is_err());
    assert_eq!(c, CliffordString::from_text("X,S,S,H,H")?);

    c.set_slice(None, Some(2), None, &CliffordString::from_text("Y,Y")?)?;
    assert_eq!(c, CliffordString::from_text("Y,Y,S,H,H")?);

    // Tableau assignment (single index and slice broadcast)
    let h_tab = gate_data("H")?.tableau().unwrap();
    let s_tab = gate_data("S")?.tableau().unwrap();
    let cx_tab = gate_data("CX")?.tableau().unwrap();
    c.set(0, &h_tab)?;
    assert_eq!(c, CliffordString::from_text("H,Y,S,H,H")?);
    c.set_slice(None, None, None, &s_tab)?;
    assert_eq!(c, CliffordString::from_text("S,S,S,S,S")?);
    assert!(c.set(0, &cx_tab).is_err());
    assert!(c.set_slice(None, None, None, &cx_tab).is_err());

    // PauliString slice assignment
    c.set_slice(None, Some(4), None, &PauliString::from_str("_XYZ")?)?;
    assert_eq!(c, CliffordString::from_text("I,X,Y,Z,S")?);
    assert!(c
        .set_slice(None, Some(3), None, &PauliString::from_str("XY")?)
        .is_err());

    // Out-of-bounds and invalid gate errors
    assert!(c.set(5, "H").is_err());
    assert!(c.set(-6, "H").is_err());
    assert!(c.set(0, "CX").is_err());
    assert!(c.set(0, gate_data("M")?).is_err());
    assert!(c.set_slice(None, None, Some(0), "H").is_err());
    Ok(())
}

#[test]
fn clifford_string_arithmetic_and_powers() -> Result<(), StimError> {
    // Pairwise multiplication (* and *=) with length padding
    let mut a = CliffordString::from_text("Z,H,S,C_XYZ")?;
    let b = CliffordString::from_text("S,Z,S,C_XYZ,I")?;
    assert_eq!(
        &a * &b,
        CliffordString::from_text("S_DAG,SQRT_Y,Z,C_ZYX,I")?
    );
    a *= &b;
    assert_eq!(a, CliffordString::from_text("S_DAG,SQRT_Y,Z,C_ZYX,I")?);

    let x = CliffordString::from_text("X")?;
    let h = CliffordString::from_text("H")?;
    let z = CliffordString::from_text("Z")?;
    assert_eq!(&x * &h, &h * &z);
    assert_ne!(&x * &h, &z * &h);
    assert_eq!(&x * &h, CliffordString::from_text("SQRT_Y")?);

    // Concatenation (+ and +=)
    let mut c = CliffordString::from_text("I,X,H")?;
    let d = CliffordString::from_text("Y,S")?;
    assert_eq!(&c + &d, CliffordString::from_text("I,X,H,Y,S")?);
    c += &d;
    assert_eq!(c, CliffordString::from_text("I,X,H,Y,S")?);

    // Repetition (* usize, usize *, *= usize)
    let e = CliffordString::from_text("I,X,H")?;
    assert_eq!(&e * 3, CliffordString::from_text("I,X,H,I,X,H,I,X,H")?);
    assert_eq!(2 * &e, CliffordString::from_text("I,X,H,I,X,H")?);
    let zero = 0usize;
    assert_eq!(zero * &e, CliffordString::from_text("")?);
    assert_eq!(5 * CliffordString::from_text("I")?, CliffordString::new(5)?);
    let mut e2 = e.copy();
    e2 *= 2;
    assert_eq!(e2, CliffordString::from_text("I,X,H,I,X,H")?);

    // Overflow check on repeat
    assert!(e.repeat(usize::MAX).is_err());

    // Powers (pow and ipow)
    let p = CliffordString::from_text("I,X,H,S,C_XYZ")?;
    assert_eq!(p.pow(0), CliffordString::from_text("I,I,I,I,I")?);
    assert_eq!(p.pow(1), CliffordString::from_text("I,X,H,S,C_XYZ")?);
    assert_eq!(
        p.pow(12_000_001),
        CliffordString::from_text("I,X,H,S,C_XYZ")?
    );
    assert_eq!(p.pow(2), CliffordString::from_text("I,I,I,Z,C_ZYX")?);
    assert_eq!(p.pow(3), CliffordString::from_text("I,X,H,S_DAG,I")?);
    assert_eq!(p.pow(-1), CliffordString::from_text("I,X,H,S_DAG,C_ZYX")?);
    assert_eq!(p.pow(12), CliffordString::new(5)?);

    let mut pm = p.copy();
    pm.ipow(3);
    assert_eq!(pm, CliffordString::from_text("I,X,H,S_DAG,I")?);
    pm.ipow(2);
    assert_eq!(pm, CliffordString::from_text("I,I,I,Z,I")?);
    pm.ipow(2);
    assert_eq!(pm, CliffordString::from_text("I,I,I,I,I")?);
    Ok(())
}

#[test]
fn clifford_string_random_and_all_cliffords() -> Result<(), StimError> {
    let c1 = CliffordString::random(128, None)?;
    let c2 = CliffordString::random(128, None)?;
    assert_eq!(c1.len(), 128);
    assert_eq!(c2.len(), 128);
    assert_ne!(c1, c2);

    // Seeded determinism
    let s1 = CliffordString::random(64, Some(12345))?;
    let s2 = CliffordString::random(64, Some(12345))?;
    let s3 = CliffordString::random(64, Some(12346))?;
    assert_eq!(s1, s2);
    assert_ne!(s1, s3);

    // all_cliffords_string exact order and completeness
    let all = CliffordString::all_cliffords_string();
    assert_eq!(all.len(), 24);
    assert_eq!(
        all.slice(None, Some(8), None)?.to_string(),
        "I,X,Y,Z,H_XY,S,S_DAG,H_NXY"
    );
    assert_eq!(
        all.slice(Some(8), Some(16), None)?.to_string(),
        "H,SQRT_Y_DAG,H_NXZ,SQRT_Y,H_YZ,H_NYZ,SQRT_X,SQRT_X_DAG"
    );
    assert_eq!(
        all.slice(Some(16), None, None)?.to_string(),
        "C_XYZ,C_XYNZ,C_NXYZ,C_XNYZ,C_ZYX,C_ZNYX,C_NZYX,C_ZYNX"
    );

    let from_gate_data: HashSet<String> = all_gate_data()
        .values()
        .filter(|g| g.is_unitary() && g.is_single_qubit_gate())
        .map(|g| g.name())
        .collect();
    let from_all: HashSet<String> = all.iter().map(|g| g.name()).collect();
    assert_eq!(from_all.len(), 24);
    assert_eq!(from_all, from_gate_data);

    // Every single Clifford inverted via pow(-1) matches GateData::inverse
    let inv = all.pow(-1);
    for (g, g_inv) in all.iter().zip(inv.iter()) {
        assert_eq!(g.inverse(), Some(g_inv));
    }
    assert_eq!(&all * &inv, CliffordString::new(24)?);
    Ok(())
}

#[test]
fn clifford_string_xyz_outputs_and_bit_packed() -> Result<(), StimError> {
    // Upstream test_x_outputs / test_y_outputs / test_z_outputs
    let c = CliffordString::from_text("I,X,Y,Z,H,S,S_DAG,C_XYZ,C_ZYX,SQRT_X,SQRT_X_DAG")?;
    let (xp, xs) = c.x_outputs();
    assert_eq!(xp, PauliString::from_str("XXXXZYYYZXX")?);
    assert_eq!(
        xs,
        vec![false, false, true, true, false, false, true, false, false, false, false]
    );

    let (yp, ys) = c.y_outputs();
    assert_eq!(yp, PauliString::from_str("YYYYYXXZXZZ")?);
    assert_eq!(
        ys,
        vec![false, true, false, true, true, true, false, false, false, false, true]
    );

    let (zp, zs) = c.z_outputs();
    assert_eq!(zp, PauliString::from_str("ZZZZXZZXYYY")?);
    assert_eq!(
        zs,
        vec![false, true, true, false, false, false, false, false, false, true, false]
    );

    // Bit-packed examples from stim.pyi and official Python stim
    let s1 = CliffordString::from_text("I,Y,H,S")?;
    assert_eq!(s1.x_outputs_bit_packed(), ("+XXZY".parse()?, vec![2]));
    assert_eq!(s1.y_outputs_bit_packed(), ("+YYYX".parse()?, vec![12]));
    assert_eq!(s1.z_outputs_bit_packed(), ("+ZZXZ".parse()?, vec![2]));

    let s2 = CliffordString::from_text("I,X,H,S")?;
    assert_eq!(s2.x_outputs_bit_packed(), ("+XXZY".parse()?, vec![0]));
    assert_eq!(s2.y_outputs_bit_packed(), ("+YYYX".parse()?, vec![14]));
    assert_eq!(s2.z_outputs_bit_packed(), ("+ZZXZ".parse()?, vec![2]));

    // Cross-check all 24 Cliffords against official Python stim output
    let all = CliffordString::all_cliffords_string();
    assert_eq!(
        all.x_outputs_bit_packed(),
        ("+XXXXYYYYZZZZXXXXYYYYZZZZ".parse()?, vec![204, 60, 204])
    );
    assert_eq!(
        all.y_outputs_bit_packed(),
        ("+YYYYXXXXYYYYZZZZZZZZXXXX".parse()?, vec![170, 165, 170])
    );
    assert_eq!(
        all.z_outputs_bit_packed(),
        ("+ZZZZZZZZXXXXYYYYXXXXYYYY".parse()?, vec![150, 102, 102])
    );

    // Non-multiple-of-8 length (9 qubits) to test bit-packing padding bits are zeroed
    let nine = CliffordString::from_text("X,Y,Z,H,S,S_DAG,C_XYZ,C_ZYX,SQRT_X")?;
    assert_eq!(
        nine.x_outputs_bit_packed(),
        ("+XXXZYYYZX".parse()?, vec![38, 0])
    );
    assert_eq!(
        nine.y_outputs_bit_packed(),
        ("+YYYYXXZXZ".parse()?, vec![29, 0])
    );
    assert_eq!(
        nine.z_outputs_bit_packed(),
        ("+ZZZXZZXYY".parse()?, vec![3, 1])
    );

    // Empty string outputs
    let empty = CliffordString::new(0)?;
    assert_eq!(empty.x_outputs(), (PauliString::new(0)?, vec![]));
    assert_eq!(empty.x_outputs_bit_packed(), (PauliString::new(0)?, vec![]));
    assert_eq!(empty.y_outputs(), (PauliString::new(0)?, vec![]));
    assert_eq!(empty.y_outputs_bit_packed(), (PauliString::new(0)?, vec![]));
    assert_eq!(empty.z_outputs(), (PauliString::new(0)?, vec![]));
    assert_eq!(empty.z_outputs_bit_packed(), (PauliString::new(0)?, vec![]));
    Ok(())
}
