use stim_rs::*;

fn ps(text: &str) -> PauliString {
    text.parse().unwrap()
}

fn is_parallel_state_vector(actual: &[(f32, f32)], expected: &[(f32, f32)]) -> bool {
    if actual.len() != expected.len() {
        return false;
    }
    let norm_sq = |v: &[(f32, f32)]| -> f32 { v.iter().map(|&(r, i)| r * r + i * i).sum() };
    assert!((norm_sq(actual).sqrt() - 1.0).abs() < 1e-4);
    assert!((norm_sq(expected).sqrt() - 1.0).abs() < 1e-4);
    // dot(actual, conj(expected))
    let mut dot_re = 0.0f32;
    let mut dot_im = 0.0f32;
    for (&(ar, ai), &(er, ei)) in actual.iter().zip(expected.iter()) {
        dot_re += ar * er + ai * ei;
        dot_im += ai * er - ar * ei;
    }
    let dot_abs = (dot_re * dot_re + dot_im * dot_im).sqrt();
    (dot_abs - 1.0).abs() < 1e-4
}

fn assert_allclose_sv(actual: &[(f32, f32)], expected: &[(f32, f32)], atol: f32) {
    assert_eq!(actual.len(), expected.len());
    for (k, (&(ar, ai), &(er, ei))) in actual.iter().zip(expected.iter()).enumerate() {
        assert!(
            (ar - er).abs() <= atol && (ai - ei).abs() <= atol,
            "mismatch at index {k}: actual=({ar}, {ai}) expected=({er}, {ei})"
        );
    }
}

fn bloch_str(sim: &TableauSimulator, n: usize) -> String {
    (0..n)
        .map(|k| sim.peek_bloch(k).to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn test_basic() -> Result<(), StimError> {
    let mut s = TableauSimulator::new(None);
    assert!(!s.measure(0)?);
    assert!(!s.measure(0)?);
    s.x(&[0])?;
    assert!(s.measure(0)?);
    assert!(s.measure(0)?);
    s.reset(&[0])?;
    assert!(!s.measure(0)?);
    s.h(&[0])?;
    s.h(&[0])?;
    s.sqrt_x(&[1])?;
    s.sqrt_x(&[1])?;
    assert_eq!(s.measure_many(&[0, 1])?, vec![false, true]);
    Ok(())
}

#[test]
fn test_access_tableau() -> Result<(), StimError> {
    let mut s = TableauSimulator::new(None);
    assert_eq!(s.current_inverse_tableau(), Tableau::new(0)?);

    s.h(&[0])?;
    assert_eq!(s.current_inverse_tableau().to_string(), "+-xz-\n| ++\n| ZX");

    s.h(&[0])?;
    assert_eq!(s.current_inverse_tableau(), Tableau::new(1)?);

    s.h(&[1])?;
    s.h(&[1])?;
    assert_eq!(s.current_inverse_tableau(), Tableau::new(2)?);

    s.h(&[2])?;
    let mut expected_sim = TableauSimulator::new(None);
    expected_sim.do_circuit(&Circuit::from_text("H 2")?)?;
    assert_eq!(
        s.current_inverse_tableau(),
        expected_sim.current_inverse_tableau()
    );

    let mut s2 = TableauSimulator::new(None);
    s2.h(&[0])?;
    s2.cnot(&[0, 1])?;
    assert_eq!(
        s2.current_inverse_tableau().to_string(),
        "+-xz-xz-\n| ++ ++\n| ZX _X\n| X_ XZ"
    );
    Ok(())
}

#[test]
fn test_gates_present_match_circuit() -> Result<(), StimError> {
    type GateFn = fn(&mut TableauSimulator, &[usize]) -> Result<(), StimError>;
    let single_qubit_gates: &[(&str, GateFn)] = &[
        ("X", TableauSimulator::x),
        ("Y", TableauSimulator::y),
        ("Z", TableauSimulator::z),
        ("H", TableauSimulator::h),
        ("H_XZ", TableauSimulator::h_xz),
        ("H_XY", TableauSimulator::h_xy),
        ("H_YZ", TableauSimulator::h_yz),
        ("C_XYZ", TableauSimulator::c_xyz),
        ("C_ZYX", TableauSimulator::c_zyx),
        ("SQRT_X", TableauSimulator::sqrt_x),
        ("SQRT_X_DAG", TableauSimulator::sqrt_x_dag),
        ("SQRT_Y", TableauSimulator::sqrt_y),
        ("SQRT_Y_DAG", TableauSimulator::sqrt_y_dag),
        ("S", TableauSimulator::s),
        ("S_DAG", TableauSimulator::s_dag),
    ];

    for &(name, gate_fn) in single_qubit_gates {
        let mut s1 = TableauSimulator::new(None);
        let mut s2 = TableauSimulator::new(None);
        s1.h(&[0])?;
        s2.h(&[0])?;
        s1.cnot(&[0, 1])?;
        s2.cnot(&[0, 1])?;
        gate_fn(&mut s1, &[0])?;
        s2.do_circuit(&Circuit::from_text(&format!("{name} 0"))?)?;
        assert_eq!(
            s1.current_inverse_tableau(),
            s2.current_inverse_tableau(),
            "mismatch for single-qubit gate {name}"
        );
    }

    let two_qubit_gates: &[(&str, GateFn)] = &[
        ("SWAP", TableauSimulator::swap),
        ("ISWAP", TableauSimulator::iswap),
        ("ISWAP_DAG", TableauSimulator::iswap_dag),
        ("XCX", TableauSimulator::xcx),
        ("XCY", TableauSimulator::xcy),
        ("XCZ", TableauSimulator::xcz),
        ("YCX", TableauSimulator::ycx),
        ("YCY", TableauSimulator::ycy),
        ("YCZ", TableauSimulator::ycz),
        ("CNOT", TableauSimulator::cnot),
        ("CX", TableauSimulator::cx),
        ("ZCX", TableauSimulator::zcx),
        ("CY", TableauSimulator::cy),
        ("ZCY", TableauSimulator::zcy),
        ("CZ", TableauSimulator::cz),
        ("ZCZ", TableauSimulator::zcz),
    ];

    for &(name, gate_fn) in two_qubit_gates {
        let mut s1 = TableauSimulator::new(None);
        let mut s2 = TableauSimulator::new(None);
        for k in 0..2 {
            s1.h(&[k])?;
            s2.h(&[k])?;
            s1.cnot(&[k, k + 2])?;
            s2.cnot(&[k, k + 2])?;
        }
        gate_fn(&mut s1, &[0, 1])?;
        s2.do_circuit(&Circuit::from_text(&format!("{name} 0 1"))?)?;
        assert_eq!(
            s1.current_inverse_tableau(),
            s2.current_inverse_tableau(),
            "mismatch for two-qubit gate {name}"
        );
    }
    Ok(())
}

#[test]
fn test_single_qubit_gate_bloch_examples() -> Result<(), StimError> {
    type GateFn = fn(&mut TableauSimulator, &[usize]) -> Result<(), StimError>;
    let cases: &[(&str, GateFn, &str)] = &[
        ("h", TableauSimulator::h, "+Z -Y +X"),
        ("h_xz", TableauSimulator::h_xz, "+Z -Y +X"),
        ("h_xy", TableauSimulator::h_xy, "+Y +X -Z"),
        ("h_yz", TableauSimulator::h_yz, "-X +Z +Y"),
        ("c_xyz", TableauSimulator::c_xyz, "+Y +Z +X"),
        ("c_zyx", TableauSimulator::c_zyx, "+Z +X +Y"),
        ("x", TableauSimulator::x, "+X -Y -Z"),
        ("y", TableauSimulator::y, "-X +Y -Z"),
        ("z", TableauSimulator::z, "-X -Y +Z"),
        ("s", TableauSimulator::s, "+Y -X +Z"),
        ("s_dag", TableauSimulator::s_dag, "-Y +X +Z"),
        ("sqrt_x", TableauSimulator::sqrt_x, "+X +Z -Y"),
        ("sqrt_x_dag", TableauSimulator::sqrt_x_dag, "+X -Z +Y"),
        ("sqrt_y", TableauSimulator::sqrt_y, "-Z +Y +X"),
        ("sqrt_y_dag", TableauSimulator::sqrt_y_dag, "+Z +Y -X"),
    ];

    for &(name, gate_fn, expected) in cases {
        let mut s = TableauSimulator::new(None);
        s.reset_x(&[0])?;
        s.reset_y(&[1])?;
        assert_eq!(bloch_str(&s, 3), "+X +Y +Z");
        gate_fn(&mut s, &[0, 1, 2])?;
        assert_eq!(bloch_str(&s, 3), expected, "mismatch for {name}");
    }

    // Resets
    let mut s = TableauSimulator::new(None);
    s.x(&[0])?;
    s.reset(&[0])?;
    assert_eq!(s.peek_bloch(0), ps("+Z"));
    s.reset_x(&[0])?;
    assert_eq!(s.peek_bloch(0), ps("+X"));
    s.reset_y(&[0])?;
    assert_eq!(s.peek_bloch(0), ps("+Y"));
    s.h(&[0])?;
    s.reset_z(&[0])?;
    assert_eq!(s.peek_bloch(0), ps("+Z"));
    Ok(())
}

#[test]
fn test_two_qubit_gate_bloch_examples() -> Result<(), StimError> {
    type GateFn = fn(&mut TableauSimulator, &[usize]) -> Result<(), StimError>;
    let cases: &[(&str, GateFn, &str)] = &[
        ("swap", TableauSimulator::swap, "+Y +X +X +Z"),
        ("iswap", TableauSimulator::iswap, "+_ +_ +Y +Z"),
        ("iswap_dag", TableauSimulator::iswap_dag, "+_ +_ -Y +Z"),
        ("cnot", TableauSimulator::cnot, "+_ +_ +Z +X"),
        ("zcx", TableauSimulator::zcx, "+_ +_ +Z +X"),
        ("cx", TableauSimulator::cx, "+_ +_ +Z +X"),
        ("cz", TableauSimulator::cz, "+_ +_ +Z +X"),
        ("zcz", TableauSimulator::zcz, "+_ +_ +Z +X"),
        ("cy", TableauSimulator::cy, "+X +Y +Z +X"),
        ("zcy", TableauSimulator::zcy, "+X +Y +Z +X"),
        ("xcx", TableauSimulator::xcx, "+X +Y +Z +X"),
        ("xcy", TableauSimulator::xcy, "+X +Y +_ +_"),
        ("xcz", TableauSimulator::xcz, "+X +Y +_ +_"),
        ("ycx", TableauSimulator::ycx, "+_ +_ +Z +X"),
        ("ycy", TableauSimulator::ycy, "+X +Y +_ +_"),
        ("ycz", TableauSimulator::ycz, "+_ +_ +_ +_"),
    ];

    for &(name, gate_fn, expected) in cases {
        let mut s = TableauSimulator::new(None);
        s.reset_x(&[0, 3])?;
        s.reset_y(&[1])?;
        assert_eq!(bloch_str(&s, 4), "+X +Y +Z +X");
        gate_fn(&mut s, &[0, 1, 2, 3])?;
        assert_eq!(bloch_str(&s, 4), expected, "mismatch for {name}");
    }
    Ok(())
}

#[test]
fn test_do_and_do_circuit() -> Result<(), StimError> {
    let mut s = TableauSimulator::new(None);
    s.do_operation(&Circuit::from_text("S 0")?)?;
    let mut expected = TableauSimulator::new(None);
    expected.s(&[0])?;
    assert_eq!(
        s.current_inverse_tableau(),
        expected.current_inverse_tableau()
    );

    let mut s2 = TableauSimulator::new(None);
    s2.do_circuit(&Circuit::from_text("H 0")?)?;
    assert_eq!(s2.peek_bloch(0), ps("+X"));

    // Repeat block via circuit
    let mut s3 = TableauSimulator::new(None);
    s3.x(&[0])?;
    s3.do_circuit(&Circuit::from_text(
        "REPEAT 100 {\n    CNOT 0 1 1 2 2 3 3 4 4 5 5 6 6 7 7 0\n}",
    )?)?;
    assert_eq!(s3.peek_z(0), 1);
    assert_eq!(s3.peek_z(1), 1);
    assert_eq!(s3.peek_z(2), 1);
    assert_eq!(s3.peek_z(3), -1);
    assert_eq!(s3.peek_z(4), 1);
    assert_eq!(s3.peek_z(5), -1);
    assert_eq!(s3.peek_z(6), 1);
    assert_eq!(s3.peek_z(7), 1);
    Ok(())
}

#[test]
fn test_peek_bloch() -> Result<(), StimError> {
    let mut s = TableauSimulator::new(None);
    assert_eq!(s.peek_bloch(0), ps("+Z"));
    s.x(&[0])?;
    assert_eq!(s.peek_bloch(0), ps("-Z"));
    s.h(&[0])?;
    assert_eq!(s.peek_bloch(0), ps("-X"));
    s.sqrt_x(&[1])?;
    assert_eq!(s.peek_bloch(1), ps("-Y"));
    s.cz(&[0, 1])?;
    assert_eq!(s.peek_bloch(0), ps("+I"));
    assert_eq!(s.peek_bloch(1), ps("+I"));
    Ok(())
}

#[test]
fn test_copy_and_clone() -> Result<(), StimError> {
    let mut s = TableauSimulator::new(None);
    s.h(&[0])?;
    let s2 = s.copy(false, None)?;
    assert_eq!(s.current_inverse_tableau(), s2.current_inverse_tableau());

    let s3 = s.clone();
    assert_eq!(s.current_inverse_tableau(), s3.current_inverse_tableau());
    Ok(())
}

#[test]
fn test_paulis_and_do_pauli_string() -> Result<(), StimError> {
    let mut s = TableauSimulator::new(None);
    let evens: Vec<usize> = (0..22).step_by(2).collect();
    let all22: Vec<usize> = (0..22).collect();
    s.h(&evens)?;
    s.cnot(&all22)?;

    s.do_operation(ps("ZZZ_YYY_XXX"))?;
    s.z(&[0, 1, 2])?;
    s.y(&[4, 5, 6])?;
    s.x(&[8, 9, 10])?;

    s.cnot(&all22)?;
    s.h(&evens)?;
    assert_eq!(s.measure_many(&all22)?, vec![false; 22]);

    let all500: Vec<usize> = (0..500).collect();
    let mut s = TableauSimulator::new(None);
    let z500 = ps(&"Z".repeat(500));
    s.do_operation(&z500)?;
    assert_eq!(s.measure_many(&all500)?, vec![false; 500]);
    s.do_pauli_string(&ps(&"X".repeat(500)))?;
    assert_eq!(s.measure_many(&all500)?, vec![true; 500]);

    let mut s = TableauSimulator::new(None);
    s.do_pauli_string(&ps("IXYZ"))?;
    assert_eq!(s.peek_bloch(0), ps("+Z"));
    assert_eq!(s.peek_bloch(1), ps("-Z"));
    assert_eq!(s.peek_bloch(2), ps("-Z"));
    assert_eq!(s.peek_bloch(3), ps("+Z"));
    Ok(())
}

#[test]
fn test_measure_kickback() -> Result<(), StimError> {
    let mut s = TableauSimulator::new(Some(0));
    assert_eq!(s.measure_kickback(0)?, (false, None));
    assert_eq!(s.measure_kickback(0)?, (false, None));
    assert_eq!(s.current_measurement_record(), vec![false, false]);

    s.h(&[0])?;
    let (m, kick) = s.measure_kickback(0)?;
    assert_eq!(kick, Some(ps("X")));
    assert_eq!(s.measure_kickback(0)?, (m, None));
    assert_eq!(s.current_measurement_record(), vec![false, false, m, m]);

    let mut s = TableauSimulator::new(Some(1));
    s.h(&[0])?;
    s.cnot(&[0, 1])?;
    let (m, kick) = s.measure_kickback(0)?;
    assert_eq!(kick, Some(ps("XX")));
    assert_eq!(s.measure_kickback(0)?, (m, None));

    let mut s = TableauSimulator::new(Some(2));
    s.h(&[0])?;
    s.cnot(&[0, 1])?;
    let (m, kick) = s.measure_kickback(1)?;
    assert_eq!(kick, Some(ps("XX")));
    assert_eq!(s.measure_kickback(0)?, (m, None));
    Ok(())
}

#[test]
fn test_post_select_using_measure_kickback() -> Result<(), StimError> {
    let mut s = TableauSimulator::new(Some(7));
    s.h(&[0])?;
    s.cnot(&[0, 1])?;
    s.cnot(&[0, 2])?;

    let (m, kick) = s.measure_kickback(2)?;
    if !m {
        s.do_pauli_string(&kick.expect("GHZ measurement must be random"))?;
    }
    assert_eq!(s.measure_many(&[0, 1, 2])?, vec![true, true, true]);
    Ok(())
}

#[test]
fn test_measure_kickback_random_branches() -> Result<(), StimError> {
    let mut s = TableauSimulator::new(Some(123));
    // Build a richly entangled 8-qubit Clifford state
    s.do_circuit(&Circuit::from_text(
        "H 0 1 2 3 4 5 6 7\n\
         CZ 0 1 2 3 4 5 6 7\n\
         S 1 3 4 6\n\
         CX 1 2 3 4 5 6 7 0\n\
         H 0 2 4 6\n\
         CY 0 4 1 5 2 6 3 7",
    )?)?;
    assert_eq!(s.peek_z(4), 0);

    let mut post_false = None;
    let mut post_true = None;
    for seed in 0..100u64 {
        if post_false.is_some() && post_true.is_some() {
            break;
        }
        let mut s2 = s.copy(false, Some(seed))?;
        if s2.measure(4)? {
            post_true = Some(s2);
        } else {
            post_false = Some(s2);
        }
    }
    let post_false = post_false.unwrap();
    let post_true = post_true.unwrap();

    let (result, kick) = s.measure_kickback(4)?;
    let kick = kick.expect("expected random measurement kickback");
    assert_eq!(kick.len(), 8);
    if result {
        s.do_pauli_string(&kick)?;
    }
    assert_eq!(
        s.canonical_stabilizers()?,
        post_false.canonical_stabilizers()?
    );
    s.do_pauli_string(&kick)?;
    assert_eq!(
        s.canonical_stabilizers()?,
        post_true.canonical_stabilizers()?
    );
    Ok(())
}

#[test]
fn test_set_num_qubits() -> Result<(), StimError> {
    let mut s = TableauSimulator::new(Some(0));
    s.h(&[0])?;
    s.cnot(&[0, 1])?;
    s.cnot(&[0, 2])?;
    s.cnot(&[0, 3])?;
    let t = s.current_inverse_tableau();
    s.set_num_qubits(8)?;
    s.set_num_qubits(4)?;
    assert_eq!(s.current_inverse_tableau(), t);
    assert_eq!(s.peek_bloch(0), ps("_"));
    s.set_num_qubits(8)?;
    s.set_num_qubits(4)?;
    s.cnot(&[0, 4])?;
    s.set_num_qubits(4)?;
    let b = s.peek_bloch(0);
    assert!(b == ps("+Z") || b == ps("-Z"));
    Ok(())
}

#[test]
fn test_canonical_stabilizers() -> Result<(), StimError> {
    let mut s = TableauSimulator::new(None);
    s.h(&[0])?;
    s.h(&[1])?;
    s.h(&[2])?;
    s.cz(&[0, 1])?;
    s.cz(&[1, 2])?;
    assert_eq!(
        s.canonical_stabilizers()?,
        vec![ps("+X_X"), ps("+ZXZ"), ps("+_ZX")]
    );
    s.s(&[1])?;
    assert_eq!(
        s.canonical_stabilizers()?,
        vec![ps("+X_X"), ps("-ZXY"), ps("+_ZX")]
    );
    Ok(())
}

#[test]
fn test_classical_control_via_circuit() -> Result<(), StimError> {
    let mut s = TableauSimulator::new(None);
    let cx_rec = Circuit::from_text("CNOT rec[-1] 0")?;
    assert!(s.do_circuit(&cx_rec).is_err());

    assert!(!s.measure(1)?);
    s.do_circuit(&cx_rec)?;
    assert!(!s.measure(0)?);

    s.x(&[1])?;
    assert!(s.measure(1)?);
    s.do_circuit(&cx_rec)?;
    assert!(s.measure(0)?);
    Ok(())
}

#[test]
fn test_collision_and_pairing() -> Result<(), StimError> {
    let mut s = TableauSimulator::new(None);
    assert!(matches!(
        s.cnot(&[0, 0]),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(matches!(
        s.swap(&[0, 1, 2, 2]),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(matches!(s.cnot(&[0]), Err(StimError::InvalidArgument(_))));
    assert!(matches!(
        s.swap(&[0, 1, 2]),
        Err(StimError::InvalidArgument(_))
    ));
    s.swap(&[0, 2, 2, 1])?;
    Ok(())
}

#[test]
fn test_is_parallel_state_vector_helper() {
    assert!(is_parallel_state_vector(&[(1.0, 0.0)], &[(1.0, 0.0)]));
    assert!(is_parallel_state_vector(&[(1.0, 0.0)], &[(0.0, 1.0)]));
    assert!(is_parallel_state_vector(&[(0.0, 1.0)], &[(1.0, 0.0)]));
    assert!(!is_parallel_state_vector(
        &[(1.0, 0.0)],
        &[(1.0, 0.0), (2.0, 0.0)]
    ));
    let half = [(0.5, 0.0); 4];
    assert!(is_parallel_state_vector(&half, &half));
    assert!(is_parallel_state_vector(&half, &[(0.0, 0.5); 4]));
    assert!(is_parallel_state_vector(&half, &[(0.0, -0.5); 4]));
    assert!(!is_parallel_state_vector(
        &half,
        &[(0.0, -0.5), (0.0, -0.5), (0.0, -0.5), (0.0, 0.5)]
    ));
    assert!(!is_parallel_state_vector(
        &half,
        &[(1.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0)]
    ));
}

#[test]
fn test_to_state_vector() -> Result<(), StimError> {
    let r2 = std::f32::consts::FRAC_1_SQRT_2;
    let mut s = TableauSimulator::new(None);
    assert!(is_parallel_state_vector(
        &s.state_vector("little")?,
        &[(1.0, 0.0)]
    ));
    s.set_num_qubits(1)?;
    assert!(is_parallel_state_vector(
        &s.state_vector("little")?,
        &[(1.0, 0.0), (0.0, 0.0)]
    ));
    s.set_num_qubits(2)?;
    s.x(&[0])?;
    assert!(is_parallel_state_vector(
        &s.state_vector("little")?,
        &[(0.0, 0.0), (1.0, 0.0), (0.0, 0.0), (0.0, 0.0)]
    ));
    s.h(&[1])?;
    assert!(is_parallel_state_vector(
        &s.state_vector("little")?,
        &[(0.0, 0.0), (r2, 0.0), (0.0, 0.0), (r2, 0.0)]
    ));
    s.h(&[0])?;
    assert!(is_parallel_state_vector(
        &s.state_vector("little")?,
        &[(0.5, 0.0), (-0.5, 0.0), (0.5, 0.0), (-0.5, 0.0)]
    ));
    s.cnot(&[1, 0])?;
    assert!(is_parallel_state_vector(
        &s.state_vector("little")?,
        &[(0.5, 0.0), (-0.5, 0.0), (-0.5, 0.0), (0.5, 0.0)]
    ));
    s.x(&[2])?;
    assert!(is_parallel_state_vector(
        &s.state_vector("little")?,
        &[
            (0.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            (0.5, 0.0),
            (-0.5, 0.0),
            (-0.5, 0.0),
            (0.5, 0.0),
        ]
    ));

    let mut s = TableauSimulator::new(None);
    s.set_num_qubits(3)?;
    s.sqrt_x(&[2])?;
    assert_allclose_sv(
        &s.state_vector("little")?,
        &[
            (r2, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            (0.0, -r2),
            (0.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
        ],
        1e-4,
    );
    assert_allclose_sv(
        &s.state_vector("big")?,
        &[
            (r2, 0.0),
            (0.0, -r2),
            (0.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
        ],
        1e-4,
    );
    assert!(matches!(
        s.state_vector("unknown"),
        Err(StimError::InvalidArgument(_))
    ));

    // Exact precision.
    s.h(&[1])?;
    assert_eq!(
        s.state_vector("little")?,
        vec![
            (0.5, 0.0),
            (0.0, 0.0),
            (0.5, 0.0),
            (0.0, 0.0),
            (0.0, -0.5),
            (0.0, 0.0),
            (0.0, -0.5),
            (0.0, 0.0),
        ]
    );

    // stim.pyi example: x(2); sqrt_x(1, 2)
    let mut s2 = TableauSimulator::new(None);
    s2.x(&[2])?;
    s2.sqrt_x(&[1, 2])?;
    assert_eq!(
        s2.state_vector("little")?,
        vec![
            (0.5, 0.0),
            (0.0, 0.0),
            (0.0, -0.5),
            (0.0, 0.0),
            (0.0, 0.5),
            (0.0, 0.0),
            (0.5, 0.0),
            (0.0, 0.0),
        ]
    );
    Ok(())
}

#[test]
fn test_peek_observable_expectation() -> Result<(), StimError> {
    let mut s = TableauSimulator::new(None);
    s.do_circuit(&Circuit::from_text("H 0\nCNOT 0 1 0 2\nX 0")?)?;

    assert_eq!(s.peek_observable_expectation(&ps("ZZ_"))?, -1);
    assert_eq!(s.peek_observable_expectation(&ps("_ZZ"))?, 1);
    assert_eq!(s.peek_observable_expectation(&ps("Z_Z"))?, -1);
    assert_eq!(s.peek_observable_expectation(&ps("XXX"))?, 1);
    assert_eq!(s.peek_observable_expectation(&ps("-XXX"))?, -1);
    assert_eq!(s.peek_observable_expectation(&ps("YYX"))?, 1);
    assert_eq!(s.peek_observable_expectation(&ps("XYY"))?, -1);

    assert_eq!(s.peek_observable_expectation(&ps(""))?, 1);
    assert_eq!(s.peek_observable_expectation(&ps("-I"))?, -1);
    assert_eq!(s.peek_observable_expectation(&ps("_____"))?, 1);
    assert_eq!(s.peek_observable_expectation(&ps("XXXZZZZZ"))?, 1);
    assert_eq!(s.peek_observable_expectation(&ps("XXXZZZZX"))?, 0);

    assert!(s.peek_observable_expectation(&ps("iZZ")).is_err());
    assert!(s.peek_observable_expectation(&ps("-iZZ")).is_err());
    Ok(())
}

#[test]
fn test_postselect() -> Result<(), StimError> {
    let mut s = TableauSimulator::new(None);
    s.h(&[0])?;
    s.cnot(&[0, 1])?;
    s.postselect_x(&[0], false)?;
    assert_eq!(s.peek_bloch(0), ps("+X"));
    assert_eq!(s.peek_bloch(1), ps("+X"));

    s.postselect_y(&[2, 3, 4], false)?;
    assert_eq!(s.peek_bloch(4), ps("+Y"));
    s.postselect_x(&[8], true)?;
    assert_eq!(s.peek_bloch(8), ps("-X"));

    s.postselect_z(&[9], false)?;
    assert_eq!(s.peek_bloch(9), ps("+Z"));
    assert!(s.postselect_z(&[10], true).is_err());

    s.postselect_y(&[1000], true)?;
    assert_eq!(s.peek_bloch(1000), ps("-Y"));
    Ok(())
}

#[test]
fn test_peek_pauli() -> Result<(), StimError> {
    let mut s = TableauSimulator::new(None);
    assert_eq!(s.peek_x(0), 0);
    assert_eq!(s.peek_y(0), 0);
    assert_eq!(s.peek_z(0), 1);

    assert_eq!(s.peek_x(1000), 0);
    assert_eq!(s.peek_y(1000), 0);
    assert_eq!(s.peek_z(1000), 1);
    // Non-disturbing peek does not expand num_qubits.
    assert_eq!(s.num_qubits(), 0);

    s.h(&[100])?;
    s.z(&[100])?;
    assert_eq!(s.peek_x(100), -1);
    assert_eq!(s.peek_y(100), 0);
    assert_eq!(s.peek_z(100), 0);

    s.h_xy(&[100])?;
    assert_eq!(s.peek_x(100), 0);
    assert_eq!(s.peek_y(100), -1);
    assert_eq!(s.peek_z(100), 0);
    Ok(())
}

#[test]
fn test_do_tableau_and_set_inverse_tableau() -> Result<(), StimError> {
    // Obtain H and CNOT tableaus via helper simulators (H^-1 = H, CNOT^-1 = CNOT).
    let mut helper_h = TableauSimulator::new(None);
    helper_h.h(&[0])?;
    let tab_h = helper_h.current_inverse_tableau();

    let mut helper_cx = TableauSimulator::new(None);
    helper_cx.cnot(&[0, 1])?;
    let tab_cx = helper_cx.current_inverse_tableau();

    let mut s = TableauSimulator::new(None);
    s.do_tableau(&tab_h, &[0])?;
    assert_eq!(s.peek_bloch(0), ps("+X"));
    s.do_tableau(&tab_cx, &[0, 1])?;
    assert_eq!(s.peek_bloch(0), ps("+I"));
    assert_eq!(s.peek_observable_expectation(&ps("XX"))?, 1);
    assert_eq!(s.peek_observable_expectation(&ps("ZZ"))?, 1);

    assert!(matches!(
        s.do_tableau(&Tableau::new(1)?, &[1, 2]),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(matches!(
        s.do_tableau(&Tableau::new(3)?, &[2, 3, 2]),
        Err(StimError::InvalidArgument(_))
    ));
    s.do_tableau(&Tableau::new(0)?, &[])?;

    // Cyclic 3-qubit rotation example from stim.pyi:
    // Forward rot3 sends q0->q1, q1->q2, q2->q0, whose inverse sends q1->q0, q2->q1, q0->q2
    // i.e. SWAP 0 1 then SWAP 1 2 -> inverse of that is rot3!
    let mut helper_rot3 = TableauSimulator::new(None);
    helper_rot3.swap(&[0, 1])?;
    helper_rot3.swap(&[1, 2])?;
    let rot3 = helper_rot3.current_inverse_tableau();

    let mut sim = TableauSimulator::new(None);
    sim.h(&[1])?;
    sim.h_yz(&[2])?;
    assert_eq!(bloch_str(&sim, 4), "+Z +X +Y +Z");
    sim.do_tableau(&rot3, &[1, 2, 3])?;
    assert_eq!(bloch_str(&sim, 4), "+Z +Z +X +Y");
    sim.do_tableau(&rot3, &[1, 2, 3])?;
    assert_eq!(bloch_str(&sim, 4), "+Z +Y +Z +X");

    // set_inverse_tableau round-trip
    let mut sim2 = TableauSimulator::new(None);
    sim2.set_inverse_tableau(&rot3);
    assert_eq!(sim2.current_inverse_tableau(), rot3);
    Ok(())
}

#[test]
fn test_c_xyz_zyx_and_gate_aliases() -> Result<(), StimError> {
    let mut s = TableauSimulator::new(None);
    s.c_xyz(&[0, 2])?;
    s.c_zyx(&[1, 2])?;
    assert_eq!(s.peek_bloch(0), ps("X"));
    assert_eq!(s.peek_bloch(1), ps("Y"));
    assert_eq!(s.peek_bloch(2), ps("Z"));

    let mut s = TableauSimulator::new(None);
    s.h_xz(&[0])?;
    assert_eq!(s.peek_bloch(0), ps("X"));

    s.zcx(&[0, 1])?;
    assert_eq!(s.canonical_stabilizers()?, vec![ps("+XX"), ps("+ZZ")]);
    s.cx(&[0, 1])?;
    assert_eq!(s.canonical_stabilizers()?, vec![ps("+X_"), ps("+_Z")]);

    s.zcy(&[0, 1])?;
    assert_eq!(s.canonical_stabilizers()?, vec![ps("+XY"), ps("+ZZ")]);

    s.zcz(&[0, 1])?;
    assert_eq!(s.canonical_stabilizers()?, vec![ps("-XY"), ps("+ZZ")]);
    Ok(())
}

#[test]
fn test_num_qubits() -> Result<(), StimError> {
    let mut s = TableauSimulator::new(None);
    assert_eq!(s.num_qubits(), 0);
    s.cx(&[3, 1])?;
    assert_eq!(s.num_qubits(), 4);
    Ok(())
}

#[test]
fn test_set_state_from_state_vector() -> Result<(), StimError> {
    let mut s = TableauSimulator::new(None);
    let expected = [
        (0.5, 0.0),
        (0.5, 0.0),
        (0.0, 0.0),
        (0.0, 0.0),
        (-0.5, 0.0),
        (0.5, 0.0),
        (0.0, 0.0),
        (0.0, 0.0),
    ];
    s.set_state_from_state_vector(&expected, "little")?;
    assert_allclose_sv(&s.state_vector("little")?, &expected, 1e-6);

    // Big-endian test
    let r2 = std::f32::consts::FRAC_1_SQRT_2;
    s.set_state_from_state_vector(&[(r2, 0.0), (0.0, r2), (0.0, 0.0), (0.0, 0.0)], "big")?;
    assert_eq!(s.peek_bloch(0), ps("+Z"));
    assert_eq!(s.peek_bloch(1), ps("+Y"));

    // Error cases
    assert!(s.set_state_from_state_vector(&[], "little").is_err());
    assert!(s
        .set_state_from_state_vector(&[(1.0, 0.0), (0.0, 0.0), (0.0, 0.0)], "little")
        .is_err());
    assert!(s
        .set_state_from_state_vector(&[(r2, 0.0), (0.5, 0.5)], "little")
        .is_err());
    assert!(s
        .set_state_from_state_vector(&[(1.0, 0.0), (1.0, 0.0), (1.0, 0.0), (0.0, 0.0)], "little")
        .is_err());
    assert!(matches!(
        s.set_state_from_state_vector(&[(1.0, 0.0)], "middle"),
        Err(StimError::InvalidArgument(_))
    ));
    Ok(())
}

#[test]
fn test_set_state_from_stabilizers() -> Result<(), StimError> {
    let r2 = std::f32::consts::FRAC_1_SQRT_2;
    let mut s = TableauSimulator::new(None);
    s.set_state_from_stabilizers(&[], false, false)?;
    assert_eq!(s.current_inverse_tableau(), Tableau::new(0)?);

    s.set_state_from_stabilizers(&[ps("XXX"), ps("_ZZ"), ps("ZZ_")], false, false)?;
    assert_allclose_sv(
        &s.state_vector("little")?,
        &[
            (r2, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            (r2, 0.0),
        ],
        1e-6,
    );

    // Redundant & underconstrained
    let stabs = vec![ps("XX_"), ps("ZZ_"), ps("-YY_"), ps("")];
    assert!(s.set_state_from_stabilizers(&stabs, false, false).is_err());
    assert!(s.set_state_from_stabilizers(&stabs, true, false).is_err());
    s.set_state_from_stabilizers(&stabs, true, true)?;
    assert_eq!(s.num_qubits(), 3);
    assert_eq!(s.peek_observable_expectation(&ps("XX_"))?, 1);
    assert_eq!(s.peek_observable_expectation(&ps("ZZ_"))?, 1);

    // Imaginary, contradictory, anticommuting
    assert!(s
        .set_state_from_stabilizers(&[ps("iZ")], false, false)
        .is_err());
    assert!(s
        .set_state_from_stabilizers(&[ps("+Z"), ps("-Z")], true, true)
        .is_err());
    assert!(s
        .set_state_from_stabilizers(&[ps("+Z"), ps("+X")], true, true)
        .is_err());
    Ok(())
}

#[test]
// The expected bits come from the Linux wheel. Stim draws noise through the C++ standard library's
// random distributions, whose output differs between implementations (libstdc++, libc++, MSVC).
#[cfg_attr(
    not(all(target_os = "linux", target_env = "gnu")),
    ignore = "seeded output depends on the C++ standard library"
)]
fn test_seed_matches_official_python() -> Result<(), StimError> {
    let run_h_meas = |seed: u64| -> Result<Vec<bool>, StimError> {
        let mut s = TableauSimulator::new(Some(seed));
        let mut bits = Vec::with_capacity(32);
        for _ in 0..32 {
            s.h(&[0])?;
            bits.push(s.measure(0)?);
        }
        Ok(bits)
    };

    // Exact expected values obtained from official python stim (same Stim HEAD).
    let expected_seed_0 = vec![
        false, true, false, false, false, true, true, false, false, true, false, true, true, false,
        true, false, false, false, true, false, true, false, true, true, false, false, true, true,
        true, true, true, true,
    ];
    let expected_seed_1 = vec![
        true, true, true, true, true, true, true, false, true, true, false, false, false, true,
        true, true, false, false, true, false, false, false, true, true, false, true, true, false,
        true, true, false, false,
    ];
    let expected_seed_12345 = vec![
        false, true, false, false, true, false, false, true, true, false, false, true, true, true,
        false, false, true, false, false, true, true, false, false, false, false, false, true,
        true, true, true, true, true,
    ];

    assert_eq!(run_h_meas(0)?, expected_seed_0);
    assert_eq!(run_h_meas(1)?, expected_seed_1);
    assert_eq!(run_h_meas(12345)?, expected_seed_12345);

    // Seeded noise channels exact comparison with Python (seed=42)
    let mut sn = TableauSimulator::new(Some(42));
    let q16: Vec<usize> = (0..16).collect();
    sn.x_error(&q16, 0.4)?;
    sn.y_error(&q16, 0.4)?;
    sn.z_error(&q16, 0.4)?;
    sn.depolarize1(&q16, 0.5)?;
    sn.depolarize2(&q16, 0.5)?;
    assert_eq!(
        sn.measure_many(&q16)?,
        vec![
            false, false, false, false, false, false, true, true, false, false, false, false, true,
            true, true, true,
        ]
    );

    // Seeded measure_observable exact comparison with Python (seed=99)
    let mut so = TableauSimulator::new(Some(99));
    so.h(&[0])?;
    so.cnot(&[0, 1])?;
    let xx = ps("XX");
    let mut obs_bits = Vec::with_capacity(32);
    for _ in 0..32 {
        obs_bits.push(so.measure_observable(&xx, 0.3)?);
    }
    assert_eq!(
        obs_bits,
        vec![
            true, false, true, false, false, false, false, false, false, false, false, false,
            false, false, false, false, false, false, true, false, false, false, false, false,
            true, true, false, true, false, true, false, true,
        ]
    );
    Ok(())
}

#[test]
fn test_copy_rng_and_seed_modes() -> Result<(), StimError> {
    // copy_rng=true copies PRNG state
    let mut s1 = TableauSimulator::new(Some(0));
    let mut s2 = s1.copy(true, None)?;
    for _ in 0..100 {
        s1.h(&[0])?;
        s2.h(&[0])?;
        assert_eq!(s1.measure(0)?, s2.measure(0)?);
    }

    // copy_rng=false, seed=None uses fresh entropy
    let mut s1 = TableauSimulator::new(Some(0));
    let mut s2 = s1.copy(false, None)?;
    let mut saw_same = false;
    let mut saw_diff = false;
    for _ in 0..100 {
        s1.h(&[0])?;
        s2.h(&[0])?;
        if s1.measure(0)? == s2.measure(0)? {
            saw_same = true;
        } else {
            saw_diff = true;
        }
    }
    assert!(saw_same && saw_diff);

    // copy_rng=false, seed=Some(1) matches TableauSimulator::new(Some(1))
    let mut s1 = TableauSimulator::new(Some(0));
    let mut s2 = TableauSimulator::new(Some(1));
    let mut s3 = s1.copy(false, Some(1))?;
    let mut saw_same = false;
    let mut saw_diff = false;
    for _ in 0..100 {
        s1.h(&[0])?;
        s2.h(&[0])?;
        s3.h(&[0])?;
        let m1 = s1.measure(0)?;
        let m2 = s2.measure(0)?;
        let m3 = s3.measure(0)?;
        assert_eq!(m2, m3);
        if m1 == m3 {
            saw_same = true;
        } else {
            saw_diff = true;
        }
    }
    assert!(saw_same && saw_diff);

    // copy_rng=true + seed=Some(_) is an error
    let s = TableauSimulator::new(None);
    assert!(matches!(
        s.copy(true, Some(0)),
        Err(StimError::InvalidArgument(_))
    ));
    Ok(())
}

#[test]
fn test_measure_observable() -> Result<(), StimError> {
    let mut s = TableauSimulator::new(Some(0));

    assert!(matches!(
        s.measure_observable(&ps("XX"), -0.1),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(matches!(
        s.measure_observable(&ps("XX"), 1.1),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(matches!(
        s.measure_observable(&ps("XX"), f64::NAN),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(s.measure_observable(&ps("iXX"), 0.0).is_err());

    s.h(&[0])?;
    s.cnot(&[0, 1])?;
    assert!(!s.measure_observable(&ps("ZZ"), 0.0)?);
    assert!(s.measure_observable(&ps("YY"), 0.0)?);
    assert!(s.measure_observable(&ps("-"), 0.0)?);
    assert!(!s.measure_observable(&PauliString::new(0)?, 0.0)?);
    assert!(!s.measure_observable(&PauliString::new(2)?, 0.0)?);
    assert!(!s.measure_observable(&PauliString::new(5)?, 0.0)?);

    let id0 = PauliString::new(0)?;
    let mut count = 0usize;
    for _ in 0..1000 {
        if s.measure_observable(&id0, 0.1)? {
            count += 1;
        }
    }
    assert!((25..=300).contains(&count));
    Ok(())
}

#[test]
fn test_noise_methods() -> Result<(), StimError> {
    // x_error
    let mut s = TableauSimulator::new(Some(0));
    assert_eq!(s.peek_bloch(0), ps("+Z"));
    s.x_error(&[0, 1, 2], 0.0)?;
    assert_eq!(s.peek_bloch(0), ps("+Z"));
    s.x_error(&[0], 1.0)?;
    assert_eq!(s.peek_bloch(0), ps("-Z"));
    assert!(matches!(
        s.x_error(&[0], -0.1),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(matches!(
        s.x_error(&[0], 1.1),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(matches!(
        s.x_error(&[], f64::NAN),
        Err(StimError::InvalidArgument(_))
    ));

    // z_error
    let mut s = TableauSimulator::new(Some(0));
    s.reset_x(&[0])?;
    assert_eq!(s.peek_bloch(0), ps("+X"));
    s.z_error(&[0], 0.0)?;
    assert_eq!(s.peek_bloch(0), ps("+X"));
    s.z_error(&[0], 1.0)?;
    assert_eq!(s.peek_bloch(0), ps("-X"));
    assert!(matches!(
        s.z_error(&[0], -0.1),
        Err(StimError::InvalidArgument(_))
    ));

    // y_error
    let mut s = TableauSimulator::new(Some(0));
    s.reset_y(&[0])?;
    assert_eq!(s.peek_bloch(0), ps("+Y"));
    s.y_error(&[0], 0.0)?;
    assert_eq!(s.peek_bloch(0), ps("+Y"));
    s.y_error(&[0], 1.0)?;
    assert_eq!(s.peek_bloch(0), ps("+Y")); // Y stabilizes |i>
    s.reset_z(&[0])?;
    s.y_error(&[0], 1.0)?;
    assert_eq!(s.peek_bloch(0), ps("-Z"));
    assert!(matches!(
        s.y_error(&[0], 2.0),
        Err(StimError::InvalidArgument(_))
    ));

    // depolarize1
    let mut s = TableauSimulator::new(Some(0));
    s.h(&[0])?;
    s.cnot(&[0, 1])?;
    let t = s.current_inverse_tableau();
    s.depolarize1(&[0], 0.0)?;
    assert_eq!(s.current_inverse_tableau(), t);
    s.depolarize1(&[0], 1.0)?;
    assert_ne!(s.current_inverse_tableau(), t);
    assert!(matches!(
        s.depolarize1(&[0], -0.01),
        Err(StimError::InvalidArgument(_))
    ));

    // depolarize2
    let mut s = TableauSimulator::new(Some(0));
    s.h(&[0, 1])?;
    s.cnot(&[0, 2, 1, 3])?;
    let t = s.current_inverse_tableau();
    s.depolarize2(&[0, 1], 0.0)?;
    assert_eq!(s.current_inverse_tableau(), t);
    assert!(matches!(
        s.depolarize2(&[1], 1.0),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(matches!(
        s.depolarize2(&[1, 1], 1.0),
        Err(StimError::InvalidArgument(_))
    ));
    assert_eq!(s.current_inverse_tableau(), t);
    s.depolarize2(&[0, 1], 1.0)?;
    assert_ne!(s.current_inverse_tableau(), t);
    assert!(matches!(
        s.depolarize2(&[0, 1], 1.5),
        Err(StimError::InvalidArgument(_))
    ));
    Ok(())
}

#[test]
fn test_bad_inverse_padding_issue_is_fixed() -> Result<(), StimError> {
    let qs: Vec<usize> = (0..467).collect();
    let mut sim = TableauSimulator::new(None);
    sim.h(&qs)?;
    let stabs = sim.canonical_stabilizers()?;
    assert_eq!(stabs.len(), 467);
    assert_eq!(stabs[466], ps(&format!("{}X", "_".repeat(466))));
    Ok(())
}

#[test]
fn test_postselect_observable() -> Result<(), StimError> {
    let mut sim = TableauSimulator::new(None);
    assert_eq!(sim.peek_bloch(0), ps("+Z"));

    sim.postselect_observable(&ps("+X"), false)?;
    assert_eq!(sim.peek_bloch(0), ps("+X"));

    sim.postselect_observable(&ps("+Z"), false)?;
    assert_eq!(sim.peek_bloch(0), ps("+Z"));

    sim.postselect_observable(&ps("-X"), false)?;
    assert_eq!(sim.peek_bloch(0), ps("-X"));

    sim.postselect_observable(&ps("+Z"), false)?;
    assert_eq!(sim.peek_bloch(0), ps("+Z"));

    sim.postselect_observable(&ps("-X"), true)?;
    assert_eq!(sim.peek_bloch(0), ps("+X"));

    assert!(sim.postselect_observable(&ps("-X"), false).is_err());
    assert_eq!(sim.peek_bloch(0), ps("+X"));

    assert!(sim.postselect_observable(&ps("iZ"), false).is_err());
    assert_eq!(sim.peek_bloch(0), ps("+X"));

    sim.postselect_observable(&ps("+XX"), false)?;
    sim.postselect_observable(&ps("+ZZ"), false)?;
    assert_eq!(sim.peek_observable_expectation(&ps("+YY"))?, -1);
    Ok(())
}

#[test]
fn test_bounds_and_safety_checks() -> Result<(), StimError> {
    let mut sim = TableauSimulator::new(None);
    let too_big = 1usize << 24;

    assert!(matches!(
        sim.h(&[too_big]),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(matches!(
        sim.cnot(&[0, too_big]),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(matches!(
        sim.measure(too_big),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(matches!(
        sim.measure_many(&[too_big]),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(matches!(
        sim.measure_kickback(too_big),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(matches!(
        sim.postselect_x(&[too_big], false),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(matches!(
        sim.postselect_y(&[too_big], false),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(matches!(
        sim.postselect_z(&[too_big], false),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(matches!(
        sim.set_num_qubits(too_big),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(matches!(
        sim.do_tableau(&Tableau::new(1)?, &[too_big]),
        Err(StimError::InvalidArgument(_))
    ));

    // State vector refuses huge qubit counts cleanly instead of overflowing / OOMing.
    sim.set_num_qubits(30)?;
    assert!(sim.state_vector("little").is_err());

    // Empty slices are valid no-ops.
    let mut empty = TableauSimulator::new(None);
    empty.h(&[])?;
    empty.cnot(&[])?;
    empty.x_error(&[], 0.5)?;
    empty.depolarize2(&[], 0.5)?;
    empty.postselect_x(&[], false)?;
    assert_eq!(empty.measure_many(&[])?, Vec::<bool>::new());
    assert_eq!(empty.num_qubits(), 0);
    Ok(())
}

#[test]
fn test_do_operation_repeat_block_and_circuit_item() -> Result<(), StimError> {
    let c = Circuit::from_text(
        "X 0
         REPEAT 3 {
             M 0
             X 0
         }
         REPEAT 2 {
             H 0
         }",
    )?;

    // Passing CircuitItem by value and by reference (matches official Python stim output).
    let mut s = TableauSimulator::new(None);
    let item0 = c.get(0).unwrap();
    let item1 = c.get(1).unwrap();
    let item2 = c.get(2).unwrap();
    s.do_operation(&item0)?;
    s.do_operation(item1)?;
    assert_eq!(s.current_measurement_record(), vec![true, false, true]);
    assert_eq!(s.peek_bloch(0), ps("+Z"));
    s.do_operation(&item2)?;
    assert_eq!(s.peek_bloch(0), ps("+Z"));

    // Passing CircuitRepeatBlock by reference and by value.
    let mut s2 = TableauSimulator::new(None);
    let block = CircuitRepeatBlock::new(3, Circuit::from_text("X 0\nM 0")?, "")?;
    s2.do_operation(&block)?;
    assert_eq!(s2.current_measurement_record(), vec![true, false, true]);
    s2.do_operation(block)?;
    assert_eq!(
        s2.current_measurement_record(),
        vec![true, false, true, false, true, false]
    );

    // Iterating items of a circuit into do_operation matches do_circuit.
    let mut s3 = TableauSimulator::new(Some(7));
    let mut s4 = TableauSimulator::new(Some(7));
    for item in c.iter() {
        s3.do_operation(item)?;
    }
    s4.do_circuit(&c)?;
    assert_eq!(
        s3.current_measurement_record(),
        s4.current_measurement_record()
    );
    assert_eq!(s3.current_inverse_tableau(), s4.current_inverse_tableau());
    Ok(())
}
