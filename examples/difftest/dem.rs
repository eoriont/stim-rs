//! DetectorErrorModel, DemInstruction, DemRepeatBlock, DemTarget, and CompiledDemSampler ops
//! (mirrors tools/difftest/areas/dem.py).
use crate::common::*;
use std::error::Error;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use stim_rs::*;

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Result<Self, Box<dyn Error>> {
        let base = std::env::var("TMPDIR").unwrap_or_else(|_| ".".into());
        let id = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = PathBuf::from(base).join(format!("difftest_dem_{}_{}", std::process::id(), id));
        std::fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dem(a: &[String], i: usize) -> Result<DetectorErrorModel, Box<dyn Error>> {
    Ok(DetectorErrorModel::from_text(arg(a, i)?)?)
}

fn opt_isize(a: &[String], i: usize) -> Result<Option<isize>, Box<dyn Error>> {
    Ok(a_opt_i64(a, i)?.map(|x| x as isize))
}

fn floats(s: &str) -> Result<Vec<f64>, Box<dyn Error>> {
    split_list(s)
}

fn parse_target_tok(tok: &str) -> Result<DemInstructionTarget, Box<dyn Error>> {
    if tok == "^" {
        return Ok(DemInstructionTarget::Target(target_separator()));
    }
    if let Some(rest) = tok.strip_prefix('D') {
        return Ok(DemInstructionTarget::Target(target_relative_detector_id(
            rest.parse()?,
        )?));
    }
    if let Some(rest) = tok.strip_prefix('L') {
        return Ok(DemInstructionTarget::Target(target_logical_observable_id(
            rest.parse()?,
        )?));
    }
    Ok(DemInstructionTarget::Shift(tok.parse()?))
}

fn parse_targets(s: &str) -> Result<Vec<DemInstructionTarget>, Box<dyn Error>> {
    s.split_whitespace().map(parse_target_tok).collect()
}

fn fmt_target(t: &DemTarget) -> String {
    let v = match t.val() {
        Ok(x) => x.to_string(),
        Err(_) => "ERR".to_string(),
    };
    format!(
        "{}:{}{}{}:{}",
        t,
        b(t.is_relative_detector_id()),
        b(t.is_logical_observable_id()),
        b(t.is_separator()),
        v
    )
}

fn fmt_inst_target(t: &DemInstructionTarget) -> String {
    match t {
        DemInstructionTarget::Target(dt) => format!("T:{}", fmt_target(dt)),
        DemInstructionTarget::Shift(v) => format!("S:{v}"),
    }
}

fn fmt_inst(inst: &DemInstruction) -> String {
    [
        inst.to_string(),
        inst.instruction_type().to_string(),
        inst.tag().to_string(),
        fl(inst.args_copy()),
        l(inst.targets_copy().iter().map(fmt_inst_target)),
        l(inst
            .target_groups()
            .iter()
            .map(|g| l(g.iter().map(fmt_target)))),
    ]
    .join("|")
}

fn fmt_repeat(rb: &DemRepeatBlock) -> String {
    [
        "REPEAT".to_string(),
        rb.repeat_count().to_string(),
        rb.instruction_type().to_string(),
        rb.body_copy().to_string(),
    ]
    .join("|")
}

fn fmt_item(item: &DemItem) -> String {
    match item {
        DemItem::RepeatBlock(rb) => fmt_repeat(rb),
        DemItem::Instruction(inst) => fmt_inst(inst),
    }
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

fn fmt_batch(batch: &DemSampleBatch, bit_packed: bool) -> String {
    let err_s = match &batch.err_data {
        None => "None".to_string(),
        Some(e) => fmt_table(e, bit_packed),
    };
    format!(
        "{}#{}#{}",
        fmt_table(&batch.det_data, bit_packed),
        fmt_table(&batch.obs_data, bit_packed),
        err_s
    )
}

fn get_indexed(d: &DetectorErrorModel, idx: i64) -> Result<DemItem, Box<dyn Error>> {
    let n = d.len() as i64;
    let j = if idx < 0 { idx + n } else { idx };
    if j < 0 || j >= n {
        return fail("index out of range");
    }
    Ok(d.get(j as usize)?)
}

pub fn run(op: &str, a: &[String]) -> Option<R> {
    Some(match op {
        "d.parse" => (|| Ok(dem(a, 0)?.to_string()))(),
        "d.counts" => (|| {
            let d = dem(a, 0)?;
            Ok(format!(
                "{},{},{},{}",
                d.len(),
                d.num_detectors(),
                d.num_errors(),
                d.num_observables()
            ))
        })(),
        "d.eq" => (|| {
            let (x, y) = (dem(a, 0)?, dem(a, 1)?);
            Ok(format!("{}{}", b(x == y), b(x != y)))
        })(),
        "d.approx_equals" => (|| Ok(b(dem(a, 0)?.approx_equals(&dem(a, 1)?, a_f64(a, 2)?))))(),
        "d.add" => (|| Ok((&dem(a, 0)? + &dem(a, 1)?).to_string()))(),
        "d.iadd" => (|| {
            let mut d = dem(a, 0)?;
            d += &dem(a, 1)?;
            Ok(d.to_string())
        })(),
        "d.mul" => (|| Ok((&dem(a, 0)? * a_u64(a, 1)?).to_string()))(),
        "d.rmul" => (|| Ok((a_u64(a, 1)? * &dem(a, 0)?).to_string()))(),
        "d.imul" => (|| {
            let mut d = dem(a, 0)?;
            d *= a_u64(a, 1)?;
            Ok(d.to_string())
        })(),
        "d.getitem" => (|| {
            let d = dem(a, 0)?;
            let item = get_indexed(&d, a_i64(a, 1)?)?;
            Ok(fmt_item(&item))
        })(),
        "d.slice" => (|| {
            let d = dem(a, 0)?;
            Ok(
                d.slice(opt_isize(a, 1)?, opt_isize(a, 2)?, opt_isize(a, 3)?)?
                    .to_string(),
            )
        })(),
        "d.iter" => (|| Ok(l(dem(a, 0)?.iter().map(|x| fmt_item(&x)))))(),
        "d.copy" => (|| {
            let d = dem(a, 0)?;
            let mut c = d.copy();
            let eq = c == d;
            c.clear();
            Ok(format!("{}|{}|{}", b(eq), d, c))
        })(),
        "d.clear" => (|| {
            let mut d = dem(a, 0)?;
            d.clear();
            Ok(format!("{}|{}", d, d.len()))
        })(),
        "d.flattened" => (|| Ok(dem(a, 0)?.try_flattened()?.to_string()))(),
        "d.rounded" => (|| {
            let digits = u8::try_from(a_u64(a, 1)?)?;
            Ok(dem(a, 0)?.try_rounded(digits)?.to_string())
        })(),
        "d.without_tags" => (|| Ok(dem(a, 0)?.without_tags().to_string()))(),
        "d.detector_coords" => (|| {
            let d = dem(a, 0)?;
            let only = arg(a, 1)?;
            let r = if only == "None" {
                d.get_detector_coordinates(None)?
            } else {
                let ids: Vec<u64> = split_list(only)?;
                d.get_detector_coordinates(Some(&ids))?
            };
            Ok(coords(&r))
        })(),
        "d.shortest_graphlike" => (|| {
            Ok(dem(a, 0)?
                .shortest_graphlike_error(a_bool(a, 1)?)?
                .to_string())
        })(),
        "d.file_roundtrip" => (|| {
            let d = dem(a, 0)?;
            let td = TempDir::new()?;
            let p = td.path("m.dem");
            d.to_file(&p)?;
            let raw = std::fs::read_to_string(&p)?;
            let back = DetectorErrorModel::from_file(&p)?;
            Ok(format!("{raw}#{back}"))
        })(),
        "d.from_file_bad" => (|| {
            let td = TempDir::new()?;
            let p = td.path("bad.dem");
            if !a_bool(a, 1)? {
                std::fs::write(&p, arg(a, 0)?)?;
            }
            Ok(DetectorErrorModel::from_file(&p)?.to_string())
        })(),
        "d.append_inst" => (|| {
            let mut d = dem(a, 0)?;
            let inst = DemInstruction::from_text(arg(a, 1)?)?;
            d.append(&inst)?;
            Ok(d.to_string())
        })(),
        "d.append_repeat" => (|| {
            let mut d = dem(a, 0)?;
            let rb = DemRepeatBlock::new(a_u64(a, 1)?, dem(a, 2)?);
            d.append(&rb)?;
            Ok(d.to_string())
        })(),
        "d.append_dem" => (|| {
            let mut d = dem(a, 0)?;
            let other = dem(a, 1)?;
            d.append(&other)?;
            Ok(d.to_string())
        })(),
        "d.append_item" => (|| {
            let mut d = dem(a, 0)?;
            let other = dem(a, 1)?;
            let item = get_indexed(&other, a_i64(a, 2)?)?;
            d.append(&item)?;
            Ok(d.to_string())
        })(),
        "d.append_by_name" => (|| {
            let mut d = dem(a, 0)?;
            d.append_instruction(
                arg(a, 1)?,
                &floats(arg(a, 2)?)?,
                &parse_targets(arg(a, 3)?)?,
                arg(a, 4)?,
            )?;
            Ok(d.to_string())
        })(),
        "d.inst_parse" => (|| Ok(fmt_inst(&DemInstruction::from_text(arg(a, 0)?)?)))(),
        "d.inst_new" => (|| {
            let inst = DemInstruction::new(
                arg(a, 0)?,
                &floats(arg(a, 1)?)?,
                &parse_targets(arg(a, 2)?)?,
                arg(a, 3)?,
            )?;
            Ok(fmt_inst(&inst))
        })(),
        "d.inst_eq" => (|| {
            let x = DemInstruction::from_text(arg(a, 0)?)?;
            let y = DemInstruction::from_text(arg(a, 1)?)?;
            Ok(format!("{}{}", b(x == y), b(x != y)))
        })(),
        "d.repeat_new" => (|| {
            let rb = DemRepeatBlock::new(a_u64(a, 0)?, dem(a, 1)?);
            Ok(fmt_repeat(&rb))
        })(),
        "d.repeat_eq" => (|| {
            let r1 = DemRepeatBlock::new(a_u64(a, 0)?, dem(a, 1)?);
            let r2 = DemRepeatBlock::new(a_u64(a, 2)?, dem(a, 3)?);
            Ok(format!("{}{}", b(r1 == r2), b(r1 != r2)))
        })(),
        "d.target_parse" => (|| Ok(fmt_target(&arg(a, 0)?.parse::<DemTarget>()?)))(),
        "d.target_det" => (|| {
            let k = a_u64(a, 0)?;
            let t1 = DemTarget::relative_detector_id(k)?;
            let t2 = target_relative_detector_id(k)?;
            Ok(format!("{}|{}", fmt_target(&t1), fmt_target(&t2)))
        })(),
        "d.target_obs" => (|| {
            let k = a_u64(a, 0)?;
            let t1 = DemTarget::logical_observable_id(k)?;
            let t2 = target_logical_observable_id(k)?;
            Ok(format!("{}|{}", fmt_target(&t1), fmt_target(&t2)))
        })(),
        "d.target_sep" => {
            let t1 = DemTarget::separator();
            let t2 = target_separator();
            Ok(format!("{}|{}", fmt_target(&t1), fmt_target(&t2)))
        }
        "d.target_eq" => (|| {
            let x = DemTarget::from_text(arg(a, 0)?)?;
            let y = DemTarget::from_text(arg(a, 1)?)?;
            Ok(format!("{}{}", b(x == y), b(x != y)))
        })(),
        "d.sample" => (|| {
            let d = dem(a, 0)?;
            let seed = a_u64(a, 1)?;
            let shots = a_usize(a, 2)?;
            let bp = a_bool(a, 3)?;
            let re = a_bool(a, 4)?;
            let mut s = d.compile_sampler(Some(seed))?;
            let batch = s.sample(
                shots,
                DemSampleOptions {
                    return_errors: re,
                    recorded_errors_to_replay: None,
                },
            )?;
            Ok(fmt_batch(&batch, bp))
        })(),
        "d.sample_multi" => (|| {
            let d = dem(a, 0)?;
            let seed = a_u64(a, 1)?;
            let s1 = a_usize(a, 2)?;
            let s2 = a_usize(a, 3)?;
            let bp = a_bool(a, 4)?;
            let re = a_bool(a, 5)?;
            let mut s = d.compile_sampler(Some(seed))?;
            let b1 = s.sample(
                s1,
                DemSampleOptions {
                    return_errors: re,
                    recorded_errors_to_replay: None,
                },
            )?;
            let b2 = s.sample(
                s2,
                DemSampleOptions {
                    return_errors: re,
                    recorded_errors_to_replay: None,
                },
            )?;
            Ok(format!("{}||{}", fmt_batch(&b1, bp), fmt_batch(&b2, bp)))
        })(),
        "d.sample_replay" => (|| {
            let d = dem(a, 0)?;
            let seed = a_u64(a, 1)?;
            let s1 = a_usize(a, 2)?;
            let s2 = a_usize(a, 3)?;
            let cd = a_i64(a, 4)?;
            let bp = a_bool(a, 5)?;
            let re = a_bool(a, 6)?;
            let _pr = a_bool(a, 7)?;
            let mut sampler = d.compile_sampler(Some(seed))?;
            let initial = sampler.sample(
                s1,
                DemSampleOptions {
                    return_errors: true,
                    recorded_errors_to_replay: None,
                },
            )?;
            let err_table = if cd != 0 {
                let ne = (d.num_errors() as i64 + cd).max(0) as usize;
                BitTable::new(s1, ne)
            } else {
                initial.err_data.ok_or("missing err_data")?
            };
            let replayed = sampler.sample(
                s2,
                DemSampleOptions {
                    return_errors: re,
                    recorded_errors_to_replay: Some(&err_table),
                },
            )?;
            let after = sampler.sample(
                5,
                DemSampleOptions {
                    return_errors: false,
                    recorded_errors_to_replay: None,
                },
            )?;
            Ok(format!(
                "{}||{}",
                fmt_batch(&replayed, bp),
                fmt_batch(&after, bp)
            ))
        })(),
        "d.sample_write" => (|| {
            let d = dem(a, 0)?;
            let seed = a_u64(a, 1)?;
            let shots = a_usize(a, 2)?;
            let use_det = a_bool(a, 3)?;
            let det_fmt = arg(a, 4)?;
            let use_obs = a_bool(a, 5)?;
            let obs_fmt = arg(a, 6)?;
            let use_err = a_bool(a, 7)?;
            let err_fmt = arg(a, 8)?;
            let td = TempDir::new()?;
            let p_det = td.path("det");
            let p_obs = td.path("obs");
            let p_err = td.path("err");
            let mut s = d.compile_sampler(Some(seed))?;
            s.sample_write(
                shots,
                DemSampleWriteOptions {
                    det_out_file: if use_det { Some(p_det.clone()) } else { None },
                    det_out_format: det_fmt.parse()?,
                    obs_out_file: if use_obs { Some(p_obs.clone()) } else { None },
                    obs_out_format: obs_fmt.parse()?,
                    err_out_file: if use_err { Some(p_err.clone()) } else { None },
                    err_out_format: err_fmt.parse()?,
                    replay_err_in_file: None,
                    replay_err_in_format: SampleFormat::Format01,
                },
            )?;
            let mut out = Vec::with_capacity(3);
            for (used, p) in [(use_det, &p_det), (use_obs, &p_obs), (use_err, &p_err)] {
                if !used {
                    out.push("-".to_string());
                } else {
                    out.push(hex(&std::fs::read(p)?));
                }
            }
            Ok(out.join("|"))
        })(),
        "d.sample_write_replay" => (|| {
            let d = dem(a, 0)?;
            let seed = a_u64(a, 1)?;
            let shots = a_usize(a, 2)?;
            let rep_shots = a_usize(a, 3)?;
            let det_fmt = arg(a, 4)?;
            let obs_fmt = arg(a, 5)?;
            let err_fmt = arg(a, 6)?;
            let rep_fmt = arg(a, 7)?;
            let missing_rep = a_bool(a, 8)?;
            let td = TempDir::new()?;
            let p_rep = td.path("rep");
            let p_det = td.path("det");
            let p_obs = td.path("obs");
            let p_err = td.path("err");
            if !missing_rep {
                let mut s1 = d.compile_sampler(Some(seed))?;
                s1.sample_write(
                    rep_shots,
                    DemSampleWriteOptions {
                        det_out_file: None,
                        obs_out_file: None,
                        err_out_file: Some(p_rep.clone()),
                        err_out_format: rep_fmt.parse()?,
                        ..Default::default()
                    },
                )?;
            }
            let mut s2 = d.compile_sampler(Some(seed + 1))?;
            s2.sample_write(
                shots,
                DemSampleWriteOptions {
                    det_out_file: Some(p_det.clone()),
                    det_out_format: det_fmt.parse()?,
                    obs_out_file: Some(p_obs.clone()),
                    obs_out_format: obs_fmt.parse()?,
                    err_out_file: Some(p_err.clone()),
                    err_out_format: err_fmt.parse()?,
                    replay_err_in_file: Some(p_rep.clone()),
                    replay_err_in_format: rep_fmt.parse()?,
                },
            )?;
            let mut out = Vec::with_capacity(3);
            for p in [&p_det, &p_obs, &p_err] {
                out.push(hex(&std::fs::read(p)?));
            }
            Ok(out.join("|"))
        })(),
        "d.sample_then_write" => (|| {
            let d = dem(a, 0)?;
            let seed = a_u64(a, 1)?;
            let s1 = a_usize(a, 2)?;
            let s2 = a_usize(a, 3)?;
            let det_fmt = arg(a, 4)?;
            let obs_fmt = arg(a, 5)?;
            let err_fmt = arg(a, 6)?;
            let mut s = d.compile_sampler(Some(seed))?;
            let b1 = s.sample(
                s1,
                DemSampleOptions {
                    return_errors: true,
                    recorded_errors_to_replay: None,
                },
            )?;
            let td = TempDir::new()?;
            let p_det = td.path("det");
            let p_obs = td.path("obs");
            let p_err = td.path("err");
            s.sample_write(
                s2,
                DemSampleWriteOptions {
                    det_out_file: Some(p_det.clone()),
                    det_out_format: det_fmt.parse()?,
                    obs_out_file: Some(p_obs.clone()),
                    obs_out_format: obs_fmt.parse()?,
                    err_out_file: Some(p_err.clone()),
                    err_out_format: err_fmt.parse()?,
                    ..Default::default()
                },
            )?;
            let mut out = Vec::with_capacity(3);
            for p in [&p_det, &p_obs, &p_err] {
                out.push(hex(&std::fs::read(p)?));
            }
            Ok(format!("{}||{}", fmt_batch(&b1, true), out.join("|")))
        })(),
        _ => return None,
    })
}
