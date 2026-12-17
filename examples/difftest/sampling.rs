//! Sampling, m2d conversion, shot data I/O, and CLI main ops
//! (mirrors tools/difftest/areas/sampling.py).
use crate::common::*;
use std::error::Error;
use std::fs::{self, File};
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use stim_rs::*;

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new() -> Result<Self, Box<dyn Error>> {
        let base = std::env::var("TMPDIR").unwrap_or_else(|_| ".".into());
        let id = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = Path::new(&base).join(format!("dt_sp_{}_{id}", std::process::id()));
        fs::create_dir_all(&path)?;
        Ok(Self { path })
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

fn unhex(s: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    if !s.len().is_multiple_of(2) {
        return fail("odd hex length");
    }
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for chunk in bytes.as_chunks::<2>().0 {
        let hi = (chunk[0] as char).to_digit(16).ok_or("bad hex")?;
        let lo = (chunk[1] as char).to_digit(16).ok_or("bad hex")?;
        out.push(((hi << 4) | lo) as u8);
    }
    Ok(out)
}

fn fmt_table(t: &BitTable, bit_packed: bool) -> String {
    if bit_packed {
        let rows: Vec<String> = (0..t.rows()).map(|r| hex(t.row(r))).collect();
        format!("{}x{}:{}", t.rows(), t.row_stride(), rows.join("|"))
    } else {
        let rows: Vec<String> = (0..t.rows()).map(|r| bits(t.row_bools(r))).collect();
        format!("{}x{}:{}", t.rows(), t.cols(), rows.join("|"))
    }
}

fn make_bit_table(
    num_rows: usize,
    num_cols: usize,
    bytes: Vec<u8>,
    in_packed: bool,
) -> Result<BitTable, Box<dyn Error>> {
    let packed = BitTable::from_packed(num_rows, num_cols, bytes)?;
    if in_packed {
        Ok(packed)
    } else {
        Ok(BitTable::from_rows(&packed.to_bools(), num_cols)?)
    }
}

fn opt_u64(a: &[String], i: usize) -> Result<Option<u64>, Box<dyn Error>> {
    match arg(a, i)? {
        "None" => Ok(None),
        s => Ok(Some(s.parse()?)),
    }
}

fn circ(a: &[String], i: usize) -> Result<Circuit, Box<dyn Error>> {
    Ok(Circuit::from_text(arg(a, i)?)?)
}

fn run_cli_isolated(
    argv: &[String],
    stdin_bytes: Option<&[u8]>,
    dir: &TempDir,
) -> Result<(i32, Vec<u8>), Box<dyn Error>> {
    extern "C" {
        fn fork() -> i32;
        fn dup2(oldfd: i32, newfd: i32) -> i32;
        fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
    }

    let in_path = dir.join("__stdin");
    let out_path = dir.join("__stdout");
    let err_path = dir.join("__stderr");
    let status_path = dir.join("__status");

    if let Some(bytes) = stdin_bytes {
        fs::write(&in_path, bytes)?;
    }

    let pid = unsafe { fork() };
    if pid < 0 {
        return fail("fork failed");
    }
    if pid == 0 {
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if stdin_bytes.is_some() {
                if let Ok(f) = File::open(&in_path) {
                    unsafe {
                        dup2(f.as_raw_fd(), 0);
                    }
                }
            } else if let Ok(f) = File::open("/dev/null") {
                unsafe {
                    dup2(f.as_raw_fd(), 0);
                }
            }
            if let Ok(f) = File::create(&out_path) {
                unsafe {
                    dup2(f.as_raw_fd(), 1);
                }
            }
            if let Ok(f) = File::create(&err_path) {
                unsafe {
                    dup2(f.as_raw_fd(), 2);
                }
            }
            stim_rs::main(argv)
        }));
        match res {
            Ok(Ok(rc)) => {
                let _ = fs::write(&status_path, format!("OK\n{rc}"));
            }
            Ok(Err(e)) => {
                let _ = fs::write(&status_path, format!("ERR\n{e}"));
            }
            Err(_) => {
                let _ = fs::write(&status_path, "PANIC\nchild panicked");
            }
        }
        std::process::exit(0);
    }

    let mut wstatus: i32 = 0;
    let r = unsafe { waitpid(pid, &mut wstatus, 0) };
    if r < 0 {
        return fail("waitpid failed");
    }
    if (wstatus & 0x7f) != 0 || ((wstatus >> 8) & 0xff) != 0 {
        return fail(format!("cli child terminated abnormally: status={wstatus}"));
    }

    let status_txt = fs::read_to_string(&status_path)?;
    let (kind, rest) = status_txt.split_once('\n').unwrap_or((&status_txt, ""));
    match kind {
        "OK" => {
            let rc: i32 = rest.trim().parse()?;
            let stdout_bytes = fs::read(&out_path).unwrap_or_default();
            Ok((rc, stdout_bytes))
        }
        "ERR" => fail(rest),
        _ => panic!("cli child panic: {rest}"),
    }
}

pub fn run(op: &str, a: &[String]) -> Option<R> {
    Some(match op {
        "sp.ms.sample" => (|| {
            let c = circ(a, 0)?;
            let skip_ref = a_bool(a, 1)?;
            let seed = opt_u64(a, 2)?;
            let ref_mode = arg(a, 3)?;
            let ref_data = arg(a, 4)?;
            let shots = a_usize(a, 5)?;
            let bit_packed = a_bool(a, 6)?;
            let reference_sample = match ref_mode {
                "none" => None,
                "bits" => Some(ReferenceSample::Bits(
                    ref_data.chars().map(|ch| ch == '1').collect(),
                )),
                "packed" => Some(ReferenceSample::BitPacked(unhex(ref_data)?)),
                other => return fail(format!("unknown ref_mode {other}")),
            };
            let mut s = c.compile_sampler(CompileSamplerOptions {
                skip_reference_sample: skip_ref,
                seed,
                reference_sample,
            })?;
            let tbl = s.sample(shots)?;
            Ok(fmt_table(&tbl, bit_packed))
        })(),

        "sp.ms.sample_bit_packed" => (|| {
            let c = circ(a, 0)?;
            let skip_ref = a_bool(a, 1)?;
            let seed = opt_u64(a, 2)?;
            let shots = a_usize(a, 3)?;
            let mut s = CompiledMeasurementSampler::new(
                &c,
                CompileSamplerOptions {
                    skip_reference_sample: skip_ref,
                    seed,
                    reference_sample: None,
                },
            )?;
            let tbl = s.sample_bit_packed(shots)?;
            Ok(fmt_table(&tbl, true))
        })(),

        "sp.ms.multi_sample" => (|| {
            let c = circ(a, 0)?;
            let skip_ref = a_bool(a, 1)?;
            let seed = opt_u64(a, 2)?;
            let shots1 = a_usize(a, 3)?;
            let shots2 = a_usize(a, 4)?;
            let mut s = c.compile_sampler(CompileSamplerOptions {
                skip_reference_sample: skip_ref,
                seed,
                reference_sample: None,
            })?;
            let t1 = s.sample(shots1)?;
            let t2 = s.sample(shots2)?;
            Ok(format!(
                "{}#{}",
                fmt_table(&t1, true),
                fmt_table(&t2, false)
            ))
        })(),

        "sp.ms.sample_write" => (|| {
            let c = circ(a, 0)?;
            let skip_ref = a_bool(a, 1)?;
            let seed = opt_u64(a, 2)?;
            let shots = a_usize(a, 3)?;
            let fmt = arg(a, 4)?;
            let bad_path = a_bool(a, 5)?;
            let mut s = c.compile_sampler(CompileSamplerOptions {
                skip_reference_sample: skip_ref,
                seed,
                reference_sample: None,
            })?;
            let dir = TempDir::new()?;
            let p = if bad_path {
                dir.join("no_such_dir").join("out.dat")
            } else {
                dir.join("out.dat")
            };
            s.sample_write(shots, &p, fmt)?;
            Ok(hex(&fs::read(&p)?))
        })(),

        "sp.legacy_sampler" => (|| {
            let c = circ(a, 0)?;
            let skip_ref = a_bool(a, 1)?;
            let seed = opt_u64(a, 2)?;
            let shots = a_usize(a, 3)?;
            let bit_packed = a_bool(a, 4)?;
            let mut s = Sampler::new(
                &c,
                SamplerOptions {
                    skip_reference_sample: skip_ref,
                    seed,
                },
            )?;
            let nm = s.num_measurements();
            if bit_packed {
                let raw = s.sample_bit_packed(shots)?;
                let stride = nm.div_ceil(8);
                let rows: Vec<String> = (0..shots)
                    .map(|r| hex(&raw[r * stride..(r + 1) * stride]))
                    .collect();
                Ok(format!("{shots}x{stride}:{}", rows.join("|")))
            } else {
                let mat = s.sample(shots)?;
                let rows: Vec<String> = mat.iter().map(bits).collect();
                Ok(format!("{shots}x{nm}:{}", rows.join("|")))
            }
        })(),

        "sp.ds.sample" => (|| {
            let c = circ(a, 0)?;
            let seed = opt_u64(a, 1)?;
            let shots = a_usize(a, 2)?;
            let prepend = a_bool(a, 3)?;
            let append = a_bool(a, 4)?;
            let separate = a_bool(a, 5)?;
            let bit_packed = a_bool(a, 6)?;
            let transposed = a_bool(a, 7)?;
            let mut s = c.compile_detector_sampler(seed)?;
            if separate {
                let (dets, obs) = s.sample_separate_observables(shots, transposed)?;
                Ok(format!(
                    "{}#{}",
                    fmt_table(&dets, bit_packed),
                    fmt_table(&obs, bit_packed)
                ))
            } else {
                let dets = s.sample(
                    shots,
                    DetectorSampleOptions {
                        prepend_observables: prepend,
                        append_observables: append,
                        transposed,
                    },
                )?;
                Ok(fmt_table(&dets, bit_packed))
            }
        })(),

        "sp.ds.sample_into" => (|| {
            let c = circ(a, 0)?;
            let seed = opt_u64(a, 1)?;
            let shots = a_usize(a, 2)?;
            let prepend = a_bool(a, 3)?;
            let append = a_bool(a, 4)?;
            let transposed = a_bool(a, 5)?;
            let with_obs = a_bool(a, 6)?;
            let bad_shape = arg(a, 7)?;
            let mut s = CompiledDetectorSampler::new(&c, seed)?;
            let nd = s.num_detectors()
                + if prepend { s.num_observables() } else { 0 }
                + if append { s.num_observables() } else { 0 };
            let no = s.num_observables();
            let (mut det_rows, mut det_cols) = if transposed { (nd, shots) } else { (shots, nd) };
            let (mut obs_rows, mut obs_cols) = if transposed { (no, shots) } else { (shots, no) };
            match bad_shape {
                "det_rows" => det_rows += 1,
                "det_cols" => det_cols += 8,
                "obs_rows" => obs_rows += 1,
                "obs_cols" => obs_cols += 8,
                "none" => {}
                other => return fail(format!("unknown bad_shape {other}")),
            }
            let mut dets_out = BitTable::from_packed(
                det_rows,
                det_cols,
                vec![0xFFu8; det_rows * det_cols.div_ceil(8)],
            )?;
            let mut obs_out = if with_obs {
                Some(BitTable::from_packed(
                    obs_rows,
                    obs_cols,
                    vec![0xFFu8; obs_rows * obs_cols.div_ceil(8)],
                )?)
            } else {
                None
            };
            s.sample_into(
                shots,
                DetectorSampleOptions {
                    prepend_observables: prepend,
                    append_observables: append,
                    transposed,
                },
                &mut dets_out,
                obs_out.as_mut(),
            )?;
            let mut out = fmt_table(&dets_out, true);
            if let Some(obs) = obs_out {
                out.push('#');
                out.push_str(&fmt_table(&obs, true));
            }
            Ok(out)
        })(),

        "sp.ds.sample_bit_packed" => (|| {
            let c = circ(a, 0)?;
            let seed = opt_u64(a, 1)?;
            let shots = a_usize(a, 2)?;
            let prepend = a_bool(a, 3)?;
            let append = a_bool(a, 4)?;
            let mut s = c.compile_detector_sampler(seed)?;
            let tbl = s.sample_bit_packed(shots, prepend, append)?;
            Ok(fmt_table(&tbl, true))
        })(),

        "sp.ds.multi_sample" => (|| {
            let c = circ(a, 0)?;
            let seed = opt_u64(a, 1)?;
            let shots1 = a_usize(a, 2)?;
            let shots2 = a_usize(a, 3)?;
            let mut s = c.compile_detector_sampler(seed)?;
            let (d1, o1) = s.sample_separate_observables(shots1, false)?;
            let d2 = s.sample(
                shots2,
                DetectorSampleOptions {
                    prepend_observables: false,
                    append_observables: true,
                    transposed: true,
                },
            )?;
            Ok(format!(
                "{}#{}#{}",
                fmt_table(&d1, true),
                fmt_table(&o1, true),
                fmt_table(&d2, false)
            ))
        })(),

        "sp.ds.sample_write" => (|| {
            let c = circ(a, 0)?;
            let seed = opt_u64(a, 1)?;
            let shots = a_usize(a, 2)?;
            let fmt = arg(a, 3)?;
            let prepend = a_bool(a, 4)?;
            let append = a_bool(a, 5)?;
            let with_obs = a_bool(a, 6)?;
            let obs_fmt = arg(a, 7)?;
            let bad_path = a_bool(a, 8)?;
            let mut s = c.compile_detector_sampler(seed)?;
            let dir = TempDir::new()?;
            let p = if bad_path {
                dir.join("no_such_dir").join("det.dat")
            } else {
                dir.join("det.dat")
            };
            let op = if with_obs {
                Some(dir.join("obs.dat"))
            } else {
                None
            };
            s.sample_write(
                shots,
                &p,
                DetectorSampleWriteOptions {
                    format: fmt.to_owned(),
                    obs_out_filepath: op.clone(),
                    obs_out_format: obs_fmt.to_owned(),
                    prepend_observables: prepend,
                    append_observables: append,
                },
            )?;
            let mut out = hex(&fs::read(&p)?);
            if let Some(op_path) = op {
                out.push('#');
                out.push_str(&hex(&fs::read(&op_path)?));
            }
            Ok(out)
        })(),

        "sp.m2d.convert" => (|| {
            let c = circ(a, 0)?;
            let skip_ref = a_bool(a, 1)?;
            let num_shots = a_usize(a, 2)?;
            let meas_cols = a_usize(a, 3)?;
            let meas_bytes = unhex(arg(a, 4)?)?;
            let has_sweep = a_bool(a, 5)?;
            let sw_shots = a_usize(a, 6)?;
            let sw_cols = a_usize(a, 7)?;
            let sw_bytes = unhex(arg(a, 8)?)?;
            let sep_obs = a_bool(a, 9)?;
            let app_obs = a_bool(a, 10)?;
            let in_packed = a_bool(a, 11)?;
            let out_packed = a_bool(a, 12)?;

            let conv = c.compile_m2d_converter(skip_ref)?;
            let meas = make_bit_table(num_shots, meas_cols, meas_bytes, in_packed)?;
            let sweep = if has_sweep {
                Some(make_bit_table(sw_shots, sw_cols, sw_bytes, in_packed)?)
            } else {
                None
            };
            if sep_obs {
                let (dets, obs) =
                    conv.convert_separate_observables(&meas, sweep.as_ref(), app_obs)?;
                Ok(format!(
                    "{}#{}",
                    fmt_table(&dets, out_packed),
                    fmt_table(&obs, out_packed)
                ))
            } else {
                let dets = conv.convert(&meas, sweep.as_ref(), app_obs)?;
                Ok(fmt_table(&dets, out_packed))
            }
        })(),

        "sp.m2d.convert_file" => (|| {
            let c = circ(a, 0)?;
            let skip_ref = a_bool(a, 1)?;
            let meas_fmt = arg(a, 2)?;
            let meas_bytes = unhex(arg(a, 3)?)?;
            let has_sweep = a_bool(a, 4)?;
            let sweep_fmt = arg(a, 5)?;
            let sweep_bytes = unhex(arg(a, 6)?)?;
            let det_fmt = arg(a, 7)?;
            let app_obs = a_bool(a, 8)?;
            let has_obs = a_bool(a, 9)?;
            let obs_fmt = arg(a, 10)?;
            let missing_in = a_bool(a, 11)?;

            let conv = CompiledMeasurementsToDetectionEventsConverter::new(&c, skip_ref)?;
            let dir = TempDir::new()?;
            let mp = if missing_in {
                dir.join("missing.in")
            } else {
                let p = dir.join("meas.in");
                fs::write(&p, meas_bytes)?;
                p
            };
            let sp = if has_sweep {
                let p = dir.join("sweep.in");
                fs::write(&p, sweep_bytes)?;
                Some(p)
            } else {
                None
            };
            let dp = dir.join("dets.out");
            let op = if has_obs {
                Some(dir.join("obs.out"))
            } else {
                None
            };
            conv.convert_file(
                &mp,
                &dp,
                ConvertFileOptions {
                    measurements_format: meas_fmt.to_owned(),
                    sweep_bits_filepath: sp,
                    sweep_bits_format: sweep_fmt.to_owned(),
                    detection_events_format: det_fmt.to_owned(),
                    append_observables: app_obs,
                    obs_out_filepath: op.clone(),
                    obs_out_format: obs_fmt.to_owned(),
                },
            )?;
            let mut out = hex(&fs::read(&dp)?);
            if let Some(op_path) = op {
                out.push('#');
                out.push_str(&hex(&fs::read(&op_path)?));
            }
            Ok(out)
        })(),

        "sp.io.read" => (|| {
            let fmt = arg(a, 0)?;
            let raw = unhex(arg(a, 1)?)?;
            let nm = a_usize(a, 2)?;
            let nd = a_usize(a, 3)?;
            let no = a_usize(a, 4)?;
            let sep_obs = a_bool(a, 5)?;
            let bit_packed = a_bool(a, 6)?;
            let missing = a_bool(a, 7)?;
            let dir = TempDir::new()?;
            let p = if missing {
                dir.join("missing.dat")
            } else {
                let p = dir.join("in.dat");
                fs::write(&p, raw)?;
                p
            };
            let counts = ShotDataCounts {
                num_measurements: nm,
                num_detectors: nd,
                num_observables: no,
            };
            if sep_obs {
                let (dets, obs) = read_shot_data_file_separate_observables(&p, fmt, counts)?;
                Ok(format!(
                    "{}#{}",
                    fmt_table(&dets, bit_packed),
                    fmt_table(&obs, bit_packed)
                ))
            } else {
                let tbl = read_shot_data_file(&p, fmt, counts)?;
                Ok(fmt_table(&tbl, bit_packed))
            }
        })(),

        "sp.io.write" => (|| {
            let fmt = arg(a, 0)?;
            let num_shots = a_usize(a, 1)?;
            let cols = a_usize(a, 2)?;
            let data = unhex(arg(a, 3)?)?;
            let nm = a_usize(a, 4)?;
            let nd = a_usize(a, 5)?;
            let no = a_usize(a, 6)?;
            let in_packed = a_bool(a, 7)?;
            let tbl = make_bit_table(num_shots, cols, data, in_packed)?;
            let counts = ShotDataCounts {
                num_measurements: nm,
                num_detectors: nd,
                num_observables: no,
            };
            let dir = TempDir::new()?;
            let p = dir.join("out.dat");
            write_shot_data_file(&tbl, &p, fmt, counts)?;
            Ok(hex(&fs::read(&p)?))
        })(),

        "sp.cli" => (|| {
            let argv_enc = arg(a, 0)?;
            let files_in_enc = arg(a, 1)?;
            let out_files_enc = arg(a, 2)?;
            let stdin_hex = arg(a, 3)?;
            let check_stdout = arg(a, 4)? == "1";

            let dir = TempDir::new()?;
            let d_str = dir.path.to_str().ok_or("non-utf8 tmpdir")?;
            if !files_in_enc.is_empty() {
                for line in files_in_enc.split('\n') {
                    let (name, h) = line.split_once('=').ok_or("bad files_in")?;
                    fs::write(dir.join(name), unhex(h)?)?;
                }
            }
            let argv: Vec<String> = if argv_enc == "<EMPTY>" {
                Vec::new()
            } else {
                argv_enc
                    .split('\n')
                    .map(|tok| tok.replace("{D}", d_str))
                    .collect()
            };
            let stdin_bytes = if stdin_hex == "NONE" {
                None
            } else {
                Some(unhex(stdin_hex)?)
            };
            let (rc, stdout_bytes) = run_cli_isolated(&argv, stdin_bytes.as_deref(), &dir)?;
            let stdout_hex = if check_stdout {
                hex(&stdout_bytes)
            } else {
                String::new()
            };
            let mut parts = Vec::new();
            for name in out_files_enc.split(',').filter(|s| !s.is_empty()) {
                let p = dir.join(name);
                if p.exists() {
                    parts.push(format!("{name}:{}", hex(&fs::read(&p)?)));
                } else {
                    parts.push(format!("{name}:MISSING"));
                }
            }
            Ok(format!("{rc}|{stdout_hex}|{}", parts.join(",")))
        })(),

        _ => return None,
    })
}
