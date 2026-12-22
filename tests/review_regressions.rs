//! Regression tests for memory errors that were reachable from safe Rust through upstream code. Each
//! one crashed or wrote out of bounds before it was fixed, so run them under `tools/asan_test.sh` too.

use stim_rs::*;

fn circuit(text: &str) -> Circuit {
    Circuit::from_text(text).unwrap()
}

#[test]
fn flow_text_with_huge_or_missing_terms() {
    assert!(Flow::from_text("X1000000*Z18446744073709551614 -> 1").is_err());
    assert!(Flow::from_text("X10000000000000 -> 1").is_err());
    // A heap string with no slack, so that reading past its end is visible to AddressSanitizer.
    let text: Box<str> = "X -> -".into();
    assert!(Flow::from_text(&text).is_err());
    // Indices in brackets have a larger range than qubits.
    for text in ["X5 -> Z7 xor rec[-20000000]", "1 -> Z xor obs[4000000000]"] {
        assert!(Flow::from_text(text).is_ok(), "{text}");
    }
}

#[test]
fn solve_flow_measurements_with_many_flows() {
    let good = Flow::from_text("X -> Z").unwrap();
    let bad = Flow::from_text("X -> X").unwrap();
    let c = circuit("H 0");
    // python gives [None, [], None, [], []] here, although it solves the third flow when given alone.
    let flows = [
        bad.clone(),
        good.clone(),
        good.clone(),
        good.clone(),
        good.clone(),
    ];
    let solved = c.solve_flow_measurements(&flows).unwrap();
    assert_eq!(
        solved,
        [None, Some(vec![]), Some(vec![]), Some(vec![]), Some(vec![])]
    );
    let many: Vec<Flow> = (0..1000)
        .map(|k| {
            if k % 3 == 0 {
                bad.clone()
            } else {
                good.clone()
            }
        })
        .collect();
    let solved = c.solve_flow_measurements(&many).unwrap();
    for (k, s) in solved.iter().enumerate() {
        assert_eq!(s.is_none(), k % 3 == 0, "{k}");
    }
}

#[test]
fn hits_files_with_indices_past_the_record() {
    let dir = std::env::temp_dir().join(format!("stim_rs_review_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("in.hits");
    let out = dir.join("out.01");

    let dem = DetectorErrorModel::from_text("error(0.1) D0\nerror(0.1) D1").unwrap();
    let replay = |text: &str, shots: usize| {
        std::fs::write(&path, text).unwrap();
        let options = DemSampleWriteOptions {
            det_out_file: Some(out.clone()),
            det_out_format: "01".parse().unwrap(),
            replay_err_in_file: Some(path.clone()),
            replay_err_in_format: "hits".parse().unwrap(),
            ..Default::default()
        };
        dem.compile_sampler(Some(1))
            .unwrap()
            .sample_write(shots, options)
            .map(|()| std::fs::read_to_string(&out).unwrap())
    };
    assert_eq!(replay("1\n\n0,1\n", 3).unwrap(), "01\n00\n11\n");
    assert!(replay("9999999\n", 1).is_err());
    assert!(replay("2\n", 1).is_err());
    assert!(replay("18446744073709551617\n", 1).is_err());

    std::fs::write(&path, "9999999\n").unwrap();
    let converter = circuit("M 0\nDETECTOR rec[-1]")
        .compile_m2d_converter(false)
        .unwrap();
    let convert = || {
        let options = ConvertFileOptions {
            measurements_format: "hits".parse().unwrap(),
            ..Default::default()
        };
        converter.convert_file(&path, &out, options)
    };
    assert!(convert().is_err());
    std::fs::write(&path, "0\n\n").unwrap();
    assert!(convert().is_ok());
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "1\n0\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn qasm_export_rejects_lookbacks_before_the_start() {
    assert!(circuit("DETECTOR rec[-1]").to_qasm(3, false).is_err());
    assert!(circuit("M 0\nDETECTOR rec[-5]").to_qasm(3, false).is_err());
    assert!(circuit("REPEAT 3 {\nM 0\nDETECTOR rec[-2]\n}")
        .to_qasm(3, false)
        .is_err());
    assert!(
        circuit("M 0\nREPEAT 3 {\nM 0\nDETECTOR rec[-2]\n}\nDETECTOR rec[-4]")
            .to_qasm(3, false)
            .is_ok()
    );
}

#[test]
fn reference_samples_of_huge_circuits_are_errors() {
    let c = circuit("H 16777214\nM 0\nDETECTOR rec[-1]");
    assert!(c.reference_sample().is_err());
    assert!(c.reference_detector_and_observable_signs().is_err());
    assert!(c.compile_sampler(CompileSamplerOptions::default()).is_err());
    assert!(c.compile_m2d_converter(false).is_err());
    assert!(c.to_qasm(3, false).is_err());
    assert!(TableauSimulator::new(Some(1))
        .do_circuit_repeated(&c, 2)
        .is_err());
}

#[test]
fn values_that_used_to_panic() {
    assert!("D4611686018427387904".parse::<CoordFilter>().is_err());
    assert!("L4294967296".parse::<CoordFilter>().is_err());

    let mut text = "H 0".to_string();
    for _ in 0..200 {
        text = format!("REPEAT 2 {{\n{text}\n}}");
    }
    let block = CircuitRepeatBlock::new(3, circuit(&text), "a]b").unwrap();
    let shown = block.to_string();
    assert!(
        shown.starts_with("REPEAT[a\\Cb] 3 {\n    REPEAT 2 {\n"),
        "{shown}"
    );
    assert_eq!(shown.matches('}').count(), 201);
}

#[test]
fn bit_table_ignores_padding_bits() {
    let a = BitTable::from_packed(2, 3, vec![0xFF, 0xF8]).unwrap();
    let b = BitTable::from_packed(2, 3, vec![0x07, 0x00]).unwrap();
    assert_eq!(a, b);
    assert!(BitTable::from_packed(2, 0, vec![]).is_ok());
}

// Found by the 2026-12-21 review: calls that simulate every qubit, or allocate per detector or
// observable, without a size check first.

#[test]
fn count_determined_measurements_on_a_huge_qubit_index() {
    let c = circuit("M 4000000");
    assert!(c.count_determined_measurements(false).is_err());
    assert!(c.count_determined_measurements(true).is_err());
}

#[test]
fn has_flow_on_a_huge_qubit_index() {
    let c = circuit("M 4000000");
    let flow = Flow::from_text("1 -> 1").unwrap();
    assert!(c.has_flow(&flow, false).is_err());
    assert!(c.has_all_flows(&[flow], false).is_err());
}

#[test]
fn has_flow_with_a_wide_flow_on_a_small_circuit() {
    let c = circuit("M 0");
    let flow = Flow::from_text("Z4000000 -> Z4000000").unwrap();
    assert!(c.has_flow(&flow, false).is_err());
    assert!(c.has_all_flows(&[flow], false).is_err());
}

#[test]
fn reference_signs_with_a_huge_observable_index() {
    let c = circuit("M 0\nOBSERVABLE_INCLUDE(10000000000000000) rec[-1]");
    assert!(c.reference_detector_and_observable_signs().is_err());
    assert!(c
        .reference_detector_and_observable_signs_bit_packed()
        .is_err());
}

#[test]
fn missing_detectors_with_a_zero_lookback() {
    // 64 measurements, so that one bit past the row is outside the allocation.
    let targets: Vec<String> = (0..64).map(|q| q.to_string()).collect();
    let text = format!("M {}\nDETECTOR rec[-0]", targets.join(" "));
    if let Ok(c) = Circuit::from_text(&text) {
        assert!(c.missing_detectors(true).is_err());
        assert!(c.missing_detectors(false).is_err());
    }
}

#[test]
fn detector_sample_write_with_a_huge_observable_index() {
    let c = circuit("M 0\nOBSERVABLE_INCLUDE(10000000000000000) rec[-1]");
    let path = std::env::temp_dir().join(format!("stim_rs_reg_dsw_{}.b8", std::process::id()));
    let result = c
        .compile_detector_sampler(Some(0))
        .and_then(|mut s| s.sample_write(1, &path, DetectorSampleWriteOptions::default()));
    let _ = std::fs::remove_file(&path);
    assert!(result.is_err());
}

#[test]
fn m2d_convert_file_with_a_huge_observable_index() {
    let c = circuit("M 0\nOBSERVABLE_INCLUDE(10000000000000000) rec[-1]");
    let dir = std::env::temp_dir();
    let m_path = dir.join(format!("stim_rs_reg_m2d_m_{}.01", std::process::id()));
    let d_path = dir.join(format!("stim_rs_reg_m2d_d_{}.01", std::process::id()));
    std::fs::write(&m_path, "0\n").unwrap();
    let result = c
        .compile_m2d_converter(true)
        .and_then(|m| m.convert_file(&m_path, &d_path, ConvertFileOptions::default()));
    let _ = std::fs::remove_file(&m_path);
    let _ = std::fs::remove_file(&d_path);
    assert!(result.is_err());
}

#[test]
fn m2d_convert_file_onto_its_own_input() {
    let c = circuit("X 0\nM 0\nDETECTOR rec[-1]");
    let path = std::env::temp_dir().join(format!("stim_rs_reg_m2d_same_{}.01", std::process::id()));
    std::fs::write(&path, "0\n1\n").unwrap();
    let m = c.compile_m2d_converter(false).unwrap();
    let result = m.convert_file(&path, &path, ConvertFileOptions::default());
    let kept = std::fs::read_to_string(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert!(result.is_err());
    assert_eq!(kept, "0\n1\n");
}

#[test]
fn listing_every_detector_of_a_huge_repeat_block() {
    let c = circuit("REPEAT 1000000000000 {\n    M 0\n    DETECTOR rec[-1]\n}");
    assert!(c.get_detector_coordinates(None).is_err());
    assert!(c
        .detecting_regions(DetectingRegionsOptions::default())
        .is_err());
    let dem = DetectorErrorModel::from_text(
        "repeat 1000000000000 {\n    detector D0\n    shift_detectors 1\n}",
    )
    .unwrap();
    assert!(dem.get_detector_coordinates(None).is_err());
}
