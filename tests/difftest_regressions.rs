//! Regression tests for bugs found by differential testing against python stim
//! (`tools/difftest`). Every expected value below was produced by the official python stim
//! (`/home/tarr/stim-rs/pyref/bin/python`, stim 1.17.dev1793079540); the python call is cited
//! next to each value.

use stim_rs::*;

// Per-area regression tests found by the area workers of `tools/difftest`.
#[path = "difftest_regressions/algebra.rs"]
mod algebra;
#[path = "difftest_regressions/analysis.rs"]
mod analysis;
#[path = "difftest_regressions/convert.rs"]
mod convert;
#[path = "difftest_regressions/dem.rs"]
mod dem;
#[path = "difftest_regressions/sim.rs"]
mod sim;

/// Upstream `get_final_qubit_coords` reads past the end of its per-iteration shift vector when a
/// `QUBIT_COORDS` inside a `REPEAT` block lists more coordinates than the shift vector has
/// entries. stim-rs used to return heap garbage for those entries.
#[test]
fn final_qubit_coordinates_in_repeat_block_with_more_coords_than_shift() {
    // python: stim.Circuit('REPEAT 2 {\nQUBIT_COORDS(1,2) 0\nQUBIT_COORDS(3) 0\n}').get_final_qubit_coordinates()
    //   == {0: [1.0, 2.0, 3.0]}
    let c = Circuit::from_text("REPEAT 2 {\nQUBIT_COORDS(1,2) 0\nQUBIT_COORDS(3) 0\n}").unwrap();
    let coords = c.get_final_qubit_coordinates();
    assert_eq!(coords.len(), 1);
    assert_eq!(coords[&0], vec![1.0, 2.0, 3.0]);

    // python: stim.Circuit('REPEAT 2 {\n H 0\n REPEAT 1 {\n QUBIT_COORDS(1, 4, 2) 0\n }\n'
    //   ' QUBIT_COORDS(0, 3) 0\n}\nQUBIT_COORDS(2) 0\nQUBIT_COORDS(4) 0').get_final_qubit_coordinates()
    //   == {0: [1.0, 4.0, 2.0, 0.0, 3.0, 2.0, 4.0]} in the difftest run; repeated python runs also
    //   printed 1.63e-322 / 6.8e+73 garbage at indices 3 and 4 (the upstream out-of-bounds read).
    //   The defined result (missing per-iteration gain = 0) is the one asserted here.
    let c = Circuit::from_text(
        "REPEAT 2 {\n H 0\n REPEAT 1 {\n QUBIT_COORDS(1, 4, 2) 0\n }\n QUBIT_COORDS(0, 3) 0\n}\nQUBIT_COORDS(2) 0\nQUBIT_COORDS(4) 0",
    )
    .unwrap();
    let got: Vec<u64> = c.get_final_qubit_coordinates()[&0]
        .iter()
        .map(|v| v.to_bits())
        .collect();
    let want: Vec<u64> = [1.0f64, 4.0, 2.0, 0.0, 3.0, 2.0, 4.0]
        .iter()
        .map(|v| v.to_bits())
        .collect();
    assert_eq!(got, want);
}

/// Upstream's slice diagram drawer divides by zero (SIGFPE, killing the process; python stim
/// crashes the interpreter too) when the requested tick range leaves no tick slices to draw.
/// stim-rs must report an error instead of aborting.
#[test]
fn slice_diagrams_with_no_remaining_ticks_error_instead_of_crashing() {
    let two_ticks = Circuit::from_text("H 0\nTICK\nH 0\nTICK").unwrap();
    let one_tick = Circuit::from_text("H 0\nTICK\nH 0").unwrap();
    for ty in [DiagramType::TimesliceSvg, DiagramType::DetsliceWithOpsSvg] {
        let opts = |tick: DiagramTick| DiagramOptions {
            tick: Some(tick),
            ..Default::default()
        };
        assert!(two_ticks.diagram(ty, opts(DiagramTick::from(2))).is_err());
        assert!(two_ticks
            .diagram(ty, opts(DiagramTick::from(2..4)))
            .is_err());
        assert!(one_tick.diagram(ty, opts(DiagramTick::from(2))).is_err());
        // python: stim.Circuit('H 0\nTICK\nH 0\nTICK').diagram('timeslice-svg', tick=1) succeeds.
        assert!(two_ticks.diagram(ty, opts(DiagramTick::from(1))).is_ok());
        // python: stim.Circuit('H 0\nTICK\nH 0').diagram('timeslice-svg', tick=3) succeeds
        // (upstream's unsigned wraparound leaves one slice).
        assert!(one_tick.diagram(ty, opts(DiagramTick::from(3))).is_ok());
    }
}
