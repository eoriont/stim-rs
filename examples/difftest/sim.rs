//! Simulator ops: TableauSimulator and FlipSimulator (mirrors tools/difftest/areas/sim.py).
use crate::common::*;
use std::error::Error;
use stim_rs::*;

fn dec_circ(s: &str) -> String {
    s.replace("@@", "\n")
}

fn parse_bool_str(s: &str) -> Result<bool, Box<dyn Error>> {
    match s {
        "True" | "1" | "true" => Ok(true),
        "False" | "0" | "false" => Ok(false),
        other => fail(format!("bad bool {other:?}")),
    }
}

fn parse_opt_usize(s: &str) -> Result<Option<usize>, Box<dyn Error>> {
    if s == "None" {
        Ok(None)
    } else {
        Ok(Some(s.parse()?))
    }
}

fn parse_opt_u64(s: &str) -> Result<Option<u64>, Box<dyn Error>> {
    if s == "None" {
        Ok(None)
    } else {
        Ok(Some(s.parse()?))
    }
}

fn from_hex(s: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    if !s.len().is_multiple_of(2) {
        return fail("odd hex length");
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    for i in (0..s.len()).step_by(2) {
        out.push(u8::from_str_radix(&s[i..i + 2], 16)?);
    }
    Ok(out)
}

fn decode_f32_le(hex_str: &str) -> Result<f32, Box<dyn Error>> {
    let bytes = from_hex(hex_str)?;
    let arr: [u8; 4] = bytes.try_into().map_err(|_| "expected 4 bytes for f32")?;
    Ok(f32::from_le_bytes(arr))
}

fn decode_sv_f32(spec: &str) -> Result<Vec<(f32, f32)>, Box<dyn Error>> {
    if spec.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for pair in spec.split(',') {
        let (re_h, im_h) = pair.split_once(':').ok_or("bad complex pair")?;
        out.push((decode_f32_le(re_h)?, decode_f32_le(im_h)?));
    }
    Ok(out)
}

fn make_tableau_from_spec(n: usize, circ_text: &str) -> Result<Tableau, Box<dyn Error>> {
    if n == 0 {
        return Ok(Tableau::new(0)?);
    }
    let c = Circuit::from_text(&dec_circ(circ_text))?;
    Ok(Tableau::from_circuit(
        &c,
        TableauFromCircuitOptions::default(),
    )?)
}

fn run_tab_seq(sim: &mut TableauSimulator, seq: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let mut out = Vec::new();
    if seq.is_empty() {
        return Ok(out);
    }
    for line in seq.split('\n') {
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('|').collect();
        let cmd = parts[0];
        match cmd {
            "GATE1" => {
                let name = parts[1];
                let qs: Vec<usize> = split_list(parts[2])?;
                match name {
                    "h" => sim.h(&qs)?,
                    "h_xz" => sim.h_xz(&qs)?,
                    "h_xy" => sim.h_xy(&qs)?,
                    "h_yz" => sim.h_yz(&qs)?,
                    "c_xyz" => sim.c_xyz(&qs)?,
                    "c_zyx" => sim.c_zyx(&qs)?,
                    "x" => sim.x(&qs)?,
                    "y" => sim.y(&qs)?,
                    "z" => sim.z(&qs)?,
                    "s" => sim.s(&qs)?,
                    "s_dag" => sim.s_dag(&qs)?,
                    "sqrt_x" => sim.sqrt_x(&qs)?,
                    "sqrt_x_dag" => sim.sqrt_x_dag(&qs)?,
                    "sqrt_y" => sim.sqrt_y(&qs)?,
                    "sqrt_y_dag" => sim.sqrt_y_dag(&qs)?,
                    "reset" => sim.reset(&qs)?,
                    "reset_x" => sim.reset_x(&qs)?,
                    "reset_y" => sim.reset_y(&qs)?,
                    "reset_z" => sim.reset_z(&qs)?,
                    other => return fail(format!("unknown GATE1 {other}")),
                }
            }
            "GATE2" => {
                let name = parts[1];
                let qs: Vec<usize> = split_list(parts[2])?;
                match name {
                    "swap" => sim.swap(&qs)?,
                    "iswap" => sim.iswap(&qs)?,
                    "iswap_dag" => sim.iswap_dag(&qs)?,
                    "cnot" => sim.cnot(&qs)?,
                    "cx" => sim.cx(&qs)?,
                    "zcx" => sim.zcx(&qs)?,
                    "cy" => sim.cy(&qs)?,
                    "zcy" => sim.zcy(&qs)?,
                    "cz" => sim.cz(&qs)?,
                    "zcz" => sim.zcz(&qs)?,
                    "xcx" => sim.xcx(&qs)?,
                    "xcy" => sim.xcy(&qs)?,
                    "xcz" => sim.xcz(&qs)?,
                    "ycx" => sim.ycx(&qs)?,
                    "ycy" => sim.ycy(&qs)?,
                    "ycz" => sim.ycz(&qs)?,
                    other => return fail(format!("unknown GATE2 {other}")),
                }
            }
            "NOISE" => {
                let name = parts[1];
                let p: f64 = parts[2].parse()?;
                let qs: Vec<usize> = split_list(parts[3])?;
                match name {
                    "depolarize1" => sim.depolarize1(&qs, p)?,
                    "depolarize2" => sim.depolarize2(&qs, p)?,
                    "x_error" => sim.x_error(&qs, p)?,
                    "y_error" => sim.y_error(&qs, p)?,
                    "z_error" => sim.z_error(&qs, p)?,
                    other => return fail(format!("unknown NOISE {other}")),
                }
            }
            "DO_CIRC" => {
                let c = Circuit::from_text(&dec_circ(parts[1]))?;
                sim.do_operation(&c)?;
            }
            "DO_CIRC2" => {
                let c = Circuit::from_text(&dec_circ(parts[1]))?;
                sim.do_circuit(&c)?;
            }
            "DO_PS" => {
                let ps: PauliString = parts[1].parse()?;
                sim.do_operation(&ps)?;
            }
            "DO_PS2" => {
                let ps: PauliString = parts[1].parse()?;
                sim.do_pauli_string(&ps)?;
            }
            "DO_INST" => {
                let c = Circuit::from_text(&dec_circ(parts[1]))?;
                match c.get(0).ok_or("empty circuit")? {
                    CircuitItem::Instruction(inst) => sim.do_operation(&inst)?,
                    CircuitItem::RepeatBlock(_) => return fail("unexpected repeat block"),
                }
            }
            "DO_REP" => {
                let reps: u64 = parts[1].parse()?;
                let body = Circuit::from_text(&dec_circ(parts[2]))?;
                let rb = CircuitRepeatBlock::new(reps, body, "")?;
                sim.do_operation(&rb)?;
            }
            "DO_TAB" => {
                let n: usize = parts[1].parse()?;
                let tab = make_tableau_from_spec(n, parts[2])?;
                let qs: Vec<usize> = split_list(parts[3])?;
                sim.do_tableau(&tab, &qs)?;
            }
            "M" => {
                let res = sim.measure(parts[1].parse()?)?;
                out.push(format!("M:{}", b(res)));
            }
            "MM" => {
                let qs: Vec<usize> = split_list(parts[1])?;
                let res = sim.measure_many(&qs)?;
                out.push(format!("MM:{}", bits(res)));
            }
            "MK" => {
                let (res, kick) = sim.measure_kickback(parts[1].parse()?)?;
                let ks = match kick {
                    Some(p) => p.to_string(),
                    None => "None".to_string(),
                };
                out.push(format!("MK:{}:{}", b(res), ks));
            }
            "MO" => {
                let ps: PauliString = parts[1].parse()?;
                let p: f64 = parts[2].parse()?;
                let res = sim.measure_observable(&ps, p)?;
                out.push(format!("MO:{}", b(res)));
            }
            "PX" => out.push(format!("PX:{}", sim.peek_x(parts[1].parse()?))),
            "PY" => out.push(format!("PY:{}", sim.peek_y(parts[1].parse()?))),
            "PZ" => out.push(format!("PZ:{}", sim.peek_z(parts[1].parse()?))),
            "PB" => out.push(format!("PB:{}", sim.peek_bloch(parts[1].parse()?))),
            "PO" => {
                let ps: PauliString = parts[1].parse()?;
                out.push(format!("PO:{}", sim.peek_observable_expectation(&ps)?));
            }
            "PSX" => {
                let desired = parse_bool_str(parts[1])?;
                let qs: Vec<usize> = split_list(parts[2])?;
                sim.postselect_x(&qs, desired)?;
            }
            "PSY" => {
                let desired = parse_bool_str(parts[1])?;
                let qs: Vec<usize> = split_list(parts[2])?;
                sim.postselect_y(&qs, desired)?;
            }
            "PSZ" => {
                let desired = parse_bool_str(parts[1])?;
                let qs: Vec<usize> = split_list(parts[2])?;
                sim.postselect_z(&qs, desired)?;
            }
            "PSO" => {
                let desired = parse_bool_str(parts[1])?;
                let ps: PauliString = parts[2].parse()?;
                sim.postselect_observable(&ps, desired)?;
            }
            "NQ" => out.push(format!("NQ:{}", sim.num_qubits())),
            "SET_NQ" => sim.set_num_qubits(parts[1].parse()?)?,
            "CS" => {
                let stabs = sim.canonical_stabilizers()?;
                out.push(format!("CS:{}", l(stabs.iter().map(|s| s.to_string()))));
            }
            "CIT" => out.push(format!("CIT:{}", sim.current_inverse_tableau())),
            "SIT" => {
                let n: usize = parts[1].parse()?;
                let tab = make_tableau_from_spec(n, parts[2])?;
                sim.set_inverse_tableau(&tab);
            }
            "CMR" => out.push(format!("CMR:{}", bits(sim.current_measurement_record()))),
            "SV" => {
                let sv = sim.state_vector(parts[1])?;
                out.push(format!(
                    "SV:{}",
                    l(sv.iter().map(|&(re, im)| c(re as f64, im as f64)))
                ));
            }
            "SET_SV" => {
                let sv = decode_sv_f32(parts[2])?;
                sim.set_state_from_state_vector(&sv, parts[1])?;
            }
            "SET_STAB" => {
                let allow_red = parse_bool_str(parts[1])?;
                let allow_under = parse_bool_str(parts[2])?;
                let stabs: Vec<PauliString> = if parts[3].is_empty() {
                    Vec::new()
                } else {
                    parts[3]
                        .split(',')
                        .map(|s| s.parse())
                        .collect::<Result<Vec<_>, _>>()?
                };
                sim.set_state_from_stabilizers(&stabs, allow_red, allow_under)?;
            }
            other => return fail(format!("unknown tab cmd {other}")),
        }
    }
    Ok(out)
}

fn fmt_bit_table_packed(bt: &BitTable) -> String {
    let rows = bt.rows();
    let stride = bt.row_stride();
    let body = if rows == 0 {
        String::new()
    } else {
        (0..rows)
            .map(|r| hex(bt.row(r)))
            .collect::<Vec<_>>()
            .join("|")
    };
    format!("{rows}x{stride}:{body}")
}

fn fmt_bit_table_bools(bt: &BitTable) -> String {
    let rows = bt.rows();
    let cols = bt.cols();
    let body = if rows == 0 {
        String::new()
    } else {
        (0..rows)
            .map(|r| bits(bt.row_bools(r)))
            .collect::<Vec<_>>()
            .join("|")
    };
    format!("{rows}x{cols}:{body}")
}

fn pack_bools_le(bs: &[bool]) -> Vec<u8> {
    let mut out = vec![0u8; bs.len().div_ceil(8)];
    for (i, &bit) in bs.iter().enumerate() {
        if bit {
            out[i / 8] |= 1 << (i % 8);
        }
    }
    out
}

fn fmt_get_flips(
    bt: &BitTable,
    major: Option<usize>,
    minor: Option<usize>,
    bit_packed: bool,
) -> String {
    match (major, minor) {
        (None, None) => {
            if bit_packed {
                fmt_bit_table_packed(bt)
            } else {
                fmt_bit_table_bools(bt)
            }
        }
        (Some(_), None) => {
            if bit_packed {
                format!("{}:{}", bt.row_stride(), hex(bt.row(0)))
            } else {
                format!("{}:{}", bt.cols(), bits(bt.row_bools(0)))
            }
        }
        (None, Some(_)) => {
            let col_bits: Vec<bool> = (0..bt.rows()).map(|r| bt.get(r, 0)).collect();
            if bit_packed {
                let packed = pack_bools_le(&col_bits);
                format!("{}:{}", packed.len(), hex(&packed))
            } else {
                format!("{}:{}", col_bits.len(), bits(col_bits))
            }
        }
        (Some(_), Some(_)) => b(bt.get(0, 0)),
    }
}

fn fmt_export_slot(opt: &Option<BitTable>, bit_packed: bool) -> String {
    match opt {
        None => "None".to_string(),
        Some(bt) => {
            if bit_packed {
                fmt_bit_table_packed(bt)
            } else {
                fmt_bit_table_bools(bt)
            }
        }
    }
}

fn run_flip_seq(sim: &mut FlipSimulator, seq: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let mut out = Vec::new();
    if seq.is_empty() {
        return Ok(out);
    }
    for line in seq.split('\n') {
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('|').collect();
        let cmd = parts[0];
        match cmd {
            "COUNTS" => out.push(format!(
                "C:{},{},{},{},{}",
                sim.batch_size(),
                sim.num_qubits(),
                sim.num_measurements(),
                sim.num_detectors(),
                sim.num_observables()
            )),
            "DO_CIRC" => {
                let c = Circuit::from_text(&dec_circ(parts[1]))?;
                sim.do_circuit(&c)?;
            }
            "DO_INST" => {
                let c = Circuit::from_text(&dec_circ(parts[1]))?;
                match c.get(0).ok_or("empty circuit")? {
                    CircuitItem::Instruction(inst) => sim.do_instruction(&inst)?,
                    CircuitItem::RepeatBlock(_) => return fail("unexpected repeat block"),
                }
            }
            "DO_REP" => {
                let reps: u64 = parts[1].parse()?;
                let body = Circuit::from_text(&dec_circ(parts[2]))?;
                sim.do_circuit_repeated(&body, reps)?;
            }
            "SET_PF" => {
                let kind = parts[1];
                let val = parts[2];
                let q: usize = parts[3].parse()?;
                let inst: usize = parts[4].parse()?;
                if kind == "int" {
                    let v: u8 = val.parse()?;
                    sim.set_pauli_flip(v, q, inst)?;
                } else if val.len() == 1 && (q + inst).is_multiple_of(2) {
                    let ch = val.chars().next().unwrap();
                    sim.set_pauli_flip(ch, q, inst)?;
                } else {
                    sim.set_pauli_flip(val, q, inst)?;
                }
            }
            "BCAST" => {
                let kind = parts[1];
                let val = parts[2];
                let p: f64 = parts[3].parse()?;
                let rows: usize = parts[4].parse()?;
                let cols: usize = parts[5].parse()?;
                let bytes = from_hex(parts[6])?;
                let mask = BitTable::from_packed(rows, cols, bytes)?;
                if kind == "int" {
                    let v: u8 = val.parse()?;
                    sim.broadcast_pauli_errors(v, &mask, p)?;
                } else {
                    sim.broadcast_pauli_errors(val, &mask, p)?;
                }
            }
            "PEEK_ALL" => {
                let ps = sim.peek_pauli_flips(None)?;
                out.push(format!("PA:{}", l(ps.iter().map(|p| p.to_string()))));
            }
            "PEEK_ONE" => {
                let idx: usize = parts[1].parse()?;
                let one = sim.peek_pauli_flip(idx)?;
                let via_many = sim.peek_pauli_flips(Some(idx))?;
                if via_many.len() != 1 || via_many[0] != one {
                    return fail("peek_pauli_flip vs peek_pauli_flips(Some) mismatch");
                }
                out.push(format!("P1:{one}"));
            }
            "GET_M" | "GET_D" | "GET_O" => {
                let major = parse_opt_usize(parts[1])?;
                let minor = parse_opt_usize(parts[2])?;
                let bp = parse_bool_str(parts[3])?;
                let bt = match cmd {
                    "GET_M" => sim.get_measurement_flips(major, minor)?,
                    "GET_D" => sim.get_detector_flips(major, minor)?,
                    _ => sim.get_observable_flips(major, minor)?,
                };
                out.push(format!("{cmd}:{}", fmt_get_flips(&bt, major, minor, bp)));
            }
            "APP_M2" => {
                let rows: usize = parts[1].parse()?;
                let cols: usize = parts[2].parse()?;
                let bytes = from_hex(parts[3])?;
                let table = BitTable::from_packed(rows, cols, bytes)?;
                sim.append_measurement_flips(&table)?;
            }
            "APP_M1" => {
                let bs: Vec<bool> = parts[1].chars().map(|ch| ch == '1').collect();
                sim.append_measurement_flip(&bs)?;
            }
            "CLEAR" => sim.clear(),
            "BERN" => {
                let n: usize = parts[1].parse()?;
                let p: f64 = parts[2].parse()?;
                let mode = parts[3];
                match mode {
                    "unpacked" => {
                        let res = sim.generate_bernoulli_samples(n, p)?;
                        out.push(format!("BU:{}", bits(res)));
                    }
                    "packed" => {
                        let res = sim.generate_bernoulli_samples_bit_packed(n, p)?;
                        out.push(format!("BP:{}", hex(&res)));
                    }
                    "packed_into" => {
                        let buf_len: usize = parts[4].parse()?;
                        let mut buf = vec![0xAAu8; buf_len];
                        sim.generate_bernoulli_samples_bit_packed_into(n, p, &mut buf)?;
                        out.push(format!("BI:{}", hex(&buf)));
                    }
                    other => return fail(format!("unknown bern mode {other}")),
                }
            }
            "EXPORT" => {
                let transpose = parse_bool_str(parts[1])?;
                let bit_packed = parse_bool_str(parts[2])?;
                let opts = FlipSimulatorExportOptions {
                    transpose,
                    output_xs: parse_bool_str(parts[3])?,
                    output_zs: parse_bool_str(parts[4])?,
                    output_measure_flips: parse_bool_str(parts[5])?,
                    output_detector_flips: parse_bool_str(parts[6])?,
                    output_observable_flips: parse_bool_str(parts[7])?,
                };
                let t = sim.to_bit_tables(opts)?;
                let slots = [
                    fmt_export_slot(&t.xs, bit_packed),
                    fmt_export_slot(&t.zs, bit_packed),
                    fmt_export_slot(&t.measure_flips, bit_packed),
                    fmt_export_slot(&t.detector_flips, bit_packed),
                    fmt_export_slot(&t.observable_flips, bit_packed),
                ];
                out.push(format!("EX:{}", l(slots)));
            }
            other => return fail(format!("unknown flip cmd {other}")),
        }
    }
    Ok(out)
}

fn tab_run(a: &[String]) -> R {
    let mut sim = TableauSimulator::new(Some(a_u64(a, 0)?));
    Ok(run_tab_seq(&mut sim, arg(a, 1)?)?.join("\n"))
}

fn tab_copy(a: &[String]) -> R {
    let mut sim = TableauSimulator::new(Some(a_u64(a, 0)?));
    let mut out = run_tab_seq(&mut sim, arg(a, 1)?)?;
    let copy_rng = a_bool(a, 2)?;
    let copy_seed = parse_opt_u64(arg(a, 3)?)?;
    let mut sim2 = sim.copy(copy_rng, copy_seed)?;
    out.push("---ORIG---".to_string());
    out.extend(run_tab_seq(&mut sim, arg(a, 4)?)?);
    out.push("---COPY---".to_string());
    out.extend(run_tab_seq(&mut sim2, arg(a, 5)?)?);
    Ok(out.join("\n"))
}

fn flip_run(a: &[String]) -> R {
    let opts = FlipSimulatorOptions {
        disable_stabilizer_randomization: a_bool(a, 1)?,
        num_qubits: a_usize(a, 2)?,
        seed: Some(a_u64(a, 3)?),
    };
    let mut sim = FlipSimulator::new(a_usize(a, 0)?, opts)?;
    Ok(run_flip_seq(&mut sim, arg(a, 4)?)?.join("\n"))
}

fn flip_copy(a: &[String]) -> R {
    let opts = FlipSimulatorOptions {
        disable_stabilizer_randomization: a_bool(a, 1)?,
        num_qubits: a_usize(a, 2)?,
        seed: Some(a_u64(a, 3)?),
    };
    let mut sim = FlipSimulator::new(a_usize(a, 0)?, opts)?;
    let mut out = run_flip_seq(&mut sim, arg(a, 4)?)?;
    let copy_rng = a_bool(a, 5)?;
    let copy_seed = parse_opt_u64(arg(a, 6)?)?;
    let mut sim2 = sim.copy(copy_rng, copy_seed)?;
    out.push("---ORIG---".to_string());
    out.extend(run_flip_seq(&mut sim, arg(a, 7)?)?);
    out.push("---COPY---".to_string());
    out.extend(run_flip_seq(&mut sim2, arg(a, 8)?)?);
    Ok(out.join("\n"))
}

pub fn run(op: &str, a: &[String]) -> Option<R> {
    Some(match op {
        "s.tab_seq" | "s.tab_gates" | "s.tab_state" | "s.tab_err" => tab_run(a),
        "s.tab_copy" => tab_copy(a),
        "s.flip_seq" | "s.flip_bernoulli" | "s.flip_export" | "s.flip_err" => flip_run(a),
        "s.flip_copy" => flip_copy(a),
        _ => return None,
    })
}
