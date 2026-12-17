"""Algebra ops: PauliString, Tableau, and CliffordString (op prefix `al.`)."""
import math
import struct

import numpy as np
import stim

import gen
from areas.circuit import parse_targets
from common import L, b, bitrows, bits, c, cl, ints, packed

# All 24 single-qubit Clifford names + aliases for CliffordString testing.
CLIFFORD_1Q = [
    "I", "X", "Y", "Z",
    "H", "H_XY", "H_XZ", "H_YZ", "H_NXY", "H_NXZ", "H_NYZ",
    "S", "S_DAG", "SQRT_Z", "SQRT_Z_DAG",
    "SQRT_X", "SQRT_X_DAG", "SQRT_Y", "SQRT_Y_DAG",
    "C_XYZ", "C_ZYX", "C_NXYZ", "C_XNYZ", "C_XYNZ",
    "C_NZYX", "C_ZNYX", "C_ZYNX",
]


def opt(s):
    return None if s == "None" else int(s)


def enc_f32(x):
    return struct.pack("<f", np.float32(x)).hex()


def dec_f32(h):
    return struct.unpack("<f", bytes.fromhex(h))[0]


def enc_c32(re, im):
    return f"{enc_f32(re)}:{enc_f32(im)}"


def dec_c32(s):
    r, i = s.split(":")
    return complex(dec_f32(r), dec_f32(i))


def enc_vec(xs):
    return " ".join(enc_c32(np.real(z), np.imag(z)) for z in xs)


def dec_vec(s):
    if not s:
        return []
    return [dec_c32(tok) for tok in s.split()]


def enc_mat(rows):
    if len(rows) == 0:
        return "EMPTY"
    return ";".join(enc_vec(r) for r in rows)


def dec_mat(s):
    if s == "EMPTY":
        return []
    return [dec_vec(r) for r in s.split(";")]


def fmt_c32_mat(arr):
    arr = np.asarray(arr)
    rows = [cl(row) for row in arr]
    return f"{arr.shape[0]}x{arr.shape[1]}:" + L(rows)


def fmt_tab(t):
    return f"{len(t)}|{t}"


def tab_from_spec(spec):
    if spec == "":
        return stim.Tableau(0)
    return stim.Tableau.from_circuit(stim.Circuit(spec))


def dec_sign(s):
    return {"+1": 1, "-1": -1, "+i": 1j, "-i": -1j}[s]


def dec_bool_table(s):
    shape_s, _, body = s.partition(":")
    r_s, c_s = shape_s.split("x")
    r, cols = int(r_s), int(c_s)
    if r == 0:
        return np.zeros((0, cols), dtype=np.bool_)
    rows = body.split("|") if body else [""] * r
    return np.array([[ch == "1" for ch in row] for row in rows], dtype=np.bool_)


def enc_bool_table(arr):
    arr = np.asarray(arr, dtype=np.bool_)
    return f"{arr.shape[0]}x{arr.shape[1]}:" + bitrows(arr)


def dec_packed_table(s):
    shape_s, _, body = s.partition(":")
    r_s, c_s = shape_s.split("x")
    r, cols = int(r_s), int(c_s)
    stride = (cols + 7) // 8
    if r == 0:
        return np.zeros((0, stride), dtype=np.uint8)
    rows = body.split("|") if body else [""] * r
    return np.array([list(bytes.fromhex(row)) for row in rows], dtype=np.uint8)


def enc_packed_table(arr, cols):
    arr = np.asarray(arr, dtype=np.uint8)
    return f"{arr.shape[0]}x{cols}:" + packed(arr)


def fmt_sign(z):
    # PauliSign is discrete {+1, -1, +i, -i}; Python stim's FlexPauliString::get_phase
    # returns (-0-1j) for -i due to (-1+0j)*(0+1j), whereas Rust PauliSign::MinusI is (0.0, -1.0).
    z = complex(z)
    if z == 1:
        return "+1"
    if z == -1:
        return "-1"
    if z == 1j:
        return "+i"
    if z == -1j:
        return "-i"
    return c(z)


def _ps_set_sign(p, z_s):
    ps = stim.PauliString(p)
    ps.sign = dec_c32(z_s)
    return f"{ps}|{fmt_sign(ps.sign)}"


def _ps_set_int(p, idx, val):
    ps = stim.PauliString(p)
    ps[int(idx)] = int(val)
    return str(ps)


def _ps_set_char(p, idx, ch):
    ps = stim.PauliString(p)
    ps[int(idx)] = ch
    return str(ps)


def _ps_iadd(a, b_):
    ps = stim.PauliString(a)
    ps += stim.PauliString(b_)
    return str(ps)


def _ps_imul_ps(a, b_):
    ps = stim.PauliString(a)
    ps *= stim.PauliString(b_)
    return str(ps)


def _ps_imul_scalar(a, z_s):
    ps = stim.PauliString(a)
    ps *= dec_c32(z_s)
    return str(ps)


def _ps_imul_int(a, k):
    ps = stim.PauliString(a)
    ps *= int(k)
    return str(ps)


def _ps_idiv_scalar(a, z_s):
    ps = stim.PauliString(a)
    ps /= dec_c32(z_s)
    return str(ps)


def _ps_from_qubit_map(spec):
    d = {}
    if spec:
        for pair in spec.split(";"):
            k_s, v_s = pair.split(":")
            d[int(k_s)] = int(v_s)
    return str(stim.PauliString(d))


def _ps_from_pauli_groups(spec):
    d = {}
    if spec:
        for grp in spec.split(";"):
            p_s, qs_s = grp.split(":")
            qs = [int(x) for x in qs_s.split(",") if x]
            d[int(p_s)] = qs
    return str(stim.PauliString(d))


def _ps_to_numpy(p, bp):
    ps = stim.PauliString(p)
    xs, zs = ps.to_numpy(bit_packed=(bp == "True"))
    if bp == "True":
        return f"{len(xs)}:{packed(xs)}|{len(zs)}:{packed(zs)}"
    return f"{len(xs)}:{bits(xs)}|{len(zs)}:{bits(zs)}"


def _ps_from_numpy(xs_s, zs_s, sign_s):
    xs = np.array([ch == "1" for ch in xs_s], dtype=np.bool_)
    zs = np.array([ch == "1" for ch in zs_s], dtype=np.bool_)
    return str(stim.PauliString.from_numpy(xs=xs, zs=zs, sign=dec_sign(sign_s)))


def _ps_from_numpy_packed(xs_hex, zs_hex, nq, sign_s):
    xs = np.frombuffer(bytes.fromhex(xs_hex), dtype=np.uint8)
    zs = np.frombuffer(bytes.fromhex(zs_hex), dtype=np.uint8)
    return str(stim.PauliString.from_numpy(xs=xs, zs=zs, num_qubits=int(nq), sign=dec_sign(sign_s)))


def _ps_iter_all(nq, min_w, max_w, allowed):
    it = stim.PauliString.iter_all(
        int(nq),
        min_weight=int(min_w),
        max_weight=opt(max_w),
        allowed_paulis=allowed,
    )
    return L(str(p) for p in it)


def _tab_iadd(a, b_):
    t = tab_from_spec(a)
    t += tab_from_spec(b_)
    return fmt_tab(t)


def _tab_append(base, gate, tgs):
    t = tab_from_spec(base)
    g = tab_from_spec(gate)
    targets = [int(x) for x in tgs.split()] if tgs else []
    t.append(g, targets)
    return fmt_tab(t)


def _tab_prepend(base, gate, tgs):
    t = tab_from_spec(base)
    g = tab_from_spec(gate)
    targets = [int(x) for x in tgs.split()] if tgs else []
    t.prepend(g, targets)
    return fmt_tab(t)


def _tab_from_conjugated_generators(xs_s, zs_s):
    xs = [stim.PauliString(s) for s in xs_s.split(";")] if xs_s else []
    zs = [stim.PauliString(s) for s in zs_s.split(";")] if zs_s else []
    return fmt_tab(stim.Tableau.from_conjugated_generators(xs=xs, zs=zs))


def _tab_from_stabilizers(stabs_s, allow_red, allow_under):
    stabs = [stim.PauliString(s) for s in stabs_s.split(";")] if stabs_s else []
    t = stim.Tableau.from_stabilizers(
        stabs,
        allow_redundant=(allow_red == "True"),
        allow_underconstrained=(allow_under == "True"),
    )
    return fmt_tab(t)


def _tab_to_numpy(spec, bp):
    t = tab_from_spec(spec)
    x2x, x2z, z2x, z2z, xs, zs = t.to_numpy(bit_packed=(bp == "True"))
    if bp == "True":
        parts = [
            f"{a.shape[0]}x{a.shape[1]}:{packed(a)}" for a in (x2x, x2z, z2x, z2z)
        ] + [f"{len(xs)}:{packed(xs)}", f"{len(zs)}:{packed(zs)}"]
        return "#".join(parts)
    parts = [
        f"{a.shape[0]}x{a.shape[1]}:{bitrows(a)}" for a in (x2x, x2z, z2x, z2z)
    ] + [f"{len(xs)}:{bits(xs)}", f"{len(zs)}:{bits(zs)}"]
    return "#".join(parts)


def _tab_from_numpy(x2x_s, x2z_s, z2x_s, z2z_s, xs_s, zs_s):
    x2x = dec_bool_table(x2x_s)
    x2z = dec_bool_table(x2z_s)
    z2x = dec_bool_table(z2x_s)
    z2z = dec_bool_table(z2z_s)
    xs = None if xs_s == "None" else np.array([ch == "1" for ch in xs_s], dtype=np.bool_)
    zs = None if zs_s == "None" else np.array([ch == "1" for ch in zs_s], dtype=np.bool_)
    return fmt_tab(stim.Tableau.from_numpy(x2x=x2x, x2z=x2z, z2x=z2x, z2z=z2z, x_signs=xs, z_signs=zs))


def _tab_from_numpy_packed(x2x_s, x2z_s, z2x_s, z2z_s, xs_s, zs_s):
    x2x = dec_packed_table(x2x_s)
    x2z = dec_packed_table(x2z_s)
    z2x = dec_packed_table(z2x_s)
    z2z = dec_packed_table(z2z_s)
    xs = None if xs_s == "None" else np.frombuffer(bytes.fromhex(xs_s), dtype=np.uint8)
    zs = None if zs_s == "None" else np.frombuffer(bytes.fromhex(zs_s), dtype=np.uint8)
    return fmt_tab(stim.Tableau.from_numpy(x2x=x2x, x2z=x2z, z2x=z2x, z2z=z2z, x_signs=xs, z_signs=zs))


def _tab_outputs(spec, kind, idx):
    t = tab_from_spec(spec)
    i = int(idx)
    if kind == "x":
        return str(t.x_output(i))
    if kind == "y":
        return str(t.y_output(i))
    return str(t.z_output(i))


def _tab_signs(spec, kind, idx):
    t = tab_from_spec(spec)
    i = int(idx)
    if kind == "x":
        return str(t.x_sign(i))
    if kind == "y":
        return str(t.y_sign(i))
    return str(t.z_sign(i))


def _tab_output_pauli(spec, kind, i_idx, o_idx):
    t = tab_from_spec(spec)
    i, o = int(i_idx), int(o_idx)
    fn = {
        "x": t.x_output_pauli,
        "y": t.y_output_pauli,
        "z": t.z_output_pauli,
        "ix": t.inverse_x_output_pauli,
        "iy": t.inverse_y_output_pauli,
        "iz": t.inverse_z_output_pauli,
    }[kind]
    return str(fn(i, o))


def _tab_inv_output(spec, kind, idx, uns):
    t = tab_from_spec(spec)
    i = int(idx)
    u = uns == "True"
    fn = {"x": t.inverse_x_output, "y": t.inverse_y_output, "z": t.inverse_z_output}[kind]
    return str(fn(i, unsigned=u))


def _tab_iter_all(nq, uns):
    it = stim.Tableau.iter_all(int(nq), unsigned=(uns == "True"))
    return L(str(t) for t in it)


def _cs_from_gates(kind, names_s):
    names = [x for x in names_s.split(",") if x != ""] if names_s != "EMPTY" else []
    if kind == "str":
        return str(stim.CliffordString(names))
    return str(stim.CliffordString([stim.gate_data(n) for n in names]))


def _cs_set_idx(s, idx, kind, val):
    cs = stim.CliffordString(s)
    i = int(idx)
    if kind == "str":
        cs[i] = val
    elif kind == "gatedata":
        cs[i] = stim.gate_data(val)
    elif kind == "tableau":
        cs[i] = tab_from_spec(val)
    return str(cs)


def _cs_set_slice(s, a, z, st, kind, val):
    cs = stim.CliffordString(s)
    sl = slice(opt(a), opt(z), opt(st))
    if kind == "str":
        cs[sl] = val
    elif kind == "gatedata":
        cs[sl] = stim.gate_data(val)
    elif kind == "tableau":
        cs[sl] = tab_from_spec(val)
    elif kind == "cs":
        cs[sl] = stim.CliffordString(val)
    elif kind == "ps":
        cs[sl] = stim.PauliString(val)
    return str(cs)


def _cs_iadd(a, b_):
    cs = stim.CliffordString(a)
    cs += stim.CliffordString(b_)
    return str(cs)


def _cs_imul_cs(a, b_):
    cs = stim.CliffordString(a)
    cs *= stim.CliffordString(b_)
    return str(cs)


def _cs_imul_int(a, k):
    cs = stim.CliffordString(a)
    cs *= int(k)
    return str(cs)


def _cs_ipow(a, p):
    cs = stim.CliffordString(a)
    cs **= int(p)
    return str(cs)


def _cs_outputs(s, kind, bp):
    cs = stim.CliffordString(s)
    fn = {"x": cs.x_outputs, "y": cs.y_outputs, "z": cs.z_outputs}[kind]
    ps, signs = fn(bit_packed_signs=(bp == "True"))
    if bp == "True":
        return f"{ps}|{len(signs)}:{packed(signs)}"
    return f"{ps}|{len(signs)}:{bits(signs)}"


PY = {
    # ---- PauliString ----
    "al.ps_from_text": lambda t: str(stim.PauliString(t)),
    "al.ps_new": lambda n: str(stim.PauliString(int(n))),
    "al.ps_from_paulis": lambda xs: str(stim.PauliString([int(x) for x in xs.split()] if xs else [])),
    "al.ps_from_chars": lambda s: str(stim.PauliString(list(s))),
    "al.ps_from_qubit_map": _ps_from_qubit_map,
    "al.ps_from_pauli_groups": _ps_from_pauli_groups,
    "al.ps_props": lambda p: (
        lambda ps: f"{ps}|{len(ps)}|{ps.weight}|{fmt_sign(ps.sign)}|{b(ps.copy() == ps)}|{ps.copy()}"
    )(stim.PauliString(p)),
    "al.ps_set_sign": _ps_set_sign,
    "al.ps_get": lambda p, i: str(stim.PauliString(p)[int(i)]),
    "al.ps_slice": lambda p, a, z, s: str(stim.PauliString(p)[opt(a):opt(z):opt(s)]),
    "al.ps_set_int": _ps_set_int,
    "al.ps_set_char": _ps_set_char,
    "al.ps_add": lambda a, b_: str(stim.PauliString(a) + stim.PauliString(b_)),
    "al.ps_iadd": _ps_iadd,
    "al.ps_mul_ps": lambda a, b_: str(stim.PauliString(a) * stim.PauliString(b_)),
    "al.ps_imul_ps": _ps_imul_ps,
    "al.ps_mul_scalar": lambda a, z: str(stim.PauliString(a) * dec_c32(z)),
    "al.ps_rmul_scalar": lambda a, z: str(dec_c32(z) * stim.PauliString(a)),
    "al.ps_imul_scalar": _ps_imul_scalar,
    "al.ps_mul_int": lambda a, k: str(stim.PauliString(a) * int(k)),
    "al.ps_rmul_int": lambda a, k: str(int(k) * stim.PauliString(a)),
    "al.ps_imul_int": _ps_imul_int,
    "al.ps_div_scalar": lambda a, z: str(stim.PauliString(a) / dec_c32(z)),
    "al.ps_idiv_scalar": _ps_idiv_scalar,
    "al.ps_neg": lambda a: str(-stim.PauliString(a)),
    "al.ps_eq": lambda a, b_: b(stim.PauliString(a) == stim.PauliString(b_)) + b(stim.PauliString(a) != stim.PauliString(b_)),
    "al.ps_commutes": lambda a, b_: b(stim.PauliString(a).commutes(stim.PauliString(b_))),
    "al.ps_pauli_indices": lambda a, inc: ints(stim.PauliString(a).pauli_indices(inc)),
    "al.ps_extended_product": lambda a, b_: (
        lambda ph, prod: f"{c(ph)}|{prod}"
    )(*stim.PauliString(a).extended_product(stim.PauliString(b_))),
    "al.ps_after_circuit": lambda p, circ: str(stim.PauliString(p).after(stim.Circuit(circ))),
    "al.ps_before_circuit": lambda p, circ: str(stim.PauliString(p).before(stim.Circuit(circ))),
    "al.ps_after_inst": lambda p, name, tgs, args: str(
        stim.PauliString(p).after(stim.CircuitInstruction(name, parse_targets(tgs), [float(x) for x in args.split()]))
    ),
    "al.ps_before_inst": lambda p, name, tgs, args: str(
        stim.PauliString(p).before(stim.CircuitInstruction(name, parse_targets(tgs), [float(x) for x in args.split()]))
    ),
    "al.ps_after_tableau": lambda p, tab, tgs: str(
        stim.PauliString(p).after(tab_from_spec(tab), targets=[int(x) for x in tgs.split()] if tgs else [])
    ),
    "al.ps_before_tableau": lambda p, tab, tgs: str(
        stim.PauliString(p).before(tab_from_spec(tab), targets=[int(x) for x in tgs.split()] if tgs else [])
    ),
    "al.ps_to_numpy": _ps_to_numpy,
    "al.ps_from_numpy": _ps_from_numpy,
    "al.ps_from_numpy_packed": _ps_from_numpy_packed,
    "al.ps_to_tableau": lambda p: fmt_tab(stim.PauliString(p).to_tableau()),
    "al.ps_to_unitary_matrix": lambda p, endian: fmt_c32_mat(stim.PauliString(p).to_unitary_matrix(endian=endian)),
    "al.ps_from_unitary_matrix": lambda m, endian, uns: str(
        stim.PauliString.from_unitary_matrix(dec_mat(m), endian=endian, unsigned=(uns == "True"))
    ),
    "al.ps_iter_all": _ps_iter_all,

    # ---- Tableau ----
    "al.tab_new": lambda n: fmt_tab(stim.Tableau(int(n))),
    "al.tab_from_named_gate": lambda name: fmt_tab(stim.Tableau.from_named_gate(name)),
    "al.tab_from_circuit": lambda circ, inoise, imeas, ires: fmt_tab(
        stim.Tableau.from_circuit(
            stim.Circuit(circ),
            ignore_noise=(inoise == "True"),
            ignore_measurement=(imeas == "True"),
            ignore_reset=(ires == "True"),
        )
    ),
    "al.tab_from_conjugated_generators": _tab_from_conjugated_generators,
    "al.tab_from_stabilizers": _tab_from_stabilizers,
    "al.tab_from_state_vector": lambda vec, endian: fmt_tab(
        stim.Tableau.from_state_vector(dec_vec(vec), endian=endian)
    ),
    "al.tab_from_unitary_matrix": lambda mat, endian: fmt_tab(
        stim.Tableau.from_unitary_matrix(dec_mat(mat), endian=endian)
    ),
    "al.tab_to_numpy": _tab_to_numpy,
    "al.tab_from_numpy": _tab_from_numpy,
    "al.tab_from_numpy_packed": _tab_from_numpy_packed,
    "al.tab_props": lambda spec: (
        lambda t: f"{len(t)}|{t}|{b(t.copy() == t)}"
    )(tab_from_spec(spec)),
    "al.tab_call": lambda spec, p: str(tab_from_spec(spec)(stim.PauliString(p))),
    "al.tab_add": lambda a, b_: fmt_tab(tab_from_spec(a) + tab_from_spec(b_)),
    "al.tab_iadd": _tab_iadd,
    "al.tab_mul": lambda a, b_: fmt_tab(tab_from_spec(a) * tab_from_spec(b_)),
    "al.tab_then": lambda a, b_: fmt_tab(tab_from_spec(a).then(tab_from_spec(b_))),
    "al.tab_pow": lambda spec, e: fmt_tab(tab_from_spec(spec) ** int(e)),
    "al.tab_eq": lambda a, b_: b(tab_from_spec(a) == tab_from_spec(b_)) + b(tab_from_spec(a) != tab_from_spec(b_)),
    "al.tab_append": _tab_append,
    "al.tab_prepend": _tab_prepend,
    "al.tab_inverse": lambda spec, uns: fmt_tab(tab_from_spec(spec).inverse(unsigned=(uns == "True"))),
    "al.tab_output": _tab_outputs,
    "al.tab_sign": _tab_signs,
    "al.tab_output_pauli": _tab_output_pauli,
    "al.tab_inv_output": _tab_inv_output,
    "al.tab_to_circuit": lambda spec, method: str(tab_from_spec(spec).to_circuit(method=method)),
    "al.tab_to_pauli_string": lambda spec: str(tab_from_spec(spec).to_pauli_string()),
    "al.tab_to_stabilizers": lambda spec, canon: L(
        str(p) for p in tab_from_spec(spec).to_stabilizers(canonicalize=(canon == "True"))
    ),
    "al.tab_to_state_vector": lambda spec, endian: cl(tab_from_spec(spec).to_state_vector(endian=endian)),
    "al.tab_to_unitary_matrix": lambda spec, endian: fmt_c32_mat(tab_from_spec(spec).to_unitary_matrix(endian=endian)),
    "al.tab_iter_all": _tab_iter_all,

    # ---- CliffordString ----
    "al.cs_from_text": lambda t: str(stim.CliffordString(t)),
    "al.cs_new": lambda n: str(stim.CliffordString(int(n))),
    "al.cs_from_pauli_string": lambda p: str(stim.CliffordString(stim.PauliString(p))),
    "al.cs_from_circuit": lambda c_: str(stim.CliffordString(stim.Circuit(c_))),
    "al.cs_from_gates": _cs_from_gates,
    "al.cs_props": lambda s: (
        lambda cs: f"{len(cs)}|{cs}|{b(cs.copy() == cs)}|{cs.copy()}"
    )(stim.CliffordString(s)),
    "al.cs_get": lambda s, i: stim.CliffordString(s)[int(i)].name,
    "al.cs_slice": lambda s, a, z, st: str(stim.CliffordString(s)[opt(a):opt(z):opt(st)]),
    "al.cs_set_idx": _cs_set_idx,
    "al.cs_set_slice": _cs_set_slice,
    "al.cs_add": lambda a, b_: str(stim.CliffordString(a) + stim.CliffordString(b_)),
    "al.cs_iadd": _cs_iadd,
    "al.cs_mul_cs": lambda a, b_: str(stim.CliffordString(a) * stim.CliffordString(b_)),
    "al.cs_imul_cs": _cs_imul_cs,
    "al.cs_mul_int": lambda a, k: str(stim.CliffordString(a) * int(k)),
    "al.cs_rmul_int": lambda a, k: str(int(k) * stim.CliffordString(a)),
    "al.cs_imul_int": _cs_imul_int,
    "al.cs_pow": lambda a, p: str(stim.CliffordString(a) ** int(p)),
    "al.cs_ipow": _cs_ipow,
    "al.cs_eq": lambda a, b_: b(stim.CliffordString(a) == stim.CliffordString(b_)) + b(stim.CliffordString(a) != stim.CliffordString(b_)),
    "al.cs_all_cliffords": lambda: str(stim.CliffordString.all_cliffords_string()),
    "al.cs_outputs": _cs_outputs,
}


# ---- Random input generators ----

def rand_ps(rng, max_n=10, sign=True, allow_large=False):
    if allow_large and rng.random() < 0.2:
        n = rng.choice([8, 9, 15, 16, 17, 63, 64, 65])
    else:
        n = rng.randint(0, max_n)
    return gen.random_pauli_string(rng, n=n, sign=sign)


def rand_ps_text(rng):
    k = rng.random()
    if k < 0.55:
        return rand_ps(rng, max_n=12, sign=True, allow_large=True)
    if k < 0.72:
        # Sparse notation (valid)
        s = rng.choice(["", "+", "-", "i", "+i", "-i"])
        terms = [f"{rng.choice('IXYZ')}{rng.randint(0, 20)}" for _ in range(rng.randint(1, 4))]
        return s + "*".join(terms)
    if k < 0.85:
        # Dense with I / missing sign / empty
        s = rng.choice(["", "+", "-", "i", "+i", "-i"])
        return s + "".join(rng.choice("_IXYZ") for _ in range(rng.randint(0, 8)))
    # Invalid / edge text
    return rng.choice([
        "", "+", "-", "i", "+i", "-i", "+_", "-I",
        "++X", "--X", "iiX", "jX", "A", "X0*Y", "X-1", "X0*", "*X0",
        "X 0", "xyz", "X0*A1", "I0", "X10*Y10", "X0*X0*Y0",
    ])


def rand_unitary_circuit(rng, num_qubits, max_ops=10):
    if num_qubits == 0:
        return ""
    lines = [f"I {num_qubits - 1}"]
    for _ in range(rng.randint(0, max_ops)):
        if num_qubits >= 2 and rng.random() < 0.45:
            g = rng.choice(gen.UNITARY_2)
            a, b_ = rng.sample(range(num_qubits), 2)
            lines.append(f"{g} {a} {b_}")
        else:
            g = rng.choice(gen.UNITARY_1)
            q = rng.randrange(num_qubits)
            lines.append(f"{g} {q}")
    return "\n".join(lines)


def rand_tab_spec(rng, max_n=5, allow_zero=True, allow_large=False):
    if allow_large and rng.random() < 0.2:
        n = rng.choice([8, 9, 10])
    elif allow_zero and rng.random() < 0.1:
        n = 0
    else:
        n = rng.randint(1, max_n)
    return rand_unitary_circuit(rng, n, max_ops=max(4, n * 3))


def rand_cs(rng, max_n=10, allow_large=False):
    if allow_large and rng.random() < 0.2:
        n = rng.choice([0, 8, 9, 15, 16, 17, 63, 64, 65])
    else:
        n = rng.randint(0, max_n)
    return ",".join(rng.choice(CLIFFORD_1Q) for _ in range(n))


def rand_cs_text(rng):
    k = rng.random()
    if k < 0.65:
        return rand_cs(rng, max_n=10, allow_large=True)
    if k < 0.8:
        # Whitespace and trailing comma
        gates = [rng.choice(CLIFFORD_1Q) for _ in range(rng.randint(0, 6))]
        sep = rng.choice([",", ", ", " , ", "\t,\n"])
        trail = rng.choice(["", ",", " , "])
        return rng.choice(["", "  "]) + sep.join(gates) + trail
    return rng.choice([
        "", "   ", ",", ",,", "H,,S", "CX", "M", "X_ERROR", "FOO",
        "H,CX", "I,I,", "H_XZ,SQRT_Z,C_XYZ", "h", "x",
    ])


def rand_scalar_c32(rng):
    if rng.random() < 0.7:
        re, im = rng.choice([(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)])
    else:
        re, im = rng.choice([
            (0.0, 0.0), (2.0, 0.0), (-2.0, 0.0), (0.0, 2.0), (0.5, 0.0),
            (1.0, 1.0), (-1.0, -1.0), (1.0001, 0.0), (float("nan"), 0.0),
            (float("inf"), 0.0),
        ])
    return enc_c32(re, im)


def rand_slice_args(rng, n):
    def r():
        if rng.random() < 0.3:
            return "None"
        return str(rng.randint(-n - 3, n + 3))
    step = "None" if rng.random() < 0.35 else str(rng.choice([-3, -2, -1, 0, 1, 2, 3]))
    return r(), r(), step


def rand_endian(rng):
    return rng.choice(["little", "big", "little", "big", "middle", ""])


def cases(rng, n):
    ops = sorted(PY)
    for _ in range(n):
        op = rng.choice(ops)
        if op == "al.ps_from_text":
            yield op, [rand_ps_text(rng)]
        elif op == "al.ps_new":
            yield op, [rng.choice([0, 1, 2, 3, 7, 8, 9, 16, 65])]
        elif op == "al.ps_from_paulis":
            k = rng.randint(0, 10)
            if rng.random() < 0.25:
                vals = [rng.choice([0, 1, 2, 3, 4, 5, 255]) for _ in range(max(1, k))]
            else:
                vals = [rng.randint(0, 3) for _ in range(k)]
            yield op, [" ".join(map(str, vals))]
        elif op == "al.ps_from_chars":
            if rng.random() < 0.25:
                s = "".join(rng.choice("_IXYZxyzA0!?") for _ in range(rng.randint(1, 6)))
            else:
                s = "".join(rng.choice("_IXYZxyz") for _ in range(rng.randint(0, 8)))
            yield op, [s]
        elif op == "al.ps_from_qubit_map":
            m = rng.randint(0, 5)
            qs = rng.sample(range(11), m)
            pairs = []
            for q in qs:
                v = rng.choice([0, 1, 2, 3, 4]) if rng.random() < 0.2 else rng.randint(0, 3)
                pairs.append(f"{q}:{v}")
            yield op, [";".join(pairs)]
        elif op == "al.ps_from_pauli_groups":
            if rng.random() < 0.15:
                # Edge case: invalid Pauli key with empty qubit list vs non-empty list
                yield op, [rng.choice(["4:", "4:0", "1:0;2:0", "1:2;0:2", "0:2;1:2"])]
            else:
                m = rng.randint(0, 4)
                grps = []
                used_p = set()
                for _ in range(m):
                    p = rng.choice([0, 1, 2, 3, 4]) if rng.random() < 0.15 else rng.randint(0, 3)
                    if p in used_p:
                        continue
                    used_p.add(p)
                    qs = [rng.randint(0, 8) for _ in range(rng.randint(0, 3))]
                    grps.append(f"{p}:" + ",".join(map(str, qs)))
                yield op, [";".join(grps)]
        elif op in ("al.ps_props", "al.ps_neg", "al.ps_to_tableau"):
            yield op, [rand_ps(rng, max_n=10, sign=True, allow_large=True)]
        elif op in ("al.ps_set_sign", "al.ps_mul_scalar", "al.ps_rmul_scalar",
                    "al.ps_imul_scalar", "al.ps_div_scalar", "al.ps_idiv_scalar"):
            yield op, [rand_ps(rng, max_n=8), rand_scalar_c32(rng)]
        elif op == "al.ps_get":
            p = rand_ps(rng, max_n=8)
            plen = len(stim.PauliString(p))
            yield op, [p, rng.randint(-plen - 2, plen + 2)]
        elif op == "al.ps_slice":
            p = rand_ps(rng, max_n=10)
            plen = len(stim.PauliString(p))
            a, z, st = rand_slice_args(rng, plen)
            yield op, [p, a, z, st]
        elif op == "al.ps_set_int":
            p = rand_ps(rng, max_n=8)
            plen = len(stim.PauliString(p))
            idx = rng.randint(-plen - 2, plen + 2)
            val = rng.choice([0, 1, 2, 3, 4, 5]) if rng.random() < 0.2 else rng.randint(0, 3)
            yield op, [p, idx, val]
        elif op == "al.ps_set_char":
            p = rand_ps(rng, max_n=8)
            plen = len(stim.PauliString(p))
            idx = rng.randint(-plen - 2, plen + 2)
            ch = rng.choice(["_", "I", "X", "Y", "Z", "x", "y", "z", "A", "0"])
            yield op, [p, idx, ch]
        elif op in ("al.ps_add", "al.ps_iadd", "al.ps_mul_ps", "al.ps_imul_ps",
                    "al.ps_commutes", "al.ps_extended_product"):
            yield op, [rand_ps(rng, max_n=10), rand_ps(rng, max_n=10)]
        elif op == "al.ps_eq":
            a = rand_ps(rng, max_n=8)
            b_ = a if rng.random() < 0.35 else rand_ps(rng, max_n=8)
            yield op, [a, b_]
        elif op in ("al.ps_mul_int", "al.ps_rmul_int", "al.ps_imul_int"):
            yield op, [rand_ps(rng, max_n=6), rng.choice([0, 1, 2, 3, 4, 5])]
        elif op == "al.ps_pauli_indices":
            p = rand_ps(rng, max_n=10, allow_large=True)
            inc = rng.choice(["", "X", "Y", "Z", "I", "_", "XYZ", "XZ", "xY", "_Ixyz", "IY", "A", "XY?"])
            yield op, [p, inc]
        elif op in ("al.ps_after_circuit", "al.ps_before_circuit"):
            p = rand_ps(rng, max_n=6)
            if rng.random() < 0.7:
                circ = rand_unitary_circuit(rng, rng.randint(1, 6), max_ops=8)
            else:
                circ = gen.random_circuit(rng, num_qubits=rng.randint(1, 5), max_ops=6)
            yield op, [p, circ]
        elif op in ("al.ps_after_inst", "al.ps_before_inst"):
            p = rand_ps(rng, max_n=6)
            if rng.random() < 0.65:
                if rng.random() < 0.5:
                    name = rng.choice(gen.UNITARY_1)
                    tgs = " ".join(str(q) for q in rng.sample(range(6), rng.randint(1, 3)))
                else:
                    name = rng.choice(gen.UNITARY_2)
                    tgs = " ".join(str(q) for q in rng.sample(range(6), 2))
                args = ""
            else:
                name = rng.choice(["X_ERROR", "M", "R", "SPP", "MPP", "TICK", "H", "CX"])
                if name == "X_ERROR":
                    tgs, args = "0", "0.1"
                elif name in ("SPP", "MPP"):
                    tgs, args = "X0 * Z1", ""
                elif name == "TICK":
                    tgs, args = "", ""
                elif name == "CX":
                    tgs, args = "0 1", ""
                else:
                    tgs, args = "0", ""
            yield op, [p, name, tgs, args]
        elif op in ("al.ps_after_tableau", "al.ps_before_tableau"):
            p = rand_ps(rng, max_n=6)
            plen = len(stim.PauliString(p))
            tn = rng.choice([0, 1, 2, 3])
            tab = rand_unitary_circuit(rng, tn, max_ops=6)
            if rng.random() < 0.55 and tn > 0 and tn <= plen:
                # Single or multi-application of tableau
                reps = 2 if (2 * tn <= plen and rng.random() < 0.4) else 1
                tgs = rng.sample(range(plen), reps * tn)
            else:
                # Possibly OOB, duplicate, wrong count, or empty 0-qubit tableau
                cnt = rng.choice([max(0, tn - 1), tn, tn + 1])
                tgs = [rng.randint(0, plen + 2) for _ in range(cnt)]
            yield op, [p, tab, " ".join(map(str, tgs))]
        elif op == "al.ps_to_numpy":
            yield op, [rand_ps(rng, max_n=12, allow_large=True), rng.choice(["True", "False"])]
        elif op == "al.ps_from_numpy":
            n1 = rng.choice([0, 1, 2, 7, 8, 9, 17])
            n2 = n1 if rng.random() < 0.8 else rng.randint(0, 10)
            xs_s = "".join(rng.choice("01") for _ in range(n1))
            zs_s = "".join(rng.choice("01") for _ in range(n2))
            yield op, [xs_s, zs_s, rng.choice(["+1", "-1", "+i", "-i"])]
        elif op == "al.ps_from_numpy_packed":
            nq = rng.choice([0, 1, 2, 7, 8, 9, 15, 16, 17])
            nb = (nq + 7) // 8
            if rng.random() < 0.75:
                nb1 = nb2 = nb
            else:
                nb1 = rng.randint(0, nb + 2)
                nb2 = rng.randint(0, nb + 2)
            # Include arbitrary high bits in trailing byte to test masking!
            xs_b = bytes(rng.randint(0, 255) for _ in range(nb1))
            zs_b = bytes(rng.randint(0, 255) for _ in range(nb2))
            yield op, [xs_b.hex(), zs_b.hex(), nq, rng.choice(["+1", "-1", "+i", "-i"])]
        elif op == "al.ps_to_unitary_matrix":
            yield op, [rand_ps(rng, max_n=3), rand_endian(rng)]
        elif op == "al.ps_from_unitary_matrix":
            endian = rand_endian(rng)
            uns = rng.choice(["True", "False"])
            k = rng.random()
            if k < 0.65:
                p = stim.PauliString(rand_ps(rng, max_n=3))
                e = endian if endian in ("little", "big") else "little"
                mat = p.to_unitary_matrix(endian=e).astype(np.complex64)
                if rng.random() < 0.4:
                    # Global phase (valid if unsigned=True, invalid if unsigned=False)
                    theta = rng.uniform(0.1, 6.0)
                    mat = (mat * np.complex64(math.cos(theta) + 1j * math.sin(theta))).astype(np.complex64)
                if rng.random() < 0.2:
                    # Small noise within tolerance or outside tolerance
                    eps = rng.choice([1e-4, 5e-2])
                    mat[0, 0] += np.complex64(eps)
                rows = [list(r) for r in mat]
            else:
                # Invalid matrices: empty, non-square, non-pow2, jagged, Hadamard (non-Pauli), non-unitary
                choice = rng.randrange(7)
                if choice == 0:
                    rows = []
                elif choice == 1:
                    rows = [[1, 0, 0], [0, 1, 0], [0, 0, 1]]
                elif choice == 2:
                    rows = [[1, 0], [0, 1, 0]]
                elif choice == 3:
                    rows = [[1, 0], [0, 1], [0, 0]]
                elif choice == 4:
                    rows = [[1, 0], [1, 0]]
                elif choice == 5:
                    rows = [[rng.choice([1, -1, 1j, -1j, 0.5])]]
                else:
                    s = np.float32(0.5 ** 0.5)
                    rows = [[s, s], [s, -s]]
            yield op, [enc_mat(rows), endian, uns]
        elif op == "al.ps_iter_all":
            nq = rng.randint(0, 4)
            min_w = rng.randint(0, nq + 2)
            max_w = "None" if rng.random() < 0.3 else str(rng.randint(-2, nq + 2))
            allowed = rng.choice(["", "X", "Y", "Z", "XZ", "XY", "YZ", "XYZ", "XXZ", "I", "x", "A"])
            yield op, [nq, min_w, max_w, allowed]

        # ---- Tableau ----
        elif op == "al.tab_new":
            yield op, [rng.choice([0, 1, 2, 3, 4, 8, 9])]
        elif op == "al.tab_from_named_gate":
            name = rng.choice(gen.ALL_GATES + ["CNOT", "H_XZ", "ZCX", "NOT_A_GATE", "", "h"])
            yield op, [name]
        elif op == "al.tab_from_circuit":
            if rng.random() < 0.35:
                circ = rand_unitary_circuit(rng, rng.randint(0, 5), max_ops=8)
            else:
                circ = gen.random_circuit(rng, num_qubits=rng.randint(1, 4), max_ops=8)
            yield op, [circ, rng.choice(["True", "False"]), rng.choice(["True", "False"]), rng.choice(["True", "False"])]
        elif op == "al.tab_from_conjugated_generators":
            spec = rand_tab_spec(rng, max_n=4, allow_zero=True)
            t = tab_from_spec(spec)
            xs = [t.x_output(i) for i in range(len(t))]
            zs = [t.z_output(i) for i in range(len(t))]
            if rng.random() < 0.35:
                # Perturb to test error paths
                c_ = rng.randrange(4)
                if c_ == 0 and xs:
                    xs[0] = xs[0] * 1j
                elif c_ == 1 and xs:
                    xs.pop()
                elif c_ == 2 and xs:
                    xs[0] = stim.PauliString(rand_ps(rng, max_n=4, sign=False))
                elif c_ == 3 and zs:
                    zs[0] = zs[0] + stim.PauliString("X")
            yield op, [";".join(str(x) for x in xs), ";".join(str(z) for z in zs)]
        elif op == "al.tab_from_stabilizers":
            spec = rand_tab_spec(rng, max_n=4, allow_zero=True)
            t = tab_from_spec(spec)
            stabs = t.to_stabilizers(canonicalize=rng.random() < 0.5)
            k = rng.random()
            if k < 0.25 and stabs:
                # Underconstrained
                stabs = stabs[:rng.randrange(len(stabs))]
            elif k < 0.5 and stabs:
                # Redundant
                stabs.append(stabs[0] * stabs[-1])
            elif k < 0.65 and stabs:
                # Contradictory or anticommuting or imag
                stabs.append(rng.choice([-stabs[0], stabs[0] * 1j, t.x_output(0)]))
            elif k < 0.8 and stabs:
                # Varying lengths
                stabs[0] = stabs[0] + stim.PauliString("__")
            yield op, [";".join(str(p) for p in stabs), rng.choice(["True", "False"]), rng.choice(["True", "False"])]
        elif op == "al.tab_from_state_vector":
            endian = rand_endian(rng)
            if rng.random() < 0.65:
                spec = rand_tab_spec(rng, max_n=3, allow_zero=True)
                t = tab_from_spec(spec)
                e = endian if endian in ("little", "big") else "little"
                sv = t.to_state_vector(endian=e).astype(np.complex64)
                if rng.random() < 0.2 and len(sv) > 1:
                    # Perturb clearly inside (0.01) or clearly outside (0.45) Stim's 0.125 norm^2 threshold
                    sv[0] += np.complex64(rng.choice([0.01, 0.45]))
                if rng.random() < 0.4:
                    # Global phase + scale (stabilizer state vectors can be unnormalized!)
                    scale = rng.uniform(0.3, 3.0)
                    theta = rng.uniform(0.0, 6.28)
                    sv = (sv * np.complex64(scale * (math.cos(theta) + 1j * math.sin(theta)))).astype(np.complex64)
                vec = list(sv)
            else:
                vec = rng.choice([[], [0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.2, 0.3, 0.4]])
            yield op, [enc_vec(vec), endian]
        elif op == "al.tab_from_unitary_matrix":
            endian = rand_endian(rng)
            if rng.random() < 0.65:
                spec = rand_tab_spec(rng, max_n=2, allow_zero=True)
                t = tab_from_spec(spec)
                e = endian if endian in ("little", "big") else "little"
                if len(t) == 0:
                    rows = [[1.0]]
                else:
                    mat = t.to_unitary_matrix(endian=e).astype(np.complex64)
                    if rng.random() < 0.2:
                        mat[0, 0] += np.complex64(rng.choice([0.01, 0.45]))
                    if rng.random() < 0.4:
                        theta = rng.uniform(0.0, 6.28)
                        mat = (mat * np.complex64(math.cos(theta) + 1j * math.sin(theta))).astype(np.complex64)
                    rows = [list(r) for r in mat]
            else:
                # Non-Clifford T gate, non-square, jagged, empty
                rows = rng.choice([
                    [],
                    [[1, 0], [0, math.cos(math.pi / 4) + 1j * math.sin(math.pi / 4)]],
                    [[1, 0, 0], [0, 1, 0], [0, 0, 1]],
                    [[1, 0], [0, 1, 0]],
                ])
            yield op, [enc_mat(rows), endian]
        elif op == "al.tab_to_numpy":
            yield op, [rand_tab_spec(rng, max_n=5, allow_zero=True, allow_large=True), rng.choice(["True", "False"])]
        elif op == "al.tab_from_numpy":
            spec = rand_tab_spec(rng, max_n=5, allow_zero=True, allow_large=True)
            t = tab_from_spec(spec)
            x2x, x2z, z2x, z2z, xs, zs = t.to_numpy(bit_packed=False)
            if rng.random() < 0.25 and len(t) > 0:
                # Flip a bit to violate invariants or break shape
                if rng.random() < 0.6:
                    x2x[0, 0] = not x2x[0, 0]
                else:
                    x2z = np.zeros((len(t) + 1, len(t)), dtype=np.bool_)
            xs_s = "None" if rng.random() < 0.25 else bits(xs)
            zs_s = "None" if rng.random() < 0.25 else bits(zs)
            if xs_s != "None" and rng.random() < 0.1:
                xs_s += "0"
            yield op, [enc_bool_table(x2x), enc_bool_table(x2z), enc_bool_table(z2x), enc_bool_table(z2z), xs_s, zs_s]
        elif op == "al.tab_from_numpy_packed":
            spec = rand_tab_spec(rng, max_n=5, allow_zero=True, allow_large=True)
            t = tab_from_spec(spec)
            nq = len(t)
            x2x, x2z, z2x, z2z, xs, zs = t.to_numpy(bit_packed=True)
            # Optionally set unused trailing bits when nq % 8 != 0
            if nq % 8 != 0 and rng.random() < 0.35:
                garbage = (0xFF << (nq % 8)) & 0xFF
                x2x = x2x.copy()
                x2x[0, -1] |= garbage
                xs = xs.copy()
                xs[-1] |= garbage
            if rng.random() < 0.25 and nq > 0:
                if rng.random() < 0.6:
                    z2z = z2z.copy()
                    z2z[0, 0] ^= 1
                else:
                    xs = np.zeros((len(xs) + 1,), dtype=np.uint8)
            xs_s = "None" if rng.random() < 0.25 else packed(xs)
            zs_s = "None" if rng.random() < 0.25 else packed(zs)
            yield op, [
                enc_packed_table(x2x, nq), enc_packed_table(x2z, nq),
                enc_packed_table(z2x, nq), enc_packed_table(z2z, nq),
                xs_s, zs_s,
            ]
        elif op == "al.tab_props":
            yield op, [rand_tab_spec(rng, max_n=5, allow_zero=True)]
        elif op == "al.tab_call":
            spec = rand_tab_spec(rng, max_n=5, allow_zero=True)
            t = tab_from_spec(spec)
            p = rand_ps(rng, max_n=len(t) + 2) if rng.random() < 0.3 else gen.random_pauli_string(rng, n=len(t))
            yield op, [spec, p]
        elif op in ("al.tab_add", "al.tab_iadd"):
            yield op, [rand_tab_spec(rng, max_n=4, allow_zero=True), rand_tab_spec(rng, max_n=4, allow_zero=True)]
        elif op in ("al.tab_mul", "al.tab_then"):
            a = rand_tab_spec(rng, max_n=5, allow_zero=True)
            na = len(tab_from_spec(a))
            b_ = rand_unitary_circuit(rng, na) if rng.random() < 0.75 else rand_tab_spec(rng, max_n=5, allow_zero=True)
            yield op, [a, b_]
        elif op == "al.tab_pow":
            spec = rand_tab_spec(rng, max_n=4, allow_zero=True)
            exp = rng.choice([0, 1, -1, 2, -2, 3, -3, 5, -7, 12, 1000001, -1000001])
            yield op, [spec, exp]
        elif op == "al.tab_eq":
            a = rand_tab_spec(rng, max_n=4, allow_zero=True)
            b_ = a if rng.random() < 0.35 else rand_tab_spec(rng, max_n=4, allow_zero=True)
            yield op, [a, b_]
        elif op in ("al.tab_append", "al.tab_prepend"):
            base = rand_tab_spec(rng, max_n=5, allow_zero=True)
            nb = len(tab_from_spec(base))
            ng = rng.randint(0, min(3, max(1, nb)))
            gate = rand_unitary_circuit(rng, ng, max_ops=4)
            if rng.random() < 0.7 and ng <= nb:
                tgs = rng.sample(range(nb), ng)
            else:
                cnt = rng.choice([max(0, ng - 1), ng, ng + 1])
                tgs = [rng.randint(0, nb + 1) for _ in range(cnt)]
            yield op, [base, gate, " ".join(map(str, tgs))]
        elif op == "al.tab_inverse":
            yield op, [rand_tab_spec(rng, max_n=5, allow_zero=True), rng.choice(["True", "False"])]
        elif op in ("al.tab_output", "al.tab_sign"):
            spec = rand_tab_spec(rng, max_n=5, allow_zero=True)
            nt = len(tab_from_spec(spec))
            idx = rng.randint(0, nt + 1)
            yield op, [spec, rng.choice(["x", "y", "z"]), idx]
        elif op == "al.tab_output_pauli":
            spec = rand_tab_spec(rng, max_n=5, allow_zero=True)
            nt = len(tab_from_spec(spec))
            yield op, [spec, rng.choice(["x", "y", "z", "ix", "iy", "iz"]), rng.randint(0, nt + 1), rng.randint(0, nt + 1)]
        elif op == "al.tab_inv_output":
            spec = rand_tab_spec(rng, max_n=5, allow_zero=True)
            nt = len(tab_from_spec(spec))
            yield op, [spec, rng.choice(["x", "y", "z"]), rng.randint(0, nt + 1), rng.choice(["True", "False"])]
        elif op == "al.tab_to_circuit":
            spec = rand_tab_spec(rng, max_n=5, allow_zero=True)
            method = rng.choice(["elimination", "graph_state", "mpp_state", "mpp_state_unsigned", "bad_method"])
            yield op, [spec, method]
        elif op == "al.tab_to_pauli_string":
            if rng.random() < 0.5:
                # Pauli-only circuit
                nq = rng.randint(0, 5)
                lines = [f"I {nq - 1}"] if nq > 0 else []
                for q in range(nq):
                    lines.append(f"{rng.choice(['I', 'X', 'Y', 'Z'])} {q}")
                spec = "\n".join(lines)
            else:
                spec = rand_tab_spec(rng, max_n=4, allow_zero=True)
            yield op, [spec]
        elif op == "al.tab_to_stabilizers":
            yield op, [rand_tab_spec(rng, max_n=5, allow_zero=True), rng.choice(["True", "False"])]
        elif op == "al.tab_to_state_vector":
            yield op, [rand_tab_spec(rng, max_n=4, allow_zero=True), rand_endian(rng)]
        elif op == "al.tab_to_unitary_matrix":
            yield op, [rand_tab_spec(rng, max_n=3, allow_zero=True), rand_endian(rng)]
        elif op == "al.tab_iter_all":
            nq, uns = rng.choice([(0, "False"), (0, "True"), (1, "False"), (1, "True"), (2, "True")])
            yield op, [nq, uns]

        # ---- CliffordString ----
        elif op == "al.cs_from_text":
            yield op, [rand_cs_text(rng)]
        elif op == "al.cs_new":
            yield op, [rng.choice([0, 1, 2, 5, 8, 9, 16, 65])]
        elif op == "al.cs_from_pauli_string":
            yield op, [rand_ps(rng, max_n=10, sign=True, allow_large=True)]
        elif op == "al.cs_from_circuit":
            if rng.random() < 0.6:
                nq = rng.randint(1, 6)
                lines = []
                for _ in range(rng.randint(0, 8)):
                    k = rng.random()
                    if k < 0.6:
                        lines.append(f"{rng.choice(CLIFFORD_1Q)} {rng.randrange(nq)}")
                    elif k < 0.72:
                        lines.append("TICK")
                    elif k < 0.85:
                        lines.append(f"QUBIT_COORDS(1, 2) {rng.randrange(nq)}")
                    else:
                        lines.append(f"REPEAT {rng.randint(1, 3)} {{\n    {rng.choice(CLIFFORD_1Q)} {rng.randrange(nq)}\n}}")
                circ = "\n".join(lines)
            else:
                circ = gen.random_circuit(rng, num_qubits=rng.randint(1, 4), max_ops=6)
            yield op, [circ]
        elif op == "al.cs_from_gates":
            kind = rng.choice(["str", "gatedata"])
            if rng.random() < 0.7:
                k = rng.randint(0, 8)
                names = [rng.choice(CLIFFORD_1Q) for _ in range(k)]
            else:
                names = [rng.choice(CLIFFORD_1Q + ["CX", "CZ", "M", "X_ERROR", "NOPE"]) for _ in range(rng.randint(1, 4))]
            yield op, [kind, "EMPTY" if not names else ",".join(names)]
        elif op == "al.cs_props":
            yield op, [rand_cs(rng, max_n=10, allow_large=True)]
        elif op == "al.cs_get":
            s = rand_cs(rng, max_n=8)
            slen = len(stim.CliffordString(s))
            yield op, [s, rng.randint(-slen - 2, slen + 2)]
        elif op == "al.cs_slice":
            s = rand_cs(rng, max_n=10)
            slen = len(stim.CliffordString(s))
            a, z, st = rand_slice_args(rng, slen)
            yield op, [s, a, z, st]
        elif op == "al.cs_set_idx":
            s = rand_cs(rng, max_n=8)
            slen = len(stim.CliffordString(s))
            idx = rng.randint(-slen - 2, slen + 2)
            kind = rng.choice(["str", "gatedata", "tableau"])
            if kind in ("str", "gatedata"):
                val = rng.choice(CLIFFORD_1Q) if rng.random() < 0.75 else rng.choice(["CX", "M", "X_ERROR", "NOPE"])
            else:
                tn = 1 if rng.random() < 0.75 else rng.choice([0, 2])
                val = rand_unitary_circuit(rng, tn, max_ops=4)
            yield op, [s, idx, kind, val]
        elif op == "al.cs_set_slice":
            s = rand_cs(rng, max_n=8)
            slen = len(stim.CliffordString(s))
            a, z, st = rand_slice_args(rng, slen)
            kind = rng.choice(["str", "gatedata", "tableau", "cs", "ps"])
            # Compute target slice length when valid so we generate matching slices often
            try:
                tlen = len(range(slen)[slice(opt(a), opt(z), opt(st))])
            except ValueError:
                tlen = 2
            if kind in ("str", "gatedata"):
                val = rng.choice(CLIFFORD_1Q) if rng.random() < 0.75 else rng.choice(["CX", "M", "NOPE"])
            elif kind == "tableau":
                tn = 1 if rng.random() < 0.75 else rng.choice([0, 2])
                val = rand_unitary_circuit(rng, tn, max_ops=4)
            elif kind == "cs":
                vlen = tlen if rng.random() < 0.7 else rng.randint(0, 6)
                val = ",".join(rng.choice(CLIFFORD_1Q) for _ in range(vlen))
            else:
                vlen = tlen if rng.random() < 0.7 else rng.randint(0, 6)
                val = gen.random_pauli_string(rng, n=vlen, sign=True)
            yield op, [s, a, z, st, kind, val]
        elif op in ("al.cs_add", "al.cs_iadd", "al.cs_mul_cs", "al.cs_imul_cs"):
            yield op, [rand_cs(rng, max_n=8), rand_cs(rng, max_n=8)]
        elif op in ("al.cs_mul_int", "al.cs_rmul_int", "al.cs_imul_int"):
            yield op, [rand_cs(rng, max_n=6), rng.choice([0, 1, 2, 3, 4])]
        elif op in ("al.cs_pow", "al.cs_ipow"):
            yield op, [rand_cs(rng, max_n=8), rng.choice([0, 1, -1, 2, -2, 3, 4, 6, 12, 12000001, -12000001, -(1 << 63)])]
        elif op == "al.cs_eq":
            a = rand_cs(rng, max_n=8)
            b_ = a if rng.random() < 0.35 else rand_cs(rng, max_n=8)
            yield op, [a, b_]
        elif op == "al.cs_all_cliffords":
            yield op, []
        elif op == "al.cs_outputs":
            yield op, [rand_cs(rng, max_n=10, allow_large=True), rng.choice(["x", "y", "z"]), rng.choice(["True", "False"])]
        else:
            raise AssertionError(op)
