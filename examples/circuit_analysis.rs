use stim_rs::{
    Circuit, CircuitGeneratedOptions, DetectingRegionsOptions, DetectorErrorModel,
    DetectorErrorModelOptions,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Build a distance-3 rotated surface code memory circuit with circuit-level noise.
    let circuit = Circuit::generated(
        "surface_code:rotated_memory_z",
        3,
        3,
        CircuitGeneratedOptions {
            after_clifford_depolarization: 0.001,
            before_round_data_depolarization: 0.001,
            before_measure_flip_probability: 0.001,
            after_reset_flip_probability: 0.001,
        },
    )?;

    // 2. Extract a decomposed detector error model.
    let dem = circuit.detector_error_model_with(DetectorErrorModelOptions {
        decompose_errors: true,
        ..Default::default()
    })?;
    println!(
        "DEM: {} detectors, {} observables, {} error mechanisms",
        dem.num_detectors(),
        dem.num_observables(),
        dem.num_errors(),
    );

    // 3. Find a shortest graphlike undetectable logical error (circuit-level code distance).
    let graphlike_err = circuit.shortest_graphlike_error(true, false)?;
    println!(
        "Shortest graphlike logical error has weight {}:",
        graphlike_err.len()
    );
    for (idx, err) in graphlike_err.iter().enumerate() {
        let terms: Vec<String> = err
            .dem_error_terms()
            .iter()
            .map(|t| t.dem_target().to_string())
            .collect();
        let loc = &err.circuit_error_locations()[0];
        println!(
            "  [{idx}] terms=[{}] at tick {} gate={} flipped={:?}",
            terms.join(" "),
            loc.tick_offset(),
            loc.instruction_targets().gate().unwrap_or("<none>"),
            loc.flipped_pauli_product()
                .iter()
                .map(|p| p.gate_target().to_string())
                .collect::<Vec<_>>(),
        );
    }

    // 4. Heuristic hypergraph search for undetectable logical errors.
    let searched = circuit.search_for_undetectable_logical_errors(4, 4, true, false)?;
    println!(
        "Heuristic search found an undetectable logical error of weight {}.",
        searched.len()
    );

    // 5. Explain a specific DEM error back to its circuit error locations.
    let small = Circuit::from_text(
        "H 0
         CNOT 0 1
         DEPOLARIZE1(0.01) 0
         CNOT 0 1
         H 0
         M 0 1
         DETECTOR rec[-1]
         DETECTOR rec[-2]",
    )?;
    let filter = DetectorErrorModel::from_text("error(1) D0 D1")?;
    let explained = small.explain_detector_error_model_errors(Some(&filter), true)?;
    println!(
        "Explained 'D0 D1' on Bell circuit ({} match): {}",
        explained.len(),
        explained[0]
    );

    // 6. Inspect detecting regions across TICKs and missing deterministic detectors.
    let annotated = Circuit::from_text(
        "R 0 1
         TICK
         H 0
         TICK
         CNOT 0 1
         TICK
         MX 0 1
         DETECTOR rec[-1] rec[-2]",
    )?;
    let regions = annotated.detecting_regions(DetectingRegionsOptions::default())?;
    println!("Detecting regions:");
    for (target, ticks) in &regions {
        for (tick, pauli) in ticks {
            println!("  {target} @ tick {tick}: {pauli}");
        }
    }

    let unannotated = Circuit::from_text("R 0 1\nCNOT 0 1\nM 0 1")?;
    let missing = unannotated.missing_detectors(false)?;
    println!("Missing detectors:\n{missing}");

    // 7. Export a MaxSAT formulation for minimum-weight undetectable logical error.
    let sat_circuit = Circuit::from_text(
        "X_ERROR(0.1) 0
         M 0
         OBSERVABLE_INCLUDE(0) rec[-1]
         X_ERROR(0.4) 0
         M 0
         DETECTOR rec[-1] rec[-2]",
    )?;
    let wcnf = sat_circuit.shortest_error_sat_problem("WDIMACS")?;
    println!(
        "WDIMACS SAT problem ({} lines):\n{wcnf}",
        wcnf.lines().count()
    );

    Ok(())
}
