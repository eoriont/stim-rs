use stim_rs::{
    BitTable, Circuit, CircuitInstruction, CircuitRepeatBlock, FlipSimulator,
    FlipSimulatorExportOptions, FlipSimulatorOptions, PauliString, StimError, SurfaceCodeConfig,
};

fn count_pauli_chars(flips: &[PauliString], qubit: usize) -> [usize; 4] {
    let mut counts = [0usize; 4];
    for p in flips {
        let s = p.to_string();
        let ch = s.as_bytes()[1 + qubit] as char;
        match ch {
            '_' | 'I' => counts[0] += 1,
            'X' => counts[1] += 1,
            'Y' => counts[2] += 1,
            'Z' => counts[3] += 1,
            other => panic!("unexpected pauli char {other}"),
        }
    }
    counts
}

#[test]
fn get_measurement_flips_basic() -> Result<(), StimError> {
    let mut s = FlipSimulator::new(11, FlipSimulatorOptions::default())?;
    assert_eq!(s.num_measurements(), 0);
    assert_eq!(s.num_qubits(), 0);
    assert_eq!(s.batch_size(), 11);

    s.do_circuit(&Circuit::from_text("X_ERROR(1) 100\nM 100")?)?;
    assert_eq!(s.num_measurements(), 1);
    assert_eq!(s.num_qubits(), 101);
    assert_eq!(s.batch_size(), 11);

    let m = s.get_measurement_flips(Some(0), None)?;
    assert_eq!((m.rows(), m.cols()), (1, 11));
    assert_eq!(m.row_bools(0), vec![true; 11]);
    assert_eq!(s.num_measurements(), 1);
    assert_eq!(s.num_qubits(), 101);
    assert_eq!(s.batch_size(), 11);
    Ok(())
}

#[test]
fn get_measurement_flips_selectors_and_errors() -> Result<(), StimError> {
    let mut sim = FlipSimulator::new(
        8,
        FlipSimulatorOptions {
            disable_stabilizer_randomization: true,
            ..Default::default()
        },
    )?;
    sim.do_circuit(&Circuit::from_text("X_ERROR(1) 1\nM 0 1")?)?;

    assert_eq!(
        sim.get_measurement_flips(Some(0), None)?.row_bools(0),
        vec![false; 8]
    );
    assert_eq!(
        sim.get_measurement_flips(Some(1), None)?.row_bools(0),
        vec![true; 8]
    );
    let inst = sim.get_measurement_flips(None, Some(3))?;
    assert_eq!((inst.rows(), inst.cols()), (2, 1));
    assert!(!inst.get(0, 0));
    assert!(inst.get(1, 0));

    let single = sim.get_measurement_flips(Some(1), Some(3))?;
    assert_eq!((single.rows(), single.cols()), (1, 1));
    assert!(single.get(0, 0));

    assert!(sim.get_measurement_flips(Some(2), None).is_err());
    assert!(sim.get_measurement_flips(None, Some(8)).is_err());
    Ok(())
}

#[test]
fn stabilizer_randomization() -> Result<(), StimError> {
    let mut s = FlipSimulator::new(
        256,
        FlipSimulatorOptions {
            num_qubits: 10,
            disable_stabilizer_randomization: true,
            ..Default::default()
        },
    )?;
    let id10 = PauliString::new(10)?;
    assert_eq!(s.peek_pauli_flips(None)?, vec![id10; 256]);
    s.do_circuit(&Circuit::from_text("R 19")?)?;
    let id20 = PauliString::new(20)?;
    assert_eq!(s.peek_pauli_flips(None)?, vec![id20; 256]);

    // With stabilizer randomization enabled (default), initial Pauli flips are I or Z with ~50% Z.
    let mut s = FlipSimulator::new(
        256,
        FlipSimulatorOptions {
            num_qubits: 10,
            disable_stabilizer_randomization: false,
            seed: Some(1234),
        },
    )?;
    let flips = s.peek_pauli_flips(None)?;
    assert_eq!(flips.len(), 256);
    let mut z_count = 0usize;
    for q in 0..10 {
        let c = count_pauli_chars(&flips, q);
        assert_eq!(c[1], 0);
        assert_eq!(c[2], 0);
        z_count += c[3];
    }
    let ratio = z_count as f64 / (256.0 * 10.0);
    assert!(ratio > 0.2 && ratio < 0.8, "unexpected Z ratio {ratio}");

    s.do_circuit(&Circuit::from_text("R 19")?)?;
    let flips = s.peek_pauli_flips(None)?;
    assert_eq!(flips[0].len(), 20);
    let mut z_count2 = 0usize;
    for q in 0..20 {
        let c = count_pauli_chars(&flips, q);
        assert_eq!(c[1], 0);
        assert_eq!(c[2], 0);
        z_count2 += c[3];
    }
    let ratio2 = z_count2 as f64 / (256.0 * 20.0);
    assert!(ratio2 > 0.2 && ratio2 < 0.8, "unexpected Z ratio {ratio2}");
    Ok(())
}

#[test]
fn get_detector_flips() -> Result<(), StimError> {
    let mut s = FlipSimulator::new(11, FlipSimulatorOptions::default())?;
    assert_eq!(s.num_measurements(), 0);
    assert_eq!(s.num_qubits(), 0);
    assert_eq!(s.batch_size(), 11);

    s.do_circuit(&Circuit::from_text(
        "X_ERROR(1) 25\nM 24 25\nDETECTOR rec[-1]\nDETECTOR rec[-1]\nDETECTOR rec[-1]",
    )?)?;
    assert_eq!(s.num_measurements(), 2);
    assert_eq!(s.num_detectors(), 3);
    assert_eq!(s.num_qubits(), 26);
    assert_eq!(s.batch_size(), 11);

    let all = s.get_detector_flips(None, None)?;
    assert_eq!((all.rows(), all.cols()), (3, 11));
    assert_eq!(all.to_bools(), vec![vec![true; 11]; 3]);

    let det1 = s.get_detector_flips(Some(1), None)?;
    assert_eq!((det1.rows(), det1.cols()), (1, 11));
    assert_eq!(det1.row_bools(0), vec![true; 11]);

    let inst1 = s.get_detector_flips(None, Some(1))?;
    assert_eq!((inst1.rows(), inst1.cols()), (3, 1));
    assert_eq!(inst1.to_bools(), vec![vec![true]; 3]);

    let one = s.get_detector_flips(Some(1), Some(1))?;
    assert_eq!((one.rows(), one.cols()), (1, 1));
    assert!(one.get(0, 0));

    assert!(s.get_detector_flips(Some(3), None).is_err());
    assert!(s.get_detector_flips(None, Some(11)).is_err());
    Ok(())
}

#[test]
fn get_observable_flips() -> Result<(), StimError> {
    let mut s = FlipSimulator::new(11, FlipSimulatorOptions::default())?;
    assert_eq!(s.num_observables(), 0);

    s.do_circuit(&Circuit::from_text(
        "X_ERROR(1) 25\nM 24 25\nOBSERVABLE_INCLUDE(2) rec[-1]",
    )?)?;
    assert_eq!(s.num_measurements(), 2);
    assert_eq!(s.num_detectors(), 0);
    assert_eq!(s.num_observables(), 3);
    assert_eq!(s.num_qubits(), 26);
    assert_eq!(s.batch_size(), 11);

    assert_eq!(
        s.get_observable_flips(Some(1), None)?.row_bools(0),
        vec![false; 11]
    );
    assert_eq!(
        s.get_observable_flips(Some(2), None)?.row_bools(0),
        vec![true; 11]
    );
    let inst1 = s.get_observable_flips(None, Some(1))?;
    assert_eq!(inst1.to_bools(), vec![vec![false], vec![false], vec![true]]);
    assert!(!s.get_observable_flips(Some(1), Some(1))?.get(0, 0));
    assert!(s.get_observable_flips(Some(2), Some(1))?.get(0, 0));

    assert!(s.get_observable_flips(Some(3), None).is_err());
    assert!(s.get_observable_flips(None, Some(11)).is_err());
    Ok(())
}

#[test]
fn peek_pauli_flips_statistics() -> Result<(), StimError> {
    let mut sim = FlipSimulator::new(
        500,
        FlipSimulatorOptions {
            disable_stabilizer_randomization: true,
            seed: Some(101),
            ..Default::default()
        },
    )?;
    sim.do_circuit(&Circuit::from_text(
        "X_ERROR(0.3) 1\nY_ERROR(0.3) 2\nZ_ERROR(0.3) 3\nDEPOLARIZE1(0.3) 4",
    )?)?;
    assert_eq!(sim.num_qubits(), 5);
    assert_eq!(sim.batch_size(), 500);

    let flips = sim.peek_pauli_flips(None)?;
    assert_eq!(flips.len(), 500);
    assert_eq!(flips[0].len(), 5);

    let c0 = count_pauli_chars(&flips, 0);
    let c1 = count_pauli_chars(&flips, 1);
    let c2 = count_pauli_chars(&flips, 2);
    let c3 = count_pauli_chars(&flips, 3);
    let c4 = count_pauli_chars(&flips, 4);

    assert_eq!(c0, [500, 0, 0, 0]);
    assert_eq!(c1[2], 0);
    assert_eq!(c1[3], 0);
    assert!(c1[0] > 250 && c1[0] < 450 && c1[1] > 0);
    assert_eq!(c2[1], 0);
    assert_eq!(c2[3], 0);
    assert!(c2[0] > 250 && c2[0] < 450 && c2[2] > 0);
    assert_eq!(c3[1], 0);
    assert_eq!(c3[2], 0);
    assert!(c3[0] > 250 && c3[0] < 450 && c3[3] > 0);
    assert!(c4[0] > 250 && c4[0] < 450 && c4[1] > 0 && c4[2] > 0 && c4[3] > 0);

    assert_eq!(sim.peek_pauli_flips(Some(0))?, vec![flips[0].clone()]);
    assert!(sim.peek_pauli_flips(Some(500)).is_err());
    Ok(())
}

#[test]
fn set_pauli_flip_and_errors() -> Result<(), StimError> {
    let mut sim = FlipSimulator::new(
        2,
        FlipSimulatorOptions {
            num_qubits: 3,
            disable_stabilizer_randomization: true,
            ..Default::default()
        },
    )?;
    let p = |s: &str| s.parse::<PauliString>().unwrap();
    assert_eq!(sim.peek_pauli_flips(None)?, vec![p("___"), p("___")]);

    sim.set_pauli_flip('X', 2, 0)?;
    assert_eq!(sim.peek_pauli_flips(None)?, vec![p("__X"), p("___")]);

    sim.set_pauli_flip(3u8, 1, 1)?;
    assert_eq!(sim.peek_pauli_flips(None)?, vec![p("__X"), p("_Z_")]);

    sim.set_pauli_flip(2u8, 0, 1)?;
    assert_eq!(sim.peek_pauli_flips(None)?, vec![p("__X"), p("YZ_")]);

    sim.set_pauli_flip("X", 0, 1)?;
    assert_eq!(sim.peek_pauli_flips(None)?, vec![p("__X"), p("XZ_")]);

    sim.set_pauli_flip(0u8, 2, 0)?;
    assert_eq!(sim.peek_pauli_flips(None)?, vec![p("___"), p("XZ_")]);

    // Auto-expansion when qubit_index >= num_qubits.
    sim.set_pauli_flip('X', 4, 0)?;
    assert_eq!(sim.num_qubits(), 5);
    assert_eq!(sim.peek_pauli_flips(None)?, vec![p("____X"), p("XZ___")]);

    // Invalid paulis & out-of-range indices.
    assert!(sim.set_pauli_flip(4u8, 0, 0).is_err());
    assert!(sim.set_pauli_flip('R', 0, 0).is_err());
    assert!(sim.set_pauli_flip("XY", 0, 0).is_err());
    assert!(sim.set_pauli_flip('X', 0, 2).is_err());
    assert!(sim.set_pauli_flip('X', u32::MAX as usize, 0).is_err());
    Ok(())
}

#[test]
fn broadcast_pauli_errors_deterministic_and_errors() -> Result<(), StimError> {
    let p = |s: &str| s.parse::<PauliString>().unwrap();

    // Test with chars & strings, then with u8 codes.
    for use_ints in [false, true] {
        let mut sim = FlipSimulator::new(
            2,
            FlipSimulatorOptions {
                num_qubits: 3,
                disable_stabilizer_randomization: true,
                ..Default::default()
            },
        )?;
        let m1 = BitTable::from_rows(&[[true, false], [false, false], [true, true]], 2)?;
        if use_ints {
            sim.broadcast_pauli_errors(1u8, &m1, 1.0)?;
        } else {
            sim.broadcast_pauli_errors('X', &m1, 1.0)?;
        }
        assert_eq!(sim.peek_pauli_flips(None)?, vec![p("+X_X"), p("+__X")]);

        let m2 = BitTable::from_rows(&[[true, true], [true, false], [false, false]], 2)?;
        if use_ints {
            sim.broadcast_pauli_errors(3u8, &m2, 1.0)?;
        } else {
            sim.broadcast_pauli_errors("Z", &m2, 1.0)?;
        }
        assert_eq!(sim.peek_pauli_flips(None)?, vec![p("+YZX"), p("+Z_X")]);

        let m3 = BitTable::from_rows(&[[true, false], [false, true], [false, true]], 2)?;
        if use_ints {
            sim.broadcast_pauli_errors(2u8, &m3, 1.0)?;
        } else {
            sim.broadcast_pauli_errors('Y', &m3, 1.0)?;
        }
        assert_eq!(sim.peek_pauli_flips(None)?, vec![p("+_ZX"), p("+ZYZ")]);

        let m4 = BitTable::from_rows(&[[true, true], [false, true], [true, true]], 2)?;
        if use_ints {
            sim.broadcast_pauli_errors(0u8, &m4, 1.0)?;
        } else {
            sim.broadcast_pauli_errors('I', &m4, 1.0)?;
        }
        assert_eq!(sim.peek_pauli_flips(None)?, vec![p("+_ZX"), p("+ZYZ")]);

        // Errors: bad pauli, wrong batch_size, bad probability.
        assert!(sim.broadcast_pauli_errors("whoops", &m4, 1.0).is_err());
        assert!(sim.broadcast_pauli_errors(4u8, &m4, 1.0).is_err());
        let bad_cols_wide = BitTable::new(3, 3);
        let bad_cols_narrow = BitTable::new(3, 1);
        assert!(sim
            .broadcast_pauli_errors('X', &bad_cols_wide, 1.0)
            .is_err());
        assert!(sim
            .broadcast_pauli_errors('X', &bad_cols_narrow, 1.0)
            .is_err());
        assert!(sim.broadcast_pauli_errors('X', &m4, -0.1).is_err());
        assert!(sim.broadcast_pauli_errors('X', &m4, 1.1).is_err());
        assert!(sim.broadcast_pauli_errors('X', &m4, f64::NAN).is_err());
    }

    // Expanding qubit count & tolerating fewer rows in mask.
    let mut sim = FlipSimulator::new(
        2,
        FlipSimulatorOptions {
            num_qubits: 3,
            disable_stabilizer_randomization: true,
            ..Default::default()
        },
    )?;
    let m_expand = BitTable::from_rows(
        &[[true, false], [false, false], [true, true], [true, true]],
        2,
    )?;
    sim.broadcast_pauli_errors('X', &m_expand, 1.0)?;
    assert_eq!(sim.num_qubits(), 4);
    assert_eq!(sim.peek_pauli_flips(None)?, vec![p("+X_XX"), p("+__XX")]);

    let m_small = BitTable::from_rows(&[[true, false], [false, false]], 2)?;
    sim.broadcast_pauli_errors('X', &m_small, 1.0)?;
    assert_eq!(sim.peek_pauli_flips(None)?, vec![p("+__XX"), p("+__XX")]);

    // p=0 still expands num_qubits without flipping.
    let mut sim_p0 = FlipSimulator::new(
        4,
        FlipSimulatorOptions {
            num_qubits: 1,
            disable_stabilizer_randomization: true,
            ..Default::default()
        },
    )?;
    sim_p0.broadcast_pauli_errors('X', &BitTable::new(5, 4), 0.0)?;
    assert_eq!(sim_p0.num_qubits(), 5);
    Ok(())
}

#[test]
fn broadcast_pauli_errors_various_batch_sizes() -> Result<(), StimError> {
    let weight = |p: &PauliString| -> usize {
        p.to_string()
            .as_bytes()
            .iter()
            .skip(1)
            .filter(|&&b| b != b'_')
            .count()
    };

    for batch_size in [7usize, 8, 9, 63, 64, 65] {
        let mut sim = FlipSimulator::new(
            batch_size,
            FlipSimulatorOptions {
                disable_stabilizer_randomization: true,
                seed: Some(55),
                ..Default::default()
            },
        )?;
        let mask = BitTable::from_rows(&vec![vec![true; batch_size]; 10], batch_size)?;
        sim.broadcast_pauli_errors('X', &mask, 0.99)?;
        let total: usize = sim.peek_pauli_flips(None)?.iter().map(weight).sum();
        assert!(total > 0);
    }

    for batch_size in [0usize, 7, 8, 9, 63, 64, 65] {
        let mut sim = FlipSimulator::new(
            batch_size,
            FlipSimulatorOptions {
                disable_stabilizer_randomization: true,
                ..Default::default()
            },
        )?;
        let mask = BitTable::from_rows(&vec![vec![true; batch_size]; 10], batch_size)?;
        sim.broadcast_pauli_errors('X', &mask, 0.0)?;
        let total: usize = sim.peek_pauli_flips(None)?.iter().map(weight).sum();
        assert_eq!(total, 0);

        sim.broadcast_pauli_errors('X', &mask, 1.0)?;
        let total: usize = sim.peek_pauli_flips(None)?.iter().map(weight).sum();
        assert_eq!(total, batch_size * 10);
    }
    Ok(())
}

#[test]
fn append_measurement_flips_example() -> Result<(), StimError> {
    let mut sim = FlipSimulator::new(9, FlipSimulatorOptions::default())?;

    // Single bool row
    sim.append_measurement_flip(&[false, true, false, false, true, false, false, true, true])?;
    assert_eq!(
        sim.get_measurement_flips(None, None)?.to_bools(),
        vec![vec![
            false, true, false, false, true, false, false, true, true
        ]]
    );

    // Single bit-packed row (0b11001001 = bits 0,3,6,7)
    let packed1 = BitTable::from_packed(1, 9, vec![0b1100_1001, 0])?;
    sim.append_measurement_flips(&packed1)?;

    // Multiple bit-packed rows (also include dirty high bits in last byte to verify masking)
    let packed3 = BitTable::from_packed(3, 9, vec![0xFF, 0xFF, 0x00, 0x00, 0xFF, 0x01])?;
    sim.append_measurement_flips(&packed3)?;

    // Multiple bool rows
    let rows2 = BitTable::from_rows(
        &[
            [true, false, true, false, true, false, true, false, true],
            [false, true, false, true, false, true, false, true, false],
        ],
        9,
    )?;
    sim.append_measurement_flips(&rows2)?;

    assert_eq!(sim.num_measurements(), 7);
    let expected = vec![
        vec![false, true, false, false, true, false, false, true, true],
        vec![true, false, false, true, false, false, true, true, false],
        vec![true, true, true, true, true, true, true, true, true],
        vec![
            false, false, false, false, false, false, false, false, false,
        ],
        vec![true, true, true, true, true, true, true, true, true],
        vec![true, false, true, false, true, false, true, false, true],
        vec![false, true, false, true, false, true, false, true, false],
    ];
    assert_eq!(sim.get_measurement_flips(None, None)?.to_bools(), expected);

    // Wrong width must fail.
    assert!(sim.append_measurement_flips(&BitTable::new(1, 8)).is_err());
    assert!(sim.append_measurement_flip(&[false; 8]).is_err());

    // Zero rows is a valid no-op.
    sim.append_measurement_flips(&BitTable::new(0, 9))?;
    assert_eq!(sim.num_measurements(), 7);
    Ok(())
}

#[test]
fn to_bit_tables_full_and_transposed() -> Result<(), StimError> {
    let mut sim = FlipSimulator::new(
        50,
        FlipSimulatorOptions {
            seed: Some(42),
            ..Default::default()
        },
    )?;
    let circuit = Circuit::surface_code(SurfaceCodeConfig {
        task: "rotated_memory_x".to_string(),
        distance: 5,
        rounds: 3,
        after_clifford_depolarization: 0.1,
        ..Default::default()
    })?;
    sim.do_circuit(&circuit)?;

    let all = sim.to_bit_tables(FlipSimulatorExportOptions::all())?;
    let xs0 = all.xs.as_ref().unwrap();
    let zs0 = all.zs.as_ref().unwrap();
    let ms0 = all.measure_flips.as_ref().unwrap();
    let ds0 = all.detector_flips.as_ref().unwrap();
    let os0 = all.observable_flips.as_ref().unwrap();

    assert_eq!((xs0.rows(), xs0.cols()), (sim.num_qubits(), 50));
    assert_eq!((zs0.rows(), zs0.cols()), (sim.num_qubits(), 50));
    assert_eq!((ms0.rows(), ms0.cols()), (sim.num_measurements(), 50));
    assert_eq!((ds0.rows(), ds0.cols()), (sim.num_detectors(), 50));
    assert_eq!((os0.rows(), os0.cols()), (sim.num_observables(), 50));

    // Cross-check against peek_pauli_flips and get_*_flips.
    let paulis = sim.peek_pauli_flips(None)?;
    for (k, p) in paulis.iter().enumerate() {
        let s = p.to_string();
        for q in 0..sim.num_qubits() {
            let ch = s.as_bytes()[1 + q] as char;
            let expect_x = ch == 'X' || ch == 'Y';
            let expect_z = ch == 'Z' || ch == 'Y';
            assert_eq!(xs0.get(q, k), expect_x);
            assert_eq!(zs0.get(q, k), expect_z);
        }
        let mk = sim.get_measurement_flips(None, Some(k))?;
        for r in 0..sim.num_measurements() {
            assert_eq!(ms0.get(r, k), mk.get(r, 0));
        }
        let dk = sim.get_detector_flips(None, Some(k))?;
        for r in 0..sim.num_detectors() {
            assert_eq!(ds0.get(r, k), dk.get(r, 0));
        }
        let ok = sim.get_observable_flips(None, Some(k))?;
        for r in 0..sim.num_observables() {
            assert_eq!(os0.get(r, k), ok.get(r, 0));
        }
    }

    // Individual selection checks.
    let only_xs = sim.to_bit_tables(FlipSimulatorExportOptions {
        output_xs: true,
        ..Default::default()
    })?;
    assert_eq!(only_xs.xs.as_ref(), Some(xs0));
    assert!(only_xs.zs.is_none());
    assert!(only_xs.measure_flips.is_none());
    assert!(only_xs.detector_flips.is_none());
    assert!(only_xs.observable_flips.is_none());

    // Transposed checks.
    let all_t = sim.to_bit_tables(FlipSimulatorExportOptions {
        transpose: true,
        ..FlipSimulatorExportOptions::all()
    })?;
    let assert_transposed = |a: &BitTable, at: &BitTable| {
        assert_eq!((at.rows(), at.cols()), (a.cols(), a.rows()));
        for r in 0..a.rows() {
            for c in 0..a.cols() {
                assert_eq!(at.get(c, r), a.get(r, c));
            }
        }
    };
    assert_transposed(xs0, all_t.xs.as_ref().unwrap());
    assert_transposed(zs0, all_t.zs.as_ref().unwrap());
    assert_transposed(ms0, all_t.measure_flips.as_ref().unwrap());
    assert_transposed(ds0, all_t.detector_flips.as_ref().unwrap());
    assert_transposed(os0, all_t.observable_flips.as_ref().unwrap());

    // Error when no outputs requested.
    assert!(sim
        .to_bit_tables(FlipSimulatorExportOptions::default())
        .is_err());
    Ok(())
}

#[test]
fn generate_bernoulli_samples_and_slices() -> Result<(), StimError> {
    let mut sim = FlipSimulator::new(
        10,
        FlipSimulatorOptions {
            seed: Some(123),
            ..Default::default()
        },
    )?;

    let v = sim.generate_bernoulli_samples(1001, 0.0)?;
    assert_eq!(v.len(), 1001);
    assert_eq!(v.iter().filter(|&&b| b).count(), 0);

    let v = sim.generate_bernoulli_samples(1001, 1.0)?;
    assert_eq!(v.len(), 1001);
    assert_eq!(v.iter().filter(|&&b| b).count(), 1001);

    let v = sim.generate_bernoulli_samples(1 << 16, 0.25)?;
    let ones = v.iter().filter(|&&b| b).count() as isize;
    assert!((ones - (1 << 14)).abs() < (1 << 12));

    let packed0 = sim.generate_bernoulli_samples_bit_packed(1001, 0.0)?;
    assert_eq!(packed0.len(), 126);
    assert!(packed0.iter().all(|&b| b == 0));

    let packed1 = sim.generate_bernoulli_samples_bit_packed(1001, 1.0)?;
    assert_eq!(packed1.len(), 126);
    assert!(packed1[..125].iter().all(|&b| b == 0xFF));
    assert_eq!(packed1[125], 0x01);

    // Sub-slice in-place writing (tests unaligned start & end + trailing bit masking).
    let mut buf = [0u8; 32];
    sim.generate_bernoulli_samples_bit_packed_into(256 - 101, 1.0, &mut buf[1..21])?;
    assert_eq!(buf[0], 0);
    assert!(buf[1..20].iter().all(|&b| b == 0xFF));
    assert_eq!(buf[20], 7);
    assert!(buf[21..].iter().all(|&b| b == 0));

    // Unaligned tiny slice (< 8 bytes, no 64-bit aligned word inside slice).
    let mut tiny = [0xAAu8; 16];
    sim.generate_bernoulli_samples_bit_packed_into(19, 1.0, &mut tiny[1..4])?;
    assert_eq!(tiny[0], 0xAA);
    assert_eq!(tiny[1], 0xFF);
    assert_eq!(tiny[2], 0xFF);
    assert_eq!(tiny[3], 0x07);
    assert_eq!(tiny[4], 0xAA);

    // 2^16 bit-packed statistical check.
    let big = sim.generate_bernoulli_samples_bit_packed(1 << 16, 0.25)?;
    let ones: isize = big.iter().map(|b| b.count_ones() as isize).sum();
    assert!((ones - (1 << 14)).abs() < (1 << 12));

    // Invalid probabilities & buffer lengths.
    assert!(sim.generate_bernoulli_samples(10, -0.1).is_err());
    assert!(sim.generate_bernoulli_samples(10, 1.1).is_err());
    assert!(sim.generate_bernoulli_samples(10, f64::NAN).is_err());
    assert!(sim.generate_bernoulli_samples_bit_packed(10, -0.1).is_err());
    assert!(sim
        .generate_bernoulli_samples_bit_packed_into(10, 0.5, &mut [0u8; 3])
        .is_err());

    // Zero samples.
    assert!(sim.generate_bernoulli_samples(0, 0.25)?.is_empty());
    assert!(sim
        .generate_bernoulli_samples_bit_packed(0, 0.25)?
        .is_empty());
    sim.generate_bernoulli_samples_bit_packed_into(0, 0.25, &mut [])?;
    Ok(())
}

#[test]
fn do_circuit_repeated_clear_copy_and_errors() -> Result<(), StimError> {
    let mut sim = FlipSimulator::new(
        1,
        FlipSimulatorOptions {
            disable_stabilizer_randomization: true,
            ..Default::default()
        },
    )?;
    sim.do_circuit(&Circuit::from_text("X_ERROR(1) 0 1 3")?)?;
    sim.do_circuit_repeated(&Circuit::from_text("H 0\nC_XYZ 1")?, 5)?;
    assert_eq!(sim.peek_pauli_flip(0)?.to_string(), "+ZZ_X");

    // Lookback before beginning of time must return Err, not abort.
    assert!(sim
        .do_circuit(&Circuit::from_text("DETECTOR rec[-1]")?)
        .is_err());

    // Copy with copy_rng=true produces identical future random samples.
    let mut s1 = FlipSimulator::new(
        256,
        FlipSimulatorOptions {
            seed: Some(88),
            ..Default::default()
        },
    )?;
    s1.set_pauli_flip('X', 2, 3)?;
    let s2 = s1.copy(false, None)?;
    assert_eq!(s2.peek_pauli_flips(None)?, s1.peek_pauli_flips(None)?);

    let mut s3 = s1.copy(true, None)?;
    let noisy = Circuit::from_text("X_ERROR(0.25) 0\nM 0")?;
    s1.do_circuit(&noisy)?;
    s3.do_circuit(&noisy)?;
    assert_eq!(
        s1.get_measurement_flips(None, None)?,
        s3.get_measurement_flips(None, None)?
    );

    // copy_rng=true + seed=Some(_) must fail.
    assert!(s1.copy(true, Some(1)).is_err());

    // clear resets records while keeping num_qubits.
    let mut sc = FlipSimulator::new(16, FlipSimulatorOptions::default())?;
    sc.do_circuit(&Circuit::from_text("M(0.1) 9")?)?;
    assert_eq!(sc.num_qubits(), 10);
    assert_eq!(sc.num_measurements(), 1);
    sc.clear();
    assert_eq!(sc.num_qubits(), 10);
    assert_eq!(sc.num_measurements(), 0);
    assert_eq!(sc.num_detectors(), 0);
    Ok(())
}

#[test]
fn batch_size_zero() -> Result<(), StimError> {
    let mut s = FlipSimulator::new(
        0,
        FlipSimulatorOptions {
            num_qubits: 3,
            seed: Some(7),
            ..Default::default()
        },
    )?;
    assert_eq!(s.batch_size(), 0);
    assert_eq!(s.num_qubits(), 3);
    assert!(s.peek_pauli_flips(None)?.is_empty());
    assert!(s.peek_pauli_flip(0).is_err());

    s.do_circuit(&Circuit::from_text(
        "X_ERROR(0.5) 0\nM 0\nDETECTOR rec[-1]\nOBSERVABLE_INCLUDE(0) rec[-1]",
    )?)?;
    assert_eq!(s.num_measurements(), 1);
    assert_eq!(s.num_detectors(), 1);
    assert_eq!(s.num_observables(), 1);

    let m = s.get_measurement_flips(None, None)?;
    assert_eq!((m.rows(), m.cols()), (1, 0));

    let t = s.to_bit_tables(FlipSimulatorExportOptions::all())?;
    assert_eq!(
        (t.xs.as_ref().unwrap().rows(), t.xs.as_ref().unwrap().cols()),
        (3, 0)
    );
    assert_eq!(
        (
            t.detector_flips.as_ref().unwrap().rows(),
            t.detector_flips.as_ref().unwrap().cols()
        ),
        (1, 0)
    );

    let tt = s.to_bit_tables(FlipSimulatorExportOptions {
        transpose: true,
        ..FlipSimulatorExportOptions::all()
    })?;
    assert_eq!(
        (
            tt.xs.as_ref().unwrap().rows(),
            tt.xs.as_ref().unwrap().cols()
        ),
        (0, 3)
    );
    Ok(())
}

/// Exact bit-for-bit parity against official Python `stim.FlipSimulator`.
///
/// Uses `batch_size = 256` (a multiple of both 128-bit SSE2 and 256-bit AVX2 SIMD widths) for
/// circuit sampling so seeded outputs agree bit-for-bit with the PyPI wheel (`_stim_sse2`, W=128) as
/// well as `STIM_RS_SIMD_WIDTH=256` (`W=256`).
#[test]
// The expected bits come from the Linux wheel. Stim draws noise through the C++ standard library's
// random distributions, whose output differs between implementations (libstdc++, libc++, MSVC).
#[cfg_attr(
    not(all(target_os = "linux", target_env = "gnu")),
    ignore = "seeded output depends on the C++ standard library"
)]
fn seeded_exact_parity_with_python_stim() -> Result<(), StimError> {
    // 1. Seeded surface code simulation (distance=3, rounds=2, p=0.05, batch_size=256, seed=2025).
    let circuit = Circuit::surface_code(SurfaceCodeConfig {
        task: "rotated_memory_x".to_string(),
        distance: 3,
        rounds: 2,
        after_clifford_depolarization: 0.05,
        ..Default::default()
    })?;

    // 1a. Stabilizer randomization enabled (default).
    let mut sim = FlipSimulator::new(
        256,
        FlipSimulatorOptions {
            seed: Some(2025),
            ..Default::default()
        },
    )?;
    sim.do_circuit(&circuit)?;
    assert_eq!(sim.num_qubits(), 26);
    assert_eq!(sim.num_measurements(), 25);
    assert_eq!(sim.num_detectors(), 16);
    assert_eq!(sim.num_observables(), 1);
    let ds = sim.get_detector_flips(None, None)?;
    let os = sim.get_observable_flips(None, None)?;
    assert_eq!(&ds.row(0)[..8], &[0, 4, 64, 6, 4, 0, 0, 0]);
    assert_eq!(&ds.row(1)[..8], &[12, 84, 1, 28, 0, 192, 141, 9]);
    assert_eq!(&os.row(0)[..8], &[64, 4, 41, 0, 8, 76, 21, 0]);
    assert_eq!(
        sim.peek_pauli_flip(0)?.to_string(),
        "+_ZZX_YZZY__Z_ZZ_ZY_Z___ZZZ"
    );

    // 1b. Stabilizer randomization disabled.
    let mut sim_norand = FlipSimulator::new(
        256,
        FlipSimulatorOptions {
            disable_stabilizer_randomization: true,
            seed: Some(2025),
            ..Default::default()
        },
    )?;
    sim_norand.do_circuit(&circuit)?;
    let ds_nr = sim_norand.get_detector_flips(None, None)?;
    let os_nr = sim_norand.get_observable_flips(None, None)?;
    assert_eq!(&ds_nr.row(0)[..8], &[64, 9, 0, 32, 0, 56, 16, 5]);
    assert_eq!(&ds_nr.row(1)[..8], &[44, 66, 17, 4, 9, 244, 192, 10]);
    assert_eq!(&os_nr.row(0)[..8], &[138, 109, 128, 10, 96, 158, 209, 130]);
    assert_eq!(
        sim_norand.peek_pauli_flip(0)?.to_string(),
        "+_X_X_X___ZXZY_____________"
    );

    // 2. Seeded broadcast_pauli_errors (batch_size=13, num_qubits=5, p=0.35, seed=777).
    let mut s3 = FlipSimulator::new(
        13,
        FlipSimulatorOptions {
            num_qubits: 5,
            disable_stabilizer_randomization: true,
            seed: Some(777),
        },
    )?;
    let mut mask = BitTable::new(5, 13);
    for q in 0..5 {
        for k in 0..13 {
            mask.set(q, k, (q + k) % 2 == 0);
        }
    }
    s3.broadcast_pauli_errors('Y', &mask, 0.35)?;
    let bcast_strs: Vec<String> = s3
        .peek_pauli_flips(None)?
        .into_iter()
        .map(|p| p.to_string())
        .collect();
    assert_eq!(
        bcast_strs,
        vec![
            "+__Y__", "+_____", "+____Y", "+_Y_Y_", "+__Y_Y", "+_Y___", "+____Y", "+___Y_",
            "+__Y__", "+_____", "+__Y__", "+___Y_", "+Y_Y__"
        ]
    );

    // 3. Seeded generate_bernoulli_samples (unpacked and bit-packed).
    let mut sb1 = FlipSimulator::new(
        16,
        FlipSimulatorOptions {
            seed: Some(99),
            ..Default::default()
        },
    )?;
    assert_eq!(
        sb1.generate_bernoulli_samples(20, 0.3)?,
        vec![
            true, false, false, false, true, false, true, false, true, false, false, false, false,
            true, false, false, false, false, false, false
        ]
    );
    let mut sb2 = FlipSimulator::new(
        16,
        FlipSimulatorOptions {
            seed: Some(99),
            ..Default::default()
        },
    )?;
    assert_eq!(
        sb2.generate_bernoulli_samples_bit_packed(20, 0.3)?,
        vec![24, 41, 0]
    );
    let mut sb3 = FlipSimulator::new(
        16,
        FlipSimulatorOptions {
            seed: Some(31415),
            ..Default::default()
        },
    )?;
    assert_eq!(
        sb3.generate_bernoulli_samples_bit_packed(100, 0.4)?,
        vec![5, 131, 18, 117, 240, 211, 18, 70, 194, 74, 0, 59, 0]
    );

    // 4. Seeded copy(false, Some(555)).
    let mut sc1 = FlipSimulator::new(
        16,
        FlipSimulatorOptions {
            disable_stabilizer_randomization: true,
            seed: Some(100),
            ..Default::default()
        },
    )?;
    sc1.do_circuit(&Circuit::from_text("X_ERROR(0.3) 0 1")?)?;
    let mut sc2 = sc1.copy(false, Some(555))?;
    sc2.do_circuit(&Circuit::from_text("Z_ERROR(0.4) 0 1\nM 0 1")?)?;
    assert_eq!(
        sc2.get_measurement_flips(None, None)?.as_bytes(),
        &[152, 64, 8, 2]
    );
    assert_eq!(sc2.peek_pauli_flip(0)?.to_string(), "+ZZ");
    Ok(())
}

#[test]
fn do_operation_circuit_instruction_repeat_block_and_item() -> Result<(), StimError> {
    // Matches official Python stim.FlipSimulator.do docstring & execution.
    let mut sim = FlipSimulator::new(
        1,
        FlipSimulatorOptions {
            disable_stabilizer_randomization: true,
            ..Default::default()
        },
    )?;
    let circuit = Circuit::from_text(
        "X_ERROR(1) 0 1 3
         REPEAT 5 {
             H 0
             C_XYZ 1
         }",
    )?;
    sim.do_operation(&circuit)?;
    assert_eq!(sim.peek_pauli_flip(0)?.to_string(), "+ZZ_X");

    let item0 = circuit.get(0).unwrap();
    let item1 = circuit.get(1).unwrap();
    sim.do_operation(&item0)?;
    assert_eq!(sim.peek_pauli_flip(0)?.to_string(), "+YY__");
    sim.do_operation(item1)?;
    assert_eq!(sim.peek_pauli_flip(0)?.to_string(), "+YX__");

    // Passing CircuitInstruction and CircuitRepeatBlock directly (ref and owned).
    let mut sim2 = FlipSimulator::new(
        1,
        FlipSimulatorOptions {
            disable_stabilizer_randomization: true,
            ..Default::default()
        },
    )?;
    let inst = CircuitInstruction::from_text("X_ERROR(1) 0 1 3")?;
    let block = CircuitRepeatBlock::new(5, Circuit::from_text("H 0\nC_XYZ 1")?, "")?;
    sim2.do_operation(&inst)?;
    sim2.do_operation(&block)?;
    assert_eq!(sim2.peek_pauli_flip(0)?.to_string(), "+ZZ_X");
    sim2.do_operation(inst)?;
    sim2.do_operation(block)?;
    assert_eq!(sim2.peek_pauli_flip(0)?.to_string(), "+YX__");
    Ok(())
}
