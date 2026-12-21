use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use stim_rs::*;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "stim_rs_sampling_{prefix}_{}_{id}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn join(&self, name: impl AsRef<Path>) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn types_are_send_and_sync() {
    assert_send_sync::<CompiledMeasurementSampler>();
    assert_send_sync::<CompiledDetectorSampler>();
    assert_send_sync::<CompiledMeasurementsToDetectionEventsConverter>();
}

// ============================================================================
// CompiledMeasurementSampler tests (ported from compiled_measurement_sampler_pybind_test.py)
// ============================================================================

#[test]
fn compiled_measurement_sampler_sample() -> Result<(), StimError> {
    let c = Circuit::from_text("X 1\nM 0 1 2 3")?;
    let expected_bools = vec![vec![false, true, false, false]; 5];

    let mut s = c.compile_sampler(CompileSamplerOptions::default())?;
    assert_eq!(s.num_measurements(), 4);
    let table = s.sample(5)?;
    assert_eq!(table.rows(), 5);
    assert_eq!(table.cols(), 4);
    assert_eq!(table.to_bools(), expected_bools);
    assert_eq!(table.as_bytes(), &[0b00010u8; 5]);

    let table_bp = c
        .compile_sampler(CompileSamplerOptions::default())?
        .sample_bit_packed(5)?;
    assert_eq!(table_bp.as_bytes(), &[0b00010u8; 5]);

    // stim.pyi sample_bit_packed example
    let c2 = Circuit::from_text("X 0 1 2 3 4 5 6 7 10\nM 0 1 2 3 4 5 6 7 8 9 10")?;
    let t2 = c2
        .compile_sampler(CompileSamplerOptions::default())?
        .sample_bit_packed(1)?;
    assert_eq!(t2.rows(), 1);
    assert_eq!(t2.cols(), 11);
    assert_eq!(t2.row(0), &[255u8, 4u8]);
    Ok(())
}

#[test]
fn measurements_vs_resets() -> Result<(), StimError> {
    for src in [
        "RX 0\nRY 1\nRZ 2\nH 0\nH_YZ 1\nM 0 1 2",
        "H 0\nH_YZ 1\nMRX 0\nMRY 1\nMRZ 2\nH 0\nH_YZ 1\nM 0 1 2",
        "H 0\nH_YZ 1\nMRX 0\nMRY 1\nMRZ 2",
    ] {
        let shots = Circuit::from_text(src)?
            .compile_sampler(CompileSamplerOptions::default())?
            .sample(100)?;
        assert!(shots.as_bytes().iter().all(|&b| b == 0));
    }
    Ok(())
}

#[test]
fn measurement_sampler_sample_write() -> Result<(), StimError> {
    let c = Circuit::from_text("X 0 4 5\nM 0 1 2 3 4 5 6")?;
    let dir = TempDir::new("msample_write");
    let path = dir.join("tmp.dat");

    c.compile_sampler(CompileSamplerOptions::default())?
        .sample_write(5, &path, SampleFormat::B8)?;
    assert_eq!(fs::read(&path).unwrap(), vec![0x31u8; 5]);

    c.compile_sampler(CompileSamplerOptions::default())?
        .sample_write(5, &path, "01")?;
    assert_eq!(fs::read_to_string(&path).unwrap(), "1000110\n".repeat(5));

    // Zero shots writes an empty file cleanly.
    c.compile_sampler(CompileSamplerOptions::default())?
        .sample_write(0, &path, "01")?;
    assert_eq!(fs::read_to_string(&path).unwrap(), "");
    Ok(())
}

#[test]
fn skip_reference_sample() -> Result<(), StimError> {
    let c_x = Circuit::from_text("X 0\nM 0")?;
    assert_eq!(
        c_x.compile_sampler(CompileSamplerOptions::default())?
            .sample(1)?
            .to_bools(),
        vec![vec![true]]
    );
    assert_eq!(
        c_x.compile_sampler(CompileSamplerOptions {
            skip_reference_sample: false,
            ..Default::default()
        })?
        .sample(1)?
        .to_bools(),
        vec![vec![true]]
    );
    assert_eq!(
        c_x.compile_sampler(CompileSamplerOptions {
            skip_reference_sample: true,
            ..Default::default()
        })?
        .sample(1)?
        .to_bools(),
        vec![vec![false]]
    );

    let c_err = Circuit::from_text("X_ERROR(1) 0\nM 0")?;
    assert_eq!(
        c_err
            .compile_sampler(CompileSamplerOptions {
                skip_reference_sample: false,
                ..Default::default()
            })?
            .sample(1)?
            .to_bools(),
        vec![vec![true]]
    );
    assert_eq!(
        c_err
            .compile_sampler(CompileSamplerOptions {
                skip_reference_sample: true,
                ..Default::default()
            })?
            .sample(1)?
            .to_bools(),
        vec![vec![true]]
    );
    Ok(())
}

#[test]
fn reference_sample_init_and_validation() -> Result<(), StimError> {
    let c = Circuit::from_text("X 0\nM 0")?;
    assert_eq!(
        c.compile_sampler(CompileSamplerOptions {
            reference_sample: None,
            ..Default::default()
        })?
        .sample(1)?
        .to_bools(),
        vec![vec![true]]
    );
    assert_eq!(
        c.compile_sampler(CompileSamplerOptions {
            reference_sample: Some(ReferenceSample::Bits(vec![false])),
            ..Default::default()
        })?
        .sample(1)?
        .to_bools(),
        vec![vec![false]]
    );
    let ref_sample = c.reference_sample()?;
    assert_eq!(
        c.compile_sampler(CompileSamplerOptions {
            reference_sample: Some(ref_sample.into()),
            ..Default::default()
        })?
        .sample(1)?
        .to_bools(),
        vec![vec![true]]
    );

    // Packed reference sample with dirty high bits must mask trailing bits cleanly.
    let c_packed = Circuit::from_text("M 0 1 2")?;
    let dirty_packed = vec![0b1111_1101u8]; // bits 0,2 set; bits 3..7 out of range
    let shots = c_packed
        .compile_sampler(CompileSamplerOptions {
            reference_sample: Some(ReferenceSample::BitPacked(dirty_packed)),
            ..Default::default()
        })?
        .sample(2)?;
    assert_eq!(shots.to_bools(), vec![vec![true, false, true]; 2]);
    assert_eq!(shots.row(0), &[0b0000_0101u8]);

    // Mutually exclusive with skip_reference_sample=true.
    let c_err = Circuit::from_text("X_ERROR(1) 0\nM 0")?;
    let err = c_err
        .compile_sampler(CompileSamplerOptions {
            skip_reference_sample: true,
            reference_sample: Some(ReferenceSample::Bits(vec![false])),
            ..Default::default()
        })
        .unwrap_err();
    assert!(matches!(err, StimError::InvalidArgument(_)));

    // Length mismatches rejected safely (no OOB).
    assert!(c_packed
        .compile_sampler(CompileSamplerOptions {
            reference_sample: Some(ReferenceSample::Bits(vec![false, false])),
            ..Default::default()
        })
        .is_err());
    assert!(c_packed
        .compile_sampler(CompileSamplerOptions {
            reference_sample: Some(ReferenceSample::BitPacked(vec![0u8, 0u8])),
            ..Default::default()
        })
        .is_err());

    // Reference sample from circuit agrees with default reference sample under same seed.
    let c_mpp = Circuit::from_text("H 0\nX 1\nCNOT 0 1\nH 0 1 2\nMPP Y1*Y2 X1*X2 Z1*Z2")?;
    let ref_bits = c_mpp.reference_sample()?;
    let ref_packed = c_mpp.reference_sample_bit_packed()?;
    let a = c_mpp
        .compile_sampler(CompileSamplerOptions {
            seed: Some(0),
            reference_sample: Some(ReferenceSample::Bits(ref_bits)),
            ..Default::default()
        })?
        .sample(11)?;
    let b = c_mpp
        .compile_sampler(CompileSamplerOptions {
            seed: Some(0),
            reference_sample: Some(ReferenceSample::BitPacked(ref_packed)),
            ..Default::default()
        })?
        .sample(11)?;
    let d = c_mpp
        .compile_sampler(CompileSamplerOptions {
            seed: Some(0),
            ..Default::default()
        })?
        .sample(11)?;
    assert_eq!(a, d);
    assert_eq!(b, d);
    Ok(())
}

#[test]
fn measurement_sampler_debug_and_consistent_large() -> Result<(), StimError> {
    let c = Circuit::from_text("X 0\nM 0")?;
    let s1 = c.compile_sampler(CompileSamplerOptions::default())?;
    let s2 = c.compile_sampler(CompileSamplerOptions {
        skip_reference_sample: true,
        ..Default::default()
    })?;
    let dbg1 = format!("{s1:?}");
    let dbg2 = format!("{s2:?}");
    assert!(dbg1.contains("CompiledMeasurementSampler"));
    assert!(dbg1.contains("skip_reference_sample: false"));
    assert!(dbg2.contains("skip_reference_sample: true"));

    let c_big = Circuit::from_text("REPEAT 501 {\n M(0.5) 0\n}")?;
    let a = c_big
        .compile_sampler(CompileSamplerOptions {
            seed: Some(42),
            ..Default::default()
        })?
        .sample(311)?;
    let b = c_big
        .compile_sampler(CompileSamplerOptions {
            seed: Some(42),
            ..Default::default()
        })?
        .sample_bit_packed(311)?;
    assert_eq!(a.rows(), 311);
    assert_eq!(a.cols(), 501);
    assert_eq!(a, b);
    Ok(())
}

// ============================================================================
// CompiledDetectorSampler tests (ported from compiled_detector_sampler_pybind_test.py)
// ============================================================================

#[test]
fn compiled_detector_sampler_trivial_and_observables() -> Result<(), StimError> {
    let c_triv = Circuit::from_text("X_ERROR(1) 0\nM 0\nDETECTOR rec[-1]")?;
    let dets = c_triv
        .compile_detector_sampler(None)?
        .sample(2, DetectorSampleOptions::default())?;
    assert_eq!(dets.to_bools(), vec![vec![true], vec![true]]);

    let c = Circuit::from_text(
        r#"
        X_ERROR(1) 0
        M 0 1 2
        DETECTOR rec[-3] rec[-2]
        DETECTOR rec[-3] rec[-1]
        DETECTOR rec[-1] rec[-2]
        OBSERVABLE_INCLUDE(0) rec[-3]
        OBSERVABLE_INCLUDE(3) rec[-2] rec[-1]
        OBSERVABLE_INCLUDE(0) rec[-2]
    "#,
    )?;
    let mut s = c.compile_detector_sampler(None)?;
    assert_eq!(s.num_detectors(), 3);
    assert_eq!(s.num_observables(), 4);
    assert!(format!("{s:?}").contains("CompiledDetectorSampler"));

    assert_eq!(
        s.sample(5, DetectorSampleOptions::default())?.to_bools(),
        vec![vec![true, true, false]; 5]
    );
    assert_eq!(
        s.sample(
            5,
            DetectorSampleOptions {
                prepend_observables: true,
                ..Default::default()
            }
        )?
        .to_bools(),
        vec![vec![true, false, false, false, true, true, false]; 5]
    );
    assert_eq!(
        s.sample(
            5,
            DetectorSampleOptions {
                append_observables: true,
                ..Default::default()
            }
        )?
        .to_bools(),
        vec![vec![true, true, false, true, false, false, false]; 5]
    );
    assert_eq!(
        s.sample(
            5,
            DetectorSampleOptions {
                prepend_observables: true,
                append_observables: true,
                transposed: false,
            }
        )?
        .to_bools(),
        vec![vec![true, false, false, false, true, true, false, true, false, false, false]; 5]
    );

    let (dets, obs) = s.sample_separate_observables(5, false)?;
    assert_eq!(dets.to_bools(), vec![vec![true, true, false]; 5]);
    assert_eq!(obs.to_bools(), vec![vec![true, false, false, false]; 5]);
    assert_eq!(dets.as_bytes(), &[3u8; 5]);
    assert_eq!(obs.as_bytes(), &[1u8; 5]);

    assert_eq!(s.sample_bit_packed(5, false, false)?.as_bytes(), &[3u8; 5]);
    Ok(())
}

#[test]
fn detector_sampler_sample_write_and_obs_file() -> Result<(), StimError> {
    let dir = TempDir::new("dsample_write");
    let c = Circuit::from_text(
        r#"
        X_ERROR(1) 0
        M 0 1 2
        DETECTOR rec[-3] rec[-2]
        DETECTOR rec[-3] rec[-1]
        DETECTOR rec[-1] rec[-2]
        OBSERVABLE_INCLUDE(0) rec[-3]
        OBSERVABLE_INCLUDE(3) rec[-2] rec[-1]
        OBSERVABLE_INCLUDE(0) rec[-2]
    "#,
    )?;
    let path = dir.join("tmp.dat");
    c.compile_detector_sampler(None)?.sample_write(
        5,
        &path,
        DetectorSampleWriteOptions {
            format: SampleFormat::B8,
            ..Default::default()
        },
    )?;
    assert_eq!(fs::read(&path).unwrap(), vec![0x03u8; 5]);

    c.compile_detector_sampler(None)?.sample_write(
        5,
        &path,
        DetectorSampleWriteOptions {
            format: SampleFormat::Format01,
            prepend_observables: true,
            ..Default::default()
        },
    )?;
    assert_eq!(fs::read_to_string(&path).unwrap(), "1000110\n".repeat(5));

    c.compile_detector_sampler(None)?.sample_write(
        5,
        &path,
        DetectorSampleWriteOptions {
            format: SampleFormat::Format01,
            append_observables: true,
            ..Default::default()
        },
    )?;
    assert_eq!(fs::read_to_string(&path).unwrap(), "1101000\n".repeat(5));

    // Separate obs file
    let c2 = Circuit::from_text(
        r#"
        X_ERROR(1) 1
        MR 0 1
        DETECTOR rec[-2]
        DETECTOR rec[-2]
        DETECTOR rec[-2]
        DETECTOR rec[-1]
        DETECTOR rec[-2]
        DETECTOR rec[-2]
        OBSERVABLE_INCLUDE(1) rec[-1]
        OBSERVABLE_INCLUDE(2) rec[-2]
    "#,
    )?;
    let det_path = dir.join("det");
    let obs_path = dir.join("obs");
    c2.compile_detector_sampler(None)?.sample_write(
        100,
        &det_path,
        DetectorSampleWriteOptions {
            format: SampleFormat::Dets,
            obs_out_filepath: Some(obs_path.clone()),
            obs_out_format: SampleFormat::Hits,
            ..Default::default()
        },
    )?;
    assert_eq!(
        fs::read_to_string(&det_path).unwrap(),
        "shot D3\n".repeat(100)
    );
    assert_eq!(fs::read_to_string(&obs_path).unwrap(), "1\n".repeat(100));

    // Combining append_observables + obs_out_filepath must fail.
    assert!(c2
        .compile_detector_sampler(None)?
        .sample_write(
            10,
            &det_path,
            DetectorSampleWriteOptions {
                format: SampleFormat::Format01,
                obs_out_filepath: Some(obs_path),
                append_observables: true,
                ..Default::default()
            }
        )
        .is_err());
    Ok(())
}

#[test]
fn detector_sampler_fills_10000_shots() -> Result<(), StimError> {
    let c = Circuit::from_text("X_ERROR(1) 0\nM 0\nDETECTOR rec[-1]")?;
    let dets = c
        .compile_detector_sampler(None)?
        .sample(10_000, DetectorSampleOptions::default())?;
    assert_eq!(dets.rows(), 10_000);
    assert_eq!(dets.cols(), 1);
    assert!(dets.as_bytes().iter().all(|&b| b == 1));
    Ok(())
}

#[test]
fn detector_sampler_manual_output_buffers_and_transposed() -> Result<(), StimError> {
    let c = Circuit::from_text(
        r#"
        X_ERROR(1) 0
        M 0
        DETECTOR
        DETECTOR
        DETECTOR rec[-1]
        DETECTOR rec[-1]

        DETECTOR rec[-1]
        DETECTOR
        DETECTOR
        DETECTOR rec[-1]

        DETECTOR rec[-1]
        OBSERVABLE_INCLUDE(0) rec[-1]
    "#,
    )?;
    let mut sampler = c.compile_detector_sampler(None)?;

    // Wrong shapes rejected cleanly (normal & transposed).
    for (r, cols) in [(17, 8), (17, 10), (18, 9), (16, 9)] {
        let mut bad = BitTable::new(r, cols);
        assert!(sampler
            .sample_into(17, DetectorSampleOptions::default(), &mut bad, None)
            .is_err());
    }
    for (r, cols) in [(17, 9), (8, 17), (10, 17), (9, 18), (9, 16)] {
        let mut bad = BitTable::new(r, cols);
        assert!(sampler
            .sample_into(
                17,
                DetectorSampleOptions {
                    transposed: true,
                    ..Default::default()
                },
                &mut bad,
                None
            )
            .is_err());
    }
    {
        let mut ok_det = BitTable::new(17, 9);
        let mut bad_obs = BitTable::new(17, 2);
        assert!(sampler
            .sample_into(
                17,
                DetectorSampleOptions::default(),
                &mut ok_det,
                Some(&mut bad_obs)
            )
            .is_err());
    }

    // Normal layout into pre-allocated buffer
    let mut det_buf = BitTable::new(17, 9);
    sampler.sample_into(17, DetectorSampleOptions::default(), &mut det_buf, None)?;
    assert_eq!(
        det_buf.to_bools(),
        vec![vec![false, false, true, true, true, false, false, true, true]; 17]
    );
    for s in 0..17 {
        assert_eq!(det_buf.row(s), &[0b10011100u8, 0b1u8]);
    }

    // Normal layout with append_observables + separate obs_out
    let mut det_app = BitTable::new(17, 10);
    let mut obs_buf = BitTable::new(17, 1);
    sampler.sample_into(
        17,
        DetectorSampleOptions {
            append_observables: true,
            ..Default::default()
        },
        &mut det_app,
        Some(&mut obs_buf),
    )?;
    assert_eq!(
        det_app.to_bools(),
        vec![vec![false, false, true, true, true, false, false, true, true, true]; 17]
    );
    assert_eq!(obs_buf.to_bools(), vec![vec![true]; 17]);

    // Transposed layout into pre-allocated buffers
    let pattern = [false, false, true, true, true, false, false, true, true];
    let mut det_t = BitTable::new(9, 17);
    let mut obs_t = BitTable::new(1, 17);
    sampler.sample_into(
        17,
        DetectorSampleOptions {
            transposed: true,
            ..Default::default()
        },
        &mut det_t,
        Some(&mut obs_t),
    )?;
    for (i, &bit) in pattern.iter().enumerate() {
        assert_eq!(
            det_t.row(i),
            if bit { &[255u8, 255, 1] } else { &[0u8, 0, 0] }
        );
    }
    assert_eq!(obs_t.row(0), &[255u8, 255, 1]);

    // stim.pyi transposed 90-shot example
    let c_doc = Circuit::from_text(
        r#"
        R 0 1 2
        CX 0 1 2 1
        X_ERROR(1.0) 0
        M 0 1 2
        DETECTOR rec[-2]
        DETECTOR rec[-1] rec[-2] rec[-3]
        OBSERVABLE_INCLUDE(0) rec[-1]
    "#,
    )?;
    let (dets90, obs90) = c_doc
        .compile_detector_sampler(None)?
        .sample_separate_observables(90, true)?;
    assert_eq!(dets90.rows(), 2);
    assert_eq!(dets90.cols(), 90);
    assert_eq!(dets90.row(0), &[0u8; 12]);
    assert_eq!(
        dets90.row(1),
        &[255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 3]
    );
    assert_eq!(obs90.row(0), &[0u8; 12]);
    Ok(())
}

#[test]
fn consistent_data_across_detector_sampling_options() -> Result<(), StimError> {
    let c = Circuit::from_text("REPEAT 501 {\n M(0.5) 0\n DETECTOR rec[-1]\n}")?;
    let a = c.compile_detector_sampler(Some(42))?.sample(
        311,
        DetectorSampleOptions {
            transposed: true,
            ..Default::default()
        },
    )?;
    let b = c
        .compile_detector_sampler(Some(42))?
        .sample(311, DetectorSampleOptions::default())?;
    assert_eq!(a.rows(), 501);
    assert_eq!(a.cols(), 311);
    assert_eq!(b.rows(), 311);
    assert_eq!(b.cols(), 501);
    for shot in 0..311 {
        for det in 0..501 {
            assert_eq!(a.get(det, shot), b.get(shot, det));
        }
    }
    Ok(())
}

// ============================================================================
// Seeded cross-checks against official Python stim (same SIMD width 256)
// ============================================================================

#[test]
// The expected bits come from the Linux wheel. Stim draws noise through the C++ standard library's
// random distributions, whose output differs between implementations (libstdc++, libc++, MSVC).
#[cfg_attr(
    not(all(target_os = "linux", target_env = "gnu")),
    ignore = "seeded output depends on the C++ standard library"
)]
fn seeded_sampling_matches_official_python_stim() -> Result<(), StimError> {
    // 256 qubits (0..255) and 256 shots aligns z_table padding across 64/128/256-bit SIMD widths,
    // so our W=256 build matches official Python stim (_stim_sse2, W=128) bit-for-bit!
    let c256 = Circuit::from_text(
        r#"
        X 0 2 255
        H 1
        CNOT 1 3
        DEPOLARIZE1(0.2) 0 1 2 3 255
        M(0.1) 0 1 2 3 4 5 6 7 8 9 255
        DETECTOR rec[-11] rec[-1]
        DETECTOR rec[-10] rec[-8]
        OBSERVABLE_INCLUDE(0) rec[-1]
    "#,
    )?;
    let m256 = c256
        .compile_sampler(CompileSamplerOptions {
            seed: Some(12345),
            ..Default::default()
        })?
        .sample(256)?;
    assert_eq!(m256.rows(), 256);
    assert_eq!(m256.cols(), 11);
    assert_eq!(
        &m256.as_bytes()[..32],
        &[
            15, 4, 3, 0, 46, 0, 37, 4, 0, 4, 4, 3, 29, 4, 31, 2, 1, 0, 5, 7, 199, 4, 7, 4, 11, 4,
            7, 0, 5, 4, 65, 4
        ]
    );

    let (d256, o256) = c256
        .compile_detector_sampler(Some(98765))?
        .sample_separate_observables(256, false)?;
    assert_eq!(d256.rows(), 256);
    assert_eq!(d256.cols(), 2);
    assert_eq!(o256.rows(), 256);
    assert_eq!(o256.cols(), 1);
    assert_eq!(
        &d256.as_bytes()[..32],
        &[
            0, 0, 1, 0, 0, 2, 1, 3, 2, 2, 0, 0, 3, 0, 1, 0, 1, 1, 2, 0, 0, 2, 0, 3, 0, 1, 2, 0, 0,
            0, 0, 0
        ]
    );
    assert_eq!(
        &o256.as_bytes()[..32],
        &[
            0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0
        ]
    );

    // Non-multiple-of-SIMD-width shot counts: verify deterministic seeding, reference-sample XOR,
    // transposed consistency, and exact parity with Stim's own CLI (`stim sample` / `stim detect`).
    let c1 = Circuit::from_text(
        r#"
        X 0 2
        H 1
        CNOT 1 3
        DEPOLARIZE1(0.2) 0 1 2 3
        M(0.1) 0 1 2 3 4 5 6 7 8 9
        DETECTOR rec[-10] rec[-8]
        OBSERVABLE_INCLUDE(0) rec[-9]
    "#,
    )?;
    let m_a = c1
        .compile_sampler(CompileSamplerOptions {
            seed: Some(12345),
            ..Default::default()
        })?
        .sample(17)?;
    let m_b = c1
        .compile_sampler(CompileSamplerOptions {
            seed: Some(12345),
            ..Default::default()
        })?
        .sample(17)?;
    assert_eq!(m_a, m_b);

    let m_skip = c1
        .compile_sampler(CompileSamplerOptions {
            skip_reference_sample: true,
            seed: Some(12345),
            ..Default::default()
        })?
        .sample(17)?;
    let ref_sample = c1.reference_sample()?;
    for s in 0..17 {
        for (k, &ref_bit) in ref_sample.iter().enumerate() {
            assert_eq!(m_a.get(s, k) ^ ref_bit, m_skip.get(s, k));
        }
    }

    // Cross-check `sample_write` against Stim CLI with identical seed (both use disk-streaming batching)
    let dir = TempDir::new("seeded_cli");
    let c_path = dir.join("c.stim");
    let m_cli_path = dir.join("m_cli.b8");
    let m_api_path = dir.join("m_api.b8");
    let d_cli_path = dir.join("d_cli.b8");
    let d_api_path = dir.join("d_api.b8");
    fs::write(&c_path, c1.to_stim_string()).unwrap();

    assert_eq!(
        main([
            "sample",
            "--shots=17",
            "--seed=12345",
            "--in",
            c_path.to_str().unwrap(),
            "--out",
            m_cli_path.to_str().unwrap(),
            "--out_format=b8",
        ])?,
        0
    );
    c1.compile_sampler(CompileSamplerOptions {
        seed: Some(12345),
        ..Default::default()
    })?
    .sample_write(17, &m_api_path, "b8")?;
    assert_eq!(
        fs::read(&m_api_path).unwrap(),
        fs::read(&m_cli_path).unwrap()
    );

    assert_eq!(
        main([
            "detect",
            "--shots=70",
            "--seed=987654321",
            "--in",
            c_path.to_str().unwrap(),
            "--out",
            d_cli_path.to_str().unwrap(),
            "--out_format=b8",
        ])?,
        0
    );
    c1.compile_detector_sampler(Some(987654321))?.sample_write(
        70,
        &d_api_path,
        DetectorSampleWriteOptions {
            format: SampleFormat::B8,
            ..Default::default()
        },
    )?;
    assert_eq!(
        fs::read(&d_api_path).unwrap(),
        fs::read(&d_cli_path).unwrap()
    );
    Ok(())
}

// ============================================================================
// CompiledMeasurementsToDetectionEventsConverter tests
// (ported from measurements_to_detection_events_test.py)
// ============================================================================

#[test]
fn m2d_convert_and_sweep_bits() -> Result<(), StimError> {
    let converter = Circuit::from_text(
        r#"
        X_ERROR(0.1) 0
        X 0
        CNOT sweep[0] 0
        M 0
        DETECTOR rec[-1]
        OBSERVABLE_INCLUDE(0) rec[-1]
    "#,
    )?
    .compile_m2d_converter(false)?;
    assert_eq!(converter.num_measurements(), 1);
    assert_eq!(converter.num_detectors(), 1);
    assert_eq!(converter.num_observables(), 1);
    assert_eq!(converter.num_sweep_bits(), 1);
    assert!(format!("{converter:?}").contains("CompiledMeasurementsToDetectionEventsConverter"));

    let m2 = BitTable::from_rows(&[vec![false], vec![true]], 1)?;
    assert_eq!(
        converter.convert(&m2, None, false)?.to_bools(),
        vec![vec![true], vec![false]]
    );
    assert_eq!(
        converter.convert(&m2, None, true)?.to_bools(),
        vec![vec![true, true], vec![false, false]]
    );

    let m4 = BitTable::from_rows(&[vec![false], vec![true], vec![false], vec![true]], 1)?;
    let s4 = BitTable::from_rows(&[vec![false], vec![false], vec![true], vec![true]], 1)?;
    assert_eq!(
        converter.convert(&m4, Some(&s4), true)?.to_bools(),
        vec![
            vec![true, true],
            vec![false, false],
            vec![false, false],
            vec![true, true],
        ]
    );

    // Mismatched shapes rejected cleanly.
    let bad_meas = BitTable::new(2, 2);
    assert!(converter.convert(&bad_meas, None, false).is_err());
    let bad_sweep_shots = BitTable::new(3, 1);
    assert!(converter
        .convert(&m4, Some(&bad_sweep_shots), false)
        .is_err());
    let bad_sweep_cols = BitTable::new(4, 2);
    assert!(converter
        .convert(&m4, Some(&bad_sweep_cols), false)
        .is_err());
    Ok(())
}

#[test]
fn m2d_convert_100_bits_and_separate_observables() -> Result<(), StimError> {
    let converter = Circuit::from_text(
        r#"
        REPEAT 100 {
            CNOT sweep[0] 0
            X_ERROR(0.1) 0
            X 0
            MR 0
            DETECTOR rec[-1]
        }
        OBSERVABLE_INCLUDE(0) rec[-1]
        OBSERVABLE_INCLUDE(6) rec[-2]
        OBSERVABLE_INCLUDE(14) rec[-3]
    "#,
    )?
    .compile_m2d_converter(false)?;

    let meas = BitTable::from_rows(&[vec![false; 100], vec![true; 100]], 100)?;
    let (dets, obs) = converter.convert_separate_observables(&meas, None, false)?;
    assert_eq!(dets.rows(), 2);
    assert_eq!(dets.cols(), 100);
    assert_eq!(obs.rows(), 2);
    assert_eq!(obs.cols(), 15);
    assert_eq!(dets.to_bools(), vec![vec![true; 100], vec![false; 100]]);
    let mut exp_obs_row0 = vec![false; 15];
    exp_obs_row0[0] = true;
    exp_obs_row0[6] = true;
    exp_obs_row0[14] = true;
    assert_eq!(obs.to_bools(), vec![exp_obs_row0, vec![false; 15]]);

    // With sweep bits
    let sweeps = BitTable::from_rows(&[vec![true], vec![false]], 1)?;
    let dets_swept = converter.convert(&meas, Some(&sweeps), false)?;
    assert_eq!(
        dets_swept.to_bools(),
        vec![vec![false; 100], vec![false; 100]]
    );

    // Both separate_observables and append_observables on empty circuit
    let empty_conv = Circuit::new().compile_m2d_converter(false)?;
    let empty_m = BitTable::new(50, 0);
    let d1 = empty_conv.convert(&empty_m, None, true)?;
    let (d2, d3) = empty_conv.convert_separate_observables(&empty_m, None, false)?;
    let (d4, d5) = empty_conv.convert_separate_observables(&empty_m, None, true)?;
    assert_eq!(d1, d2);
    assert_eq!(d1, d3);
    assert_eq!(d1, d4);
    assert_eq!(d1, d5);
    Ok(())
}

#[test]
fn m2d_noiseless_and_anticommuting_observable() -> Result<(), StimError> {
    let conv = Circuit::from_text(
        r#"
        MR 0
        DETECTOR rec[-1]
        X 0
        MR 0
        DETECTOR rec[-1]
        OBSERVABLE_INCLUDE(0) rec[-1]
    "#,
    )?
    .compile_m2d_converter(false)?;
    let meas = BitTable::from_rows(
        &[
            vec![false, false],
            vec![false, true],
            vec![true, false],
            vec![true, true],
        ],
        2,
    )?;
    let (dets, obs) = conv.convert_separate_observables(&meas, None, false)?;
    assert_eq!(
        dets.to_bools(),
        vec![
            vec![false, true],
            vec![false, false],
            vec![true, true],
            vec![true, false],
        ]
    );
    assert_eq!(
        obs.to_bools(),
        vec![vec![true], vec![false], vec![true], vec![false]]
    );

    // Anticommuting pieces combining into deterministic observable
    let c_anti = Circuit::from_text(
        r#"
        MX 0
        OBSERVABLE_INCLUDE(0) rec[-1]
        MX 0
        OBSERVABLE_INCLUDE(0) rec[-1]
    "#,
    )?;
    let m = c_anti
        .compile_sampler(CompileSamplerOptions {
            seed: Some(7),
            ..Default::default()
        })?
        .sample(1000)?;
    let (_d, o) = c_anti
        .compile_m2d_converter(false)?
        .convert_separate_observables(&m, None, false)?;
    assert!(o.as_bytes().iter().all(|&b| b == 0));

    // skip_reference_sample=true
    let c_skip = Circuit::from_text("X 0\nM 0\nDETECTOR rec[-1]")?;
    let conv_skip = c_skip.compile_m2d_converter(true)?;
    let m1 = BitTable::from_rows(&[vec![false], vec![true]], 1)?;
    assert_eq!(
        conv_skip.convert(&m1, None, false)?.to_bools(),
        vec![vec![false], vec![true]]
    );
    Ok(())
}

#[test]
fn m2d_convert_file() -> Result<(), StimError> {
    let dir = TempDir::new("m2d_file");
    let converter = Circuit::from_text(
        r#"
        X_ERROR(0.1) 0
        X 0
        CNOT sweep[0] 0
        M 0
        DETECTOR rec[-1]
        OBSERVABLE_INCLUDE(0) rec[-1]
    "#,
    )?
    .compile_m2d_converter(false)?;

    let m01 = dir.join("measurements.01");
    let d01 = dir.join("detections.01");
    fs::write(&m01, "0\n1\n").unwrap();
    converter.convert_file(&m01, &d01, ConvertFileOptions::default())?;
    assert_eq!(fs::read_to_string(&d01).unwrap(), "1\n0\n");

    let mb8 = dir.join("measurements.b8");
    let sweep_hits = dir.join("sweep.hits");
    let ddets = dir.join("detections.dets");
    let obs_hits = dir.join("obs.hits");
    fs::write(&mb8, [0u8, 1, 0, 1]).unwrap();
    fs::write(&sweep_hits, "\n\n0\n0\n").unwrap();

    converter.convert_file(
        &mb8,
        &ddets,
        ConvertFileOptions {
            measurements_format: SampleFormat::B8,
            sweep_bits_filepath: Some(sweep_hits.clone()),
            sweep_bits_format: SampleFormat::Hits,
            detection_events_format: SampleFormat::Dets,
            append_observables: true,
            ..Default::default()
        },
    )?;
    assert_eq!(
        fs::read_to_string(&ddets).unwrap(),
        "shot D0 L0\nshot\nshot\nshot D0 L0\n"
    );

    converter.convert_file(
        &mb8,
        &ddets,
        ConvertFileOptions {
            measurements_format: SampleFormat::B8,
            sweep_bits_filepath: Some(sweep_hits),
            sweep_bits_format: SampleFormat::Hits,
            detection_events_format: SampleFormat::Dets,
            append_observables: false,
            obs_out_filepath: Some(obs_hits.clone()),
            obs_out_format: SampleFormat::Hits,
        },
    )?;
    assert_eq!(
        fs::read_to_string(&ddets).unwrap(),
        "shot D0\nshot\nshot\nshot D0\n"
    );
    assert_eq!(fs::read_to_string(&obs_hits).unwrap(), "0\n\n\n0\n");
    Ok(())
}

// ============================================================================
// read_shot_data_file / write_shot_data_file tests (ported from read_write_pytest.py)
// ============================================================================

#[test]
fn read_shot_data_file_01_and_errors() -> Result<(), StimError> {
    let dir = TempDir::new("read_01");
    let path = dir.join("file.01");
    fs::write(&path, "0001110011\n0000000000\n").unwrap();

    assert!(read_shot_data_file(&path, "01", ShotDataCounts::measurements(9)).is_err());
    assert!(read_shot_data_file(&path, "01", ShotDataCounts::measurements(11)).is_err());

    let table = read_shot_data_file(&path, "01", ShotDataCounts::measurements(10))?;
    assert_eq!(table.rows(), 2);
    assert_eq!(table.cols(), 10);
    assert_eq!(
        table.to_bools(),
        vec![
            vec![false, false, false, true, true, true, false, false, true, true],
            vec![false; 10],
        ]
    );
    assert_eq!(table.row(0), &[0x38u8, 0x03u8]);
    assert_eq!(table.row(1), &[0x00u8, 0x00u8]);
    Ok(())
}

#[test]
fn read_shot_data_file_dets_and_separate_observables() -> Result<(), StimError> {
    let dir = TempDir::new("read_dets");
    let path = dir.join("file.dets");
    fs::write(&path, "shot\nshot D0 D5 L0\n").unwrap();

    assert!(read_shot_data_file(&path, "dets", ShotDataCounts::measurements(9)).is_err());
    assert!(read_shot_data_file(
        &path,
        "dets",
        ShotDataCounts::detectors_and_observables(5, 2)
    )
    .is_err());

    let counts = ShotDataCounts::detectors_and_observables(10, 2);
    let combined = read_shot_data_file(&path, "dets", counts)?;
    assert_eq!(combined.rows(), 2);
    assert_eq!(combined.cols(), 12);
    assert_eq!(
        combined.to_bools(),
        vec![
            vec![false; 12],
            vec![true, false, false, false, false, true, false, false, false, false, true, false],
        ]
    );

    let (dets, obs) = read_shot_data_file_separate_observables(&path, "dets", counts)?;
    assert_eq!(dets.rows(), 2);
    assert_eq!(dets.cols(), 10);
    assert_eq!(dets.row(0), &[0u8, 0]);
    assert_eq!(dets.row(1), &[0b0010_0001u8, 0]);
    assert_eq!(obs.rows(), 2);
    assert_eq!(obs.cols(), 2);
    assert_eq!(obs.row(0), &[0u8]);
    assert_eq!(obs.row(1), &[1u8]);
    Ok(())
}

#[test]
fn write_shot_data_file_01_and_validation() -> Result<(), StimError> {
    let dir = TempDir::new("write_01");
    let path = dir.join("file.01");

    let t3 = BitTable::from_rows(&[vec![false, true, false], vec![false, true, true]], 3)?;
    assert!(write_shot_data_file(&t3, &path, "01", ShotDataCounts::measurements(4)).is_err());
    assert!(write_shot_data_file(
        &t3,
        &path,
        "01",
        ShotDataCounts {
            num_measurements: 1,
            num_detectors: 2,
            num_observables: 0,
        }
    )
    .is_err());

    write_shot_data_file(&t3, &path, "01", ShotDataCounts::measurements(3))?;
    assert_eq!(fs::read_to_string(&path).unwrap(), "010\n011\n");

    let t13 = BitTable::from_packed(2, 13, vec![0x38, 0x03, 0x00, 0x00])?;
    write_shot_data_file(&t13, &path, "01", ShotDataCounts::measurements(13))?;
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "0001110011000\n0000000000000\n"
    );
    Ok(())
}

#[test]
fn read_data_file_partial_and_big_b8() -> Result<(), StimError> {
    let dir = TempDir::new("b8_edge");
    let partial = dir.join("partial.b8");
    fs::write(&partial, vec![0u8; 273]).unwrap();
    assert!(read_shot_data_file(&partial, "b8", ShotDataCounts::detectors(2185)).is_err());

    let big = dir.join("big.b8");
    fs::write(&big, vec![0u8; 274_000]).unwrap();
    let table = read_shot_data_file(&big, "b8", ShotDataCounts::detectors(2185))?;
    assert_eq!(table.rows(), 1000);
    assert_eq!(table.cols(), 2185);
    Ok(())
}

#[test]
fn read_write_all_formats_roundtrip_and_python_byte_exactness() -> Result<(), StimError> {
    let dir = TempDir::new("all_formats");

    // 1. Exact byte-for-byte comparison with official Python stim across all 6 formats
    let mut pattern = BitTable::new(64, 13);
    for s in 0..64 {
        for b in 0..13 {
            let bit = (((s * 37 + b * 17) ^ (s >> 2)) & 1) != 0;
            pattern.set(s, b, bit);
        }
    }
    let counts = ShotDataCounts::detectors_and_observables(10, 3);
    let expected: [(&str, usize, &[u8], &[u8]); 6] = [
        (
            "01",
            896,
            &[
                48, 49, 48, 49, 48, 49, 48, 49, 48, 49, 48, 49, 48, 10, 49, 48,
            ],
            &[
                49, 10, 48, 49, 48, 49, 48, 49, 48, 49, 48, 49, 48, 49, 48, 10,
            ],
        ),
        (
            "b8",
            128,
            &[
                170, 10, 85, 21, 170, 10, 85, 21, 85, 21, 170, 10, 85, 21, 170, 10,
            ],
            &[
                170, 10, 85, 21, 170, 10, 85, 21, 85, 21, 170, 10, 85, 21, 170, 10,
            ],
        ),
        (
            "r8",
            480,
            &[1, 1, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 1, 0, 1],
            &[1, 0, 1, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 1, 1],
        ),
        (
            "ptb64",
            104,
            &[
                90, 90, 90, 90, 90, 90, 90, 90, 165, 165, 165, 165, 165, 165, 165, 165,
            ],
            &[
                165, 165, 165, 165, 165, 165, 165, 165, 90, 90, 90, 90, 90, 90, 90, 90,
            ],
        ),
        (
            "hits",
            928,
            &[
                49, 44, 51, 44, 53, 44, 55, 44, 57, 44, 49, 49, 10, 48, 44, 50,
            ],
            &[
                49, 50, 10, 49, 44, 51, 44, 53, 44, 55, 44, 57, 44, 49, 49, 10,
            ],
        ),
        (
            "dets",
            1568,
            &[
                115, 104, 111, 116, 32, 68, 49, 32, 68, 51, 32, 68, 53, 32, 68, 55,
            ],
            &[
                32, 68, 51, 32, 68, 53, 32, 68, 55, 32, 68, 57, 32, 76, 49, 10,
            ],
        ),
    ];

    for (fmt, exp_len, exp_head, exp_tail) in expected {
        let path = dir.join(format!("exact.{fmt}"));
        write_shot_data_file(&pattern, &path, fmt, counts)?;
        let raw = fs::read(&path).unwrap();
        assert_eq!(raw.len(), exp_len, "length mismatch for format {fmt}");
        assert_eq!(&raw[..16], exp_head, "head mismatch for format {fmt}");
        assert_eq!(
            &raw[raw.len() - 16..],
            exp_tail,
            "tail mismatch for format {fmt}"
        );

        let rt = read_shot_data_file(&path, fmt, counts)?;
        assert_eq!(rt, pattern, "roundtrip mismatch for format {fmt}");

        let (dets, obs) = read_shot_data_file_separate_observables(&path, fmt, counts)?;
        assert_eq!(dets.rows(), 64);
        assert_eq!(dets.cols(), 10);
        assert_eq!(obs.rows(), 64);
        assert_eq!(obs.cols(), 3);
        for s in 0..64 {
            for b in 0..10 {
                assert_eq!(dets.get(s, b), pattern.get(s, b));
            }
            for b in 0..3 {
                assert_eq!(obs.get(s, b), pattern.get(s, 10 + b));
            }
        }
    }

    // 2. Round-trip fuzz across boundary widths [11, 511, 512, 513] and all 6 formats
    let formats = [
        SampleFormat::Format01,
        SampleFormat::B8,
        SampleFormat::R8,
        SampleFormat::Ptb64,
        SampleFormat::Hits,
        SampleFormat::Dets,
    ];
    for num_bits in [11usize, 511, 512, 513] {
        let num_shots = 128; // multiple of 64 for ptb64
        let mut table = BitTable::new(num_shots, num_bits);
        for s in 0..num_shots {
            for b in 0..num_bits {
                if ((s * 131 + b * 29 + (s ^ b)) % 5) == 0 {
                    table.set(s, b, true);
                }
            }
        }
        for fmt in formats {
            let p = dir.join(format!("fuzz_{num_bits}_{fmt}.dat"));
            write_shot_data_file(&table, &p, fmt, ShotDataCounts::measurements(num_bits))?;
            let back = read_shot_data_file(&p, fmt, ShotDataCounts::measurements(num_bits))?;
            assert_eq!(back, table, "failed for width={num_bits}, fmt={fmt}");
        }
    }

    // 3. Invalid format / empty path / interior NUL rejected
    assert!(write_shot_data_file(&pattern, dir.join("bad"), "not_a_fmt", counts).is_err());
    assert!(read_shot_data_file(dir.join("nonexistent"), "01", counts).is_err());
    assert!(read_shot_data_file(Path::new(""), "01", counts).is_err());
    assert!(write_shot_data_file(&pattern, Path::new("foo\0bar"), "01", counts).is_err());
    assert!("invalid".parse::<SampleFormat>().is_err());
    assert_eq!("ptb64".parse::<SampleFormat>()?, SampleFormat::Ptb64);
    Ok(())
}

// ============================================================================
// CLI main() tests
// ============================================================================

#[test]
fn cli_main_gen_sample_detect_and_errors() -> Result<(), StimError> {
    let dir = TempDir::new("cli_main");
    let circuit_path = dir.join("rep.stim");
    let dets_path = dir.join("dets.01");

    // Port stim.pyi `main` example
    let code = main([
        "gen",
        "--code=repetition_code",
        "--task=memory",
        "--rounds=10",
        "--distance=2",
        "--out",
        circuit_path.to_str().unwrap(),
    ])?;
    assert_eq!(code, 0);
    let generated = fs::read_to_string(&circuit_path).unwrap();
    assert!(generated.contains("# Generated repetition_code circuit."));
    assert!(generated.contains("REPEAT 9 {"));
    assert!(generated.contains("OBSERVABLE_INCLUDE(0) rec[-1]"));

    // Run `stim detect` on the generated circuit
    let code = main([
        "detect",
        "--shots=16",
        "--in",
        circuit_path.to_str().unwrap(),
        "--out",
        dets_path.to_str().unwrap(),
        "--out_format=01",
    ])?;
    assert_eq!(code, 0);
    let parsed_circuit = Circuit::from_text(&generated)?;
    let read_dets = read_shot_data_file(
        &dets_path,
        "01",
        ShotDataCounts::detectors(parsed_circuit.count_detectors()?),
    )?;
    assert_eq!(read_dets.rows(), 16);
    assert!(read_dets.as_bytes().iter().all(|&b| b == 0));

    // Invalid CLI mode returns non-zero exit code without aborting
    let err_code = main(["not_a_real_stim_subcommand"])?;
    assert_ne!(err_code, 0);

    // Interior NUL rejected cleanly
    assert!(main(["gen\0bad"]).is_err());
    Ok(())
}
