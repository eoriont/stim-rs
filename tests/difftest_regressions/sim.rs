//! Regression tests for bugs found by differential testing of area `sim`
//! (`TableauSimulator` and `FlipSimulator`) against python `stim`.
//!
//! All expected values come directly from python `stim` output.

use stim_rs::*;

#[test]
#[cfg_attr(
    not(all(target_os = "linux", target_env = "gnu")),
    ignore = "seeded output depends on the C++ standard library"
)]
fn flip_sim_bernoulli_zero_samples_bit_packed_advances_rng_like_python() -> Result<(), StimError> {
    // Python stim (same version, SIMD-width-independent because disable_stabilizer_randomization=True
    // and num_qubits=0 so no SIMD RNG draws occur before generate_bernoulli_samples):
    //   for seed, p in [(1, 0.05), (42, 0.01), (123, 0.999), (7, 0.0), (7, 0.5), (7, 1.0)]:
    //       s = stim.FlipSimulator(batch_size=16, disable_stabilizer_randomization=True, num_qubits=0, seed=seed)
    //       r0 = s.generate_bernoulli_samples(0, p=p, bit_packed=True)
    //       r1 = s.generate_bernoulli_samples(64, p=0.5, bit_packed=True)
    let cases: &[(u64, f64, [u8; 8])] = &[
        (1, 0.05, [199, 42, 174, 43, 225, 138, 1, 108]),
        (42, 0.01, [77, 89, 189, 101, 130, 64, 45, 160]),
        (123, 0.999, [125, 86, 248, 156, 87, 168, 232, 206]),
        (7, 0.0, [81, 31, 206, 40, 52, 223, 216, 27]),
        (7, 0.5, [81, 31, 206, 40, 52, 223, 216, 27]),
        (7, 1.0, [81, 31, 206, 40, 52, 223, 216, 27]),
    ];

    for &(seed, p, expected_next) in cases {
        let mut sim = FlipSimulator::new(
            16,
            FlipSimulatorOptions {
                disable_stabilizer_randomization: true,
                num_qubits: 0,
                seed: Some(seed),
            },
        )?;
        let r0 = sim.generate_bernoulli_samples_bit_packed(0, p)?;
        assert!(r0.is_empty());
        let r1 = sim.generate_bernoulli_samples_bit_packed(64, 0.5)?;
        assert_eq!(r1, expected_next, "seed={seed}, p={p}");
    }

    // Python stim contiguous stride-1 `out=` slice:
    //   s = stim.FlipSimulator(batch_size=16, disable_stabilizer_randomization=True, num_qubits=0, seed=1)
    //   buf = np.empty(1, dtype=np.uint8)[:0]
    //   s.generate_bernoulli_samples(0, p=0.05, bit_packed=True, out=buf)
    //   list(s.generate_bernoulli_samples(64, p=0.5, bit_packed=True))
    //   -> [199, 42, 174, 43, 225, 138, 1, 108]
    let mut sim = FlipSimulator::new(
        16,
        FlipSimulatorOptions {
            disable_stabilizer_randomization: true,
            num_qubits: 0,
            seed: Some(1),
        },
    )?;
    sim.generate_bernoulli_samples_bit_packed_into(0, 0.05, &mut [])?;
    let r1 = sim.generate_bernoulli_samples_bit_packed(64, 0.5)?;
    assert_eq!(r1, [199, 42, 174, 43, 225, 138, 1, 108]);

    Ok(())
}

#[test]
fn tableau_sim_do_operation_circuit_repeat_block_matches_python() -> Result<(), StimError> {
    // Python stim:
    //   t = stim.TableauSimulator(seed=0)
    //   rb = stim.CircuitRepeatBlock(5, stim.Circuit("H 0\nCX 0 1\nS 1\nSWAP 0 1"))
    //   t.do(rb)
    //   t.num_qubits -> 2
    //   [str(x) for x in t.canonical_stabilizers()] -> ['-XY', '-ZZ']
    //   str(t.current_inverse_tableau()) -> "+-xz-xz-\n| ++ --\n| XX ZX\n| YZ X_"
    let mut sim = TableauSimulator::new(Some(0));
    let body = Circuit::from_text("H 0\nCX 0 1\nS 1\nSWAP 0 1")?;
    let rb = CircuitRepeatBlock::new(5, body, "")?;
    sim.do_operation(&rb)?;

    assert_eq!(sim.num_qubits(), 2);
    let stabs: Vec<String> = sim
        .canonical_stabilizers()?
        .into_iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(stabs, vec!["-XY", "-ZZ"]);
    assert_eq!(
        sim.current_inverse_tableau().to_string(),
        "+-xz-xz-\n| ++ --\n| XX ZX\n| YZ X_"
    );

    // Owned CircuitRepeatBlock with deterministic measurements:
    // Python stim:
    //   t2 = stim.TableauSimulator(seed=0)
    //   t2.do(stim.CircuitRepeatBlock(4, stim.Circuit("X 0\nCX 0 1\nM 0 1\nSWAP 0 1")))
    //   [str(x) for x in t2.canonical_stabilizers()] -> ['-Z_', '-_Z']
    //   t2.current_measurement_record() -> [True, True, False, True, False, False, True, True]
    let mut sim2 = TableauSimulator::new(Some(0));
    let body2 = Circuit::from_text("X 0\nCX 0 1\nM 0 1\nSWAP 0 1")?;
    let rb2 = CircuitRepeatBlock::new(4, body2, "")?;
    sim2.do_operation(rb2)?;

    let stabs2: Vec<String> = sim2
        .canonical_stabilizers()?
        .into_iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(stabs2, vec!["-Z_", "-_Z"]);
    assert_eq!(
        sim2.current_measurement_record(),
        vec![true, true, false, true, false, false, true, true]
    );

    Ok(())
}
