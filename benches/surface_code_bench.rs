use std::time::Instant;
use stim_rs::{
    Circuit, CircuitGeneratedOptions, CompileSamplerOptions, DemSampleOptions,
    DetectorErrorModelOptions,
};

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(|a, b| a.total_cmp(b));
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        values[mid]
    } else {
        0.5 * (values[mid - 1] + values[mid])
    }
}

fn popcount(bytes: &[u8]) -> u64 {
    bytes.iter().map(|b| u64::from(b.count_ones())).sum()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let distances: Vec<u32> = std::env::args()
        .skip(1)
        .filter(|a| !a.starts_with('-'))
        .filter_map(|a| a.parse::<u32>().ok())
        .collect();
    let distances = if distances.is_empty() {
        vec![5, 9, 13, 17, 21, 25]
    } else {
        distances
    };

    let shots: usize = std::env::var("BENCH_SHOTS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(10_000);
    let sample_iters: usize = std::env::var("BENCH_ITERS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(7);

    println!("bench,d,rounds,shots,iters,median_ms,checksum");

    for d in distances {
        let rounds = u64::from(d);
        let circuit = Circuit::generated(
            "surface_code:rotated_memory_z",
            d,
            rounds,
            CircuitGeneratedOptions {
                after_clifford_depolarization: 0.001,
                before_round_data_depolarization: 0.001,
                before_measure_flip_probability: 0.001,
                after_reset_flip_probability: 0.001,
            },
        )?;

        // 1. Measurement sampling (bit-packed BitTable).
        {
            let mut sampler = circuit.compile_sampler(CompileSamplerOptions {
                seed: Some(42),
                ..Default::default()
            })?;
            let _ = sampler.sample(shots)?; // warmup
            let mut times = Vec::with_capacity(sample_iters);
            let mut checksum = 0u64;
            for i in 0..sample_iters {
                let t0 = Instant::now();
                let batch = sampler.sample(shots)?;
                times.push(t0.elapsed().as_secs_f64() * 1e3);
                if i == 0 {
                    checksum = popcount(batch.as_bytes());
                }
            }
            println!(
                "meas_sample,{d},{rounds},{shots},{sample_iters},{:.4},{checksum}",
                median(times)
            );
        }

        // 2. Detection sampling (bit-packed, separate observables).
        {
            let mut sampler = circuit.compile_detector_sampler(Some(42))?;
            let _ = sampler.sample_separate_observables(shots, false)?; // warmup
            let mut times = Vec::with_capacity(sample_iters);
            let mut checksum = 0u64;
            for i in 0..sample_iters {
                let t0 = Instant::now();
                let (dets, obs) = sampler.sample_separate_observables(shots, false)?;
                times.push(t0.elapsed().as_secs_f64() * 1e3);
                if i == 0 {
                    checksum = popcount(dets.as_bytes()) + popcount(obs.as_bytes());
                }
            }
            println!(
                "det_sample,{d},{rounds},{shots},{sample_iters},{:.4},{checksum}",
                median(times)
            );
        }

        // 3. DEM extraction (decompose_errors = true).
        let dem_iters = if d <= 13 { sample_iters } else { 3 };
        let dem = {
            let opts = DetectorErrorModelOptions {
                decompose_errors: true,
                ..Default::default()
            };
            let _ = circuit.detector_error_model_with(opts.clone())?; // warmup
            let mut times = Vec::with_capacity(dem_iters);
            let mut last_dem = None;
            for _ in 0..dem_iters {
                let t0 = Instant::now();
                let dem = circuit.detector_error_model_with(opts.clone())?;
                times.push(t0.elapsed().as_secs_f64() * 1e3);
                last_dem = Some(dem);
            }
            let dem = last_dem.unwrap();
            let checksum = dem.num_errors();
            println!(
                "dem_extract,{d},{rounds},1,{dem_iters},{:.4},{checksum}",
                median(times)
            );
            dem
        };

        // 4. DEM sampling (bit-packed, return_errors = false).
        {
            let mut sampler = dem.compile_sampler(Some(42))?;
            let _ = sampler.sample(shots, DemSampleOptions::default())?; // warmup
            let mut times = Vec::with_capacity(sample_iters);
            let mut checksum = 0u64;
            for i in 0..sample_iters {
                let t0 = Instant::now();
                let batch = sampler.sample(shots, DemSampleOptions::default())?;
                times.push(t0.elapsed().as_secs_f64() * 1e3);
                if i == 0 {
                    checksum =
                        popcount(batch.det_data.as_bytes()) + popcount(batch.obs_data.as_bytes());
                }
            }
            println!(
                "dem_sample,{d},{rounds},{shots},{sample_iters},{:.4},{checksum}",
                median(times)
            );
        }
    }

    Ok(())
}
