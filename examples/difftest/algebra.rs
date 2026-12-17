//! Algebra ops: PauliString, Tableau, and CliffordString (mirrors tools/difftest/areas/algebra.py).
use crate::circuit::parse_targets;
use crate::common::*;
use std::error::Error;
use stim_rs::*;

type C32 = (f32, f32);

fn opt_isize(a: &[String], i: usize) -> Result<Option<isize>, Box<dyn Error>> {
    Ok(a_opt_i64(a, i)?.map(|x| x as isize))
}

fn dec_hex_bytes(s: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    if !s.len().is_multiple_of(2) {
        return fail(format!("odd hex length: {s:?}"));
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    let bytes = s.as_bytes();
    for i in (0..bytes.len()).step_by(2) {
        let pair = std::str::from_utf8(&bytes[i..i + 2])?;
        out.push(u8::from_str_radix(pair, 16)?);
    }
    Ok(out)
}

fn dec_f32(s: &str) -> Result<f32, Box<dyn Error>> {
    let b = dec_hex_bytes(s)?;
    if b.len() != 4 {
        return fail(format!("expected 4 bytes for f32, got {}", b.len()));
    }
    Ok(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn dec_c32(s: &str) -> Result<C32, Box<dyn Error>> {
    let (r, i) = s.split_once(':').ok_or("missing ':' in complex")?;
    Ok((dec_f32(r)?, dec_f32(i)?))
}

fn dec_vec(s: &str) -> Result<Vec<C32>, Box<dyn Error>> {
    if s.is_empty() {
        return Ok(Vec::new());
    }
    s.split_whitespace().map(dec_c32).collect()
}

fn dec_mat(s: &str) -> Result<Vec<Vec<C32>>, Box<dyn Error>> {
    if s == "EMPTY" {
        return Ok(Vec::new());
    }
    s.split(';').map(dec_vec).collect()
}

fn fmt_c32_vec(v: &[C32]) -> String {
    l(v.iter().map(|&(re, im)| c(re as f64, im as f64)))
}

fn fmt_c32_mat(m: &[Vec<C32>]) -> String {
    let rows = m.len();
    let cols = m.first().map_or(0, Vec::len);
    format!("{rows}x{cols}:{}", l(m.iter().map(|r| fmt_c32_vec(r))))
}

fn fmt_tab(t: &Tableau) -> String {
    format!("{}|{t}", t.len())
}

fn tab_from_spec(spec: &str) -> Result<Tableau, Box<dyn Error>> {
    if spec.is_empty() {
        Ok(Tableau::new(0)?)
    } else {
        Ok(Tableau::from_circuit(
            &Circuit::from_text(spec)?,
            TableauFromCircuitOptions::default(),
        )?)
    }
}

fn ps(a: &[String], i: usize) -> Result<PauliString, Box<dyn Error>> {
    Ok(PauliString::from_text(arg(a, i)?)?)
}

fn cs(a: &[String], i: usize) -> Result<CliffordString, Box<dyn Error>> {
    Ok(CliffordString::from_text(arg(a, i)?)?)
}

fn dec_sign(s: &str) -> Result<PauliSign, Box<dyn Error>> {
    match s {
        "+1" => Ok(PauliSign::PlusOne),
        "-1" => Ok(PauliSign::MinusOne),
        "+i" => Ok(PauliSign::PlusI),
        "-i" => Ok(PauliSign::MinusI),
        other => fail(format!("bad sign {other:?}")),
    }
}

fn dec_bool_table(s: &str) -> Result<BitTable, Box<dyn Error>> {
    let (shape_s, body) = s.split_once(':').ok_or("missing ':' in table")?;
    let (r_s, c_s) = shape_s.split_once('x').ok_or("missing 'x' in shape")?;
    let r: usize = r_s.parse()?;
    let cols: usize = c_s.parse()?;
    if r == 0 {
        return Ok(BitTable::new(0, cols));
    }
    let row_strs: Vec<&str> = if body.is_empty() {
        vec![""; r]
    } else {
        body.split('|').collect()
    };
    let rows: Vec<Vec<bool>> = row_strs
        .into_iter()
        .map(|row| row.chars().map(|ch| ch == '1').collect())
        .collect();
    Ok(BitTable::from_rows(&rows, cols)?)
}

fn dec_packed_table(s: &str) -> Result<BitTable, Box<dyn Error>> {
    let (shape_s, body) = s.split_once(':').ok_or("missing ':' in packed table")?;
    let (r_s, c_s) = shape_s.split_once('x').ok_or("missing 'x' in shape")?;
    let r: usize = r_s.parse()?;
    let cols: usize = c_s.parse()?;
    if r == 0 {
        return Ok(BitTable::new(0, cols));
    }
    let row_strs: Vec<&str> = if body.is_empty() {
        vec![""; r]
    } else {
        body.split('|').collect()
    };
    let mut data = Vec::new();
    for rs in row_strs {
        data.extend(dec_hex_bytes(rs)?);
    }
    Ok(BitTable::from_packed(r, cols, data)?)
}

fn fmt_bt_unpacked(t: &BitTable) -> String {
    let rows: Vec<String> = (0..t.rows()).map(|r| bits(t.row_bools(r))).collect();
    format!("{}x{}:{}", t.rows(), t.cols(), rows.join("|"))
}

fn fmt_bt_packed(t: &BitTable) -> String {
    let rows: Vec<String> = (0..t.rows()).map(|r| hex(t.row(r))).collect();
    format!("{}x{}:{}", t.rows(), t.row_stride(), rows.join("|"))
}

pub fn run(op: &str, a: &[String]) -> Option<R> {
    Some(match op {
        // ---- PauliString ----
        "al.ps_from_text" => (|| Ok(ps(a, 0)?.to_string()))(),
        "al.ps_new" => (|| Ok(PauliString::new(a_usize(a, 0)?)?.to_string()))(),
        "al.ps_from_paulis" => (|| {
            let vals: Vec<u8> = split_list(arg(a, 0)?)?;
            Ok(PauliString::from_paulis(&vals)?.to_string())
        })(),
        "al.ps_from_chars" => (|| {
            let chars: Vec<char> = arg(a, 0)?.chars().collect();
            Ok(PauliString::from_chars(&chars)?.to_string())
        })(),
        "al.ps_from_qubit_map" => (|| {
            let spec = arg(a, 0)?;
            let mut entries = Vec::new();
            if !spec.is_empty() {
                for pair in spec.split(';') {
                    let (k, v) = pair.split_once(':').ok_or("bad map entry")?;
                    entries.push((k.parse::<usize>()?, v.parse::<u8>()?));
                }
            }
            Ok(PauliString::from_qubit_map(entries)?.to_string())
        })(),
        "al.ps_from_pauli_groups" => (|| {
            let spec = arg(a, 0)?;
            let mut groups: Vec<(u8, Vec<usize>)> = Vec::new();
            if !spec.is_empty() {
                for grp in spec.split(';') {
                    let (p_s, qs_s) = grp.split_once(':').ok_or("bad group entry")?;
                    let p: u8 = p_s.parse()?;
                    let qs: Vec<usize> = split_list(qs_s)?;
                    groups.push((p, qs));
                }
            }
            Ok(PauliString::from_pauli_groups(groups)?.to_string())
        })(),
        "al.ps_props" => (|| {
            let p = ps(a, 0)?;
            let cp = p.copy();
            Ok(format!(
                "{p}|{}|{}|{}|{}|{cp}",
                p.len(),
                p.weight(),
                p.sign(),
                b(cp == p)
            ))
        })(),
        "al.ps_set_sign" => (|| {
            let mut p = ps(a, 0)?;
            let (re, im) = dec_c32(arg(a, 1)?)?;
            p.set_sign_complex(re, im)?;
            Ok(format!("{p}|{}", p.sign()))
        })(),
        "al.ps_get" => (|| {
            let p = ps(a, 0)?;
            let idx = a_i64(a, 1)? as isize;
            Ok(p.get_signed(idx)?.to_string())
        })(),
        "al.ps_slice" => (|| {
            let p = ps(a, 0)?;
            Ok(
                p.slice(opt_isize(a, 1)?, opt_isize(a, 2)?, opt_isize(a, 3)?)?
                    .to_string(),
            )
        })(),
        "al.ps_set_int" => (|| {
            let mut p = ps(a, 0)?;
            let idx = a_i64(a, 1)? as isize;
            let val: u8 = arg(a, 2)?.parse()?;
            p.set_signed(idx, val)?;
            Ok(p.to_string())
        })(),
        "al.ps_set_char" => (|| {
            let mut p = ps(a, 0)?;
            let idx = a_i64(a, 1)? as isize;
            let ch = arg(a, 2)?.chars().next().ok_or("empty char")?;
            p.set_char_signed(idx, ch)?;
            Ok(p.to_string())
        })(),
        "al.ps_add" => (|| Ok((&ps(a, 0)? + &ps(a, 1)?).to_string()))(),
        "al.ps_iadd" => (|| {
            let mut p = ps(a, 0)?;
            p += &ps(a, 1)?;
            Ok(p.to_string())
        })(),
        "al.ps_mul_ps" => (|| Ok((&ps(a, 0)? * &ps(a, 1)?).to_string()))(),
        "al.ps_imul_ps" => (|| {
            let mut p = ps(a, 0)?;
            p *= &ps(a, 1)?;
            Ok(p.to_string())
        })(),
        "al.ps_mul_scalar" => (|| {
            let p = ps(a, 0)?;
            let (re, im) = dec_c32(arg(a, 1)?)?;
            let res = p.mul_complex(re, im)?;
            if let Ok(sign) = PauliSign::from_complex(re, im) {
                assert_eq!(&p * sign, res);
            }
            Ok(res.to_string())
        })(),
        "al.ps_rmul_scalar" => (|| {
            let p = ps(a, 0)?;
            let (re, im) = dec_c32(arg(a, 1)?)?;
            let res = p.mul_complex(re, im)?;
            if let Ok(sign) = PauliSign::from_complex(re, im) {
                assert_eq!(sign * &p, res);
            }
            Ok(res.to_string())
        })(),
        "al.ps_imul_scalar" => (|| {
            let mut p = ps(a, 0)?;
            let (re, im) = dec_c32(arg(a, 1)?)?;
            let mut p2 = p.clone();
            p.mul_complex_assign(re, im)?;
            if let Ok(sign) = PauliSign::from_complex(re, im) {
                p2 *= sign;
                assert_eq!(p2, p);
            }
            Ok(p.to_string())
        })(),
        "al.ps_mul_int" => (|| {
            let p = ps(a, 0)?;
            let k = a_usize(a, 1)?;
            Ok((&p * k).to_string())
        })(),
        "al.ps_rmul_int" => (|| {
            let p = ps(a, 0)?;
            let k = a_usize(a, 1)?;
            Ok((k * &p).to_string())
        })(),
        "al.ps_imul_int" => (|| {
            let mut p = ps(a, 0)?;
            p *= a_usize(a, 1)?;
            Ok(p.to_string())
        })(),
        "al.ps_div_scalar" => (|| {
            let p = ps(a, 0)?;
            let (re, im) = dec_c32(arg(a, 1)?)?;
            let res = p.div_complex(re, im)?;
            if let Ok(sign) = PauliSign::from_complex(re, im) {
                assert_eq!(&p / sign, res);
            }
            Ok(res.to_string())
        })(),
        "al.ps_idiv_scalar" => (|| {
            let mut p = ps(a, 0)?;
            let (re, im) = dec_c32(arg(a, 1)?)?;
            let mut p2 = p.clone();
            p.div_complex_assign(re, im)?;
            if let Ok(sign) = PauliSign::from_complex(re, im) {
                p2 /= sign;
                assert_eq!(p2, p);
            }
            Ok(p.to_string())
        })(),
        "al.ps_neg" => (|| Ok((-&ps(a, 0)?).to_string()))(),
        "al.ps_eq" => (|| {
            let (x, y) = (ps(a, 0)?, ps(a, 1)?);
            Ok(format!("{}{}", b(x == y), b(x != y)))
        })(),
        "al.ps_commutes" => (|| Ok(b(ps(a, 0)?.commutes(&ps(a, 1)?))))(),
        "al.ps_pauli_indices" => (|| Ok(ints(ps(a, 0)?.pauli_indices(arg(a, 1)?)?)))(),
        "al.ps_extended_product" => (|| {
            let (ph, prod) = ps(a, 0)?.extended_product(&ps(a, 1)?);
            let (re, im) = ph.to_complex();
            Ok(format!("{}|{prod}", c(re as f64, im as f64)))
        })(),
        "al.ps_after_circuit" => (|| {
            let p = ps(a, 0)?;
            let circ = Circuit::from_text(arg(a, 1)?)?;
            Ok(p.after(&circ)?.to_string())
        })(),
        "al.ps_before_circuit" => (|| {
            let p = ps(a, 0)?;
            let circ = Circuit::from_text(arg(a, 1)?)?;
            Ok(p.before(&circ)?.to_string())
        })(),
        "al.ps_after_inst" => (|| {
            let p = ps(a, 0)?;
            let inst = CircuitInstruction::new(
                arg(a, 1)?,
                &parse_targets(arg(a, 2)?)?,
                &split_list::<f64>(arg(a, 3)?)?,
                "",
            )?;
            Ok(p.after_instruction(&inst)?.to_string())
        })(),
        "al.ps_before_inst" => (|| {
            let p = ps(a, 0)?;
            let inst = CircuitInstruction::new(
                arg(a, 1)?,
                &parse_targets(arg(a, 2)?)?,
                &split_list::<f64>(arg(a, 3)?)?,
                "",
            )?;
            Ok(p.before_instruction(&inst)?.to_string())
        })(),
        "al.ps_after_tableau" => (|| {
            let p = ps(a, 0)?;
            let t = tab_from_spec(arg(a, 1)?)?;
            let tgs: Vec<usize> = split_list(arg(a, 2)?)?;
            Ok(p.after_tableau(&t, &tgs)?.to_string())
        })(),
        "al.ps_before_tableau" => (|| {
            let p = ps(a, 0)?;
            let t = tab_from_spec(arg(a, 1)?)?;
            let tgs: Vec<usize> = split_list(arg(a, 2)?)?;
            Ok(p.before_tableau(&t, &tgs)?.to_string())
        })(),
        "al.ps_to_numpy" => (|| {
            let p = ps(a, 0)?;
            if a_bool(a, 1)? {
                let (xs, zs) = p.to_numpy_bit_packed();
                Ok(format!(
                    "{}:{}|{}:{}",
                    xs.len(),
                    hex(&xs),
                    zs.len(),
                    hex(&zs)
                ))
            } else {
                let (xs, zs) = p.to_numpy();
                Ok(format!(
                    "{}:{}|{}:{}",
                    xs.len(),
                    bits(&xs),
                    zs.len(),
                    bits(&zs)
                ))
            }
        })(),
        "al.ps_from_numpy" => (|| {
            let xs: Vec<bool> = arg(a, 0)?.chars().map(|ch| ch == '1').collect();
            let zs: Vec<bool> = arg(a, 1)?.chars().map(|ch| ch == '1').collect();
            let sign = dec_sign(arg(a, 2)?)?;
            Ok(PauliString::from_numpy(&xs, &zs, sign)?.to_string())
        })(),
        "al.ps_from_numpy_packed" => (|| {
            let xs = dec_hex_bytes(arg(a, 0)?)?;
            let zs = dec_hex_bytes(arg(a, 1)?)?;
            let nq = a_usize(a, 2)?;
            let sign = dec_sign(arg(a, 3)?)?;
            Ok(PauliString::from_numpy_bit_packed(&xs, &zs, nq, sign)?.to_string())
        })(),
        "al.ps_to_tableau" => (|| Ok(fmt_tab(&ps(a, 0)?.to_tableau())))(),
        "al.ps_to_unitary_matrix" => (|| {
            let m = ps(a, 0)?.to_unitary_matrix(arg(a, 1)?)?;
            Ok(fmt_c32_mat(&m))
        })(),
        "al.ps_from_unitary_matrix" => (|| {
            let m = dec_mat(arg(a, 0)?)?;
            let p = PauliString::from_unitary_matrix(&m, arg(a, 1)?, a_bool(a, 2)?)?;
            Ok(p.to_string())
        })(),
        "al.ps_iter_all" => (|| {
            let opts = PauliStringIterOptions {
                min_weight: a_usize(a, 1)?,
                max_weight: opt_isize(a, 2)?,
                allowed_paulis: arg(a, 3)?.to_string(),
            };
            let it = PauliString::iter_all(a_usize(a, 0)?, opts)?;
            Ok(l(it.map(|p| p.to_string())))
        })(),

        // ---- Tableau ----
        "al.tab_new" => (|| Ok(fmt_tab(&Tableau::new(a_usize(a, 0)?)?)))(),
        "al.tab_from_named_gate" => (|| Ok(fmt_tab(&Tableau::from_named_gate(arg(a, 0)?)?)))(),
        "al.tab_from_circuit" => (|| {
            let circ = Circuit::from_text(arg(a, 0)?)?;
            let opts = TableauFromCircuitOptions {
                ignore_noise: a_bool(a, 1)?,
                ignore_measurement: a_bool(a, 2)?,
                ignore_reset: a_bool(a, 3)?,
            };
            Ok(fmt_tab(&Tableau::from_circuit(&circ, opts)?))
        })(),
        "al.tab_from_conjugated_generators" => (|| {
            let xs_s = arg(a, 0)?;
            let zs_s = arg(a, 1)?;
            let xs: Vec<PauliString> = if xs_s.is_empty() {
                Vec::new()
            } else {
                xs_s.split(';')
                    .map(PauliString::from_text)
                    .collect::<Result<_, _>>()?
            };
            let zs: Vec<PauliString> = if zs_s.is_empty() {
                Vec::new()
            } else {
                zs_s.split(';')
                    .map(PauliString::from_text)
                    .collect::<Result<_, _>>()?
            };
            Ok(fmt_tab(&Tableau::from_conjugated_generators(&xs, &zs)?))
        })(),
        "al.tab_from_stabilizers" => (|| {
            let stabs_s = arg(a, 0)?;
            let stabs: Vec<PauliString> = if stabs_s.is_empty() {
                Vec::new()
            } else {
                stabs_s
                    .split(';')
                    .map(PauliString::from_text)
                    .collect::<Result<_, _>>()?
            };
            let t = Tableau::from_stabilizers(&stabs, a_bool(a, 1)?, a_bool(a, 2)?)?;
            Ok(fmt_tab(&t))
        })(),
        "al.tab_from_state_vector" => (|| {
            let vec = dec_vec(arg(a, 0)?)?;
            Ok(fmt_tab(&Tableau::from_state_vector(&vec, arg(a, 1)?)?))
        })(),
        "al.tab_from_unitary_matrix" => (|| {
            let mat = dec_mat(arg(a, 0)?)?;
            Ok(fmt_tab(&Tableau::from_unitary_matrix(&mat, arg(a, 1)?)?))
        })(),
        "al.tab_to_numpy" => (|| {
            let t = tab_from_spec(arg(a, 0)?)?;
            if a_bool(a, 1)? {
                let np = t.to_numpy_bit_packed();
                Ok([
                    fmt_bt_packed(&np.x2x),
                    fmt_bt_packed(&np.x2z),
                    fmt_bt_packed(&np.z2x),
                    fmt_bt_packed(&np.z2z),
                    format!("{}:{}", np.x_signs.len(), hex(&np.x_signs)),
                    format!("{}:{}", np.z_signs.len(), hex(&np.z_signs)),
                ]
                .join("#"))
            } else {
                let np = t.to_numpy();
                Ok([
                    fmt_bt_unpacked(&np.x2x),
                    fmt_bt_unpacked(&np.x2z),
                    fmt_bt_unpacked(&np.z2x),
                    fmt_bt_unpacked(&np.z2z),
                    format!("{}:{}", np.x_signs.len(), bits(&np.x_signs)),
                    format!("{}:{}", np.z_signs.len(), bits(&np.z_signs)),
                ]
                .join("#"))
            }
        })(),
        "al.tab_from_numpy" => (|| {
            let x2x = dec_bool_table(arg(a, 0)?)?;
            let x2z = dec_bool_table(arg(a, 1)?)?;
            let z2x = dec_bool_table(arg(a, 2)?)?;
            let z2z = dec_bool_table(arg(a, 3)?)?;
            let xs: Option<Vec<bool>> = match arg(a, 4)? {
                "None" => None,
                s => Some(s.chars().map(|ch| ch == '1').collect()),
            };
            let zs: Option<Vec<bool>> = match arg(a, 5)? {
                "None" => None,
                s => Some(s.chars().map(|ch| ch == '1').collect()),
            };
            let t = Tableau::from_numpy(&x2x, &x2z, &z2x, &z2z, xs.as_deref(), zs.as_deref())?;
            Ok(fmt_tab(&t))
        })(),
        "al.tab_from_numpy_packed" => (|| {
            let x2x = dec_packed_table(arg(a, 0)?)?;
            let x2z = dec_packed_table(arg(a, 1)?)?;
            let z2x = dec_packed_table(arg(a, 2)?)?;
            let z2z = dec_packed_table(arg(a, 3)?)?;
            let xs: Option<Vec<u8>> = match arg(a, 4)? {
                "None" => None,
                s => Some(dec_hex_bytes(s)?),
            };
            let zs: Option<Vec<u8>> = match arg(a, 5)? {
                "None" => None,
                s => Some(dec_hex_bytes(s)?),
            };
            let t = Tableau::from_numpy_bit_packed(
                &x2x,
                &x2z,
                &z2x,
                &z2z,
                xs.as_deref(),
                zs.as_deref(),
            )?;
            Ok(fmt_tab(&t))
        })(),
        "al.tab_props" => (|| {
            let t = tab_from_spec(arg(a, 0)?)?;
            let cp = t.copy();
            Ok(format!("{}|{t}|{}", t.len(), b(cp == t)))
        })(),
        "al.tab_call" => (|| {
            let t = tab_from_spec(arg(a, 0)?)?;
            Ok(t.call(&ps(a, 1)?)?.to_string())
        })(),
        "al.tab_add" => (|| {
            Ok(fmt_tab(
                &(&tab_from_spec(arg(a, 0)?)? + &tab_from_spec(arg(a, 1)?)?),
            ))
        })(),
        "al.tab_iadd" => (|| {
            let mut t = tab_from_spec(arg(a, 0)?)?;
            t += &tab_from_spec(arg(a, 1)?)?;
            Ok(fmt_tab(&t))
        })(),
        "al.tab_mul" => (|| {
            let x = tab_from_spec(arg(a, 0)?)?;
            let y = tab_from_spec(arg(a, 1)?)?;
            let res = x.checked_mul(&y)?;
            assert_eq!(&x * &y, res);
            Ok(fmt_tab(&res))
        })(),
        "al.tab_then" => (|| {
            let x = tab_from_spec(arg(a, 0)?)?;
            let y = tab_from_spec(arg(a, 1)?)?;
            Ok(fmt_tab(&x.then(&y)?))
        })(),
        "al.tab_pow" => (|| {
            let t = tab_from_spec(arg(a, 0)?)?;
            Ok(fmt_tab(&t.pow(a_i64(a, 1)?)))
        })(),
        "al.tab_eq" => (|| {
            let x = tab_from_spec(arg(a, 0)?)?;
            let y = tab_from_spec(arg(a, 1)?)?;
            Ok(format!("{}{}", b(x == y), b(x != y)))
        })(),
        "al.tab_append" => (|| {
            let mut t = tab_from_spec(arg(a, 0)?)?;
            let g = tab_from_spec(arg(a, 1)?)?;
            let tgs: Vec<usize> = split_list(arg(a, 2)?)?;
            t.append(&g, &tgs)?;
            Ok(fmt_tab(&t))
        })(),
        "al.tab_prepend" => (|| {
            let mut t = tab_from_spec(arg(a, 0)?)?;
            let g = tab_from_spec(arg(a, 1)?)?;
            let tgs: Vec<usize> = split_list(arg(a, 2)?)?;
            t.prepend(&g, &tgs)?;
            Ok(fmt_tab(&t))
        })(),
        "al.tab_inverse" => (|| {
            let t = tab_from_spec(arg(a, 0)?)?;
            Ok(fmt_tab(&t.inverse(a_bool(a, 1)?)))
        })(),
        "al.tab_output" => (|| {
            let t = tab_from_spec(arg(a, 0)?)?;
            let idx = a_usize(a, 2)?;
            let out = match arg(a, 1)? {
                "x" => t.x_output(idx)?,
                "y" => t.y_output(idx)?,
                "z" => t.z_output(idx)?,
                other => return fail(format!("bad kind {other:?}")),
            };
            Ok(out.to_string())
        })(),
        "al.tab_sign" => (|| {
            let t = tab_from_spec(arg(a, 0)?)?;
            let idx = a_usize(a, 2)?;
            let s = match arg(a, 1)? {
                "x" => t.x_sign(idx)?,
                "y" => t.y_sign(idx)?,
                "z" => t.z_sign(idx)?,
                other => return fail(format!("bad kind {other:?}")),
            };
            Ok(s.to_string())
        })(),
        "al.tab_output_pauli" => (|| {
            let t = tab_from_spec(arg(a, 0)?)?;
            let i_idx = a_usize(a, 2)?;
            let o_idx = a_usize(a, 3)?;
            let v = match arg(a, 1)? {
                "x" => t.x_output_pauli(i_idx, o_idx)?,
                "y" => t.y_output_pauli(i_idx, o_idx)?,
                "z" => t.z_output_pauli(i_idx, o_idx)?,
                "ix" => t.inverse_x_output_pauli(i_idx, o_idx)?,
                "iy" => t.inverse_y_output_pauli(i_idx, o_idx)?,
                "iz" => t.inverse_z_output_pauli(i_idx, o_idx)?,
                other => return fail(format!("bad kind {other:?}")),
            };
            Ok(v.to_string())
        })(),
        "al.tab_inv_output" => (|| {
            let t = tab_from_spec(arg(a, 0)?)?;
            let idx = a_usize(a, 2)?;
            let uns = a_bool(a, 3)?;
            let out = match arg(a, 1)? {
                "x" => t.inverse_x_output(idx, uns)?,
                "y" => t.inverse_y_output(idx, uns)?,
                "z" => t.inverse_z_output(idx, uns)?,
                other => return fail(format!("bad kind {other:?}")),
            };
            Ok(out.to_string())
        })(),
        "al.tab_to_circuit" => (|| {
            let t = tab_from_spec(arg(a, 0)?)?;
            Ok(t.to_circuit(arg(a, 1)?)?.to_string())
        })(),
        "al.tab_to_pauli_string" => (|| {
            let t = tab_from_spec(arg(a, 0)?)?;
            Ok(t.to_pauli_string()?.to_string())
        })(),
        "al.tab_to_stabilizers" => (|| {
            let t = tab_from_spec(arg(a, 0)?)?;
            Ok(l(t
                .to_stabilizers(a_bool(a, 1)?)
                .iter()
                .map(|p| p.to_string())))
        })(),
        "al.tab_to_state_vector" => (|| {
            let t = tab_from_spec(arg(a, 0)?)?;
            let sv = t.to_state_vector(arg(a, 1)?)?;
            Ok(fmt_c32_vec(&sv))
        })(),
        "al.tab_to_unitary_matrix" => (|| {
            let t = tab_from_spec(arg(a, 0)?)?;
            let mat = t.to_unitary_matrix(arg(a, 1)?)?;
            Ok(fmt_c32_mat(&mat))
        })(),
        "al.tab_iter_all" => (|| {
            let it = Tableau::iter_all(a_usize(a, 0)?, a_bool(a, 1)?)?;
            Ok(l(it.map(|t| t.to_string())))
        })(),

        // ---- CliffordString ----
        "al.cs_from_text" => (|| Ok(cs(a, 0)?.to_string()))(),
        "al.cs_new" => (|| Ok(CliffordString::new(a_usize(a, 0)?)?.to_string()))(),
        "al.cs_from_pauli_string" => {
            (|| Ok(CliffordString::from_pauli_string(&ps(a, 0)?).to_string()))()
        }
        "al.cs_from_circuit" => {
            (|| Ok(CliffordString::from_circuit(&Circuit::from_text(arg(a, 0)?)?)?.to_string()))()
        }
        "al.cs_from_gates" => (|| {
            let kind = arg(a, 0)?;
            let names_s = arg(a, 1)?;
            let names: Vec<&str> = if names_s == "EMPTY" {
                Vec::new()
            } else {
                names_s.split(',').filter(|s| !s.is_empty()).collect()
            };
            let res = if kind == "str" {
                CliffordString::from_gates(names)?
            } else {
                let gds: Vec<GateData> =
                    names.into_iter().map(gate_data).collect::<Result<_, _>>()?;
                CliffordString::from_gates(gds)?
            };
            Ok(res.to_string())
        })(),
        "al.cs_props" => (|| {
            let s = cs(a, 0)?;
            let cp = s.copy();
            Ok(format!("{}|{s}|{}|{cp}", s.len(), b(cp == s)))
        })(),
        "al.cs_get" => (|| {
            let s = cs(a, 0)?;
            Ok(s.get(a_i64(a, 1)? as isize)?.name().to_string())
        })(),
        "al.cs_slice" => (|| {
            let s = cs(a, 0)?;
            Ok(
                s.slice(opt_isize(a, 1)?, opt_isize(a, 2)?, opt_isize(a, 3)?)?
                    .to_string(),
            )
        })(),
        "al.cs_set_idx" => (|| {
            let mut s = cs(a, 0)?;
            let idx = a_i64(a, 1)? as isize;
            let val = arg(a, 3)?;
            match arg(a, 2)? {
                "str" => s.set(idx, val)?,
                "gatedata" => s.set(idx, gate_data(val)?)?,
                "tableau" => s.set(idx, tab_from_spec(val)?)?,
                other => return fail(format!("bad kind {other:?}")),
            }
            Ok(s.to_string())
        })(),
        "al.cs_set_slice" => (|| {
            let mut s = cs(a, 0)?;
            let start = opt_isize(a, 1)?;
            let stop = opt_isize(a, 2)?;
            let step = opt_isize(a, 3)?;
            let val = arg(a, 5)?;
            match arg(a, 4)? {
                "str" => s.set_slice(start, stop, step, val)?,
                "gatedata" => s.set_slice(start, stop, step, gate_data(val)?)?,
                "tableau" => s.set_slice(start, stop, step, tab_from_spec(val)?)?,
                "cs" => s.set_slice(start, stop, step, CliffordString::from_text(val)?)?,
                "ps" => s.set_slice(start, stop, step, PauliString::from_text(val)?)?,
                other => return fail(format!("bad kind {other:?}")),
            }
            Ok(s.to_string())
        })(),
        "al.cs_add" => (|| Ok((&cs(a, 0)? + &cs(a, 1)?).to_string()))(),
        "al.cs_iadd" => (|| {
            let mut s = cs(a, 0)?;
            s += &cs(a, 1)?;
            Ok(s.to_string())
        })(),
        "al.cs_mul_cs" => (|| Ok((&cs(a, 0)? * &cs(a, 1)?).to_string()))(),
        "al.cs_imul_cs" => (|| {
            let mut s = cs(a, 0)?;
            s *= &cs(a, 1)?;
            Ok(s.to_string())
        })(),
        "al.cs_mul_int" => (|| Ok((&cs(a, 0)? * a_usize(a, 1)?).to_string()))(),
        "al.cs_rmul_int" => (|| Ok((a_usize(a, 1)? * &cs(a, 0)?).to_string()))(),
        "al.cs_imul_int" => (|| {
            let mut s = cs(a, 0)?;
            s *= a_usize(a, 1)?;
            Ok(s.to_string())
        })(),
        "al.cs_pow" => (|| Ok(cs(a, 0)?.pow(a_i64(a, 1)?).to_string()))(),
        "al.cs_ipow" => (|| {
            let mut s = cs(a, 0)?;
            s.ipow(a_i64(a, 1)?);
            Ok(s.to_string())
        })(),
        "al.cs_eq" => (|| {
            let (x, y) = (cs(a, 0)?, cs(a, 1)?);
            Ok(format!("{}{}", b(x == y), b(x != y)))
        })(),
        "al.cs_all_cliffords" => Ok(CliffordString::all_cliffords_string().to_string()),
        "al.cs_outputs" => (|| {
            let s = cs(a, 0)?;
            let kind = arg(a, 1)?;
            let bp = a_bool(a, 2)?;
            if bp {
                let (p, signs) = match kind {
                    "x" => s.x_outputs_bit_packed(),
                    "y" => s.y_outputs_bit_packed(),
                    "z" => s.z_outputs_bit_packed(),
                    other => return fail(format!("bad kind {other:?}")),
                };
                Ok(format!("{p}|{}:{}", signs.len(), hex(&signs)))
            } else {
                let (p, signs) = match kind {
                    "x" => s.x_outputs(),
                    "y" => s.y_outputs(),
                    "z" => s.z_outputs(),
                    other => return fail(format!("bad kind {other:?}")),
                };
                Ok(format!("{p}|{}:{}", signs.len(), bits(&signs)))
            }
        })(),
        _ => return None,
    })
}
