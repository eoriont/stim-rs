use std::time::Instant;
use stim_rs::{
    BitTable, Circuit, FlipSimulator, FlipSimulatorExportOptions, FlipSimulatorOptions,
    SurfaceCodeConfig,
};

fn run_demo() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Deterministic Pauli propagation with stabilizer randomization disabled.
    let mut prop = FlipSimulator::new(
        2,
        FlipSimulatorOptions {
            num_qubits: 3,
            disable_stabilizer_randomization: true,
            ..Default::default()
        },
    )?;
    prop.set_pauli_flip('X', 0, 0)?;
    prop.set_pauli_flip('Z', 2, 1)?;
    let mask = BitTable::from_rows(&[[false, true], [true, false], [false, false]], 2)?;
    prop.broadcast_pauli_errors('Y', &mask, 1.0)?;
    prop.do_circuit(&Circuit::from_text(
        "CX 0 1\nH 2\nM 0 1 2\nDETECTOR rec[-3] rec[-2]",
    )?)?;
    println!("Propagation Pauli flips:");
    for (idx, p) in prop.peek_pauli_flips(None)?.iter().enumerate() {
        println!("  instance {idx}: {p}");
    }
    println!(
        "Propagation detector 0 flips: {:?}",
        prop.get_detector_flips(Some(0), None)?.row_bools(0)
    );

    // 2. Seeded noisy surface code batch simulation (matches Python stim.FlipSimulator).
    let circuit = Circuit::surface_code(SurfaceCodeConfig {
        task: "rotated_memory_x".to_string(),
        distance: 3,
        rounds: 3,
        after_clifford_depolarization: 0.01,
        before_measure_flip_probability: 0.01,
        after_reset_flip_probability: 0.01,
        ..Default::default()
    })?;

    let mut sim = FlipSimulator::new(
        256,
        FlipSimulatorOptions {
            seed: Some(2025),
            ..Default::default()
        },
    )?;
    sim.do_circuit(&circuit)?;

    let tables = sim.to_bit_tables(FlipSimulatorExportOptions {
        transpose: true,
        output_detector_flips: true,
        output_observable_flips: true,
        ..Default::default()
    })?;
    let dets = tables.detector_flips.as_ref().unwrap();
    let obs = tables.observable_flips.as_ref().unwrap();

    let total_det_flips: u32 = dets.as_bytes().iter().map(|b| b.count_ones()).sum();
    let total_obs_flips: u32 = obs.as_bytes().iter().map(|b| b.count_ones()).sum();
    let bernoulli = sim.generate_bernoulli_samples_bit_packed(64, 0.25)?;

    println!(
        "Surface code d=3 r=3 (batch_size={}): qubits={}, measurements={}, detectors={}, observables={}",
        sim.batch_size(),
        sim.num_qubits(),
        sim.num_measurements(),
        sim.num_detectors(),
        sim.num_observables(),
    );
    println!("Total detector flips across 256 shots: {total_det_flips}");
    println!("Total observable flips across 256 shots: {total_obs_flips}");
    println!("Instance 0 final Pauli flips: {}", sim.peek_pauli_flip(0)?);
    println!("Bernoulli(64, p=0.25) packed bytes: {:?}", bernoulli);

    sim.clear();
    println!(
        "After clear(): num_qubits={}, num_measurements={}, num_detectors={}",
        sim.num_qubits(),
        sim.num_measurements(),
        sim.num_detectors(),
    );
    Ok(())
}

fn run_bench() -> Result<(), Box<dyn std::error::Error>> {
    // Workload 1: Surface code d=5, r=5, batch_size=1024, repeated 50 times with clear().
    let circuit = Circuit::surface_code(SurfaceCodeConfig {
        task: "rotated_memory_x".to_string(),
        distance: 5,
        rounds: 5,
        after_clifford_depolarization: 0.005,
        before_measure_flip_probability: 0.005,
        after_reset_flip_probability: 0.005,
        ..Default::default()
    })?;
    let batch_size = 1024usize;
    let iters = 50usize;
    let mut sim = FlipSimulator::new(
        batch_size,
        FlipSimulatorOptions {
            seed: Some(12345),
            ..Default::default()
        },
    )?;
    // Warmup
    sim.do_circuit(&circuit)?;
    sim.clear();

    let t0 = Instant::now();
    let mut det_ones: u64 = 0;
    for _ in 0..iters {
        sim.clear();
        sim.do_circuit(&circuit)?;
        let tables = sim.to_bit_tables(FlipSimulatorExportOptions {
            transpose: true,
            output_detector_flips: true,
            output_observable_flips: true,
            ..Default::default()
        })?;
        det_ones += tables
            .detector_flips
            .as_ref()
            .unwrap()
            .as_bytes()
            .iter()
            .map(|b| b.count_ones() as u64)
            .sum::<u64>();
    }
    let dt_sc = t0.elapsed().as_secs_f64();
    let total_shots = batch_size * iters;
    println!(
        "bench_surface_code_d5_r5: shots={total_shots} elapsed_s={dt_sc:.6} shots_per_s={:.1} det_ones={det_ones}",
        total_shots as f64 / dt_sc
    );

    let mut sim_raw = FlipSimulator::new(
        batch_size,
        FlipSimulatorOptions {
            seed: Some(12345),
            ..Default::default()
        },
    )?;
    sim_raw.do_circuit(&circuit)?;
    sim_raw.clear();
    let t0b = Instant::now();
    let mut last_byte = 0u8;
    for _ in 0..iters {
        sim_raw.clear();
        sim_raw.do_circuit(&circuit)?;
        let tables = sim_raw.to_bit_tables(FlipSimulatorExportOptions {
            transpose: true,
            output_detector_flips: true,
            output_observable_flips: true,
            ..Default::default()
        })?;
        last_byte ^= tables.detector_flips.as_ref().unwrap().as_bytes()[0];
    }
    let dt_sc_raw = t0b.elapsed().as_secs_f64();
    println!(
        "bench_surface_code_d5_r5_no_popcount: shots={total_shots} elapsed_s={dt_sc_raw:.6} shots_per_s={:.1} checksum={last_byte}",
        total_shots as f64 / dt_sc_raw
    );

    // Workload 2: Bernoulli bit-packed sampling (100 batches of 1_000_000 bits, p=0.01).
    let mut bsim = FlipSimulator::new(
        256,
        FlipSimulatorOptions {
            seed: Some(12345),
            ..Default::default()
        },
    )?;
    let num_samples = 1_000_000usize;
    let b_iters = 100usize;
    let mut buf = vec![0u8; num_samples.div_ceil(8)];
    bsim.generate_bernoulli_samples_bit_packed_into(num_samples, 0.01, &mut buf)?;
    let t1 = Instant::now();
    let mut b_ones: u64 = 0;
    for _ in 0..b_iters {
        bsim.generate_bernoulli_samples_bit_packed_into(num_samples, 0.01, &mut buf)?;
        b_ones += buf.iter().map(|b| b.count_ones() as u64).sum::<u64>();
    }
    let dt_bern = t1.elapsed().as_secs_f64();
    let total_bits = num_samples * b_iters;
    println!(
        "bench_bernoulli_p001: bits={total_bits} elapsed_s={dt_bern:.6} gbits_per_s={:.3} ones={b_ones}",
        (total_bits as f64 / dt_bern) / 1e9
    );

    let mut bsim2 = FlipSimulator::new(
        256,
        FlipSimulatorOptions {
            seed: Some(12345),
            ..Default::default()
        },
    )?;
    bsim2.generate_bernoulli_samples_bit_packed_into(num_samples, 0.01, &mut buf)?;
    let t1b = Instant::now();
    for _ in 0..b_iters {
        bsim2.generate_bernoulli_samples_bit_packed_into(num_samples, 0.01, &mut buf)?;
    }
    let dt_bern_raw = t1b.elapsed().as_secs_f64();
    println!(
        "bench_bernoulli_p001_no_popcount: bits={total_bits} elapsed_s={dt_bern_raw:.6} gbits_per_s={:.3} checksum={}",
        (total_bits as f64 / dt_bern_raw) / 1e9,
        buf[0]
    );

    // Workload 3: broadcast_pauli_errors (200 iterations on 100 qubits x 1024 instances, p=0.05).
    let mut esym = FlipSimulator::new(
        1024,
        FlipSimulatorOptions {
            num_qubits: 100,
            disable_stabilizer_randomization: true,
            seed: Some(12345),
        },
    )?;
    let mask = BitTable::from_packed(100, 1024, vec![0xAAu8; 100 * 128])?;
    esym.broadcast_pauli_errors('X', &mask, 0.05)?;
    let t2 = Instant::now();
    for _ in 0..200 {
        esym.broadcast_pauli_errors('X', &mask, 0.05)?;
    }
    let dt_bcast = t2.elapsed().as_secs_f64();
    let xs = esym.to_bit_tables(FlipSimulatorExportOptions {
        output_xs: true,
        ..Default::default()
    })?;
    let x_ones: u64 = xs
        .xs
        .as_ref()
        .unwrap()
        .as_bytes()
        .iter()
        .map(|b| b.count_ones() as u64)
        .sum();
    println!(
        "bench_broadcast_100q_1024b: iters=200 elapsed_s={dt_bcast:.6} iters_per_s={:.1} x_ones={x_ones}",
        200.0 / dt_bcast
    );

    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().any(|a| a == "--bench") {
        run_bench()
    } else {
        run_demo()
    }
}
