"""Simulator ops: TableauSimulator and FlipSimulator (op prefix `s.`)."""
import math
import struct

import numpy as np
import stim

import gen
from common import L, b, bitrows, bits, c, cl, packed

GATES_1 = [
    "h", "h_xz", "h_xy", "h_yz", "c_xyz", "c_zyx",
    "x", "y", "z", "s", "s_dag",
    "sqrt_x", "sqrt_x_dag", "sqrt_y", "sqrt_y_dag",
    "reset", "reset_x", "reset_y", "reset_z",
]

GATES_2 = [
    "swap", "iswap", "iswap_dag",
    "cnot", "cx", "zcx",
    "cy", "zcy",
    "cz", "zcz",
    "xcx", "xcy", "xcz",
    "ycx", "ycy", "ycz",
]

NOISE_1_METHODS = ["depolarize1", "x_error", "y_error", "z_error"]
NOISE_2_METHODS = ["depolarize2"]

FLIP_BATCH_SIZES = [
    0, 1, 2, 3, 5, 7, 8, 9, 13, 15, 16, 17,
    31, 32, 33, 63, 64, 65, 73, 127, 128, 129, 137, 255, 256, 257, 263, 385,
]


def enc_circ(text):
    return text.replace("\n", "@@")


def dec_circ(text):
    return text.replace("@@", "\n")


def parse_ints(s):
    if not s.strip():
        return []
    return [int(x) for x in s.split()]


def parse_opt_int(s):
    return None if s == "None" else int(s)


def parse_bool(s):
    return s == "True"


def parse_pauli_arg(kind, val):
    if kind == "int":
        return int(val)
    return val


def unpack_mask_2d(rows, cols, hex_bytes):
    raw = bytes.fromhex(hex_bytes)
    stride = (cols + 7) // 8
    arr = np.zeros((rows, cols), dtype=np.bool_)
    if rows == 0 or cols == 0:
        return arr
    buf = np.frombuffer(raw, dtype=np.uint8).reshape((rows, stride))
    unpacked = np.unpackbits(buf, axis=1, bitorder="little")[:, :cols]
    arr[:, :] = unpacked.astype(np.bool_)
    return arr


def pack_mask_2d(arr):
    rows, cols = arr.shape
    if rows == 0 or cols == 0:
        return ""
    p = np.packbits(arr, axis=1, bitorder="little")
    return p.tobytes().hex()


def make_tableau_from_spec(n, circ_text):
    if n == 0:
        return stim.Tableau(0)
    c_obj = stim.Circuit(dec_circ(circ_text))
    return stim.Tableau.from_circuit(c_obj)


def decode_sv_f32(spec):
    if not spec:
        return []
    out = []
    for pair in spec.split(","):
        re_h, im_h = pair.split(":")
        re = struct.unpack("<f", bytes.fromhex(re_h))[0]
        im = struct.unpack("<f", bytes.fromhex(im_h))[0]
        out.append(np.complex64(complex(re, im)))
    return out


def encode_sv_f32(sv):
    parts = []
    for z in sv:
        re = np.float32(z.real)
        im = np.float32(z.imag)
        re_h = struct.pack("<f", float(re)).hex()
        im_h = struct.pack("<f", float(im)).hex()
        parts.append(f"{re_h}:{im_h}")
    return ",".join(parts)


def run_tab_seq(sim, seq):
    out = []
    if not seq:
        return out
    for line in seq.split("\n"):
        if not line:
            continue
        parts = line.split("|")
        cmd = parts[0]
        if cmd == "GATE1":
            name = parts[1]
            qs = parse_ints(parts[2])
            getattr(sim, name)(*qs)
        elif cmd == "GATE2":
            name = parts[1]
            qs = parse_ints(parts[2])
            getattr(sim, name)(*qs)
        elif cmd == "NOISE":
            name = parts[1]
            p = float(parts[2])
            qs = parse_ints(parts[3])
            getattr(sim, name)(*qs, p=p)
        elif cmd == "DO_CIRC":
            sim.do(stim.Circuit(dec_circ(parts[1])))
        elif cmd == "DO_CIRC2":
            sim.do_circuit(stim.Circuit(dec_circ(parts[1])))
        elif cmd == "DO_PS":
            sim.do(stim.PauliString(parts[1]))
        elif cmd == "DO_PS2":
            sim.do_pauli_string(stim.PauliString(parts[1]))
        elif cmd == "DO_INST":
            inst = stim.Circuit(dec_circ(parts[1]))[0]
            sim.do(inst)
        elif cmd == "DO_REP":
            reps = int(parts[1])
            body = stim.Circuit(dec_circ(parts[2]))
            sim.do(stim.CircuitRepeatBlock(reps, body))
        elif cmd == "DO_TAB":
            n = int(parts[1])
            tab = make_tableau_from_spec(n, parts[2])
            qs = parse_ints(parts[3])
            sim.do_tableau(tab, qs)
        elif cmd == "M":
            out.append("M:" + b(sim.measure(int(parts[1]))))
        elif cmd == "MM":
            qs = parse_ints(parts[1])
            out.append("MM:" + bits(sim.measure_many(*qs)))
        elif cmd == "MK":
            res, kick = sim.measure_kickback(int(parts[1]))
            out.append("MK:" + b(res) + ":" + ("None" if kick is None else str(kick)))
        elif cmd == "MO":
            ps = stim.PauliString(parts[1])
            p = float(parts[2])
            out.append("MO:" + b(sim.measure_observable(ps, flip_probability=p)))
        elif cmd == "PX":
            out.append("PX:" + str(sim.peek_x(int(parts[1]))))
        elif cmd == "PY":
            out.append("PY:" + str(sim.peek_y(int(parts[1]))))
        elif cmd == "PZ":
            out.append("PZ:" + str(sim.peek_z(int(parts[1]))))
        elif cmd == "PB":
            out.append("PB:" + str(sim.peek_bloch(int(parts[1]))))
        elif cmd == "PO":
            out.append("PO:" + str(sim.peek_observable_expectation(stim.PauliString(parts[1]))))
        elif cmd == "PSX":
            desired = parse_bool(parts[1])
            qs = parse_ints(parts[2])
            sim.postselect_x(qs, desired_value=desired)
        elif cmd == "PSY":
            desired = parse_bool(parts[1])
            qs = parse_ints(parts[2])
            sim.postselect_y(qs, desired_value=desired)
        elif cmd == "PSZ":
            desired = parse_bool(parts[1])
            qs = parse_ints(parts[2])
            sim.postselect_z(qs, desired_value=desired)
        elif cmd == "PSO":
            desired = parse_bool(parts[1])
            sim.postselect_observable(stim.PauliString(parts[2]), desired_value=desired)
        elif cmd == "NQ":
            out.append("NQ:" + str(sim.num_qubits))
        elif cmd == "SET_NQ":
            sim.set_num_qubits(int(parts[1]))
        elif cmd == "CS":
            out.append("CS:" + L(str(s) for s in sim.canonical_stabilizers()))
        elif cmd == "CIT":
            out.append("CIT:" + str(sim.current_inverse_tableau()))
        elif cmd == "SIT":
            n = int(parts[1])
            tab = make_tableau_from_spec(n, parts[2])
            sim.set_inverse_tableau(tab)
        elif cmd == "CMR":
            out.append("CMR:" + bits(sim.current_measurement_record()))
        elif cmd == "SV":
            sv = sim.state_vector(endian=parts[1])
            out.append("SV:" + cl(sv))
        elif cmd == "SET_SV":
            sv = decode_sv_f32(parts[2])
            sim.set_state_from_state_vector(sv, endian=parts[1])
        elif cmd == "SET_STAB":
            allow_red = parse_bool(parts[1])
            allow_under = parse_bool(parts[2])
            stabs = [] if not parts[3] else [stim.PauliString(x) for x in parts[3].split(",")]
            sim.set_state_from_stabilizers(
                stabs, allow_redundant=allow_red, allow_underconstrained=allow_under
            )
        else:
            raise AssertionError(f"unknown tab cmd {cmd!r}")
    return out


def fmt_get_flips(arr, major_opt, minor_opt, bit_packed, num_minor):
    if major_opt is None and minor_opt is None:
        if bit_packed:
            rows, cols = arr.shape
            body = "" if rows == 0 else packed(arr)
            return f"{rows}x{cols}:{body}"
        rows, cols = arr.shape
        body = "" if rows == 0 else bitrows(arr)
        return f"{rows}x{cols}:{body}"
    if major_opt is not None and minor_opt is None:
        if bit_packed:
            # Upstream Stim's 1D bits_to_numpy_uint8_packed doesn't mask SIMD padding bits
            # past batch_size, whereas BitTable (and upstream to_numpy) guarantees zero padding.
            arr = arr.copy()
            if (num_minor & 7) and len(arr) > 0:
                arr[-1] &= (1 << (num_minor & 7)) - 1
            return f"{arr.shape[0]}:{packed(arr)}"
        return f"{arr.shape[0]}:{bits(arr)}"
    if major_opt is None and minor_opt is not None:
        if bit_packed:
            return f"{arr.shape[0]}:{packed(arr)}"
        return f"{arr.shape[0]}:{bits(arr)}"
    return b(arr.item())


def fmt_export_slot(arr, bit_packed):
    if arr is None:
        return "None"
    rows, cols = arr.shape
    if bit_packed:
        body = "" if rows == 0 else packed(arr)
        return f"{rows}x{cols}:{body}"
    body = "" if rows == 0 else bitrows(arr)
    return f"{rows}x{cols}:{body}"


def run_flip_seq(sim, seq):
    out = []
    if not seq:
        return out
    for line in seq.split("\n"):
        if not line:
            continue
        parts = line.split("|")
        cmd = parts[0]
        if cmd == "COUNTS":
            out.append(
                f"C:{sim.batch_size},{sim.num_qubits},{sim.num_measurements},"
                f"{sim.num_detectors},{sim.num_observables}"
            )
        elif cmd == "DO_CIRC":
            sim.do(stim.Circuit(dec_circ(parts[1])))
        elif cmd == "DO_INST":
            inst = stim.Circuit(dec_circ(parts[1]))[0]
            sim.do(inst)
        elif cmd == "DO_REP":
            reps = int(parts[1])
            body = stim.Circuit(dec_circ(parts[2]))
            sim.do(stim.CircuitRepeatBlock(reps, body))
        elif cmd == "DO_REP":
            reps = int(parts[1])
            body = stim.Circuit(dec_circ(parts[2]))
            sim.do(stim.CircuitRepeatBlock(reps, body))
        elif cmd == "SET_PF":
            p_arg = parse_pauli_arg(parts[1], parts[2])
            sim.set_pauli_flip(p_arg, qubit_index=int(parts[3]), instance_index=int(parts[4]))
        elif cmd == "BCAST":
            p_arg = parse_pauli_arg(parts[1], parts[2])
            prob = float(parts[3])
            rows, cols = int(parts[4]), int(parts[5])
            mask = unpack_mask_2d(rows, cols, parts[6])
            sim.broadcast_pauli_errors(pauli=p_arg, mask=mask, p=prob)
        elif cmd == "PEEK_ALL":
            out.append("PA:" + L(str(p) for p in sim.peek_pauli_flips()))
        elif cmd == "PEEK_ONE":
            out.append("P1:" + str(sim.peek_pauli_flips(instance_index=int(parts[1]))))
        elif cmd in ("GET_M", "GET_D", "GET_O"):
            major = parse_opt_int(parts[1])
            minor = parse_opt_int(parts[2])
            bp = parse_bool(parts[3])
            if cmd == "GET_M":
                arr = sim.get_measurement_flips(record_index=major, instance_index=minor, bit_packed=bp)
            elif cmd == "GET_D":
                arr = sim.get_detector_flips(detector_index=major, instance_index=minor, bit_packed=bp)
            else:
                arr = sim.get_observable_flips(observable_index=major, instance_index=minor, bit_packed=bp)
            out.append(f"{cmd}:" + fmt_get_flips(arr, major, minor, bp, sim.batch_size))
        elif cmd == "APP_M2":
            rows, cols = int(parts[1]), int(parts[2])
            mask = unpack_mask_2d(rows, cols, parts[3])
            if parse_bool(parts[4]):
                stride = (cols + 7) // 8
                raw = np.frombuffer(bytes.fromhex(parts[3]), dtype=np.uint8).reshape((rows, stride))
                sim.append_measurement_flips(raw)
            else:
                sim.append_measurement_flips(mask)
        elif cmd == "APP_M1":
            arr = np.array([ch == "1" for ch in parts[1]], dtype=np.bool_)
            sim.append_measurement_flips(arr)
        elif cmd == "CLEAR":
            sim.clear()
        elif cmd == "BERN":
            n = int(parts[1])
            p = float(parts[2])
            mode = parts[3]
            if mode == "unpacked":
                arr = sim.generate_bernoulli_samples(n, p=p, bit_packed=False)
                out.append("BU:" + bits(arr))
            elif mode == "packed":
                arr = sim.generate_bernoulli_samples(n, p=p, bit_packed=True)
                out.append("BP:" + packed(arr))
            elif mode == "packed_into":
                buf_len = int(parts[4])
                # Use a 1-byte-strided slice when buf_len == 0 so Python exercises the
                # contiguous (stride=1) path matching Rust's contiguous `&mut [u8]` slice
                # (np.empty(0) has strides=(0,), which sends Python down the strided path).
                buf = np.full(max(buf_len, 1), 0xAA, dtype=np.uint8)[:buf_len]
                res = sim.generate_bernoulli_samples(n, p=p, bit_packed=True, out=buf)
                out.append("BI:" + packed(res))
            else:
                raise AssertionError(mode)
        elif cmd == "EXPORT":
            tr = parse_bool(parts[1])
            bp = parse_bool(parts[2])
            flags = [parse_bool(x) for x in parts[3:8]]
            res = sim.to_numpy(
                bit_packed=bp,
                transpose=tr,
                output_xs=flags[0],
                output_zs=flags[1],
                output_measure_flips=flags[2],
                output_detector_flips=flags[3],
                output_observable_flips=flags[4],
            )
            out.append("EX:" + L(fmt_export_slot(x, bp) for x in res))
        else:
            raise AssertionError(f"unknown flip cmd {cmd!r}")
    return out


def _tab_run(seed, seq):
    sim = stim.TableauSimulator(seed=int(seed))
    return "\n".join(run_tab_seq(sim, seq))


def _tab_copy(seed, seq_before, copy_rng, copy_seed, seq_orig, seq_copy):
    sim = stim.TableauSimulator(seed=int(seed))
    out = run_tab_seq(sim, seq_before)
    sim2 = sim.copy(copy_rng=parse_bool(copy_rng), seed=parse_opt_int(copy_seed))
    out.append("---ORIG---")
    out.extend(run_tab_seq(sim, seq_orig))
    out.append("---COPY---")
    out.extend(run_tab_seq(sim2, seq_copy))
    return "\n".join(out)


def _flip_run(batch_size, disable_rand, num_qubits, seed, seq):
    sim = stim.FlipSimulator(
        batch_size=int(batch_size),
        disable_stabilizer_randomization=parse_bool(disable_rand),
        num_qubits=int(num_qubits),
        seed=int(seed),
    )
    return "\n".join(run_flip_seq(sim, seq))


def _flip_copy(batch_size, disable_rand, num_qubits, seed, seq_before, copy_rng, copy_seed, seq_orig, seq_copy):
    sim = stim.FlipSimulator(
        batch_size=int(batch_size),
        disable_stabilizer_randomization=parse_bool(disable_rand),
        num_qubits=int(num_qubits),
        seed=int(seed),
    )
    out = run_flip_seq(sim, seq_before)
    sim2 = sim.copy(copy_rng=parse_bool(copy_rng), seed=parse_opt_int(copy_seed))
    out.append("---ORIG---")
    out.extend(run_flip_seq(sim, seq_orig))
    out.append("---COPY---")
    out.extend(run_flip_seq(sim2, seq_copy))
    return "\n".join(out)


PY = {
    "s.tab_seq": _tab_run,
    "s.tab_gates": _tab_run,
    "s.tab_state": _tab_run,
    "s.tab_err": _tab_run,
    "s.tab_copy": _tab_copy,
    "s.flip_seq": _flip_run,
    "s.flip_bernoulli": _flip_run,
    "s.flip_export": _flip_run,
    "s.flip_err": _flip_run,
    "s.flip_copy": _flip_copy,
}


# ---- random case generators ----

def rand_unitary_circuit_for_n(rng, n):
    if n == 0:
        return ""
    text = gen.random_circuit(rng, num_qubits=n, unitary_only=True, tags=False, repeat=False, coords=False, max_ops=6)
    # Ensure exact num_qubits == n by touching qubit n - 1.
    return text + f"\nI {n - 1}"


def rand_qs_str(rng, nq, k_min=1, k_max=3):
    k = rng.randint(k_min, k_max)
    return " ".join(str(rng.randrange(nq)) for _ in range(k))


def rand_pairs_str(rng, nq, max_pairs=2):
    if nq < 2:
        return ""
    out = []
    for _ in range(rng.randint(1, max_pairs)):
        a, b_q = rng.sample(range(nq), 2)
        out.extend([str(a), str(b_q)])
    return " ".join(out)


def rand_tab_circuit(rng, nq):
    return gen.random_circuit(
        rng,
        num_qubits=nq,
        noise=rng.random() < 0.7,
        feedback=rng.random() < 0.6,
        meas=rng.random() < 0.7,
        tags=rng.random() < 0.3,
        repeat=rng.random() < 0.4,
        annotations=rng.random() < 0.4,
        max_ops=6,
        sweep=False,
        heralded=rng.random() < 0.5,
        mpp=rng.random() < 0.6,
        coords=rng.random() < 0.3,
    )


def gen_tab_seq_cmds(rng, nq, length, allow_sv=True):
    cmds = [f"SET_NQ|{nq}"]
    cur_nq = nq
    has_meas = False
    for _ in range(length):
        kind = rng.choice([
            "g1", "g1", "g2", "g2", "noise", "do_circ", "do_circ2", "do_ps",
            "do_inst", "do_rep", "do_tab", "m", "mm", "mk", "mo", "peek", "peek_obs",
            "postselect", "postselect_multi", "nq", "set_nq", "cs", "cit", "cmr", "sv",
        ])
        if kind == "g1":
            g = rng.choice(GATES_1)
            qs = rand_qs_str(rng, nq, 1, 3)
            cmds.append(f"GATE1|{g}|{qs}")
        elif kind == "g2":
            if nq >= 2:
                g = rng.choice(GATES_2)
                cmds.append(f"GATE2|{g}|{rand_pairs_str(rng, nq)}")
            else:
                cmds.append(f"GATE1|{rng.choice(GATES_1)}|0")
        elif kind == "noise":
            if nq >= 2 and rng.random() < 0.3:
                p = gen.rand_prob(rng, 0.0, 0.5)
                cmds.append(f"NOISE|depolarize2|{gen.fmt_num(p)}|{rand_pairs_str(rng, nq)}")
            else:
                g = rng.choice(NOISE_1_METHODS)
                p = gen.rand_prob(rng, 0.0, 0.5)
                cmds.append(f"NOISE|{g}|{gen.fmt_num(p)}|{rand_qs_str(rng, nq, 1, 3)}")
        elif kind == "do_circ":
            cmds.append("DO_CIRC|" + enc_circ(rand_tab_circuit(rng, nq)))
        elif kind == "do_circ2":
            cmds.append("DO_CIRC2|" + enc_circ(rand_tab_circuit(rng, nq)))
        elif kind == "do_ps":
            ps = gen.random_pauli_string(rng, rng.randint(0, nq + 1), sign=True)
            cmd = rng.choice(["DO_PS", "DO_PS2"])
            cmds.append(f"{cmd}|{ps}")
        elif kind == "do_inst":
            if has_meas and rng.random() < 0.3:
                g = rng.choice(["CX", "CY", "CZ"])
                cmds.append(f"DO_INST|{g} rec[-1] {rng.randrange(nq)}")
            else:
                c_txt = gen.random_circuit(
                    rng, num_qubits=nq, noise=True, feedback=False, meas=True,
                    tags=False, repeat=False, annotations=True, max_ops=1, sweep=False,
                )
                first_line = c_txt.split("\n")[0]
                cmds.append("DO_INST|" + enc_circ(first_line))
        elif kind == "do_rep":
            body = gen.random_circuit(
                rng, num_qubits=nq, noise=True, feedback=False, meas=True,
                tags=False, repeat=False, annotations=True, max_ops=3, sweep=False,
            )
            cmds.append(f"DO_REP|{rng.randint(1, 4)}|{enc_circ(body)}")
        elif kind == "do_tab":
            tn = rng.randint(1, min(3, nq))
            qs = " ".join(str(x) for x in rng.sample(range(nq), tn))
            cmds.append(f"DO_TAB|{tn}|{enc_circ(rand_unitary_circuit_for_n(rng, tn))}|{qs}")
        elif kind == "m":
            cmds.append(f"M|{rng.randrange(nq)}")
            has_meas = True
        elif kind == "mm":
            cmds.append(f"MM|{rand_qs_str(rng, nq, 1, 4)}")
            has_meas = True
        elif kind == "mk":
            cmds.append(f"MK|{rng.randrange(nq)}")
            has_meas = True
        elif kind == "mo":
            ps = gen.random_pauli_string(rng, rng.randint(0, nq + 1), sign=False)
            p = rng.choice([0, 0, 0.1, 0.5, 0.75, 1])
            cmds.append(f"MO|{ps}|{gen.fmt_num(p)}")
            has_meas = True
        elif kind == "peek":
            if cur_nq > 0:
                q = rng.randrange(cur_nq)
                cmds.append(f"{rng.choice(['PX', 'PY', 'PZ', 'PB'])}|{q}")
        elif kind == "peek_obs":
            ps = gen.random_pauli_string(rng, rng.randint(0, nq + 1), sign=False)
            cmds.append(f"PO|{ps}")
        elif kind == "postselect":
            q = rng.randrange(nq)
            basis = rng.choice(["X", "Y", "Z", "O"])
            des = rng.choice(["False", "True"])
            if basis == "X":
                cmds.append(f"GATE1|reset|{q}")
                cmds.append(f"PSX|{des}|{q}")
            elif basis == "Y":
                cmds.append(f"GATE1|reset|{q}")
                cmds.append(f"PSY|{des}|{q}")
            elif basis == "Z":
                cmds.append(f"GATE1|reset_x|{q}")
                cmds.append(f"PSZ|{des}|{q}")
            else:
                cmds.append(f"GATE1|reset_x|{q}")
                ps = "+" + "_" * q + "Z"
                cmds.append(f"PSO|{des}|{ps}")
        elif kind == "postselect_multi" and nq >= 2:
            qs = rng.sample(range(nq), 2)
            qs_str = f"{qs[0]} {qs[1]}"
            des = rng.choice(["False", "True"])
            basis = rng.choice(["X", "Y", "Z"])
            if basis == "X":
                cmds.append(f"GATE1|reset|{qs_str}")
                cmds.append(f"GATE2|cz|{qs_str}")
                cmds.append(f"PSX|{des}|{qs_str}")
            elif basis == "Y":
                cmds.append(f"GATE1|reset|{qs_str}")
                cmds.append(f"PSY|{des}|{qs_str}")
            else:
                cmds.append(f"GATE1|reset_x|{qs_str}")
                cmds.append(f"PSZ|{des}|{qs_str}")
        elif kind == "nq":
            cmds.append("NQ")
        elif kind == "set_nq":
            new_nq = rng.randint(0, nq + 2)
            cmds.append(f"SET_NQ|{new_nq}")
            cur_nq = new_nq
        elif kind == "cs":
            cmds.append("CS")
        elif kind == "cit":
            cmds.append("CIT")
        elif kind == "cmr":
            cmds.append("CMR")
        elif kind == "sv" and allow_sv and nq <= 5:
            sv_nq = min(nq, 4)
            cmds.append(f"SET_NQ|{sv_nq}")
            cur_nq = sv_nq
            cmds.append(f"SV|{rng.choice(['little', 'big'])}")
    # Always end with a rich state summary
    cmds.append("NQ")
    cmds.append("CMR")
    cmds.append("CS")
    cmds.append("CIT")
    return cmds


def gen_tab_gates_case(rng):
    seed = rng.randrange(1 << 63)
    nq = rng.randint(2, 5)
    cmds = [f"SET_NQ|{nq}"]
    # Apply a shuffled subset of gates (including all 1q, 2q, resets, noise)
    for g in rng.sample(GATES_1, rng.randint(4, len(GATES_1))):
        cmds.append(f"GATE1|{g}|{rand_qs_str(rng, nq, 1, 3)}")
    for g in rng.sample(GATES_2, rng.randint(4, len(GATES_2))):
        cmds.append(f"GATE2|{g}|{rand_pairs_str(rng, nq, 2)}")
    for g in NOISE_1_METHODS:
        p = rng.choice([0, 0.1, 0.5, 1])
        cmds.append(f"NOISE|{g}|{gen.fmt_num(p)}|{rand_qs_str(rng, nq, 1, 3)}")
    cmds.append(f"NOISE|depolarize2|{gen.fmt_num(rng.choice([0, 0.25, 1]))}|{rand_pairs_str(rng, nq, 2)}")
    cmds.extend(["NQ", "CS", "CIT", f"SV|{rng.choice(['little', 'big'])}"])
    return [seed, "\n".join(cmds)]


def gen_tab_state_case(rng):
    seed = rng.randrange(1 << 63)
    sub = rng.choice(["sv_roundtrip", "sv_set", "stabs", "inv_tab", "do_tab", "empty_targets", "untracked_peek"])
    cmds = []
    if sub == "sv_roundtrip":
        nq = rng.randint(0, 5)
        if nq > 0:
            cmds.append("DO_CIRC|" + enc_circ(rand_tab_circuit(rng, nq)))
        cmds.append(f"SET_NQ|{nq}")
        cmds.append("SV|little")
        cmds.append("SV|big")
        cmds.append("CS")
    elif sub == "sv_set":
        # Build a valid stabilizer state vector via python stim (and occasionally corrupt it)
        nq = rng.randint(0, 4)
        tmp = stim.TableauSimulator(seed=rng.randrange(1 << 63))
        if nq > 0:
            tmp.do(stim.Circuit(rand_tab_circuit(rng, nq)))
        tmp.set_num_qubits(nq)
        endian = rng.choice(["little", "big"])
        sv = list(tmp.state_vector(endian=endian))
        if rng.random() < 0.35 and sv:
            # Multiply by a random global phase (stabilizer states are invariant up to global phase)
            phase = rng.choice([1.0, -1.0, 1j, -1j, (1.0 + 1j) / math.sqrt(2)])
            sv = [np.complex64(complex(z) * phase) for z in sv]
        if rng.random() < 0.25 and sv:
            # Corrupt state vector (non-stabilizer / unnormalized / wrong length)
            kind = rng.choice(["scale", "perturb", "trunc", "empty"])
            if kind == "scale":
                sv = [z * 2.0 for z in sv]
            elif kind == "perturb":
                sv[0] = np.complex64(sv[0] + 0.123)
            elif kind == "trunc" and len(sv) > 1:
                sv = sv[:-1]
            else:
                sv = []
        if rng.random() < 0.1:
            endian = "middle"
        cmds.append(f"SET_SV|{endian}|{encode_sv_f32(sv)}")
        cmds.extend(["NQ", "CS", "CIT", "SV|little"])
    elif sub == "stabs":
        nq = rng.randint(0, 4)
        tmp = stim.TableauSimulator(seed=rng.randrange(1 << 63))
        if nq > 0:
            tmp.do(stim.Circuit(rand_tab_circuit(rng, nq)))
        tmp.set_num_qubits(nq)
        stabs = [str(s) for s in tmp.canonical_stabilizers()]
        allow_red = rng.choice(["False", "True"])
        allow_under = rng.choice(["False", "True"])
        mod = rng.choice(["exact", "redundant", "under", "shuffle_pad", "contradict", "anticommute", "imag", "empty"])
        if mod == "redundant" and stabs:
            stabs.append(stabs[0])
            if rng.random() < 0.5:
                stabs.append("+" + "_" * nq)
        elif mod == "under" and stabs:
            stabs.pop()
        elif mod == "shuffle_pad" and stabs:
            rng.shuffle(stabs)
            # Vary lengths by trimming trailing '_'
            stabs = [s.rstrip("_") or s[:1] for s in stabs]
        elif mod == "contradict" and stabs:
            s0 = stabs[0]
            neg = ("-" if s0[0] == "+" else "+") + s0[1:]
            stabs.append(neg)
        elif mod == "anticommute":
            stabs = ["+Z", "+X"]
        elif mod == "imag":
            stabs = ["+iZ"]
        elif mod == "empty":
            stabs = []
        cmds.append(f"SET_STAB|{allow_red}|{allow_under}|{','.join(stabs)}")
        cmds.extend(["NQ", "CS", "CIT"])
    elif sub == "inv_tab":
        nq = rng.randint(0, 4)
        cmds.append(f"SIT|{nq}|{enc_circ(rand_unitary_circuit_for_n(rng, nq))}")
        cmds.extend(["NQ", "CS", "CIT", f"M|{rng.randrange(max(nq, 1))}", "CMR"])
    elif sub == "do_tab":
        nq = rng.randint(1, 5)
        cmds.append(f"SET_NQ|{nq}")
        cmds.append("DO_CIRC|" + enc_circ(rand_tab_circuit(rng, nq)))
        tn = rng.randint(0, min(3, nq))
        qs = " ".join(str(x) for x in rng.sample(range(nq), tn))
        cmds.append(f"DO_TAB|{tn}|{enc_circ(rand_unitary_circuit_for_n(rng, tn))}|{qs}")
        cmds.extend(["NQ", "CS", "CIT"])
    elif sub == "empty_targets":
        # Test 0-target calls on a simulator with >=1 qubit (on a 0-qubit simulator Python
        # bumps num_qubits to 1 via ensure_large_enough_for_qubits(0 + 1), whereas Rust treats &[] as a no-op).
        cmds.append(f"SET_NQ|{rng.randint(1, 3)}")
        kind = rng.choice(["g1", "g2", "noise1", "noise2", "mm", "psx", "psy", "psz", "do_tab0"])
        if kind == "g1":
            cmds.append(f"GATE1|{rng.choice(GATES_1)}|")
        elif kind == "g2":
            cmds.append(f"GATE2|{rng.choice(GATES_2)}|")
        elif kind == "noise1":
            cmds.append(f"NOISE|{rng.choice(NOISE_1_METHODS)}|0.1|")
        elif kind == "noise2":
            cmds.append("NOISE|depolarize2|0.1|")
        elif kind == "mm":
            cmds.append("MM|")
        elif kind == "psx":
            cmds.append("PSX|False|")
        elif kind == "psy":
            cmds.append("PSY|False|")
        elif kind == "psz":
            cmds.append("PSZ|False|")
        else:
            cmds.append("DO_TAB|0||")
        cmds.extend(["NQ", "CS", "CMR"])
    else:
        # untracked_peek: peek_x/y/z/bloch on qubit >= num_qubits.
        # Compare returned expectation/Bloch value only (Rust takes &self so it does not mutate num_qubits).
        nq = rng.randint(0, 2)
        cmds.append(f"SET_NQ|{nq}")
        q = nq + rng.randint(0, 3)
        cmds.append(f"{rng.choice(['PX', 'PY', 'PZ', 'PB'])}|{q}")
    return [seed, "\n".join(cmds)]


def gen_tab_err_case(rng):
    seed = rng.randrange(1 << 63)
    nq = rng.randint(2, 4)
    cmds = [f"SET_NQ|{nq}", "DO_CIRC|" + enc_circ(rand_tab_circuit(rng, nq))]
    err_kind = rng.choice([
        "bad_postselect_z", "bad_postselect_x", "bad_postselect_y", "bad_postselect_obs",
        "bad_postselect_bell",
        "imag_peek_obs", "imag_meas_obs", "imag_ps_obs",
        "bad_p_noise", "bad_p_mo", "odd_2q", "dup_2q", "dup_dep2", "odd_dep2",
        "bad_endian",
        "bad_do_tab_len", "bad_do_tab_dup",
        "bad_rec_fb", "sweep_in_tab", "bad_inst",
    ])
    if err_kind == "bad_postselect_z":
        cmds.extend(["GATE1|reset|0", "PSZ|True|0"])
    elif err_kind == "bad_postselect_x":
        cmds.extend(["GATE1|reset_x|0", "PSX|True|0"])
    elif err_kind == "bad_postselect_y":
        cmds.extend(["GATE1|reset_y|0", "PSY|True|0"])
    elif err_kind == "bad_postselect_obs":
        cmds.extend(["GATE1|reset|0", "PSO|True|+Z"])
    elif err_kind == "bad_postselect_bell":
        cmds.extend(["GATE1|reset|0 1", "GATE1|h|0", "GATE2|cx|0 1", "GATE1|x|1", "PSZ|False|0 1"])
    elif err_kind == "imag_peek_obs":
        cmds.append("PO|" + rng.choice(["+iX", "-iZZ", "+i"]))
    elif err_kind == "imag_meas_obs":
        cmds.append("MO|" + rng.choice(["+iX", "-iY"]) + "|0")
    elif err_kind == "imag_ps_obs":
        cmds.append("PSO|False|" + rng.choice(["+iZ", "-iXX"]))
    elif err_kind == "bad_p_noise":
        g = rng.choice(NOISE_1_METHODS + NOISE_2_METHODS)
        p = rng.choice(["-0.1", "1.01", "2.0", "nan"])
        qs = "0 1" if g == "depolarize2" else "0"
        cmds.append(f"NOISE|{g}|{p}|{qs}")
    elif err_kind == "bad_p_mo":
        p = rng.choice(["-0.01", "1.5", "nan"])
        cmds.append(f"MO|+Z|{p}")
    elif err_kind == "odd_2q":
        cmds.append(f"GATE2|{rng.choice(GATES_2)}|0 1 2")
    elif err_kind == "dup_2q":
        cmds.append(f"GATE2|{rng.choice(GATES_2)}|1 1")
    elif err_kind == "dup_dep2":
        cmds.append("NOISE|depolarize2|0.1|0 0")
    elif err_kind == "odd_dep2":
        cmds.append("NOISE|depolarize2|0.1|0")
    elif err_kind == "oob_qubit":
        big = (1 << 24) + rng.choice([0, 1, 100])
        sub = rng.choice(["g1", "g2", "m", "mm", "mk", "ps"])
        if sub == "g1":
            cmds.append(f"GATE1|h|{big}")
        elif sub == "g2":
            cmds.append(f"GATE2|cx|0 {big}")
        elif sub == "m":
            cmds.append(f"M|{big}")
        elif sub == "mm":
            cmds.append(f"MM|0 {big}")
        elif sub == "mk":
            cmds.append(f"MK|{big}")
        else:
            cmds.append(f"PSZ|False|{big}")
    elif err_kind == "oob_set_nq":
        cmds.append(f"SET_NQ|{(1 << 24) + 1}")
    elif err_kind == "bad_endian":
        cmds.append("SV|weird")
    elif err_kind == "bad_do_tab_len":
        cmds.append(f"DO_TAB|2|{enc_circ(rand_unitary_circuit_for_n(rng, 2))}|0")
    elif err_kind == "bad_do_tab_dup":
        cmds.append(f"DO_TAB|2|{enc_circ(rand_unitary_circuit_for_n(rng, 2))}|1 1")
    elif err_kind == "bad_rec_fb":
        cmds.append("DO_CIRC|CX rec[-9999] 0")
    elif err_kind == "sweep_in_tab":
        cmds.append("DO_CIRC|CX sweep[0] 0")
    else:
        cmds.append("DO_CIRC|X_ERROR(2.0) 0")
    cmds.extend(["NQ", "CS"])
    return [seed, "\n".join(cmds)]


def gen_tab_copy_case(rng):
    seed = rng.randrange(1 << 63)
    nq = rng.randint(2, 4)
    before = gen_tab_seq_cmds(rng, nq, rng.randint(2, 6), allow_sv=False)
    mode = rng.choice(["copy_rng", "reseed", "both_err"])
    if mode == "copy_rng":
        copy_rng, copy_seed = "True", "None"
        after = gen_tab_seq_cmds(rng, nq, rng.randint(3, 6), allow_sv=True)
        return [seed, "\n".join(before), copy_rng, copy_seed, "\n".join(after), "\n".join(after)]
    if mode == "reseed":
        copy_rng, copy_seed = "False", str(rng.randrange(1 << 63))
        a1 = gen_tab_seq_cmds(rng, nq, rng.randint(3, 5), allow_sv=True)
        a2 = gen_tab_seq_cmds(rng, nq, rng.randint(3, 5), allow_sv=True)
        return [seed, "\n".join(before), copy_rng, copy_seed, "\n".join(a1), "\n".join(a2)]
    return [seed, "\n".join(before), "True", str(rng.randrange(1 << 63)), "NQ", "NQ"]


# ---- FlipSimulator case generators ----

def rand_flip_circuit(rng, nq):
    if rng.random() < 0.25:
        return gen.detector_circuit(rng, max_ops=8, small=True)
    return gen.random_circuit(
        rng,
        num_qubits=nq,
        noise=True,
        feedback=rng.random() < 0.5,
        meas=True,
        tags=rng.random() < 0.3,
        repeat=rng.random() < 0.4,
        annotations=True,
        max_ops=8,
        sweep=False,
        heralded=rng.random() < 0.5,
        mpp=rng.random() < 0.6,
        coords=rng.random() < 0.3,
    )


def rand_mask_hex(rng, rows, cols):
    if rows == 0 or cols == 0:
        return ""
    stride = (cols + 7) // 8
    tail_mask = (1 << (cols & 7)) - 1 if (cols & 7) else 0xFF
    bs = bytearray()
    for _ in range(rows):
        for b_i in range(stride):
            v = rng.randrange(256)
            if b_i + 1 == stride:
                v &= tail_mask
            bs.append(v)
    return bs.hex()


def rand_pauli_spec(rng):
    if rng.random() < 0.4:
        return "int", str(rng.randint(0, 3))
    return "str", rng.choice(["I", "_", "X", "Y", "Z"])


def gen_flip_seq_cmds(rng, bs, nq, length):
    cmds = ["COUNTS"]
    # Track rough measurement/detector/observable presence so selectors often hit valid indices
    has_ops = False
    for _ in range(length):
        kind = rng.choice([
            "do_circ", "do_circ", "do_inst", "do_rep", "set_pf", "bcast",
            "peek_all", "peek_one", "get_m", "get_d", "get_o",
            "app_m2", "app_m1", "clear", "bern", "export", "counts",
        ])
        if kind == "do_circ":
            cmds.append("DO_CIRC|" + enc_circ(rand_flip_circuit(rng, nq)))
            has_ops = True
        elif kind == "do_inst":
            c_txt = gen.random_circuit(
                rng, num_qubits=nq, noise=True, feedback=False, meas=True,
                tags=False, repeat=False, annotations=False, max_ops=1, sweep=False,
            )
            cmds.append("DO_INST|" + enc_circ(c_txt.split("\n")[0]))
            has_ops = True
        elif kind == "do_rep":
            body = gen.random_circuit(
                rng, num_qubits=nq, noise=True, feedback=False, meas=True,
                tags=False, repeat=False, annotations=True, max_ops=3, sweep=False,
            )
            cmds.append(f"DO_REP|{rng.randint(1, 4)}|{enc_circ(body)}")
            has_ops = True
        elif kind == "set_pf" and bs > 0:
            pk, pv = rand_pauli_spec(rng)
            q = rng.randint(0, nq + 2)
            inst = rng.randrange(bs)
            cmds.append(f"SET_PF|{pk}|{pv}|{q}|{inst}")
        elif kind == "bcast":
            pk, pv = rand_pauli_spec(rng)
            rows = rng.randint(0, nq + 2)
            p = rng.choice([0, 1e-45, 0.005, 0.0199, 0.02, 0.1, 0.35, 0.5, 0.8, 1.0 - 1e-10, 1])
            cmds.append(f"BCAST|{pk}|{pv}|{gen.fmt_num(p)}|{rows}|{bs}|{rand_mask_hex(rng, rows, bs)}")
        elif kind == "peek_all" and bs <= 80:
            cmds.append("PEEK_ALL")
        elif kind == "peek_one" and bs > 0:
            cmds.append(f"PEEK_ONE|{rng.randrange(bs)}")
        elif kind == "get_m":
            minor = "None" if (bs == 0 or rng.random() < 0.6) else str(rng.randrange(bs))
            bp = rng.choice(["False", "True"])
            cmds.append(f"GET_M|None|{minor}|{bp}")
        elif kind == "get_d":
            minor = "None" if (bs == 0 or rng.random() < 0.6) else str(rng.randrange(bs))
            bp = rng.choice(["False", "True"])
            cmds.append(f"GET_D|None|{minor}|{bp}")
        elif kind == "get_o":
            minor = "None" if (bs == 0 or rng.random() < 0.6) else str(rng.randrange(bs))
            bp = rng.choice(["False", "True"])
            cmds.append(f"GET_O|None|{minor}|{bp}")
        elif kind == "app_m2":
            rows = rng.randint(0, 4)
            use_packed = rng.choice(["False", "True"])
            cmds.append(f"APP_M2|{rows}|{bs}|{rand_mask_hex(rng, rows, bs)}|{use_packed}")
            if rows >= 2 and rng.random() < 0.4:
                obs_idx = rng.choice([0, 1, 5])
                cmds.append(f"DO_CIRC|DETECTOR rec[-1] rec[-2]@@OBSERVABLE_INCLUDE({obs_idx}) rec[-1]")
        elif kind == "app_m1":
            s = "".join(rng.choice("01") for _ in range(bs))
            cmds.append(f"APP_M1|{s}")
        elif kind == "clear":
            cmds.append("CLEAR")
            cmds.append("COUNTS")
        elif kind == "bern":
            n = rng.choice([0, 1, 7, 8, 9, 15, 63, 64, 65, 130])
            p = rng.choice([0, 0.005, 0.02, 0.25, 0.5, 0.75, 1])
            mode = rng.choice(["unpacked", "packed", "packed_into"])
            if mode == "packed_into":
                cmds.append(f"BERN|{n}|{gen.fmt_num(p)}|packed_into|{(n + 7) // 8}")
            else:
                cmds.append(f"BERN|{n}|{gen.fmt_num(p)}|{mode}")
        elif kind == "export":
            tr = rng.choice(["False", "True"])
            bp = rng.choice(["False", "True"])
            flags = [rng.choice(["False", "True"]) for _ in range(5)]
            if all(x == "False" for x in flags):
                flags[rng.randrange(5)] = "True"
            cmds.append(f"EXPORT|{tr}|{bp}|" + "|".join(flags))
        else:
            cmds.append("COUNTS")
    if not has_ops:
        cmds.append("DO_CIRC|" + enc_circ(rand_flip_circuit(rng, nq)))
    # Always inspect final state completely
    cmds.append("COUNTS")
    cmds.append("EXPORT|False|True|True|True|True|True|True")
    cmds.append("EXPORT|True|True|True|True|True|True|True")
    if bs <= 40:
        cmds.append("PEEK_ALL")
    elif bs > 0:
        cmds.append(f"PEEK_ONE|{bs - 1}")
    return cmds


def gen_flip_bernoulli_case(rng):
    bs = rng.choice([1, 7, 16, 65, 129])
    dis = rng.choice(["False", "True"])
    nq = rng.randint(0, 3)
    seed = rng.randrange(1 << 63)
    cmds = []
    for _ in range(rng.randint(1, 5)):
        n = rng.choice([0, 1, 2, 7, 8, 9, 15, 16, 17, 31, 63, 64, 65, 127, 128, 129, 513, 4096, 4105])
        p = rng.choice([0, 0.001, 0.01, 0.019, 0.02, 0.05, 0.25, 0.5, 0.75, 0.95, 0.985, 0.999, 1])
        mode = rng.choice(["unpacked", "packed", "packed_into"])
        if mode == "packed_into":
            cmds.append(f"BERN|{n}|{gen.fmt_num(p)}|packed_into|{(n + 7) // 8}")
        else:
            cmds.append(f"BERN|{n}|{gen.fmt_num(p)}|{mode}")
    # Follow with a noisy circuit op to confirm RNG stream stays identical
    cmds.append("DO_CIRC|X_ERROR(0.3) 0 1@@M 0 1")
    cmds.append("GET_M|None|None|True")
    return [bs, dis, nq, seed, "\n".join(cmds)]


def gen_flip_export_case(rng):
    bs = rng.choice(FLIP_BATCH_SIZES)
    dis = rng.choice(["False", "True"])
    # Occasionally use >64 qubits/measurements to exercise multi-block 64x64 transpose on both axes.
    if rng.random() < 0.15:
        nq = rng.choice([63, 64, 65, 73, 130])
        seed = rng.randrange(1 << 63)
        cmds = [
            f"BCAST|str|X|0.3|{nq}|{bs}|{rand_mask_hex(rng, nq, bs)}",
            f"BCAST|str|Z|0.3|{nq}|{bs}|{rand_mask_hex(rng, nq, bs)}",
            f"APP_M2|{nq}|{bs}|{rand_mask_hex(rng, nq, bs)}|True",
            "EXPORT|False|True|True|True|True|False|False",
            "EXPORT|True|True|True|True|True|False|False",
            "EXPORT|True|False|True|False|True|False|False",
        ]
        return [bs, dis, nq, seed, "\n".join(cmds)]
    nq = rng.randint(0, 6)
    seed = rng.randrange(1 << 63)
    cmds = []
    # Run a circuit that creates measurements, detectors, observables
    circ = gen.detector_circuit(rng, max_ops=8, small=True) if rng.random() < 0.7 else rand_flip_circuit(rng, max(nq, 1))
    if rng.random() < 0.85:
        cmds.append("DO_CIRC|" + enc_circ(circ))
    # Also test exact single-index queries when we know counts exist via explicit small suffix
    if rng.random() < 0.5:
        cmds.append("DO_CIRC|X_ERROR(0.4) 0@@M 0@@DETECTOR rec[-1]@@OBSERVABLE_INCLUDE(0) rec[-1]")
        for cmd in ("GET_M", "GET_D", "GET_O"):
            for bp in ("False", "True"):
                cmds.append(f"{cmd}|0|None|{bp}")
                if bs > 0:
                    k = rng.randrange(bs)
                    cmds.append(f"{cmd}|None|{k}|{bp}")
                    cmds.append(f"{cmd}|0|{k}|{bp}")
    for tr in ("False", "True"):
        for bp in ("False", "True"):
            flags = [rng.choice(["False", "True"]) for _ in range(5)]
            if all(x == "False" for x in flags):
                flags[rng.randrange(5)] = "True"
            cmds.append(f"EXPORT|{tr}|{bp}|" + "|".join(flags))
    cmds.append("EXPORT|False|False|True|True|True|True|True")
    cmds.append("EXPORT|True|False|True|True|True|True|True")
    return [bs, dis, nq, seed, "\n".join(cmds)]


def gen_flip_copy_case(rng):
    bs = rng.choice([0, 1, 7, 9, 33, 65, 129, 257])
    dis = rng.choice(["False", "True"])
    nq = rng.randint(0, 4)
    seed = rng.randrange(1 << 63)
    before = gen_flip_seq_cmds(rng, bs, max(nq, 1), rng.randint(1, 4))
    mode = rng.choice(["copy_rng", "reseed", "both_err"])
    if mode == "copy_rng":
        after = gen_flip_seq_cmds(rng, bs, max(nq, 1), rng.randint(2, 4))
        return [bs, dis, nq, seed, "\n".join(before), "True", "None", "\n".join(after), "\n".join(after)]
    if mode == "reseed":
        a1 = gen_flip_seq_cmds(rng, bs, max(nq, 1), rng.randint(2, 3))
        a2 = gen_flip_seq_cmds(rng, bs, max(nq, 1), rng.randint(2, 3))
        return [bs, dis, nq, seed, "\n".join(before), "False", str(rng.randrange(1 << 63)), "\n".join(a1), "\n".join(a2)]
    return [bs, dis, nq, seed, "\n".join(before), "True", str(rng.randrange(1 << 63)), "COUNTS", "COUNTS"]


def gen_flip_err_case(rng):
    bs = rng.choice([1, 5, 9, 16])
    dis = rng.choice(["False", "True"])
    nq = rng.randint(1, 4)
    seed = rng.randrange(1 << 63)
    cmds = ["DO_CIRC|X_ERROR(0.2) 0@@M 0@@DETECTOR rec[-1]@@OBSERVABLE_INCLUDE(0) rec[-1]"]
    err_kind = rng.choice([
        "bad_pauli_set", "bad_inst_set", "bad_peek_one",
        "bad_get_m_rec", "bad_get_m_inst", "bad_get_d_idx", "bad_get_o_idx",
        "bad_bcast_pauli", "bad_bcast_cols", "bad_bcast_p",
        "bad_app_m2_cols", "bad_app_m1_len",
        "bad_export_none", "bad_bern_p", "bad_bern_buf",
        "bad_do_circ", "bad_rec_fb", "sweep_in_flip",
    ])
    if err_kind == "bad_pauli_set":
        if rng.random() < 0.5:
            cmds.append("SET_PF|str|Q|0|0")
        else:
            cmds.append("SET_PF|int|4|0|0")
    elif err_kind == "bad_inst_set":
        cmds.append(f"SET_PF|str|X|0|{bs}")
    elif err_kind == "bad_peek_one":
        cmds.append(f"PEEK_ONE|{bs}")
    elif err_kind == "bad_get_m_rec":
        cmds.append("GET_M|5|None|False")
    elif err_kind == "bad_get_m_inst":
        cmds.append(f"GET_M|None|{bs}|False")
    elif err_kind == "bad_get_d_idx":
        cmds.append("GET_D|5|None|False")
    elif err_kind == "bad_get_o_idx":
        cmds.append("GET_O|5|None|False")
    elif err_kind == "bad_bcast_pauli":
        cmds.append(f"BCAST|str|W|0.5|2|{bs}|{rand_mask_hex(rng, 2, bs)}")
    elif err_kind == "bad_bcast_cols":
        bad_cols = bs + 1
        cmds.append(f"BCAST|str|X|0.5|2|{bad_cols}|{rand_mask_hex(rng, 2, bad_cols)}")
    elif err_kind == "bad_bcast_p":
        p = rng.choice(["-0.1", "1.5", "nan"])
        cmds.append(f"BCAST|str|X|{p}|2|{bs}|{rand_mask_hex(rng, 2, bs)}")
    elif err_kind == "bad_app_m2_cols":
        bad_cols = bs + 1
        cmds.append(f"APP_M2|2|{bad_cols}|{rand_mask_hex(rng, 2, bad_cols)}|False")
    elif err_kind == "bad_app_m1_len":
        cmds.append("APP_M1|" + "0" * (bs + 1))
    elif err_kind == "bad_export_none":
        cmds.append("EXPORT|False|False|False|False|False|False|False")
    elif err_kind == "bad_bern_p":
        p = rng.choice(["-0.1", "1.5", "nan"])
        mode = rng.choice(["unpacked", "packed"])
        cmds.append(f"BERN|16|{p}|{mode}")
    elif err_kind == "bad_bern_buf":
        cmds.append("BERN|16|0.5|packed_into|3")
    elif err_kind == "bad_do_circ":
        cmds.append("DO_CIRC|X_ERROR(1.5) 0")
    elif err_kind == "sweep_in_flip":
        cmds.append("DO_CIRC|CX sweep[0] 0")
    else:
        cmds.append("DO_CIRC|DETECTOR rec[-100]")
    cmds.append("COUNTS")
    return [bs, dis, nq, seed, "\n".join(cmds)]


def cases(rng, n):
    ops = [
        ("s.tab_seq", 20),
        ("s.tab_gates", 10),
        ("s.tab_state", 12),
        ("s.tab_err", 10),
        ("s.tab_copy", 8),
        ("s.flip_seq", 16),
        ("s.flip_bernoulli", 8),
        ("s.flip_export", 8),
        ("s.flip_copy", 4),
        ("s.flip_err", 4),
    ]
    names = [k for k, _ in ops]
    weights = [w for _, w in ops]
    for _ in range(n):
        op = rng.choices(names, weights=weights, k=1)[0]
        if op == "s.tab_seq":
            seed = rng.randrange(1 << 63)
            nq = rng.randint(1, 5)
            yield op, [seed, "\n".join(gen_tab_seq_cmds(rng, nq, rng.randint(4, 14)))]
        elif op == "s.tab_gates":
            yield op, gen_tab_gates_case(rng)
        elif op == "s.tab_state":
            yield op, gen_tab_state_case(rng)
        elif op == "s.tab_err":
            yield op, gen_tab_err_case(rng)
        elif op == "s.tab_copy":
            yield op, gen_tab_copy_case(rng)
        elif op == "s.flip_seq":
            bs = rng.choice(FLIP_BATCH_SIZES)
            dis = rng.choice(["False", "True"])
            nq = rng.randint(0, 5)
            seed = rng.randrange(1 << 63)
            yield op, [bs, dis, nq, seed, "\n".join(gen_flip_seq_cmds(rng, bs, max(nq, 1), rng.randint(4, 12)))]
        elif op == "s.flip_bernoulli":
            yield op, gen_flip_bernoulli_case(rng)
        elif op == "s.flip_export":
            yield op, gen_flip_export_case(rng)
        elif op == "s.flip_copy":
            yield op, gen_flip_copy_case(rng)
        elif op == "s.flip_err":
            yield op, gen_flip_err_case(rng)
        else:
            raise AssertionError(op)
