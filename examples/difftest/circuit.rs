//! Circuit structure ops (mirrors tools/difftest/areas/circuit.py).
use crate::common::*;
use std::error::Error;
use stim_rs::*;

pub fn parse_target(tok: &str) -> Result<GateTarget, Box<dyn Error>> {
    if tok == "*" {
        return Ok(target_combiner());
    }
    let inv = tok.starts_with('!');
    let t = if inv { &tok[1..] } else { tok };
    if let Some(rest) = t.strip_prefix("rec[") {
        return Ok(target_rec(rest.trim_end_matches(']').parse()?)?);
    }
    if let Some(rest) = t.strip_prefix("sweep[") {
        return Ok(target_sweep_bit(rest.trim_end_matches(']').parse()?)?);
    }
    let first = t.chars().next().ok_or("empty target")?;
    if "XYZ".contains(first) {
        return Ok(target_pauli(t[1..].parse()?, first, inv)?);
    }
    let q: u32 = t.parse()?;
    if inv {
        Ok(target_inv(q)?)
    } else {
        Ok(GateTarget::qubit(q)?)
    }
}

pub fn parse_targets(s: &str) -> Result<Vec<GateTarget>, Box<dyn Error>> {
    s.split_whitespace().map(parse_target).collect()
}

fn reprs(ts: &[GateTarget]) -> String {
    l(ts.iter().map(|t| format!("{t:?}")))
}

pub fn fmt_item(item: &CircuitItem) -> String {
    match item {
        CircuitItem::RepeatBlock(rb) => [
            "REPEAT".to_string(),
            rb.repeat_count().to_string(),
            rb.tag().to_string(),
            rb.num_measurements().to_string(),
            rb.name().to_string(),
            rb.body_copy().to_string(),
        ]
        .join("|"),
        CircuitItem::Instruction(inst) => fmt_inst(inst),
    }
}

pub fn fmt_inst(inst: &CircuitInstruction) -> String {
    [
        inst.to_string(),
        inst.name().to_string(),
        inst.tag().to_string(),
        fl(inst.gate_args_copy()),
        reprs(&inst.targets_copy()),
        inst.num_measurements().to_string(),
        l(inst.target_groups().iter().map(|g| reprs(g))),
    ]
    .join("|")
}

fn counts(c: &Circuit) -> String {
    format!(
        "{},{},{},{},{},{},{}",
        c.num_qubits(),
        c.num_measurements(),
        c.num_detectors(),
        c.num_observables(),
        c.num_sweep_bits(),
        c.num_ticks(),
        c.len()
    )
}

fn circ(a: &[String], i: usize) -> Result<Circuit, Box<dyn Error>> {
    Ok(Circuit::from_text(arg(a, i)?)?)
}

fn opt_isize(a: &[String], i: usize) -> Result<Option<isize>, Box<dyn Error>> {
    Ok(a_opt_i64(a, i)?.map(|x| x as isize))
}

fn floats(s: &str) -> Result<Vec<f64>, Box<dyn Error>> {
    split_list(s)
}

pub fn run(op: &str, a: &[String]) -> Option<R> {
    Some(match op {
        "c.parse" => (|| Ok(circ(a, 0)?.to_string()))(),
        "c.counts" => (|| Ok(counts(&circ(a, 0)?)))(),
        "c.flattened" => (|| Ok(circ(a, 0)?.flattened().to_string()))(),
        "c.decomposed" => (|| Ok(circ(a, 0)?.decomposed()?.to_string()))(),
        "c.inverse" => (|| Ok(circ(a, 0)?.inverse()?.to_string()))(),
        "c.without_noise" => (|| Ok(circ(a, 0)?.without_noise().to_string()))(),
        "c.without_tags" => (|| Ok(circ(a, 0)?.without_tags().to_string()))(),
        "c.inlined_feedback" => (|| Ok(circ(a, 0)?.with_inlined_feedback()?.to_string()))(),
        "c.missing_detectors" => {
            (|| Ok(circ(a, 0)?.missing_detectors(a_bool(a, 1)?)?.to_string()))()
        }
        "c.count_determined" => (|| {
            Ok(circ(a, 0)?
                .count_determined_measurements(a_bool(a, 1)?)?
                .to_string())
        })(),
        "c.reference_sample" => (|| Ok(bits(circ(a, 0)?.reference_sample()?)))(),
        "c.reference_sample_packed" => (|| Ok(hex(&circ(a, 0)?.reference_sample_bit_packed()?)))(),
        "c.reference_signs" => (|| {
            let (d, o) = circ(a, 0)?.reference_detector_and_observable_signs()?;
            Ok(format!("{}|{}", bits(d), bits(o)))
        })(),
        "c.reference_signs_packed" => (|| {
            let (d, o) = circ(a, 0)?.reference_detector_and_observable_signs_bit_packed()?;
            Ok(format!("{}|{}", hex(&d), hex(&o)))
        })(),
        "c.final_qubit_coords" => (|| Ok(coords(&circ(a, 0)?.get_final_qubit_coordinates())))(),
        "c.detector_coords" => (|| {
            let c = circ(a, 0)?;
            let only = arg(a, 1)?;
            let r = if only == "None" {
                c.get_detector_coordinates(None)?
            } else {
                let ids: Vec<u64> = split_list(only)?;
                c.get_detector_coordinates(Some(&ids))?
            };
            Ok(coords(&r))
        })(),
        "c.getitem" => (|| {
            let c = circ(a, 0)?;
            let i = a_i64(a, 1)?;
            let n = c.len() as i64;
            let j = if i < 0 { i + n } else { i };
            if j < 0 || j >= n {
                return fail("index out of range");
            }
            Ok(fmt_item(&c.get(j as usize).ok_or("index")?))
        })(),
        "c.slice" => (|| {
            let c = circ(a, 0)?;
            Ok(
                c.slice(opt_isize(a, 1)?, opt_isize(a, 2)?, opt_isize(a, 3)?)?
                    .to_string(),
            )
        })(),
        "c.pop" => (|| {
            let mut c = circ(a, 0)?;
            let item = c.pop(opt_isize(a, 1)?)?;
            Ok(format!("{}\n#\n{}", fmt_item(&item), c))
        })(),
        "c.insert" => (|| {
            let mut c = circ(a, 0)?;
            let i = a_i64(a, 1)? as isize;
            let x = circ(a, 3)?;
            if arg(a, 2)? == "circuit" {
                c.insert(i, &x)?;
            } else {
                c.insert(i, x.get(0).ok_or("empty")?)?;
            }
            Ok(c.to_string())
        })(),
        "c.append" => (|| {
            let mut c = circ(a, 0)?;
            c.append(
                arg(a, 1)?,
                &parse_targets(arg(a, 2)?)?,
                &floats(arg(a, 3)?)?,
                arg(a, 4)?,
            )?;
            Ok(c.to_string())
        })(),
        "c.append_text" => (|| {
            let mut c = circ(a, 0)?;
            c.append_from_stim_program_text(arg(a, 1)?)?;
            Ok(c.to_string())
        })(),
        "c.add" => (|| Ok((&circ(a, 0)? + &circ(a, 1)?).to_string()))(),
        "c.iadd" => (|| {
            let mut c = circ(a, 0)?;
            c += &circ(a, 1)?;
            Ok(c.to_string())
        })(),
        "c.mul" => (|| Ok((&circ(a, 0)? * a_u64(a, 1)?).to_string()))(),
        "c.rmul" => (|| Ok((a_u64(a, 1)? * &circ(a, 0)?).to_string()))(),
        "c.imul" => (|| {
            let mut c = circ(a, 0)?;
            c *= a_u64(a, 1)?;
            Ok(c.to_string())
        })(),
        "c.eq" => (|| {
            let (x, y) = (circ(a, 0)?, circ(a, 1)?);
            Ok(format!("{}{}", b(x == y), b(x != y)))
        })(),
        "c.approx_equals" => (|| Ok(b(circ(a, 0)?.approx_equals(&circ(a, 1)?, a_f64(a, 2)?))))(),
        "c.generated" => (|| {
            let opts = CircuitGeneratedOptions {
                after_clifford_depolarization: a_f64(a, 3)?,
                before_round_data_depolarization: a_f64(a, 4)?,
                before_measure_flip_probability: a_f64(a, 5)?,
                after_reset_flip_probability: a_f64(a, 6)?,
            };
            Ok(
                Circuit::generated(arg(a, 0)?, a_u64(a, 1)? as u32, a_u64(a, 2)?, opts)?
                    .to_string(),
            )
        })(),
        "c.instruction" => (|| {
            let inst = CircuitInstruction::new(
                arg(a, 0)?,
                &parse_targets(arg(a, 1)?)?,
                &floats(arg(a, 2)?)?,
                arg(a, 3)?,
            )?;
            Ok(fmt_inst(&inst))
        })(),
        "c.repeat_block" => (|| {
            let rb = CircuitRepeatBlock::new(a_u64(a, 0)?, circ(a, 1)?, arg(a, 2)?)?;
            Ok(fmt_item(&CircuitItem::RepeatBlock(rb)))
        })(),
        "c.clear" => (|| {
            let mut c = circ(a, 0)?;
            c.clear();
            Ok(format!("{}|{}", c, c.len()))
        })(),
        "c.iter" => (|| Ok(l(circ(a, 0)?.iter().map(|x| fmt_item(&x)))))(),
        "c.file_roundtrip" => (|| {
            let c = circ(a, 0)?;
            let dir = std::env::var("TMPDIR").unwrap_or_else(|_| ".".into());
            let p =
                std::path::Path::new(&dir).join(format!("difftest_{}.stim", std::process::id()));
            c.to_file(&p)?;
            let text = std::fs::read_to_string(&p)?;
            let back = Circuit::from_file(&p)?;
            let _ = std::fs::remove_file(&p);
            Ok(format!("{text}#{back}"))
        })(),
        _ => return None,
    })
}
