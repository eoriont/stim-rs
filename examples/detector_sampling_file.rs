use std::path::PathBuf;
use stim_rs::{
    read_shot_data_file, Circuit, CircuitGeneratedOptions, CompileSamplerOptions,
    ConvertFileOptions, DetectorSampleWriteOptions, SampleFormat, ShotDataCounts,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out_dir = match std::env::args().nth(1) {
        Some(dir) => PathBuf::from(dir),
        None => std::env::temp_dir().join(format!("stim_rs_det_sample_{}", std::process::id())),
    };
    let cleanup = std::env::args().nth(1).is_none();
    std::fs::create_dir_all(&out_dir)?;

    let circuit = Circuit::generated(
        "surface_code:rotated_memory_z",
        3,
        3,
        CircuitGeneratedOptions {
            after_clifford_depolarization: 0.005,
            before_round_data_depolarization: 0.005,
            before_measure_flip_probability: 0.005,
            after_reset_flip_probability: 0.005,
        },
    )?;

    let num_meas = circuit.num_measurements() as usize;
    let num_dets = circuit.num_detectors() as usize;
    let num_obs = circuit.num_observables() as usize;
    let shots = 256usize;

    // 1. Stream detection events and observable flips directly to files.
    let dets_path = out_dir.join("detections.b8");
    let obs_path = out_dir.join("observables.01");
    let mut det_sampler = circuit.compile_detector_sampler(Some(42))?;
    det_sampler.sample_write(
        shots,
        &dets_path,
        DetectorSampleWriteOptions {
            format: SampleFormat::B8.into(),
            obs_out_filepath: Some(obs_path.clone()),
            obs_out_format: SampleFormat::Format01.into(),
            ..Default::default()
        },
    )?;

    let dets_table = read_shot_data_file(
        &dets_path,
        SampleFormat::B8,
        ShotDataCounts::detectors(num_dets),
    )?;
    let obs_table = read_shot_data_file(
        &obs_path,
        SampleFormat::Format01,
        ShotDataCounts::detectors_and_observables(0, num_obs),
    )?;

    let det_flips: u32 = dets_table.as_bytes().iter().map(|b| b.count_ones()).sum();
    let obs_flips: u32 = obs_table.as_bytes().iter().map(|b| b.count_ones()).sum();
    println!(
        "Wrote {shots} shots ({num_dets} detectors, {num_obs} observables): \
         {det_flips} detector flips, {obs_flips} observable flips"
    );
    println!(
        "File sizes: {} = {} bytes, {} = {} bytes",
        dets_path.display(),
        std::fs::metadata(&dets_path)?.len(),
        obs_path.display(),
        std::fs::metadata(&obs_path)?.len(),
    );

    // 2. Sample raw measurements to a file, then convert that file to detection events on disk.
    let meas_path = out_dir.join("measurements.b8");
    let m2d_dets_path = out_dir.join("converted.dets");
    let mut meas_sampler = circuit.compile_sampler(CompileSamplerOptions {
        seed: Some(99),
        ..Default::default()
    })?;
    meas_sampler.sample_write(shots, &meas_path, SampleFormat::B8)?;

    let converter = circuit.compile_m2d_converter(false)?;
    converter.convert_file(
        &meas_path,
        &m2d_dets_path,
        ConvertFileOptions {
            measurements_format: SampleFormat::B8.into(),
            detection_events_format: SampleFormat::Dets.into(),
            append_observables: true,
            ..Default::default()
        },
    )?;

    let converted = read_shot_data_file(
        &m2d_dets_path,
        SampleFormat::Dets,
        ShotDataCounts::detectors_and_observables(num_dets, num_obs),
    )?;
    assert_eq!(converted.rows(), shots);
    println!(
        "Converted {num_meas}-bit measurement file into {}x{} detection+observable table.",
        converted.rows(),
        converted.cols(),
    );

    if cleanup {
        std::fs::remove_dir_all(&out_dir)?;
    }
    Ok(())
}
