//! Regression tests for bugs found by differential testing of `dem` against Python `stim`.
use stim_rs::*;

#[test]
#[cfg_attr(
    not(all(target_os = "linux", target_env = "gnu")),
    ignore = "seeded output depends on the C++ standard library"
)]
fn dem_sampler_zero_shots_advances_rng_like_python_stim() -> Result<(), StimError> {
    // Expected values generated from official Python stim ():
    //   dem = stim.DetectorErrorModel("error(0.125) D0\nerror(0.25) D0 D1 L0\nerror(0.01) D1 D2 L1\n")
    //   s = dem.compile_sampler(seed=42)
    //   d0, o0, e0 = s.sample(0, bit_packed=True, return_errors=True)
    //   d1, o1, e1 = s.sample(256, bit_packed=True, return_errors=True)
    //   # d1[:16, 0]  == [0, 0, 0, 3, 3, 0, 0, 0, 1, 0, 0, 0, 0, 0, 3, 0]
    //   # d1[240:, 0] == [3, 0, 0, 1, 0, 3, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0]
    //   # o1[:16, 0]  == [0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0]
    //   # e1[:16, 0]  == [0, 0, 0, 2, 2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 2, 0]
    //   # sums: d1=210, o1=64, e1=162
    //
    //   s2 = dem.compile_sampler(seed=42)
    //   s2.sample(0, bit_packed=True, return_errors=True, recorded_errors_to_replay=e0)
    //   d2, o2, e2 = s2.sample(256, bit_packed=True, return_errors=True)
    //   # d2[:16, 0]  == [0, 0, 3, 3, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 1]
    //   # o2[:16, 0]  == [0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    //   # e2[:16, 0]  == [0, 0, 2, 2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 1]
    //   # sums: d2=208, o2=64, e2=156
    //
    // Using 0 and 256 shots ensures padded stripe counts match across 64/128/256-bit SIMD widths.
    let dem = DetectorErrorModel::from_text(
        "error(0.125) D0\nerror(0.25) D0 D1 L0\nerror(0.01) D1 D2 L1\n",
    )?;

    // 1. Non-replay sample(0) advances the PRNG identically to Python stim.
    let mut s = dem.compile_sampler(Some(42))?;
    let b0 = s.sample(
        0,
        DemSampleOptions {
            return_errors: true,
            recorded_errors_to_replay: None,
        },
    )?;
    assert_eq!(b0.det_data.rows(), 0);
    assert_eq!(b0.obs_data.rows(), 0);
    let e0 = b0.err_data.as_ref().unwrap();
    assert_eq!(e0.rows(), 0);

    let b1 = s.sample(
        256,
        DemSampleOptions {
            return_errors: true,
            recorded_errors_to_replay: None,
        },
    )?;
    let d1 = b1.det_data.as_bytes();
    let o1 = b1.obs_data.as_bytes();
    let e1 = b1.err_data.as_ref().unwrap().as_bytes();
    assert_eq!(&d1[..16], &[0, 0, 0, 3, 3, 0, 0, 0, 1, 0, 0, 0, 0, 0, 3, 0]);
    assert_eq!(
        &d1[240..],
        &[3, 0, 0, 1, 0, 3, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0]
    );
    assert_eq!(&o1[..16], &[0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0]);
    assert_eq!(&e1[..16], &[0, 0, 0, 2, 2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 2, 0]);
    assert_eq!(d1.iter().map(|&x| u64::from(x)).sum::<u64>(), 210);
    assert_eq!(o1.iter().map(|&x| u64::from(x)).sum::<u64>(), 64);
    assert_eq!(e1.iter().map(|&x| u64::from(x)).sum::<u64>(), 162);

    // 2. Replay sample(0) does NOT advance the PRNG.
    let mut s2 = dem.compile_sampler(Some(42))?;
    s2.sample(
        0,
        DemSampleOptions {
            return_errors: true,
            recorded_errors_to_replay: Some(e0),
        },
    )?;
    let b2 = s2.sample(
        256,
        DemSampleOptions {
            return_errors: true,
            recorded_errors_to_replay: None,
        },
    )?;
    let d2 = b2.det_data.as_bytes();
    let o2 = b2.obs_data.as_bytes();
    let e2 = b2.err_data.as_ref().unwrap().as_bytes();
    assert_eq!(&d2[..16], &[0, 0, 3, 3, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 1]);
    assert_eq!(&o2[..16], &[0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(&e2[..16], &[0, 0, 2, 2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 1]);
    assert_eq!(d2.iter().map(|&x| u64::from(x)).sum::<u64>(), 208);
    assert_eq!(o2.iter().map(|&x| u64::from(x)).sum::<u64>(), 64);
    assert_eq!(e2.iter().map(|&x| u64::from(x)).sum::<u64>(), 156);
    Ok(())
}
