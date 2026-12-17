use std::collections::HashSet;
use stim_rs::*;

fn ps(s: &str) -> PauliString {
    s.parse().expect("valid PauliString literal")
}

fn gate(name: &str) -> Tableau {
    Tableau::from_named_gate(name).expect("valid named gate")
}

#[test]
fn test_init_equality() -> Result<(), StimError> {
    assert_eq!(Tableau::new(0)?, Tableau::new(0)?);
    assert!(Tableau::new(0)?.is_empty());
    assert!(!Tableau::new(3)?.is_empty());
    assert_eq!(Tableau::new(3)?, Tableau::new(3)?);
    assert_ne!(Tableau::new(3)?, Tableau::new(4)?);

    assert_eq!(gate("S"), gate("S"));
    assert_ne!(gate("S"), gate("S_DAG"));
    assert_ne!(gate("S"), gate("H"));
    assert_eq!(gate("S_DAG"), gate("S_DAG"));
    Ok(())
}

#[test]
fn test_from_named_gate() {
    assert_eq!(gate("H").to_string().trim(), "+-xz-\n| ++\n| ZX");
    assert_eq!(gate("I").to_string().trim(), "+-xz-\n| ++\n| XZ");
    assert_eq!(gate("H_XZ"), gate("h"));

    let err = Tableau::from_named_gate("not a gate").unwrap_err();
    assert!(
        err.to_string().to_lowercase().contains("not found")
            || err.to_string().to_lowercase().contains("recognized"),
        "unexpected error: {err}"
    );
    let err = Tableau::from_named_gate("X_ERROR").unwrap_err();
    assert!(
        err.to_string().contains("not unitary"),
        "unexpected error: {err}"
    );
}

#[test]
fn test_identity() -> Result<(), StimError> {
    let t = Tableau::new(3)?;
    assert_eq!(t.len(), 3);
    assert_eq!(t.x_output(0)?, ps("X__"));
    assert_eq!(t.x_output(1)?, ps("_X_"));
    assert_eq!(t.x_output(2)?, ps("__X"));
    assert_eq!(t.z_output(0)?, ps("Z__"));
    assert_eq!(t.z_output(1)?, ps("_Z_"));
    assert_eq!(t.z_output(2)?, ps("__Z"));
    assert_eq!(t.y_output(0)?, ps("Y__"));
    assert_eq!(t.y_output(1)?, ps("_Y_"));
    assert_eq!(t.y_output(2)?, ps("__Y"));

    assert!(t.x_output(3).is_err());
    assert!(t.y_output(3).is_err());
    assert!(t.z_output(3).is_err());
    Ok(())
}

#[test]
fn test_pauli_output() -> Result<(), StimError> {
    let h = gate("H");
    assert_eq!(h.x_output(0)?, ps("Z"));
    assert_eq!(h.y_output(0)?, ps("-Y"));
    assert_eq!(h.z_output(0)?, ps("X"));

    let s = gate("S");
    assert_eq!(s.x_output(0)?, ps("Y"));
    assert_eq!(s.y_output(0)?, ps("-X"));
    assert_eq!(s.z_output(0)?, ps("Z"));

    let s_dag = gate("S_DAG");
    assert_eq!(s_dag.x_output(0)?, ps("-Y"));
    assert_eq!(s_dag.y_output(0)?, ps("X"));
    assert_eq!(s_dag.z_output(0)?, ps("Z"));

    let cz = gate("CZ");
    assert_eq!(cz.x_output(0)?, ps("XZ"));
    assert_eq!(cz.y_output(0)?, ps("YZ"));
    assert_eq!(cz.z_output(0)?, ps("Z_"));
    assert_eq!(cz.x_output(1)?, ps("ZX"));
    assert_eq!(cz.y_output(1)?, ps("ZY"));
    assert_eq!(cz.z_output(1)?, ps("_Z"));
    Ok(())
}

#[test]
fn test_random() -> Result<(), StimError> {
    let t = Tableau::random(10, None)?;
    assert_eq!(t.len(), 10);
    assert_ne!(t, Tableau::random(10, None)?);

    let s1 = Tableau::random(8, Some(12345))?;
    let s2 = Tableau::random(8, Some(12345))?;
    let s3 = Tableau::random(8, Some(12346))?;
    assert_eq!(s1, s2);
    assert_ne!(s1, s3);

    // Zero qubits random tableau.
    assert_eq!(Tableau::random(0, Some(0))?, Tableau::new(0)?);
    Ok(())
}

#[test]
fn test_str_and_debug() {
    let cnot = gate("cnot");
    assert_eq!(
        cnot.to_string().trim(),
        "+-xz-xz-\n| ++ ++\n| XZ _Z\n| X_ XZ"
    );
    let dbg = format!("{cnot:?}");
    assert!(dbg.contains("Tableau"));
}

#[test]
fn test_append() -> Result<(), StimError> {
    let mut t = Tableau::new(2)?;
    let err = t.append(&gate("CY"), &[0]).unwrap_err();
    assert!(err.to_string().contains("len(targets) != len(gate)"));
    let err = t.append(&gate("CY"), &[0, 0]).unwrap_err();
    assert!(err.to_string().contains("collision"));
    let err = t.append(&gate("CY"), &[1, 2]).unwrap_err();
    assert!(err.to_string().contains("target >= len(tableau)"));

    t.append(&gate("SQRT_X_DAG"), &[1])?;
    t.append(&gate("CY"), &[0, 1])?;
    t.append(&gate("SQRT_X"), &[1])?;
    assert_eq!(t, gate("CZ"));

    let mut t = Tableau::new(2)?;
    t.append(&gate("SQRT_X"), &[1])?;
    t.append(&gate("CY"), &[0, 1])?;
    t.append(&gate("SQRT_X_DAG"), &[1])?;
    assert_ne!(t, gate("CZ"));

    // Example from stim.pyi: three CNOTs make a SWAP.
    let cnot = gate("CNOT");
    let mut swap = Tableau::new(2)?;
    swap.append(&cnot, &[0, 1])?;
    swap.append(&cnot, &[1, 0])?;
    swap.append(&cnot, &[0, 1])?;
    assert_eq!(swap, gate("SWAP"));
    Ok(())
}

#[test]
fn test_prepend() -> Result<(), StimError> {
    let mut t = Tableau::new(2)?;
    let err = t.prepend(&gate("CY"), &[0]).unwrap_err();
    assert!(err.to_string().contains("len(targets) != len(gate)"));
    let err = t.prepend(&gate("CY"), &[0, 0]).unwrap_err();
    assert!(err.to_string().contains("collision"));
    let err = t.prepend(&gate("CY"), &[1, 2]).unwrap_err();
    assert!(err.to_string().contains("target >= len(tableau)"));

    t.prepend(&gate("SQRT_X_DAG"), &[1])?;
    t.prepend(&gate("CY"), &[0, 1])?;
    t.prepend(&gate("SQRT_X"), &[1])?;
    assert_ne!(t, gate("CZ"));

    let mut t = Tableau::new(2)?;
    t.prepend(&gate("SQRT_X"), &[1])?;
    t.prepend(&gate("CY"), &[0, 1])?;
    t.prepend(&gate("SQRT_X_DAG"), &[1])?;
    assert_eq!(t, gate("CZ"));

    // Example from stim.pyi.
    let mut t = gate("H");
    t.prepend(&gate("X"), &[0])?;
    assert_eq!(t, gate("SQRT_Y_DAG"));
    Ok(())
}

#[test]
fn test_from_conjugated_generators() -> Result<(), StimError> {
    assert_eq!(
        Tableau::new(3)?,
        Tableau::from_conjugated_generators(
            &[ps("X__"), ps("_X_"), ps("__X")],
            &[ps("Z__"), ps("_Z_"), ps("__Z")],
        )?
    );
    assert_eq!(
        gate("S"),
        Tableau::from_conjugated_generators(&[ps("Y")], &[ps("Z")])?
    );
    assert_eq!(
        gate("S_DAG"),
        Tableau::from_conjugated_generators(&[ps("-Y")], &[ps("Z")])?
    );
    assert_eq!(
        Tableau::new(2)?,
        Tableau::from_conjugated_generators(&[ps("X_"), ps("_X")], &[ps("Z_"), ps("_Z")])?
    );
    assert_eq!(
        Tableau::new(0)?,
        Tableau::from_conjugated_generators(&[], &[])?
    );

    // Error cases from tableau_pybind_test.py.
    let err = Tableau::from_conjugated_generators(&[ps("X_"), ps("_X")], &[ps("Z_"), ps("_Z_")])
        .unwrap_err();
    assert!(err.to_string().contains("len(p) == len(zs)"));

    let err = Tableau::from_conjugated_generators(&[ps("iX_"), ps("_X")], &[ps("Z_"), ps("_Z")])
        .unwrap_err();
    assert!(err.to_string().contains("imag"));

    let err = Tableau::from_conjugated_generators(&[ps("X_"), ps("_X")], &[ps("Z_"), ps("i_Z")])
        .unwrap_err();
    assert!(err.to_string().contains("imag"));

    let err = Tableau::from_conjugated_generators(&[ps("X_"), ps("_X_")], &[ps("Z_"), ps("_Z")])
        .unwrap_err();
    assert!(err.to_string().contains("len(p) == len(xs)"));

    let err = Tableau::from_conjugated_generators(&[ps("X_")], &[ps("Z_"), ps("_Z")]).unwrap_err();
    assert!(err.to_string().contains("len(xs) != len(zs)"));

    let err = Tableau::from_conjugated_generators(&[ps("X_"), ps("_X")], &[ps("Z_")]).unwrap_err();
    assert!(err.to_string().contains("len(xs) != len(zs)"));

    let err = Tableau::from_conjugated_generators(&[ps("X_"), ps("_Z")], &[ps("Z_"), ps("_Z")])
        .unwrap_err();
    assert!(err.to_string().contains("commutativity"));

    let err = Tableau::from_conjugated_generators(&[ps("X_"), ps("Z_")], &[ps("Z_"), ps("X_")])
        .unwrap_err();
    assert!(err.to_string().contains("commutativity"));

    let err = Tableau::from_conjugated_generators(&[ps("X_"), ps("X_")], &[ps("Z_"), ps("Z_")])
        .unwrap_err();
    assert!(err.to_string().contains("commutativity"));
    Ok(())
}

#[test]
fn test_call() -> Result<(), StimError> {
    let t = gate("CNOT");
    assert_eq!(t.call(&ps("__"))?, ps("__"));
    assert_eq!(t.call(&ps("-__"))?, ps("-__"));
    assert_eq!(t.call(&ps("i__"))?, ps("i__"));
    assert_eq!(t.call(&ps("-i__"))?, ps("-i__"));
    assert_eq!(t.call(&ps("X_"))?, ps("XX"));
    assert_eq!(t.call(&ps("Y_"))?, ps("YX"));
    assert_eq!(t.call(&ps("Z_"))?, ps("Z_"));
    assert_eq!(t.call(&ps("_X"))?, ps("_X"));
    assert_eq!(t.call(&ps("_Y"))?, ps("ZY"));
    assert_eq!(t.call(&ps("_Z"))?, ps("ZZ"));
    assert_eq!(t.call(&ps("YY"))?, ps("-XZ"));
    assert_eq!(t.call(&ps("-YY"))?, ps("XZ"));
    assert_eq!(t.call(&ps("iYY"))?, ps("-iXZ"));
    assert_eq!(t.call(&ps("-iYY"))?, ps("iXZ"));

    // Size mismatch error.
    assert!(t.call(&ps("X")).is_err());
    assert!(t.call(&ps("XXX")).is_err());
    Ok(())
}

#[test]
fn test_pow() -> Result<(), StimError> {
    let s = gate("S");
    let s_dag = gate("S_DAG");
    let z = gate("Z");
    let id = Tableau::new(1)?;

    assert_eq!(id, s.pow(0));
    assert_eq!(id, s.pow(4));
    assert_eq!(id, s.pow(-4));
    assert_eq!(s, s.pow(1));
    assert_eq!(s, s.pow(5));
    assert_eq!(s, s.pow(-3));
    assert_eq!(s, s.pow(400_000_000 + 1));
    assert_eq!(s, s.pow(-400_000_000 + 1));
    assert_eq!(s_dag, s.pow(-1));
    assert_eq!(s_dag, s.pow(3));
    assert_eq!(s_dag, s.pow(7));
    assert_eq!(s_dag, s.pow(40_000 + 3));
    assert_eq!(s_dag, s.pow(-40_000 + 3));
    assert_eq!(z, s.pow(2));
    assert_eq!(z, s.pow(6));
    assert_eq!(z, s.pow(-2));
    assert_eq!(z, s.pow(40_000 + 2));
    assert_eq!(z, s.pow(-40_000 + 2));

    // Edge case: i64::MIN is divisible by 4, so S^(i64::MIN) == I without overflow UB.
    assert_eq!(s.pow(i64::MIN), id);
    // C_XYZ has order 3; i64::MIN == -2^63 == -(2 mod 3) == 1 mod 3.
    let cxyz = gate("C_XYZ");
    assert_eq!(cxyz.pow(3), id);
    assert_eq!(cxyz.pow(i64::MIN), cxyz);
    Ok(())
}

#[test]
fn test_composition() -> Result<(), StimError> {
    assert_eq!(&Tableau::new(0)? * &Tableau::new(0)?, Tableau::new(0)?);
    assert_eq!(Tableau::new(0)?.then(&Tableau::new(0)?)?, Tableau::new(0)?);
    assert_eq!(&Tableau::new(1)? * &Tableau::new(1)?, Tableau::new(1)?);
    assert_eq!(Tableau::new(1)?.then(&Tableau::new(1)?)?, Tableau::new(1)?);

    let t = Tableau::random(4, Some(10))?;
    let t2 = Tableau::random(4, Some(11))?;
    let t3 = t.then(&t2)?;
    assert_eq!(t3, &t2 * &t);
    assert_eq!(t3, t2.checked_mul(&t)?);
    assert_eq!(t3, t2.clone() * t.clone());
    let p = ps("-XY_Z");
    assert_eq!(t2.call(&t.call(&p)?)?, t3.call(&p)?);

    let err = Tableau::new(3)?.checked_mul(&Tableau::new(4)?).unwrap_err();
    assert!(err.to_string().contains("!= len"));
    let err = Tableau::new(3)?.then(&Tableau::new(4)?).unwrap_err();
    assert!(err.to_string().contains("!= len"));
    Ok(())
}

#[test]
#[should_panic(expected = "mismatched qubit counts")]
fn test_mul_panics_on_size_mismatch() {
    let _ = &Tableau::new(3).unwrap() * &Tableau::new(4).unwrap();
}

#[test]
fn test_copy() -> Result<(), StimError> {
    let t = Tableau::new(3)?;
    let mut t2 = t.copy();
    assert_eq!(t, t2);
    t2.append(&gate("H"), &[0])?;
    assert_ne!(t, t2);
    Ok(())
}

#[test]
fn test_add_and_add_assign() -> Result<(), StimError> {
    let mut h = gate("H");
    let swap = gate("SWAP");
    let cnot = gate("CNOT");
    let combo = &(&h + &swap) + &cnot;
    assert_eq!(
        combo.to_string().trim(),
        "+-xz-xz-xz-xz-xz-\n| ++ ++ ++ ++ ++\n| ZX __ __ __ __\n| __ __ XZ __ __\n| __ XZ __ __ __\n| __ __ __ XZ _Z\n| __ __ __ X_ XZ"
    );

    h += &swap;
    h += &cnot;
    assert_eq!(h, combo);
    h += Tableau::new(0)?;
    assert_eq!(h, combo);
    assert_eq!(swap, gate("SWAP"));

    assert_eq!(Tableau::new(0)? + Tableau::new(0)?, Tableau::new(0)?);
    assert_eq!(Tableau::new(1)? + Tableau::new(2)?, Tableau::new(3)?);
    assert_eq!(Tableau::new(100)? + Tableau::new(500)?, Tableau::new(600)?);
    assert_eq!(&(&Tableau::new(0)? + &cnot) + &Tableau::new(0)?, cnot);

    let x = gate("X");
    let y = gate("Y");
    let z = gate("Z");
    assert_eq!(
        (&y + &y).to_string().trim(),
        "+-xz-xz-\n| -- --\n| XZ __\n| __ XZ"
    );
    assert_eq!(
        (&x + &x).to_string().trim(),
        "+-xz-xz-\n| +- +-\n| XZ __\n| __ XZ"
    );
    assert_eq!(
        (&z + &z).to_string().trim(),
        "+-xz-xz-\n| -+ -+\n| XZ __\n| __ XZ"
    );
    assert_eq!(
        (&x + &z).to_string().trim(),
        "+-xz-xz-\n| +- -+\n| XZ __\n| __ XZ"
    );
    assert_eq!(
        (&z + &x).to_string().trim(),
        "+-xz-xz-\n| -+ +-\n| XZ __\n| __ XZ"
    );
    Ok(())
}

#[test]
fn test_xyz_output_pauli() -> Result<(), StimError> {
    let t = Tableau::from_conjugated_generators(
        &[ps("-__Z"), ps("+XZ_"), ps("+_ZZ")],
        &[ps("-YYY"), ps("+Z_Z"), ps("-ZYZ")],
    )?;

    assert_eq!(t.x_output_pauli(0, 0)?, 0);
    assert_eq!(t.x_output_pauli(0, 1)?, 0);
    assert_eq!(t.x_output_pauli(0, 2)?, 3);
    assert_eq!(t.x_output_pauli(1, 0)?, 1);
    assert_eq!(t.x_output_pauli(1, 1)?, 3);
    assert_eq!(t.x_output_pauli(1, 2)?, 0);
    assert_eq!(t.x_output_pauli(2, 0)?, 0);
    assert_eq!(t.x_output_pauli(2, 1)?, 3);
    assert_eq!(t.x_output_pauli(2, 2)?, 3);

    assert_eq!(t.y_output_pauli(0, 0)?, 2);
    assert_eq!(t.y_output_pauli(0, 1)?, 2);
    assert_eq!(t.y_output_pauli(0, 2)?, 1);
    assert_eq!(t.y_output_pauli(1, 0)?, 2);
    assert_eq!(t.y_output_pauli(1, 1)?, 3);
    assert_eq!(t.y_output_pauli(1, 2)?, 3);
    assert_eq!(t.y_output_pauli(2, 0)?, 3);
    assert_eq!(t.y_output_pauli(2, 1)?, 1);
    assert_eq!(t.y_output_pauli(2, 2)?, 0);

    assert_eq!(t.z_output_pauli(0, 0)?, 2);
    assert_eq!(t.z_output_pauli(0, 1)?, 2);
    assert_eq!(t.z_output_pauli(0, 2)?, 2);
    assert_eq!(t.z_output_pauli(1, 0)?, 3);
    assert_eq!(t.z_output_pauli(1, 1)?, 0);
    assert_eq!(t.z_output_pauli(1, 2)?, 3);
    assert_eq!(t.z_output_pauli(2, 0)?, 3);
    assert_eq!(t.z_output_pauli(2, 1)?, 2);
    assert_eq!(t.z_output_pauli(2, 2)?, 3);

    assert!(t.x_output_pauli(3, 0).is_err());
    assert!(t.x_output_pauli(0, 3).is_err());
    assert!(t.y_output_pauli(3, 0).is_err());
    assert!(t.y_output_pauli(0, 3).is_err());
    assert!(t.z_output_pauli(3, 0).is_err());
    assert!(t.z_output_pauli(0, 3).is_err());
    Ok(())
}

#[test]
fn test_inverse_xyz_output_pauli() -> Result<(), StimError> {
    let t = Tableau::from_conjugated_generators(
        &[ps("-__Z"), ps("+XZ_"), ps("+_ZZ")],
        &[ps("-YYY"), ps("+Z_Z"), ps("-ZYZ")],
    )?
    .inverse(false);

    assert_eq!(t.inverse_x_output_pauli(0, 0)?, 0);
    assert_eq!(t.inverse_x_output_pauli(0, 1)?, 0);
    assert_eq!(t.inverse_x_output_pauli(0, 2)?, 3);
    assert_eq!(t.inverse_x_output_pauli(1, 0)?, 1);
    assert_eq!(t.inverse_x_output_pauli(1, 1)?, 3);
    assert_eq!(t.inverse_x_output_pauli(1, 2)?, 0);
    assert_eq!(t.inverse_x_output_pauli(2, 0)?, 0);
    assert_eq!(t.inverse_x_output_pauli(2, 1)?, 3);
    assert_eq!(t.inverse_x_output_pauli(2, 2)?, 3);

    assert_eq!(t.inverse_y_output_pauli(0, 0)?, 2);
    assert_eq!(t.inverse_y_output_pauli(0, 1)?, 2);
    assert_eq!(t.inverse_y_output_pauli(0, 2)?, 1);
    assert_eq!(t.inverse_y_output_pauli(1, 0)?, 2);
    assert_eq!(t.inverse_y_output_pauli(1, 1)?, 3);
    assert_eq!(t.inverse_y_output_pauli(1, 2)?, 3);
    assert_eq!(t.inverse_y_output_pauli(2, 0)?, 3);
    assert_eq!(t.inverse_y_output_pauli(2, 1)?, 1);
    assert_eq!(t.inverse_y_output_pauli(2, 2)?, 0);

    assert_eq!(t.inverse_z_output_pauli(0, 0)?, 2);
    assert_eq!(t.inverse_z_output_pauli(0, 1)?, 2);
    assert_eq!(t.inverse_z_output_pauli(0, 2)?, 2);
    assert_eq!(t.inverse_z_output_pauli(1, 0)?, 3);
    assert_eq!(t.inverse_z_output_pauli(1, 1)?, 0);
    assert_eq!(t.inverse_z_output_pauli(1, 2)?, 3);
    assert_eq!(t.inverse_z_output_pauli(2, 0)?, 3);
    assert_eq!(t.inverse_z_output_pauli(2, 1)?, 2);
    assert_eq!(t.inverse_z_output_pauli(2, 2)?, 3);

    assert!(t.inverse_x_output_pauli(3, 0).is_err());
    assert!(t.inverse_x_output_pauli(0, 3).is_err());
    assert!(t.inverse_y_output_pauli(3, 0).is_err());
    assert!(t.inverse_y_output_pauli(0, 3).is_err());
    assert!(t.inverse_z_output_pauli(3, 0).is_err());
    assert!(t.inverse_z_output_pauli(0, 3).is_err());
    Ok(())
}

#[test]
fn test_inverse_xyz_output() -> Result<(), StimError> {
    let t = Tableau::from_conjugated_generators(
        &[ps("-__Z"), ps("+XZ_"), ps("+_ZZ")],
        &[ps("-YYY"), ps("+Z_Z"), ps("-ZYZ")],
    )?;
    let t_inv = t.inverse(false);

    for k in 0..3 {
        assert_eq!(t_inv.inverse_x_output(k, false)?, t.x_output(k)?);
        assert_eq!(t_inv.inverse_y_output(k, false)?, t.y_output(k)?);
        assert_eq!(t_inv.inverse_z_output(k, false)?, t.z_output(k)?);

        let pos = |p: PauliString| -> PauliString {
            let s = p.to_string();
            let stripped = s
                .strip_prefix('-')
                .or_else(|| s.strip_prefix('+'))
                .unwrap_or(&s);
            format!("+{stripped}").parse().unwrap()
        };
        assert_eq!(t_inv.inverse_x_output(k, true)?, pos(t.x_output(k)?));
        assert_eq!(t_inv.inverse_y_output(k, true)?, pos(t.y_output(k)?));
        assert_eq!(t_inv.inverse_z_output(k, true)?, pos(t.z_output(k)?));
    }

    assert!(t.inverse_x_output(3, false).is_err());
    assert!(t.inverse_y_output(3, false).is_err());
    assert!(t.inverse_z_output(3, false).is_err());
    Ok(())
}

#[test]
fn test_inverse() -> Result<(), StimError> {
    let t = Tableau::from_conjugated_generators(
        &[ps("+XXX"), ps("-XZY"), ps("+Z_Z")],
        &[ps("-_XZ"), ps("-_X_"), ps("-X__")],
    )?;
    assert_eq!(
        t.inverse(false),
        Tableau::from_conjugated_generators(
            &[ps("-__Z"), ps("-_Z_"), ps("+XZZ")],
            &[ps("+ZZX"), ps("+YX_"), ps("+ZZ_")],
        )?
    );
    assert_eq!(
        t.inverse(true),
        Tableau::from_conjugated_generators(
            &[ps("+__Z"), ps("+_Z_"), ps("+XZZ")],
            &[ps("+ZZX"), ps("+YX_"), ps("+ZZ_")],
        )?
    );

    // Multiplying by inverse gives identity.
    let r = Tableau::random(10, Some(99))?;
    let r_inv = r.inverse(false);
    let id = Tableau::new(10)?;
    assert_eq!(&r * &r_inv, id);
    assert_eq!(&r_inv * &r, id);
    Ok(())
}

#[test]
fn test_signs() -> Result<(), StimError> {
    let s = gate("S");
    assert_eq!(s.x_sign(0)?, 1);
    assert_eq!(s.y_sign(0)?, -1);
    assert_eq!(s.z_sign(0)?, 1);

    let s_dag = gate("S_DAG");
    assert_eq!(s_dag.x_sign(0)?, -1);
    assert_eq!(s_dag.y_sign(0)?, 1);
    assert_eq!(s_dag.z_sign(0)?, 1);

    let sqrt_x = gate("SQRT_X");
    assert_eq!(sqrt_x.x_sign(0)?, 1);
    assert_eq!(sqrt_x.y_sign(0)?, 1);
    assert_eq!(sqrt_x.z_sign(0)?, -1);

    let t = Tableau::from_conjugated_generators(&[ps("-XX"), ps("-ZZ")], &[ps("+IZ"), ps("-XI")])?;
    assert_eq!(t.x_sign(0)?, -1);
    assert_eq!(t.x_sign(1)?, -1);
    assert_eq!(t.y_sign(0)?, -1);
    assert_eq!(t.y_sign(1)?, -1);
    assert_eq!(t.z_sign(0)?, 1);
    assert_eq!(t.z_sign(1)?, -1);

    assert!(t.x_sign(2).is_err());
    assert!(t.y_sign(2).is_err());
    assert!(t.z_sign(2).is_err());
    Ok(())
}

#[test]
fn test_to_pauli_string() -> Result<(), StimError> {
    assert_eq!(Tableau::new(0)?.to_pauli_string()?, ps("+"));

    let t = &(&(&gate("Z") + &gate("Y")) + &gate("I")) + &gate("X");
    assert_eq!(t.to_pauli_string()?, ps("+ZY_X"));

    let err = gate("CNOT").to_pauli_string().unwrap_err();
    assert!(err
        .to_string()
        .contains("The Tableau isn't equivalent to a Pauli product."));
    Ok(())
}

#[test]
fn test_unitary_matrix_both_endians() -> Result<(), StimError> {
    // 0-qubit identity.
    assert_eq!(
        Tableau::new(0)?.to_unitary_matrix("little")?,
        vec![vec![(1.0, 0.0)]]
    );
    assert_eq!(
        Tableau::new(0)?.to_unitary_matrix("big")?,
        vec![vec![(1.0, 0.0)]]
    );
    assert_eq!(
        Tableau::from_unitary_matrix(&[[(1.0, 0.0)]], "little")?,
        Tableau::new(0)?
    );

    // SWAP big endian.
    let swap = gate("SWAP");
    assert_eq!(
        swap.to_unitary_matrix("big")?,
        vec![
            vec![(1.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0)],
            vec![(0.0, 0.0), (0.0, 0.0), (1.0, 0.0), (0.0, 0.0)],
            vec![(0.0, 0.0), (1.0, 0.0), (0.0, 0.0), (0.0, 0.0)],
            vec![(0.0, 0.0), (0.0, 0.0), (0.0, 0.0), (1.0, 0.0)],
        ]
    );

    // CNOT big vs little endian (verified against official python stim).
    let cnot = gate("CNOT");
    assert_eq!(
        cnot.to_unitary_matrix("big")?,
        vec![
            vec![(1.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0)],
            vec![(0.0, 0.0), (1.0, 0.0), (0.0, 0.0), (0.0, 0.0)],
            vec![(0.0, 0.0), (0.0, 0.0), (0.0, 0.0), (1.0, 0.0)],
            vec![(0.0, 0.0), (0.0, 0.0), (1.0, 0.0), (0.0, 0.0)],
        ]
    );
    assert_eq!(
        cnot.to_unitary_matrix("little")?,
        vec![
            vec![(1.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0)],
            vec![(0.0, 0.0), (0.0, 0.0), (0.0, 0.0), (1.0, 0.0)],
            vec![(0.0, 0.0), (0.0, 0.0), (1.0, 0.0), (0.0, 0.0)],
            vec![(0.0, 0.0), (1.0, 0.0), (0.0, 0.0), (0.0, 0.0)],
        ]
    );

    // Hadamard from unitary matrix.
    let s = 0.5_f32.sqrt();
    let h = Tableau::from_unitary_matrix(&[[(s, 0.0), (s, 0.0)], [(s, 0.0), (-s, 0.0)]], "little")?;
    assert_eq!(h, gate("H"));

    // CY matrix in little vs big endian (from stim.pyi and official python stim).
    let cy_mat = [
        [(1.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0)],
        [(0.0, 0.0), (1.0, 0.0), (0.0, 0.0), (0.0, 0.0)],
        [(0.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, -1.0)],
        [(0.0, 0.0), (0.0, 0.0), (0.0, 1.0), (0.0, 0.0)],
    ];
    let t_little = Tableau::from_unitary_matrix(&cy_mat, "little")?;
    assert_eq!(
        t_little,
        Tableau::from_conjugated_generators(&[ps("+XZ"), ps("+YX")], &[ps("+ZZ"), ps("+_Z")])?
    );
    let t_big = Tableau::from_unitary_matrix(&cy_mat, "big")?;
    assert_eq!(t_big, gate("CY"));

    // Round-trip fuzz for both endiannesses.
    for n in 1..=4 {
        let t = Tableau::random(n, Some(100 + n as u64))?;
        for endian in ["little", "big"] {
            let u = t.to_unitary_matrix(endian)?;
            assert_eq!(Tableau::from_unitary_matrix(&u, endian)?, t);
        }
    }

    // Error cases.
    let err = Tableau::from_unitary_matrix(
        &[[(1.0, 0.0), (0.0, 0.0)], [(0.0, 0.0), (0.0, 0.0)]],
        "little",
    )
    .unwrap_err();
    assert!(err.to_string().contains("Clifford operation"));

    assert!(Tableau::from_unitary_matrix(
        &[vec![(1.0, 0.0), (0.0, 0.0)], vec![(0.0, 0.0)]],
        "little"
    )
    .is_err());
    assert!(Tableau::from_unitary_matrix(&Vec::<Vec<(f32, f32)>>::new(), "little").is_err());
    assert!(Tableau::from_unitary_matrix(&[[(1.0, 0.0)]], "middle").is_err());
    assert!(swap.to_unitary_matrix("middle").is_err());
    Ok(())
}

#[test]
fn test_state_vector_both_endians() -> Result<(), StimError> {
    // 0-qubit.
    assert_eq!(
        Tableau::new(0)?.to_state_vector("little")?,
        vec![(1.0, 0.0)]
    );
    assert_eq!(Tableau::new(0)?.to_state_vector("big")?, vec![(1.0, 0.0)]);
    assert_eq!(
        Tableau::from_state_vector(&[(1.0, 0.0)], "little")?,
        Tableau::new(0)?
    );

    // Examples from stim.pyi.
    let i = gate("I");
    let x = gate("X");
    let h = gate("H");
    assert_eq!(
        (&x + &i).to_state_vector("little")?,
        vec![(0.0, 0.0), (1.0, 0.0), (0.0, 0.0), (0.0, 0.0)]
    );
    assert_eq!(
        (&i + &x).to_state_vector("little")?,
        vec![(0.0, 0.0), (0.0, 0.0), (1.0, 0.0), (0.0, 0.0)]
    );
    assert_eq!(
        (&i + &x).to_state_vector("big")?,
        vec![(0.0, 0.0), (1.0, 0.0), (0.0, 0.0), (0.0, 0.0)]
    );
    assert_eq!(
        (&h + &h).to_state_vector("little")?,
        vec![(0.5, 0.0), (0.5, 0.0), (0.5, 0.0), (0.5, 0.0)]
    );

    // from_state_vector examples from stim.pyi.
    let s = 0.5_f32.sqrt();
    assert_eq!(
        Tableau::from_state_vector(&[(s, 0.0), (0.0, s)], "little")?,
        Tableau::from_conjugated_generators(&[ps("+Z")], &[ps("+Y")])?
    );
    assert_eq!(
        Tableau::from_state_vector(&[(s, 0.0), (0.0, 0.0), (0.0, 0.0), (s, 0.0)], "little")?,
        Tableau::from_conjugated_generators(&[ps("+Z_"), ps("+_X")], &[ps("+XX"), ps("+ZZ")])?
    );

    // Round-trip fuzz with unnormalized global phase (port of test_from_state_vector_fuzz).
    for n in 1..=6 {
        let t = Tableau::random(n, Some(200 + n as u64))?;
        for endian in ["little", "big"] {
            let v: Vec<(f32, f32)> = t
                .to_state_vector(endian)?
                .into_iter()
                .map(|(re, im)| (re * 0.7 - im * 0.3, re * 0.3 + im * 0.7))
                .collect();
            let t2 = Tableau::from_state_vector(&v, endian)?;
            assert_eq!(t.to_stabilizers(true), t2.to_stabilizers(true));
        }
    }

    // Error cases.
    assert!(Tableau::from_state_vector(&[], "little").is_err());
    assert!(Tableau::from_state_vector(&[(0.0, 0.0), (0.0, 0.0)], "little").is_err());
    assert!(Tableau::from_state_vector(&[(1.0, 0.0), (2.0, 0.0)], "little").is_err());
    assert!(Tableau::from_state_vector(&[(1.0, 0.0), (0.0, 0.0), (0.0, 0.0)], "little").is_err());
    assert!(Tableau::from_state_vector(&[(1.0, 0.0)], "other").is_err());
    assert!(h.to_state_vector("other").is_err());
    Ok(())
}

#[test]
fn test_to_and_from_circuit() -> Result<(), StimError> {
    // Example from stim.pyi for from_circuit.
    let c = Circuit::from_text("H 0\nCNOT 0 1")?;
    let t = Tableau::from_circuit(&c, ToTableauOptions::default())?;
    assert_eq!(t, c.to_tableau(ToTableauOptions::default())?);
    assert_eq!(
        t,
        Tableau::from_conjugated_generators(&[ps("+Z_"), ps("+_X")], &[ps("+XX"), ps("+ZZ")])?
    );

    // Error flags for noise / measurement / reset.
    let c_noise = Circuit::from_text("H 0\nX_ERROR(0.1) 0")?;
    assert!(Tableau::from_circuit(&c_noise, ToTableauOptions::default()).is_err());
    assert_eq!(
        Tableau::from_circuit(
            &c_noise,
            ToTableauOptions {
                ignore_noise: true,
                ..Default::default()
            }
        )?,
        gate("H")
    );

    let c_meas = Circuit::from_text("H 0\nM 0")?;
    assert!(Tableau::from_circuit(&c_meas, ToTableauOptions::default()).is_err());
    assert_eq!(
        Tableau::from_circuit(
            &c_meas,
            ToTableauOptions {
                ignore_measurement: true,
                ..Default::default()
            }
        )?,
        gate("H")
    );

    let c_reset = Circuit::from_text("H 0\nR 0")?;
    assert!(Tableau::from_circuit(&c_reset, ToTableauOptions::default()).is_err());
    assert_eq!(
        Tableau::from_circuit(
            &c_reset,
            ToTableauOptions {
                ignore_reset: true,
                ..Default::default()
            }
        )?,
        gate("H")
    );

    // Exact to_circuit outputs for all 4 methods (verified against stim.pyi and official python stim).
    let t4 = Tableau::from_conjugated_generators(
        &[ps("+YZ__"), ps("-Y_XY"), ps("+___Y"), ps("+YZX_")],
        &[ps("+XZYY"), ps("-XYX_"), ps("-ZXXZ"), ps("+XXZ_")],
    )?;

    let c_elim = t4.to_circuit("elimination")?;
    assert_eq!(
        Tableau::from_circuit(&c_elim, ToTableauOptions::default())?,
        t4
    );

    let c_graph = t4.to_circuit("graph_state")?;
    assert_eq!(
        c_graph,
        Circuit::from_text("RX 0 1 2 3\nTICK\nCZ 0 3 1 2 1 3\nTICK\nX 0 1\nZ 2\nS 2 3\nH 3\nS 3")?
    );

    let c_mpp_unsigned = t4.to_circuit("mpp_state_unsigned")?;
    assert_eq!(
        c_mpp_unsigned,
        Circuit::from_text("MPP X0*Z1*Y2*Y3 !X0*Y1*X2 !Z0*X1*X2*Z3 X0*X1*Z2")?
    );

    let c_mpp = t4.to_circuit("mpp_state")?;
    assert_eq!(
        c_mpp,
        Circuit::from_text(
            "MPP X0*Z1*Y2*Y3 !X0*Y1*X2 !Z0*X1*X2*Z3 X0*X1*Z2\n\
             CX rec[-3] 2 rec[-1] 2\n\
             CY rec[-4] 0 rec[-3] 0 rec[-3] 3 rec[-2] 3 rec[-1] 0\n\
             CZ rec[-4] 1 rec[-1] 1"
        )?
    );

    // Unknown method returns error.
    assert!(t4.to_circuit("not_a_method").is_err());

    // Round-trip random tableau for elimination and graph_state.
    let rand_t = Tableau::random(10, Some(77))?;
    let c_rand = rand_t.to_circuit("elimination")?;
    assert_eq!(
        Tableau::from_circuit(&c_rand, ToTableauOptions::default())?,
        rand_t
    );

    let c_gs = rand_t.to_circuit("graph_state")?;
    let c_gs_h = Circuit::from_text(&c_gs.to_stim_string().replace("RX", "H"))?;
    assert_eq!(
        Tableau::from_circuit(&c_gs_h, ToTableauOptions::default())?.to_stabilizers(true),
        rand_t.to_stabilizers(true)
    );

    // Endian enum works uniformly across PauliString, Tableau, and TableauSimulator.
    assert_eq!("little".parse::<Endian>()?, Endian::Little);
    assert_eq!("big".parse::<Endian>()?, Endian::Big);
    assert!("middle".parse::<Endian>().is_err());
    let u_lit = t.to_unitary_matrix(Endian::Little)?;
    let u_big = t.to_unitary_matrix(Endian::Big)?;
    assert_eq!(u_lit, t.to_unitary_matrix("little")?);
    assert_eq!(u_big, t.to_unitary_matrix("big")?);
    assert_eq!(Tableau::from_unitary_matrix(&u_lit, Endian::Little)?, t);
    assert_eq!(
        t.to_state_vector(Endian::Little)?,
        t.to_state_vector("little")?
    );
    let p_xz = ps("XZ");
    assert_eq!(
        PauliString::from_unitary_matrix(
            &p_xz.to_unitary_matrix(Endian::Big)?,
            Endian::Big,
            false
        )?,
        p_xz
    );
    let mut sim = TableauSimulator::new(None);
    sim.x(&[1])?;
    assert_eq!(
        sim.state_vector(Endian::Little)?,
        sim.state_vector("little")?
    );
    let sv_big = sim.state_vector(Endian::Big)?;
    sim.set_state_from_state_vector(&sv_big, Endian::Big)?;
    assert_eq!(sim.state_vector(Endian::Big)?, sv_big);
    Ok(())
}

#[test]
fn test_to_and_from_numpy() -> Result<(), StimError> {
    let t = Tableau::from_conjugated_generators(
        &[ps("+_XXY"), ps("+X_ZX"), ps("+_X__"), ps("-XXXY")],
        &[ps("+Z_ZY"), ps("+_X_Y"), ps("-_ZXZ"), ps("-Y_X_")],
    )?;

    let np = t.to_numpy();
    assert_eq!(np.x_signs, vec![false, false, false, true]);
    assert_eq!(np.z_signs, vec![false, false, true, true]);
    assert_eq!(
        np.x2x.to_bools(),
        vec![
            vec![false, true, true, true],
            vec![true, false, false, true],
            vec![false, true, false, false],
            vec![true, true, true, true],
        ]
    );
    assert_eq!(
        np.x2z.to_bools(),
        vec![
            vec![false, false, false, true],
            vec![false, false, true, false],
            vec![false, false, false, false],
            vec![false, false, false, true],
        ]
    );
    assert_eq!(
        np.z2x.to_bools(),
        vec![
            vec![false, false, false, true],
            vec![false, true, false, true],
            vec![false, false, true, false],
            vec![true, false, true, false],
        ]
    );
    assert_eq!(
        np.z2z.to_bools(),
        vec![
            vec![true, false, true, true],
            vec![false, false, false, true],
            vec![false, true, false, true],
            vec![true, false, false, false],
        ]
    );

    let packed = t.to_numpy_bit_packed();
    assert_eq!(packed.x_signs, vec![8]);
    assert_eq!(packed.z_signs, vec![12]);
    assert_eq!(packed.x2x.as_bytes(), &[14, 9, 2, 15]);
    assert_eq!(packed.x2z.as_bytes(), &[8, 4, 0, 8]);
    assert_eq!(packed.z2x.as_bytes(), &[8, 10, 4, 5]);
    assert_eq!(packed.z2z.as_bytes(), &[13, 8, 10, 1]);

    // Rebuild with unpacked signs and bit-packed signs.
    assert_eq!(
        Tableau::from_numpy(
            &np.x2x,
            &np.x2z,
            &np.z2x,
            &np.z2z,
            Some(&np.x_signs),
            Some(&np.z_signs),
        )?,
        t
    );
    assert_eq!(
        Tableau::from_numpy_bit_packed(
            &packed.x2x,
            &packed.x2z,
            &packed.z2x,
            &packed.z2z,
            Some(&packed.x_signs),
            Some(&packed.z_signs),
        )?,
        t
    );

    // Omitted signs default to all-positive (CNOT example from stim.pyi).
    let cnot = Tableau::from_numpy(
        &BitTable::from_rows(&[[true, true], [false, true]], 2)?,
        &BitTable::from_rows(&[[false, false], [false, false]], 2)?,
        &BitTable::from_rows(&[[false, false], [false, false]], 2)?,
        &BitTable::from_rows(&[[true, false], [true, true]], 2)?,
        None,
        None,
    )?;
    assert_eq!(cnot, gate("CNOT"));

    // Fuzz across sizes matching tableau_pybind_test.py.
    for n in [0usize, 1, 15, 16, 17, 301] {
        let rt = Tableau::random(n, Some(300 + n as u64))?;
        let d = rt.to_numpy();
        assert_eq!(
            Tableau::from_numpy(
                &d.x2x,
                &d.x2z,
                &d.z2x,
                &d.z2z,
                Some(&d.x_signs),
                Some(&d.z_signs)
            )?,
            rt
        );
        let dp = rt.to_numpy_bit_packed();
        assert_eq!(
            Tableau::from_numpy_bit_packed(
                &dp.x2x,
                &dp.x2z,
                &dp.z2x,
                &dp.z2z,
                Some(&dp.x_signs),
                Some(&dp.z_signs)
            )?,
            rt
        );
    }

    // Error cases: wrong shape, wrong sign length, non-Clifford data.
    let bad_shape = BitTable::new(2, 3);
    let ok2 = BitTable::new(2, 2);
    assert!(Tableau::from_numpy(&bad_shape, &ok2, &ok2, &ok2, None, None).is_err());
    assert!(Tableau::from_numpy(&ok2, &bad_shape, &ok2, &ok2, None, None).is_err());
    assert!(Tableau::from_numpy(&ok2, &ok2, &ok2, &ok2, Some(&[false]), None).is_err());
    assert!(
        Tableau::from_numpy(&ok2, &ok2, &ok2, &ok2, None, Some(&[false, false, false])).is_err()
    );
    // All zeros does not satisfy Clifford commutation invariants.
    let err = Tableau::from_numpy(&ok2, &ok2, &ok2, &ok2, None, None).unwrap_err();
    assert!(err.to_string().contains("commutativity"));
    Ok(())
}

#[test]
fn test_from_and_to_stabilizers() -> Result<(), StimError> {
    let t = Tableau::from_stabilizers(&[ps("XX"), ps("ZZ")], false, false)?;
    assert_eq!(
        t,
        Tableau::from_conjugated_generators(&[ps("+Z_"), ps("+_X")], &[ps("+XX"), ps("+ZZ")])?
    );

    let t2 = Tableau::from_stabilizers(&[ps("XX_"), ps("ZZ_"), ps("-YY_"), ps("")], true, true)?;
    assert_eq!(
        t2,
        Tableau::from_conjugated_generators(
            &[ps("+Z__"), ps("+_X_"), ps("+__X")],
            &[ps("+XX_"), ps("+ZZ_"), ps("+__Z")],
        )?
    );

    let t4 = Tableau::from_stabilizers(
        &[ps("XXXX"), ps("YYYY"), ps("YYZZ"), ps("XXZZ")],
        false,
        false,
    )?;
    assert_eq!(
        t4.to_stabilizers(false),
        vec![ps("XXXX"), ps("YYYY"), ps("YYZZ"), ps("XXZZ")]
    );
    assert_eq!(
        t4.to_stabilizers(true),
        vec![ps("-XX__"), ps("-ZZ__"), ps("-__XX"), ps("-__ZZ")]
    );

    // Error cases from tableau_pybind_test.py.
    let err = Tableau::from_stabilizers(&[ps("Z"), ps("X")], false, false).unwrap_err();
    assert!(err.to_string().contains("anticommute"));

    let long_x = format!("X{}", "_".repeat(500));
    let err = Tableau::from_stabilizers(&[ps("Z"), ps(&long_x)], false, false).unwrap_err();
    assert!(err.to_string().contains("anticommute"));

    let long_zx = format!("Z{}X", "_".repeat(500));
    let err =
        Tableau::from_stabilizers(&[ps("Z_"), ps("-_Z"), ps(&long_zx), ps("ZZ")], false, false)
            .unwrap_err();
    assert!(err.to_string().contains("contradict"));

    let err = Tableau::from_stabilizers(
        &[ps("-Z_"), ps(&long_zx), ps("-__Z"), ps("_Z_"), ps("Z_Z")],
        false,
        false,
    )
    .unwrap_err();
    assert!(err.to_string().contains("redundant"));

    // Imaginary stabilizer error.
    let err = Tableau::from_stabilizers(&[ps("iZ")], false, false).unwrap_err();
    assert!(err.to_string().contains("imaginary"));

    // Underconstrained error.
    assert!(Tableau::from_stabilizers(&[ps("Z_")], false, false).is_err());
    Ok(())
}

#[test]
fn test_iter_all() -> Result<(), StimError> {
    // 0 qubits.
    assert_eq!(
        Tableau::iter_all(0, true)?.collect::<Vec<_>>(),
        vec![Tableau::new(0)?]
    );
    assert_eq!(
        Tableau::iter_all(0, false)?.collect::<Vec<_>>(),
        vec![Tableau::new(0)?]
    );

    // 1 qubit (including re-iteration via &TableauIterator IntoIterator).
    let r = Tableau::iter_all(1, true)?;
    let set1: HashSet<String> = (&r).into_iter().map(|t| t.to_string()).collect();
    let set2: HashSet<String> = (&r).into_iter().map(|t| t.to_string()).collect();
    assert_eq!(set1.len(), 6);
    assert_eq!(set2.len(), 6);
    assert_eq!(Tableau::iter_all(1, false)?.count(), 24);

    // 2 qubits.
    let u2 = Tableau::iter_all(2, true)?;
    assert_eq!((&u2).into_iter().count(), 720);
    assert_eq!(Tableau::iter_all(2, false)?.count(), 11520);
    let unique_u2: HashSet<String> = (&u2).into_iter().map(|t| t.to_string()).collect();
    assert_eq!(unique_u2.len(), 720);

    // 3 qubits unsigned (port of test_iter_3q).
    assert_eq!(Tableau::iter_all(3, true)?.count(), 1_451_520);

    // Out-of-range num_qubits >= 64 returns error.
    assert!(Tableau::iter_all(64, false).is_err());
    Ok(())
}
