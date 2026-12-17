use stim_rs::{Circuit, PauliString, Tableau, TableauFromCircuitOptions, TableauSimulator};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. PauliString algebra: parsing, multiplication, commutation, and propagation.
    let xx: PauliString = "XX".parse()?;
    let yy: PauliString = "YY".parse()?;
    let zz: PauliString = "ZZ".parse()?;
    let prod = &xx * &yy;
    println!(
        "{xx} * {yy} = {prod} (weight {}, commutes with {zz}: {})",
        prod.weight(),
        prod.commutes(&zz),
    );
    assert_eq!(prod, "-ZZ".parse()?);

    let sparse = PauliString::from_text("-X0*Y2*Z3")?;
    println!(
        "Sparse PauliString '-X0*Y2*Z3' -> {sparse} (sign {})",
        sparse.sign()
    );

    let bell_circuit = Circuit::from_text("H 0\nCNOT 0 1")?;
    let x0: PauliString = "X_".parse()?;
    let z0: PauliString = "Z_".parse()?;
    let x0_after = x0.after(&bell_circuit)?;
    let z0_after = z0.after(&bell_circuit)?;
    println!("After Bell circuit: {x0} -> {x0_after}, {z0} -> {z0_after}");
    assert_eq!(x0_after.before(&bell_circuit)?, x0);

    // 2. Tableau algebra: composition, direct sum, conjugation, and synthesis.
    let h = Tableau::from_named_gate("H")?;
    let i_gate = Tableau::from_named_gate("I")?;
    let cnot = Tableau::from_named_gate("CNOT")?;
    let bell_tableau = (&h + &i_gate).then(&cnot)?;
    let from_circuit = Tableau::from_circuit(&bell_circuit, TableauFromCircuitOptions::default())?;
    assert_eq!(bell_tableau, from_circuit);

    println!("Bell tableau:\n{bell_tableau}");
    println!("Bell stabilizers: {:?}", bell_tableau.to_stabilizers(true));
    println!("Bell(X_) = {}", bell_tableau.call(&x0)?);

    // Synthesize a random 4-qubit Clifford tableau back into a circuit and verify round-trip.
    let random_clifford = Tableau::random(4, Some(42))?;
    let synthesized = random_clifford.to_circuit("elimination")?;
    let round_trip = Tableau::from_circuit(&synthesized, TableauFromCircuitOptions::default())?;
    assert_eq!(random_clifford, round_trip);
    assert_eq!(
        random_clifford.then(&random_clifford.inverse(false))?,
        Tableau::new(4)?
    );
    println!(
        "Synthesized random 4-qubit Clifford into {} instructions.",
        synthesized.len()
    );

    // 3. TableauSimulator: simulate a Bell state and inspect stabilizer expectations.
    let mut sim = TableauSimulator::new(Some(42));
    sim.do_circuit(&bell_circuit)?;
    println!(
        "Simulator canonical stabilizers: {:?}",
        sim.canonical_stabilizers()
    );
    println!(
        "<XX> = {}, <ZZ> = {}, <X_> = {}",
        sim.peek_observable_expectation(&xx)?,
        sim.peek_observable_expectation(&zz)?,
        sim.peek_observable_expectation(&x0)?,
    );
    let m0 = sim.measure(0)?;
    let m1 = sim.measure(1)?;
    assert_eq!(m0, m1);
    println!("Correlated Bell measurements: m0={m0}, m1={m1}");

    Ok(())
}
