//! Sweeps circuit entry points with circuits whose sizes are hostile: a huge qubit index, huge
//! observable indices, a zero lookback and a huge repeat count. A call may succeed or return an
//! error; it must not crash. One test per (call, circuit) so a crash names its input.
//!
//! Not covered: sampling and the measurement converter with an observable index near 2^31. They
//! need several buffers of 2^31 bits per SIMD word of shots; each fits the per-buffer limit on a
//! machine with tens of gigabytes, but together they can exhaust it. Also not covered: `detecting_regions` with an observable index near 2^31 and any call marked
//! `no_repeat` on the huge repeat block run for a very long time, and diagrams of that block run out
//! of memory. Those are long or large computations that the circuit asks for, not memory errors.

use stim_rs::*;

const QUBIT: &str = "M 4000000";
const OBS_HUGE: &str = "M 0\nOBSERVABLE_INCLUDE(10000000000000000) rec[-1]";
const OBS_31: &str = "M 0\nOBSERVABLE_INCLUDE(2000000000) rec[-1]";
const DETS: &str = "REPEAT 1000000000000 {\n    M 0\n    DETECTOR rec[-1]\n}";

fn zero_lookback() -> String {
    let targets: Vec<String> = (0..64).map(|q| q.to_string()).collect();
    format!(
        "M {}\nDETECTOR rec[-0]\nOBSERVABLE_INCLUDE(0) rec[-0]",
        targets.join(" ")
    )
}

fn run(text: &str, f: impl Fn(&Circuit)) {
    // Upstream may refuse to parse some of these; that is a fine outcome too.
    if let Ok(c) = Circuit::from_text(text) {
        f(&c);
    }
}

fn temp(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("stim_rs_hostile_{}_{}", std::process::id(), name))
}

fn text(case: &str) -> String {
    match case {
        "qubit" => QUBIT.to_string(),
        "obs_huge" => OBS_HUGE.to_string(),
        "obs_31" => OBS_31.to_string(),
        "zero_lookback" => zero_lookback(),
        "dets" => DETS.to_string(),
        _ => unreachable!(),
    }
}

// `all` runs every circuit. Calls that walk every repetition of a REPEAT block take as long as the
// block says, so they skip `dets` with `no_repeat`.
macro_rules! hostile {
    ($($name:ident $kind:ident => $body:expr;)*) => {$(
        hostile!(@cases $kind $name $body);
    )*};
    (@cases all $name:ident $body:expr) => {
        hostile!(@mod $name $body, qubit obs_huge obs_31 zero_lookback dets);
    };
    (@cases no_repeat $name:ident $body:expr) => {
        hostile!(@mod $name $body, qubit obs_huge obs_31 zero_lookback);
    };
    (@cases no_obs_31 $name:ident $body:expr) => {
        hostile!(@mod $name $body, qubit obs_huge zero_lookback dets);
    };
    (@cases no_repeat_or_obs_31 $name:ident $body:expr) => {
        hostile!(@mod $name $body, qubit obs_huge zero_lookback);
    };
    (@mod $name:ident $body:expr, $($case:ident)*) => {
        mod $name {
            use super::*;
            $(#[test] fn $case() { run(&text(stringify!($case)), $body) })*
        }
    };
}

fn flow(text: &str) -> Flow {
    Flow::from_text(text).unwrap()
}

hostile! {
    count_determined no_repeat => |c| { let _ = c.count_determined_measurements(false); let _ = c.count_determined_measurements(true); };
    decomposed all => |c| { let _ = c.decomposed(); };
    inlined_feedback no_repeat => |c| { let _ = c.with_inlined_feedback(); };
    without_noise all => |c| { let _ = c.without_noise(); };
    detector_coordinates all => |c| { let _ = c.get_detector_coordinates(Some(&[0]));
        let _ = c.get_detector_coordinates(None); };
    qubit_coordinates all => |c| { let _ = c.get_final_qubit_coordinates(); };
    reference_sample all => |c| { let _ = c.reference_sample(); let _ = c.reference_sample_bit_packed(); };
    reference_signs all => |c| {
        let _ = c.reference_detector_and_observable_signs();
        let _ = c.reference_detector_and_observable_signs_bit_packed();
        let _ = c.reference_signs();
        let _ = c.reference_signs_bit_packed();
    };
    dem_flat no_repeat => |c| { let _ = c.detector_error_model(DemOptions::default()); };
    dem_with no_repeat => |c| { let _ = c.detector_error_model_with(DetectorErrorModelOptions::default()); };
    sample_detection_events no_obs_31 => |c| { let _ = c.sample_detection_events(1, Some(0)); };
    explain_errors no_repeat => |c| { let _ = c.explain_detector_error_model_errors(None, false); };
    shortest_graphlike no_repeat => |c| { let _ = c.shortest_graphlike_error(false, false); };
    search_undetectable no_repeat => |c| { let _ = c.search_for_undetectable_logical_errors(4, 4, false, false); };
    sat_problems no_repeat => |c| { let _ = c.shortest_error_sat_problem("WDIMACS"); let _ = c.likeliest_error_sat_problem(100, "WDIMACS"); };
    detecting_regions no_repeat_or_obs_31 => |c| { let _ = c.detecting_regions(DetectingRegionsOptions::default()); };
    missing_detectors all => |c| { let _ = c.missing_detectors(false); let _ = c.missing_detectors(true); };
    inverse all => |c| { let _ = c.inverse(); };
    to_tableau no_repeat => |c| {
        let _ = c.to_tableau(ToTableauOptions { ignore_noise: true, ignore_measurement: true, ignore_reset: true });
    };
    to_qasm no_repeat => |c| { let _ = c.to_qasm(3, false); let _ = c.to_qasm(2, true); };
    urls no_repeat => |c| { let _ = c.to_quirk_url(); let _ = c.to_crumble_url(false, ()); };
    has_flow no_repeat => |c| {
        for text in ["1 -> 1", "Z -> Z", "Z4000000 -> Z4000000", "1 -> Z xor rec[-1]", "1 -> 1 xor obs[2000000000]"] {
            let f = flow(text);
            for unsigned in [false, true] {
                let _ = c.has_flow(&f, unsigned);
                let _ = c.has_all_flows(std::slice::from_ref(&f), unsigned);
            }
        }
    };
    flow_generators all => |c| { let _ = c.flow_generators(); };
    solve_flows all => |c| {
        let _ = c.solve_flow_measurements(&[flow("Z -> 1"), flow("Z4000000 -> 1")]);
    };
    time_reversed no_repeat => |c| {
        let _ = c.time_reversed_for_flows(&[flow("Z -> Z"), flow("Z4000000 -> Z4000000")], false);
    };
    diagrams no_repeat => |c| {
        for t in [
            DiagramType::TimelineText, DiagramType::TimelineSvg, DiagramType::Timeline3d,
            DiagramType::DetsliceText,
        ] {
            let _ = c.diagram(t, DiagramOptions::default());
        }
    };
    measurement_sampler all => |c| {
        for skip in [false, true] {
            let options = CompileSamplerOptions { skip_reference_sample: skip, seed: Some(0), ..Default::default() };
            if let Ok(mut s) = c.compile_sampler(options) {
                let _ = s.sample(1);
                let path = temp("ms.b8");
                let _ = s.sample_write(1, &path, "b8");
                let _ = std::fs::remove_file(&path);
            }
        }
    };
    detector_sampler no_repeat_or_obs_31 => |c| {
        if let Ok(mut s) = c.compile_detector_sampler(Some(0)) {
            let _ = s.sample(1, DetectorSampleOptions::default());
            let path = temp("ds.b8");
            let obs = temp("ds_obs.b8");
            let _ = s.sample_write(1, &path, DetectorSampleWriteOptions::default());
            let _ = s.sample_write(1, &path, DetectorSampleWriteOptions {
                append_observables: true, obs_out_filepath: Some(obs.clone()), ..Default::default()
            });
            let _ = std::fs::remove_file(&path);
            let _ = std::fs::remove_file(&obs);
        }
    };
    m2d no_obs_31 => |c| {
        for skip in [false, true] {
            if let Ok(m) = c.compile_m2d_converter(skip) {
                let cols = m.num_measurements();
                if cols <= 1 << 20 {
                    let _ = m.convert(&BitTable::new(1, cols), None, true);
                }
                let input = temp("m2d_in.b8");
                let output = temp("m2d_out.b8");
                std::fs::write(&input, [0u8; 8]).unwrap();
                let _ = m.convert_file(&input, &output, ConvertFileOptions {
                    measurements_format: SampleFormat::B8,
                    detection_events_format: SampleFormat::B8,
                    append_observables: true,
                    ..Default::default()
                });
                let _ = std::fs::remove_file(&input);
                let _ = std::fs::remove_file(&output);
            }
        }
    };
    clifford_string all => |c| { let _ = CliffordString::from_circuit(c); };
    pauli_after no_repeat => |c| {
        if let Ok(p) = PauliString::new(1) {
            let _ = p.after(c);
            let _ = p.before(c);
        }
    };
    flip_simulator all => |c| {
        if let Ok(mut s) = FlipSimulator::new(1, FlipSimulatorOptions::default()) {
            let _ = s.do_circuit(c);
        }
    };
    tableau_simulator no_repeat => |c| {
        let mut s = TableauSimulator::new(Some(0));
        let _ = s.do_circuit(c);
    };
}
