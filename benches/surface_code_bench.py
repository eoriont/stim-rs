#!/usr/bin/env python3
"""Surface-code benchmark matching benches/surface_code_bench.rs."""
import os
import statistics
import sys
import time
import numpy as np
import stim


def popcount_packed(arr: np.ndarray) -> int:
    return int(np.unpackbits(arr.ravel()).sum())


def main() -> None:
    distances = [int(a) for a in sys.argv[1:] if not a.startswith("-")]
    if not distances:
        distances = [5, 9, 13, 17, 21, 25]

    shots = int(os.environ.get("BENCH_SHOTS", "10000"))
    sample_iters = int(os.environ.get("BENCH_ITERS", "7"))

    print("bench,d,rounds,shots,iters,median_ms,checksum")

    for d in distances:
        rounds = d
        circuit = stim.Circuit.generated(
            "surface_code:rotated_memory_z",
            distance=d,
            rounds=rounds,
            after_clifford_depolarization=0.001,
            before_round_data_depolarization=0.001,
            before_measure_flip_probability=0.001,
            after_reset_flip_probability=0.001,
        )

        # 1. Measurement sampling (bit-packed).
        sampler = circuit.compile_sampler(seed=42)
        _ = sampler.sample(shots, bit_packed=True)
        times = []
        checksum = 0
        for i in range(sample_iters):
            t0 = time.perf_counter()
            batch = sampler.sample(shots, bit_packed=True)
            times.append((time.perf_counter() - t0) * 1e3)
            if i == 0:
                checksum = popcount_packed(batch)
        print(f"meas_sample,{d},{rounds},{shots},{sample_iters},{statistics.median(times):.4f},{checksum}")

        # 2. Detection sampling (bit-packed, separate observables).
        det_sampler = circuit.compile_detector_sampler(seed=42)
        _ = det_sampler.sample(shots, bit_packed=True, separate_observables=True)
        times = []
        checksum = 0
        for i in range(sample_iters):
            t0 = time.perf_counter()
            dets, obs = det_sampler.sample(shots, bit_packed=True, separate_observables=True)
            times.append((time.perf_counter() - t0) * 1e3)
            if i == 0:
                checksum = popcount_packed(dets) + popcount_packed(obs)
        print(f"det_sample,{d},{rounds},{shots},{sample_iters},{statistics.median(times):.4f},{checksum}")

        # 3. DEM extraction (decompose_errors=True).
        dem_iters = sample_iters if d <= 13 else 3
        _ = circuit.detector_error_model(decompose_errors=True)
        times = []
        dem = None
        for _ in range(dem_iters):
            t0 = time.perf_counter()
            dem = circuit.detector_error_model(decompose_errors=True)
            times.append((time.perf_counter() - t0) * 1e3)
        checksum = dem.num_errors
        print(f"dem_extract,{d},{rounds},1,{dem_iters},{statistics.median(times):.4f},{checksum}")

        # 4. DEM sampling (bit-packed, return_errors=False).
        dem_sampler = dem.compile_sampler(seed=42)
        _ = dem_sampler.sample(shots, bit_packed=True, return_errors=False)
        times = []
        checksum = 0
        for i in range(sample_iters):
            t0 = time.perf_counter()
            dets, obs, _ = dem_sampler.sample(shots, bit_packed=True, return_errors=False)
            times.append((time.perf_counter() - t0) * 1e3)
            if i == 0:
                checksum = popcount_packed(dets) + popcount_packed(obs)
        print(f"dem_sample,{d},{rounds},{shots},{sample_iters},{statistics.median(times):.4f},{checksum}")


if __name__ == "__main__":
    main()
