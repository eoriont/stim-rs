//! Circuit analysis ops (mirrors tools/difftest/areas/analysis.py).
use crate::circuit::parse_target;
use crate::common::*;
use std::collections::BTreeMap;
use std::error::Error;
use stim_rs::*;

fn circ(a: &[String], i: usize) -> Result<Circuit, Box<dyn Error>> {
    Ok(Circuit::from_text(arg(a, i)?)?)
}

fn parse_floats(s: &str) -> Result<Vec<f64>, Box<dyn Error>> {
    split_list(s)
}

fn parse_gtwc_list(s: &str) -> Result<Vec<GateTargetWithCoords>, Box<dyn Error>> {
    if s.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for item in s.split(';') {
        let (gt_s, cs) = item.split_once('|').unwrap_or((item, ""));
        out.push(GateTargetWithCoords::new(
            parse_target(gt_s)?,
            parse_floats(cs)?,
        ));
    }
    Ok(out)
}

fn parse_dtwc_list(s: &str) -> Result<Vec<DemTargetWithCoords>, Box<dyn Error>> {
    if s.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for item in s.split(';') {
        let (dt_s, cs) = item.split_once('|').unwrap_or((item, ""));
        out.push(DemTargetWithCoords::new(
            DemTarget::from_text(dt_s)?,
            parse_floats(cs)?,
        ));
    }
    Ok(out)
}

fn parse_stack_frames(s: &str) -> Result<Vec<CircuitErrorLocationStackFrame>, Box<dyn Error>> {
    if s.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for item in s.split(';') {
        let parts: Vec<&str> = item.split(',').collect();
        if parts.len() != 3 {
            return fail(format!("bad stack frame {item:?}"));
        }
        out.push(CircuitErrorLocationStackFrame::new(
            parts[0].parse()?,
            parts[1].parse()?,
            parts[2].parse()?,
        ));
    }
    Ok(out)
}

fn parse_error_loc(a: &[String], off: usize) -> Result<CircuitErrorLocation, Box<dyn Error>> {
    let tick_offset = a_u64(a, off)?;
    let flipped_pauli = parse_gtwc_list(arg(a, off + 1)?)?;
    let fm_present = arg(a, off + 2)?;
    let fm_rec_s = arg(a, off + 3)?;
    let fm_obs = parse_gtwc_list(arg(a, off + 4)?)?;
    let fm = if fm_present == "None" {
        None
    } else {
        let rec = if fm_rec_s == "None" {
            None
        } else {
            Some(fm_rec_s.parse()?)
        };
        Some(FlippedMeasurement::new(rec, fm_obs))
    };
    let it = CircuitTargetsInsideInstruction::new(
        arg(a, off + 5)?,
        arg(a, off + 6)?,
        parse_floats(arg(a, off + 7)?)?,
        a_usize(a, off + 8)?,
        a_usize(a, off + 9)?,
        parse_gtwc_list(arg(a, off + 10)?)?,
    )?;
    let frames = parse_stack_frames(arg(a, off + 11)?)?;
    let noise_tag = arg(a, off + 12)?;
    Ok(CircuitErrorLocation::new(
        tick_offset,
        flipped_pauli,
        fm,
        it,
        frames,
        noise_tag,
    ))
}

fn fmt_gtwc(x: &GateTargetWithCoords) -> String {
    [
        x.to_string(),
        format!("{:?}", x.gate_target()),
        fl(x.coords().iter().copied()),
    ]
    .join("|")
}

fn fmt_dtwc(x: &DemTargetWithCoords) -> String {
    [
        x.to_string(),
        x.dem_target().to_string(),
        fl(x.coords().iter().copied()),
    ]
    .join("|")
}

fn fmt_stack_frame(x: &CircuitErrorLocationStackFrame) -> String {
    format!(
        "{},{},{}",
        x.instruction_offset(),
        x.iteration_index(),
        x.instruction_repetitions_arg()
    )
}

fn fmt_flipped_meas(x: Option<&FlippedMeasurement>) -> String {
    match x {
        None => "None".to_string(),
        Some(fm) => {
            let rec = match fm.record_index() {
                None => "None".to_string(),
                Some(v) => v.to_string(),
            };
            format!("{}|{}", rec, l(fm.observable().iter().map(fmt_gtwc)))
        }
    }
}

fn fmt_targets_inside(x: &CircuitTargetsInsideInstruction) -> String {
    let gate_s = x.gate().unwrap_or("None").to_string();
    [
        x.to_string(),
        gate_s,
        x.tag().to_string(),
        fl(x.args().iter().copied()),
        x.target_range_start().to_string(),
        x.target_range_end().to_string(),
        l(x.targets_in_range().iter().map(fmt_gtwc)),
    ]
    .join("|")
}

fn fmt_error_loc(x: &CircuitErrorLocation) -> String {
    [
        x.to_string(),
        x.tick_offset().to_string(),
        x.noise_tag().to_string(),
        l(x.flipped_pauli_product().iter().map(fmt_gtwc)),
        fmt_flipped_meas(x.flipped_measurement()),
        fmt_targets_inside(x.instruction_targets()),
        l(x.stack_frames().iter().map(fmt_stack_frame)),
    ]
    .join("|")
}

fn fmt_explained_error(x: &ExplainedError) -> String {
    [
        x.to_string(),
        l(x.dem_error_terms().iter().map(fmt_dtwc)),
        l(x.circuit_error_locations().iter().map(fmt_error_loc)),
    ]
    .join("|")
}

fn fmt_explained_errors(xs: &[ExplainedError]) -> String {
    l(xs.iter().map(fmt_explained_error))
}

fn dem_target_sort_key(t: &DemTarget) -> (u8, u64) {
    match t.kind {
        DemTargetKind::RelativeDetectorId => (0, t.value),
        DemTargetKind::ObservableId => (1, t.value),
        DemTargetKind::Separator => (2, 0),
    }
}

fn fmt_detecting_regions(regions: &[(DemTarget, BTreeMap<u64, PauliString>)]) -> String {
    let mut entries: Vec<&(DemTarget, BTreeMap<u64, PauliString>)> = regions.iter().collect();
    entries.sort_by_key(|(t, _)| dem_target_sort_key(t));
    let parts: Vec<String> = entries
        .into_iter()
        .map(|(target, tick_map)| {
            let inner: Vec<String> = tick_map
                .iter()
                .map(|(tk, ps)| format!("{tk}:{ps}"))
                .collect();
            format!("{target}:{{{}}}", inner.join(","))
        })
        .collect();
    format!("{{{}}}", parts.join(","))
}

pub fn run(op: &str, a: &[String]) -> Option<R> {
    Some(match op {
        "an.dem" => (|| {
            let c = circ(a, 0)?;
            let approx_s = arg(a, 4)?;
            let approx = match approx_s {
                "False" => 0.0,
                "True" => 1.0,
                other => other.parse::<f64>()?,
            };
            let opts = DetectorErrorModelOptions {
                decompose_errors: a_bool(a, 1)?,
                flatten_loops: a_bool(a, 2)?,
                allow_gauge_detectors: a_bool(a, 3)?,
                approximate_disjoint_errors: approx,
                ignore_decomposition_failures: a_bool(a, 5)?,
                block_decomposition_from_introducing_remnant_edges: a_bool(a, 6)?,
            };
            Ok(c.detector_error_model_with(opts)?.to_string())
        })(),
        "an.shortest_graphlike" => (|| {
            let c = circ(a, 0)?;
            let res = c.shortest_graphlike_error(a_bool(a, 1)?, a_bool(a, 2)?)?;
            Ok(fmt_explained_errors(&res))
        })(),
        "an.search_logical" => (|| {
            let c = circ(a, 0)?;
            let res = c.search_for_undetectable_logical_errors(
                a_usize(a, 1)?,
                a_usize(a, 2)?,
                a_bool(a, 3)?,
                a_bool(a, 4)?,
            )?;
            Ok(fmt_explained_errors(&res))
        })(),
        "an.shortest_sat" => (|| {
            let c = circ(a, 0)?;
            Ok(c.shortest_error_sat_problem(arg(a, 1)?)?)
        })(),
        "an.likeliest_sat" => (|| {
            let c = circ(a, 0)?;
            let q = a_i64(a, 1)? as i32;
            Ok(c.likeliest_error_sat_problem(q, arg(a, 2)?)?)
        })(),
        "an.explain_errors" => (|| {
            let c = circ(a, 0)?;
            let dem_s = arg(a, 1)?;
            let filter = if dem_s == "None" {
                None
            } else {
                Some(DetectorErrorModel::from_text(dem_s)?)
            };
            let res = c.explain_detector_error_model_errors(filter.as_ref(), a_bool(a, 2)?)?;
            Ok(fmt_explained_errors(&res))
        })(),
        "an.detecting_regions" => (|| {
            let c = circ(a, 0)?;
            let targets_s = arg(a, 1)?;
            let targets = if targets_s == "None" {
                None
            } else if targets_s.is_empty() {
                Some(Vec::new())
            } else {
                let mut v = Vec::new();
                for tok in targets_s.split(';') {
                    let (kind, val) = tok
                        .split_once(':')
                        .ok_or_else(|| format!("bad target filter token {tok:?}"))?;
                    match kind {
                        "T" => v.push(DetectingRegionTargetFilter::Target(DemTarget::from_text(
                            val,
                        )?)),
                        "S" => v.push(DetectingRegionTargetFilter::Text(val.to_string())),
                        "A" => match val {
                            "D" => v.push(DetectingRegionTargetFilter::AllDetectors),
                            "L" => v.push(DetectingRegionTargetFilter::AllObservables),
                            _ => return fail(format!("bad A filter {val:?}")),
                        },
                        "C" => v.push(DetectingRegionTargetFilter::CoordsPrefix(parse_floats(
                            val,
                        )?)),
                        _ => return fail(format!("bad filter kind {kind:?}")),
                    }
                }
                Some(v)
            };
            let ticks_s = arg(a, 2)?;
            let ticks = if ticks_s == "None" {
                None
            } else if ticks_s.is_empty() {
                Some(Vec::new())
            } else {
                Some(split_list::<u64>(ticks_s)?)
            };
            let res = c.detecting_regions(DetectingRegionsOptions {
                targets,
                ticks,
                ignore_anticommutation_errors: a_bool(a, 3)?,
            })?;
            Ok(fmt_detecting_regions(&res))
        })(),
        "an.stack_frame" => (|| {
            let x1 = CircuitErrorLocationStackFrame::new(a_u64(a, 0)?, a_u64(a, 1)?, a_u64(a, 2)?);
            let x2 = CircuitErrorLocationStackFrame::new(a_u64(a, 3)?, a_u64(a, 4)?, a_u64(a, 5)?);
            let x1_copy = x1;
            Ok([
                fmt_stack_frame(&x1),
                b(x1 == x2),
                b(x1 != x2),
                b(x1 == x1_copy),
            ]
            .join("|"))
        })(),
        "an.gate_target_with_coords" => (|| {
            let x1 =
                GateTargetWithCoords::new(parse_target(arg(a, 0)?)?, parse_floats(arg(a, 1)?)?);
            let x2 =
                GateTargetWithCoords::new(parse_target(arg(a, 2)?)?, parse_floats(arg(a, 3)?)?);
            Ok([fmt_gtwc(&x1), b(x1 == x2), b(x1 != x2), b(x1 == x1.clone())].join("|"))
        })(),
        "an.dem_target_with_coords" => (|| {
            let x1 = DemTargetWithCoords::new(
                DemTarget::from_text(arg(a, 0)?)?,
                parse_floats(arg(a, 1)?)?,
            );
            let x2 = DemTargetWithCoords::new(
                DemTarget::from_text(arg(a, 2)?)?,
                parse_floats(arg(a, 3)?)?,
            );
            Ok([fmt_dtwc(&x1), b(x1 == x2), b(x1 != x2), b(x1 == x1.clone())].join("|"))
        })(),
        "an.flipped_measurement" => (|| {
            let r1 = arg(a, 0)?;
            let x1 = FlippedMeasurement::new(
                if r1 == "None" {
                    None
                } else {
                    Some(r1.parse()?)
                },
                parse_gtwc_list(arg(a, 1)?)?,
            );
            let r2 = arg(a, 2)?;
            let x2 = FlippedMeasurement::new(
                if r2 == "None" {
                    None
                } else {
                    Some(r2.parse()?)
                },
                parse_gtwc_list(arg(a, 3)?)?,
            );
            Ok([
                fmt_flipped_meas(Some(&x1)),
                b(x1 == x2),
                b(x1 != x2),
                b(x1 == x1.clone()),
            ]
            .join("|"))
        })(),
        "an.targets_inside" => (|| {
            let x1 = CircuitTargetsInsideInstruction::new(
                arg(a, 0)?,
                arg(a, 1)?,
                parse_floats(arg(a, 2)?)?,
                a_usize(a, 3)?,
                a_usize(a, 4)?,
                parse_gtwc_list(arg(a, 5)?)?,
            )?;
            let x2 = CircuitTargetsInsideInstruction::new(
                arg(a, 6)?,
                arg(a, 7)?,
                parse_floats(arg(a, 8)?)?,
                a_usize(a, 9)?,
                a_usize(a, 10)?,
                parse_gtwc_list(arg(a, 11)?)?,
            )?;
            Ok([
                fmt_targets_inside(&x1),
                b(x1 == x2),
                b(x1 != x2),
                b(x1 == x1.clone()),
            ]
            .join("|"))
        })(),
        "an.error_location" => (|| {
            let x1 = parse_error_loc(a, 0)?;
            let x2 = parse_error_loc(a, 13)?;
            Ok([
                fmt_error_loc(&x1),
                b(x1 == x2),
                b(x1 != x2),
                b(x1 == x1.clone()),
            ]
            .join("|"))
        })(),
        "an.explained_error" => (|| {
            let terms1 = parse_dtwc_list(arg(a, 0)?)?;
            let n1 = a_usize(a, 1)?;
            let locs1 = if n1 > 0 {
                vec![parse_error_loc(a, 2)?]
            } else {
                Vec::new()
            };
            let terms2 = parse_dtwc_list(arg(a, 15)?)?;
            let n2 = a_usize(a, 16)?;
            let locs2 = if n2 > 0 {
                vec![parse_error_loc(a, 17)?]
            } else {
                Vec::new()
            };
            let x1 = ExplainedError::new(terms1, locs1);
            let x2 = ExplainedError::new(terms2, locs2);
            Ok([
                fmt_explained_error(&x1),
                b(x1 == x2),
                b(x1 != x2),
                b(x1 == x1.clone()),
            ]
            .join("|"))
        })(),
        _ => return None,
    })
}
