//! Circuit conversion, Flow, and Diagram ops (mirrors tools/difftest/areas/convert.py).
use crate::common::*;
use std::error::Error;
use std::str::FromStr;
use stim_rs::*;

fn fmt_flow(fl: &Flow) -> String {
    [
        fl.to_string(),
        fl.input_copy().to_string(),
        fl.output_copy().to_string(),
        ints(fl.measurements_copy()),
        ints(fl.included_observables_copy()),
    ]
    .join("|")
}

fn parse_flows(s: &str) -> Result<Vec<Flow>, Box<dyn Error>> {
    if s.is_empty() {
        return Ok(Vec::new());
    }
    s.split('\n')
        .map(|line| Ok(Flow::from_text(line)?))
        .collect()
}

fn parse_target_tok(tok: &str) -> Result<GateTarget, Box<dyn Error>> {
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

fn parse_pauli_targets(s: &str) -> Result<Vec<GateTarget>, Box<dyn Error>> {
    if s.is_empty() {
        return Ok(Vec::new());
    }
    s.split_whitespace().map(parse_target_tok).collect()
}

fn parse_tick(s: &str) -> Result<Option<DiagramTick>, Box<dyn Error>> {
    if s == "None" {
        return Ok(None);
    }
    if let Some(rest) = s.strip_prefix("int:") {
        return Ok(Some(DiagramTick::Single(rest.parse()?)));
    }
    if let Some(rest) = s.strip_prefix("range:") {
        let mut parts = rest.split(':');
        let a: u64 = parts.next().ok_or("missing range start")?.parse()?;
        let z: u64 = parts.next().ok_or("missing range stop")?.parse()?;
        return Ok(Some(DiagramTick::Range(a, z)));
    }
    fail(format!("bad tick spec: {s}"))
}

fn parse_filter_coords(s: &str) -> Result<Vec<CoordFilter>, Box<dyn Error>> {
    if s == "None" {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for item in s.split(';') {
        if item == "empty" {
            out.push(CoordFilter::all_detectors());
        } else if let Some(rest) = item.strip_prefix("str:") {
            out.push(CoordFilter::from_str(rest)?);
        } else if let Some(rest) = item.strip_prefix("det:") {
            out.push(CoordFilter::detector(rest.parse()?));
        } else if let Some(rest) = item.strip_prefix("obs:") {
            out.push(CoordFilter::observable(rest.parse()?));
        } else if item == "sep" {
            out.push(CoordFilter::Target(DemTarget::separator()));
        } else if let Some(body) = item.strip_prefix("coords:") {
            if body.is_empty() {
                out.push(CoordFilter::all_detectors());
            } else {
                out.push(CoordFilter::from_str(body)?);
            }
        } else {
            return fail(format!("bad filter spec: {item}"));
        }
    }
    Ok(out)
}

fn circ(a: &[String], i: usize) -> Result<Circuit, Box<dyn Error>> {
    Ok(Circuit::from_text(arg(a, i)?)?)
}

pub fn run(op: &str, a: &[String]) -> Option<R> {
    Some(match op {
        "cv.flow_parse" => (|| Ok(fmt_flow(&Flow::from_text(arg(a, 0)?)?)))(),
        "cv.flow_new" => (|| {
            let inp = arg(a, 0)?;
            let out = arg(a, 1)?;
            let meas_spec = arg(a, 2)?;
            let obs_spec = arg(a, 3)?;
            if inp == "None" && out == "None" && meas_spec.is_empty() && obs_spec.is_empty() {
                return Ok(fmt_flow(&Flow::empty()));
            }
            let mut opts = FlowOptions::default();
            if inp != "None" {
                opts.input = Some(PauliString::from_str(inp)?);
            }
            if out != "None" {
                opts.output = Some(PauliString::from_str(out)?);
            }
            for tok in meas_spec.split_whitespace() {
                if let Some(rest) = tok.strip_prefix("t:") {
                    opts.push_measurement_target(parse_target_tok(rest)?)?;
                } else {
                    opts.measurements.push(tok.parse()?);
                }
            }
            for tok in obs_spec.split_whitespace() {
                opts.included_observables.push(tok.parse()?);
            }
            Ok(fmt_flow(&Flow::new(opts)?))
        })(),
        "cv.flow_eq" => (|| {
            let x = Flow::from_text(arg(a, 0)?)?;
            let y = Flow::from_text(arg(a, 1)?)?;
            Ok(format!("{}{}", b(x == y), b(x != y)))
        })(),
        "cv.flow_mul" => (|| {
            let x = Flow::from_text(arg(a, 0)?)?;
            let y = Flow::from_text(arg(a, 1)?)?;
            Ok(fmt_flow(&x.mul(&y)?))
        })(),
        "cv.has_flow" => (|| {
            let c = circ(a, 0)?;
            let fl = Flow::from_text(arg(a, 1)?)?;
            Ok(b(c.has_flow(&fl, a_bool(a, 2)?)?))
        })(),
        "cv.has_all_flows" => (|| {
            let c = circ(a, 0)?;
            let fls = parse_flows(arg(a, 1)?)?;
            Ok(b(c.has_all_flows(&fls, a_bool(a, 2)?)?))
        })(),
        "cv.flow_generators" => (|| {
            let gens = circ(a, 0)?.flow_generators()?;
            Ok(l(gens.iter().map(fmt_flow)))
        })(),
        "cv.solve_flow_measurements" => (|| {
            let c = circ(a, 0)?;
            let fls = parse_flows(arg(a, 1)?)?;
            let res = c.solve_flow_measurements(&fls)?;
            Ok(l(res.into_iter().map(|opt| match opt {
                None => "None".to_string(),
                Some(v) => ints(v),
            })))
        })(),
        "cv.time_reversed_for_flows" => (|| {
            let c = circ(a, 0)?;
            let fls = parse_flows(arg(a, 1)?)?;
            let (inv_c, inv_fs) = c.time_reversed_for_flows(&fls, a_bool(a, 2)?)?;
            Ok(format!("{inv_c}\n###\n{}", l(inv_fs.iter().map(fmt_flow))))
        })(),
        "cv.to_tableau" => (|| {
            let opts = ToTableauOptions {
                ignore_noise: a_bool(a, 1)?,
                ignore_measurement: a_bool(a, 2)?,
                ignore_reset: a_bool(a, 3)?,
            };
            Ok(circ(a, 0)?.to_tableau(opts)?.to_string())
        })(),
        "cv.inverse" => (|| Ok(circ(a, 0)?.inverse()?.to_string()))(),
        "cv.to_qasm" => (|| {
            let ver = a_u64(a, 1)? as u32;
            Ok(circ(a, 0)?.to_qasm(ver, a_bool(a, 2)?)?)
        })(),
        "cv.to_quirk_url" => (|| Ok(circ(a, 0)?.to_quirk_url()?))(),
        "cv.to_crumble_url" => (|| {
            let c = circ(a, 0)?;
            let skip_detectors = a_bool(a, 1)?;
            let marks_spec = arg(a, 2)?;
            let mut marks = Vec::new();
            if !marks_spec.is_empty() {
                for entry in marks_spec.split(';') {
                    let parts: Vec<&str> = entry.split('|').collect();
                    if parts.len() != 4 {
                        return fail(format!("bad mark entry: {entry}"));
                    }
                    let mark_index: i32 = parts[0].parse()?;
                    let flipped_pauli_product = parse_pauli_targets(parts[1])?;
                    let measured_observable = parse_pauli_targets(parts[2])?;
                    let mut stack_frames = Vec::new();
                    for pair in parts[3].split_whitespace() {
                        let mut it = pair.split(':');
                        let instruction_offset: u64 = it.next().ok_or("missing offset")?.parse()?;
                        let iteration_index: u64 = it.next().ok_or("missing iter")?.parse()?;
                        stack_frames.push(CrumbleStackFrame {
                            instruction_offset,
                            iteration_index,
                        });
                    }
                    marks.push(CrumbleMark {
                        mark_index,
                        flipped_pauli_product,
                        measured_observable,
                        stack_frames,
                    });
                }
            }
            Ok(c.to_crumble_url(skip_detectors, &marks)?)
        })(),
        "cv.to_crumble_url_sge" => (|| {
            let c = circ(a, 0)?;
            let skip_detectors = a_bool(a, 1)?;
            let mark_index = a_i64(a, 2)? as i32;
            let canonicalize = a_bool(a, 3)?;
            let errs = c.shortest_graphlike_error(true, canonicalize)?;
            let marks: Vec<CrumbleMark> = errs
                .iter()
                .filter_map(|e| e.circuit_error_locations().first())
                .map(|loc| CrumbleMark {
                    mark_index,
                    flipped_pauli_product: loc
                        .flipped_pauli_product()
                        .iter()
                        .map(|g| g.gate_target())
                        .collect(),
                    measured_observable: loc
                        .flipped_measurement()
                        .map(|fm| fm.observable().iter().map(|g| g.gate_target()).collect())
                        .unwrap_or_default(),
                    stack_frames: loc
                        .stack_frames()
                        .iter()
                        .map(|sf| CrumbleStackFrame {
                            instruction_offset: sf.instruction_offset(),
                            iteration_index: sf.iteration_index(),
                        })
                        .collect(),
                })
                .collect();
            Ok(c.to_crumble_url(skip_detectors, &marks)?)
        })(),
        "cv.circuit_diagram" => (|| {
            let c = circ(a, 0)?;
            let dtype = DiagramType::from_str(arg(a, 1)?)?;
            let tick = parse_tick(arg(a, 2)?)?;
            let rows = match arg(a, 3)? {
                "None" => None,
                s => Some(s.parse::<usize>()?),
            };
            let filter_coords = parse_filter_coords(arg(a, 4)?)?;
            let opts = DiagramOptions {
                tick,
                rows,
                filter_coords,
            };
            Ok(c.diagram(dtype, opts)?.into_string())
        })(),
        "cv.dem_diagram" => (|| {
            let dem = DetectorErrorModel::from_text(arg(a, 0)?)?;
            let dtype = DiagramType::from_str(arg(a, 1)?)?;
            Ok(dem.diagram(dtype)?.into_string())
        })(),
        _ => return None,
    })
}
