//! Regression tests for bugs found by differential testing against python stim
//! (`tools/difftest`). Every expected value below was produced by the official python stim
//! (stim 1.17.dev1793079540); the python call is cited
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

/// The out-of-bounds read described above is also reached by diagrams and error explanations, which
/// printed uninitialized memory such as `3.21143e-322` as a coordinate. Error analysis only uses the
/// coordinates in failure messages, so it must keep working.
#[test]
fn unsafe_repeated_qubit_coords_are_rejected_by_diagrams_and_explanations() {
    let text = "REPEAT 2 {\nQUBIT_COORDS(1,2) 0\nQUBIT_COORDS(3) 0\nTICK\n}\nR 0\nX_ERROR(0.1) 0\nM 0\nDETECTOR rec[-1]\nOBSERVABLE_INCLUDE(0) rec[-1]";
    let c = Circuit::from_text(text).unwrap();
    for t in [
        DiagramType::TimesliceSvg,
        DiagramType::DetsliceSvg,
        DiagramType::DetsliceText,
        DiagramType::DetsliceWithOpsSvg,
        DiagramType::Timeline3d,
        DiagramType::Timeline3dHtml,
    ] {
        assert!(c.diagram(t, DiagramOptions::default()).is_err(), "{t:?}");
    }
    assert!(c
        .diagram(DiagramType::TimelineSvg, DiagramOptions::default())
        .is_ok());
    assert!(c
        .diagram(DiagramType::MatchgraphSvg, DiagramOptions::default())
        .is_ok());
    assert!(c.explain_detector_error_model_errors(None, false).is_err());

    // python: str(stim.Circuit(text).detector_error_model())
    let dem = c
        .detector_error_model_with(DetectorErrorModelOptions::default())
        .unwrap();
    // Stim prints the probability through a C++ stream. libstdc++ (and so the Python wheel on
    // Linux) gives the long form; libc++ on macOS gives "0.1".
    let printed = dem.to_string();
    assert!(
        printed == "repeat 2 {\n\n}\nerror(0.1000000000000000056) D0 L0"
            || printed == "repeat 2 {\n\n}\nerror(0.1) D0 L0",
        "{printed}"
    );

    // A circuit that fails analysis builds its message from the coordinates.
    let bad = Circuit::from_text(&text.replace("R 0\n", "RX 0\n")).unwrap();
    assert!(DetectorErrorModel::from_circuit(&bad, DemOptions::default()).is_err());

    // Ordinary coordinates in repeat blocks are unaffected.
    let ok =
        Circuit::from_text("REPEAT 2 {\nQUBIT_COORDS(1,2) 0\nSHIFT_COORDS(1)\nTICK\n}").unwrap();
    assert!(ok
        .diagram(DiagramType::TimesliceSvg, DiagramOptions::default())
        .is_ok());
}

/// Upstream read past the end of a flow's input while explaining that the flow isn't satisfied, if
/// the input was shorter than the circuit (found with AddressSanitizer).
#[test]
fn time_reversed_for_flows_with_short_inputs() {
    let flow = |s: &str| s.parse::<Flow>().unwrap();
    let c = Circuit::from_text("H 0\nS 1\nCX 0 2").unwrap();
    let err = c
        .time_reversed_for_flows(&[flow("1 -> XXX")], false)
        .unwrap_err()
        .to_string();
    // python: the same call raises ValueError with this text.
    assert!(
        err.contains("(ignoring sign): 1 -> XXX\nChanging the flow to '"),
        "{err}"
    );

    // The widened inputs must not leak into the returned flows.
    let c = Circuit::from_text("R 0\nH 0").unwrap();
    let (_, flows) = c.time_reversed_for_flows(&[flow("1 -> X")], false).unwrap();
    // python: [stim.Flow("X -> rec[-1]")]
    assert_eq!(flows, [flow("X -> rec[-1]")]);
}
