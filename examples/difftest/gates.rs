//! GateData, GateTarget, and target_* ops (mirrors tools/difftest/areas/gates.py).
use crate::common::*;
use std::error::Error;
use std::str::FromStr;
use stim_rs::*;

fn fmt_unitary(mat: Option<Vec<Vec<(f32, f32)>>>) -> String {
    match mat {
        None => "None".to_string(),
        Some(rows) => l(rows
            .into_iter()
            .map(|row| l(row.into_iter().map(|(re, im)| c(re as f64, im as f64))))),
    }
}

fn fmt_flows(flows: Option<Vec<Flow>>) -> String {
    match flows {
        None => "None".to_string(),
        Some(fs) => l(fs.into_iter().map(|fl| fl.to_string())),
    }
}

fn fmt_opt_gate(g: Option<GateData>) -> String {
    match g {
        None => "None".to_string(),
        Some(gd) => gd.name(),
    }
}

fn fmt_gate_props(name: &str) -> R {
    let gd = gate_data(name)?;
    let r = gd.num_parens_arguments_range();
    Ok([
        gd.name(),
        l(gd.aliases()),
        b(gd.is_noisy_gate()),
        b(gd.is_reset()),
        b(gd.is_single_qubit_gate()),
        b(gd.is_symmetric_gate()),
        b(gd.is_two_qubit_gate()),
        b(gd.is_unitary()),
        format!("{}..{}", r.start, r.end),
        b(gd.produces_measurements()),
        b(gd.takes_measurement_record_targets()),
        b(gd.takes_pauli_targets()),
        fmt_unitary(gd.unitary_matrix()),
        fmt_flows(gd.flows()),
        fmt_opt_gate(gd.inverse()),
        gd.generalized_inverse().name(),
        fmt_opt_gate(gd.hadamard_conjugated(false)),
        fmt_opt_gate(gd.hadamard_conjugated(true)),
    ]
    .join("|"))
}

fn fmt_target(t: GateTarget) -> String {
    let qv = match t.qubit_value() {
        None => "None".to_string(),
        Some(q) => q.to_string(),
    };
    let preds = format!(
        "{}{}{}{}{}{}{}{}",
        b(t.is_qubit_target()),
        b(t.is_x_target()),
        b(t.is_y_target()),
        b(t.is_z_target()),
        b(t.is_inverted_result_target()),
        b(t.is_measurement_record_target()),
        b(t.is_combiner()),
        b(t.is_sweep_bit_target()),
    );
    [
        format!("{t:?}"),
        t.value().to_string(),
        qv,
        t.pauli_type().to_string(),
        preds,
    ]
    .join("|")
}

fn a_u32(a: &[String], i: usize) -> Result<u32, Box<dyn Error>> {
    Ok(arg(a, i)?.parse()?)
}

fn a_i32(a: &[String], i: usize) -> Result<i32, Box<dyn Error>> {
    Ok(arg(a, i)?.parse()?)
}

pub fn run(op: &str, a: &[String]) -> Option<R> {
    Some(match op {
        "g.all_keys" => (|| {
            let all = all_gate_data();
            if all != GateData::all() {
                return fail("all_gate_data() != GateData::all()");
            }
            for (k, v) in &all {
                if gate_data(k)? != *v {
                    return fail(format!("gate_data({k:?}) != all[{k:?}]"));
                }
            }
            Ok(l(all.iter().map(|(k, v)| format!("{k}:{}", v.name()))))
        })(),
        "g.data_props" => (|| fmt_gate_props(arg(a, 0)?))(),
        "g.data_ctor" => (|| {
            let s = arg(a, 0)?;
            let gd = GateData::new(s)?;
            let parsed = GateData::from_str(s)?;
            if gd != parsed {
                return fail("GateData::new != GateData::from_str");
            }
            Ok(gd.name())
        })(),
        "g.data_tableau" => (|| {
            let gd = gate_data(arg(a, 0)?)?;
            Ok(match gd.tableau() {
                None => "None".to_string(),
                Some(t) => t.to_string(),
            })
        })(),
        "g.data_eq" => (|| {
            let x = gate_data(arg(a, 0)?)?;
            let y = gate_data(arg(a, 1)?)?;
            Ok(format!("{}{}", b(x == y), b(x != y)))
        })(),
        "g.t_from_int" => (|| {
            let n = a_u32(a, 0)?;
            let t = GateTarget::new(n)?;
            let q = GateTarget::qubit(n)?;
            if t != q {
                return fail("GateTarget::new(u32) != GateTarget::qubit(u32)");
            }
            Ok(fmt_target(t))
        })(),
        "g.t_from_str" => (|| {
            let s = arg(a, 0)?;
            let t = GateTarget::new(s)?;
            let p = GateTarget::from_str(s)?;
            let owned = GateTarget::new(s.to_string())?;
            if t != p || t != owned {
                return fail("GateTarget::new(&str) != GateTarget::from_str / String");
            }
            Ok(fmt_target(t))
        })(),
        "g.t_from_target" => (|| {
            let existing = GateTarget::new(arg(a, 0)?)?;
            let existing_ref: &GateTarget = &existing;
            let wrapped = GateTarget::new(existing)?;
            let wrapped_ref = GateTarget::new(existing_ref)?;
            if wrapped != wrapped_ref {
                return fail("GateTarget::new(t) != GateTarget::new(&t)");
            }
            Ok(fmt_target(wrapped))
        })(),
        "g.t_eq" => (|| {
            let x = GateTarget::new(arg(a, 0)?)?;
            let y = GateTarget::new(arg(a, 1)?)?;
            Ok(format!("{}{}", b(x == y), b(x != y)))
        })(),
        "g.t_combiner" => (|| {
            let t = target_combiner();
            if t != GateTarget::combiner() {
                return fail("target_combiner() != GateTarget::combiner()");
            }
            Ok(fmt_target(t))
        })(),
        "g.t_rec" => (|| {
            let lb = a_i32(a, 0)?;
            let t = target_rec(lb)?;
            if t != GateTarget::rec(lb)? {
                return fail("target_rec != GateTarget::rec");
            }
            Ok(fmt_target(t))
        })(),
        "g.t_sweep" => (|| {
            let idx = a_u32(a, 0)?;
            let t = target_sweep_bit(idx)?;
            if t != GateTarget::sweep_bit(idx)? {
                return fail("target_sweep_bit != GateTarget::sweep_bit");
            }
            Ok(fmt_target(t))
        })(),
        "g.t_inv_int" => (|| Ok(fmt_target(target_inv(a_u32(a, 0)?)?)))(),
        "g.t_inv_target" => (|| {
            let base = GateTarget::new(arg(a, 0)?)?;
            let base_ref: &GateTarget = &base;
            let t = target_inv(base)?;
            if t != target_inv(base_ref)? {
                return fail("target_inv(t) != target_inv(&t)");
            }
            Ok(fmt_target(t))
        })(),
        "g.t_xyz_int" => (|| {
            let axis = arg(a, 0)?;
            let q = a_u32(a, 1)?;
            let inv = a_bool(a, 2)?;
            let t = match axis {
                "x" => {
                    let t = target_x(q, inv)?;
                    if !inv && t != GateTarget::x(q)? {
                        return fail("target_x != GateTarget::x");
                    }
                    t
                }
                "y" => {
                    let t = target_y(q, inv)?;
                    if !inv && t != GateTarget::y(q)? {
                        return fail("target_y != GateTarget::y");
                    }
                    t
                }
                "z" => {
                    let t = target_z(q, inv)?;
                    if !inv && t != GateTarget::z(q)? {
                        return fail("target_z != GateTarget::z");
                    }
                    t
                }
                other => return fail(format!("unknown axis {other:?}")),
            };
            Ok(fmt_target(t))
        })(),
        "g.t_xyz_target" => (|| {
            let axis = arg(a, 0)?;
            let base = GateTarget::new(arg(a, 1)?)?;
            let base_ref: &GateTarget = &base;
            let inv = a_bool(a, 2)?;
            let (t, t_ref) = match axis {
                "x" => (target_x(base, inv)?, target_x(base_ref, inv)?),
                "y" => (target_y(base, inv)?, target_y(base_ref, inv)?),
                "z" => (target_z(base, inv)?, target_z(base_ref, inv)?),
                other => return fail(format!("unknown axis {other:?}")),
            };
            if t != t_ref {
                return fail("target_{x,y,z}(t) != target_{x,y,z}(&t)");
            }
            Ok(fmt_target(t))
        })(),
        "g.t_pauli_str" => (|| {
            let q = a_u32(a, 0)?;
            let p = arg(a, 1)?;
            let inv = a_bool(a, 2)?;
            let res = target_pauli(q, p, inv);
            let res_owned = target_pauli(q, p.to_string(), inv);
            match (&res, &res_owned) {
                (Ok(x), Ok(y)) if x == y => {}
                (Err(_), Err(_)) => {}
                _ => return fail("target_pauli(&str) != target_pauli(String)"),
            }
            // Cross-check char impl when input is a single Unicode scalar value.
            let mut chars = p.chars();
            if let (Some(ch), None) = (chars.next(), chars.next()) {
                let res_ch = target_pauli(q, ch, inv);
                match (&res, &res_ch) {
                    (Ok(x), Ok(y)) if x == y => {}
                    (Err(_), Err(_)) => {}
                    _ => return fail("target_pauli(&str) != target_pauli(char)"),
                }
            }
            Ok(fmt_target(res?))
        })(),
        "g.t_pauli_int" => (|| {
            let q = a_u32(a, 0)?;
            let p = a_i32(a, 1)?;
            let inv = a_bool(a, 2)?;
            Ok(fmt_target(target_pauli(q, p, inv)?))
        })(),
        "g.t_combined_ps" => (|| {
            let ps = PauliString::from_str(arg(a, 0)?)?;
            let inv = a_bool(a, 1)?;
            let out = target_combined_paulis(&ps, inv)?;
            let out_val = target_combined_paulis(ps, inv)?;
            if out != out_val {
                return fail("target_combined_paulis(&ps) != target_combined_paulis(ps)");
            }
            Ok(l(out.into_iter().map(fmt_target)))
        })(),
        "g.t_combined_list" => (|| {
            let toks = arg(a, 0)?;
            let inv = a_bool(a, 1)?;
            let ts: Vec<GateTarget> = toks
                .split_whitespace()
                .map(GateTarget::new)
                .collect::<Result<_, _>>()?;
            let out_slice = target_combined_paulis(ts.as_slice(), inv)?;
            let out_vec = target_combined_paulis(ts, inv)?;
            if out_slice != out_vec {
                return fail("target_combined_paulis(&[..]) != target_combined_paulis(Vec)");
            }
            Ok(l(out_slice.into_iter().map(fmt_target)))
        })(),
        _ => return None,
    })
}
