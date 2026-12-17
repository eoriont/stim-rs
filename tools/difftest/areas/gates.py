"""GateData, GateTarget, and target_* ops."""
import stim

import gen
from common import L, b, c


def fmt_unitary(mat):
    if mat is None:
        return "None"
    return L(L(c(z) for z in row) for row in mat)


def fmt_flows(flows):
    if flows is None:
        return "None"
    return L(str(fl) for fl in flows)


def fmt_opt_gate(g):
    return "None" if g is None else g.name


def fmt_gate_props(name):
    gd = stim.gate_data(name)
    r = gd.num_parens_arguments_range
    return "|".join([
        gd.name,
        L(gd.aliases),
        b(gd.is_noisy_gate),
        b(gd.is_reset),
        b(gd.is_single_qubit_gate),
        b(gd.is_symmetric_gate),
        b(gd.is_two_qubit_gate),
        b(gd.is_unitary),
        f"{r.start}..{r.stop}",
        b(gd.produces_measurements),
        b(gd.takes_measurement_record_targets),
        b(gd.takes_pauli_targets),
        fmt_unitary(gd.unitary_matrix),
        fmt_flows(gd.flows),
        fmt_opt_gate(gd.inverse),
        gd.generalized_inverse.name,
        fmt_opt_gate(gd.hadamard_conjugated(unsigned=False)),
        fmt_opt_gate(gd.hadamard_conjugated(unsigned=True)),
    ])


def fmt_target(t):
    qv = "None" if t.qubit_value is None else str(t.qubit_value)
    preds = "".join([
        b(t.is_qubit_target),
        b(t.is_x_target),
        b(t.is_y_target),
        b(t.is_z_target),
        b(t.is_inverted_result_target),
        b(t.is_measurement_record_target),
        b(t.is_combiner),
        b(t.is_sweep_bit_target),
    ])
    return "|".join([
        repr(t),
        str(t.value),
        qv,
        t.pauli_type,
        preds,
    ])


def _xyz(axis, target_or_q, inv):
    fn = {"x": stim.target_x, "y": stim.target_y, "z": stim.target_z}[axis]
    return fmt_target(fn(target_or_q, invert=inv == "True"))


def _combined_list(toks, inv):
    ts = [stim.GateTarget(tok) for tok in toks.split()]
    out = stim.target_combined_paulis(ts, invert=inv == "True")
    return L(fmt_target(t) for t in out)


PY = {
    "g.all_keys": lambda: L(f"{k}:{v.name}" for k, v in sorted(stim.gate_data().items())),
    "g.data_props": fmt_gate_props,
    "g.data_ctor": lambda name: stim.GateData(name).name,
    "g.data_tableau": lambda name: "None" if stim.gate_data(name).tableau is None else str(stim.gate_data(name).tableau),
    "g.data_eq": lambda a, z: b(stim.gate_data(a) == stim.gate_data(z)) + b(stim.gate_data(a) != stim.gate_data(z)),
    "g.t_from_int": lambda n: fmt_target(stim.GateTarget(int(n))),
    "g.t_from_str": lambda s: fmt_target(stim.GateTarget(s)),
    "g.t_from_target": lambda tok: fmt_target(stim.GateTarget(stim.GateTarget(tok))),
    "g.t_eq": lambda a, z: b(stim.GateTarget(a) == stim.GateTarget(z)) + b(stim.GateTarget(a) != stim.GateTarget(z)),
    "g.t_combiner": lambda: fmt_target(stim.target_combiner()),
    "g.t_rec": lambda lb: fmt_target(stim.target_rec(int(lb))),
    "g.t_sweep": lambda idx: fmt_target(stim.target_sweep_bit(int(idx))),
    "g.t_inv_int": lambda q: fmt_target(stim.target_inv(int(q))),
    "g.t_inv_target": lambda tok: fmt_target(stim.target_inv(stim.GateTarget(tok))),
    "g.t_xyz_int": lambda axis, q, inv: _xyz(axis, int(q), inv),
    "g.t_xyz_target": lambda axis, tok, inv: _xyz(axis, stim.GateTarget(tok), inv),
    "g.t_pauli_str": lambda q, p, inv: fmt_target(stim.target_pauli(int(q), p, invert=inv == "True")),
    "g.t_pauli_int": lambda q, p, inv: fmt_target(stim.target_pauli(int(q), int(p), invert=inv == "True")),
    "g.t_combined_ps": lambda ps, inv: L(
        fmt_target(t) for t in stim.target_combined_paulis(stim.PauliString(ps), invert=inv == "True")
    ),
    "g.t_combined_list": _combined_list,
}


def _mixed_case(s):
    return "".join(ch.lower() if i % 2 else ch.upper() for i, ch in enumerate(s))


ALL_ALIASES = sorted({a for g in gen.ALL_GATES for a in gen.GD[g].aliases})
# Intended difference: Python's GateData.tableau raises IndexError for variable-qubit unitaries
# SPP/SPP_DAG (gates.pybind.cc checks GATE_IS_UNITARY instead of has_known_unitary_matrix),
# whereas stim-rs returns None (tested in tests/gates.rs).
TABLEAU_EXCLUDED = {"SPP", "SPP_DAG"}
TABLEAU_GATES = [g for g in gen.ALL_GATES if g not in TABLEAU_EXCLUDED]
TABLEAU_ALIASES = [a for a in ALL_ALIASES if stim.gate_data(a).name not in TABLEAU_EXCLUDED]

# Note: "" is excluded as an intended difference (Python stim.gate_data("") hits an empty
# hash-table slot and returns NOT_A_GATE; stim-rs explicitly rejects NOT_A_GATE).
INVALID_GATE_NAMES = [
    " ", "H ", " H", "NOT_A_GATE", "FOO", "CNOT2", "CX_DAG", "X_ERR",
    "h_xz ", "M2", "0", "!", "REPEAT_BLOCK", "QUBIT", "H\n", "H\t",
    "h_x", "zzzz", "cnot_", "X_ERROR(0.1)", "TICK!", "α",
]

VALID_TARGET_STRS = [
    "0", "00", "00005", "1", "5", "16777215",
    "!0", "!000", "!1", "!5", "!16777215",
    "X0", "x0", "X000", "X16777215", "!X0", "!x7", "!X16777215",
    "Y0", "y0", "Y16777215", "!Y0", "!y7", "!Y16777215",
    "Z0", "z0", "Z16777215", "!Z0", "!z7", "!Z16777215",
    "rec[-1]", "rec[-001]", "rec[-5]", "rec[-16777215]", "rec[-0]",
    "sweep[0]", "sweep[000]", "sweep[9]", "sweep[16777215]",
    "*",
]

INVALID_TARGET_STRS = [
    "", " ", " 5", "5 ", "-1", "16777216", "4294967296", "99999999999999999999999999",
    "!", "!!5", "!X", "! 5", "!rec[-1]", "!sweep[0]", "!*",
    "X", "X 1", "X-1", "X16777216", "Xα", "I0", "i0", "_0", "W0",
    "r", "re", "rec", "rec[", "rec[-", "rec[-1", "rec[0]", "rec[1]", "rec[]", "rec[-]",
    "rec[-16777216]", "rec[-1] ", "rec[-1]x",
    "s", "sw", "swe", "swee", "sweep", "sweep[", "sweep[0", "sweep[]", "sweep[-1]",
    "sweep[16777216]", "sweep[0] ", "sweep[0]x",
    "*5", "**", "* ", " *", "0a", "X0*Y1", "foo", "REC[-1]", "SWEEP[0]", "α",
]

PAULI_STR_SPELLINGS = ["I", "i", "_", "X", "x", "Y", "y", "Z", "z", "", "XX", "0", "1", "F", " X", "X "]
PAULI_INT_SPELLINGS = [-100, -1, 0, 1, 2, 3, 4, 5, 255, 256, 257, 1000, 1 << 32]

# Full u32 boundary set including [2**24, 2**32 - 1] (used for target_inv/x/y/z/pauli).
BOUNDARY_U32 = [
    0, 1, 5, (1 << 24) - 2, (1 << 24) - 1,
    1 << 24, (1 << 24) + 1, 1 << 31, (1 << 32) - 1,
    1 << 32, 1 << 40, -1, -5,
]
# Intended difference: Python's GateTarget(int) and target_sweep_bit(int) omit the 24-bit bounds
# check for [2**24, 2**32 - 1] and silently set flag bits; stim-rs rejects >= 2**24.
BOUNDARY_U32_SAFE = [0, 1, 5, (1 << 24) - 2, (1 << 24) - 1, 1 << 32, 1 << 40, -1, -5]
BOUNDARY_REC = [
    -(1 << 31) - 1, -(1 << 31), -(1 << 24) - 1, -(1 << 24),
    -((1 << 24) - 1), -100, -2, -1, 0, 1, 100, (1 << 31),
]


def exhaustive_cases():
    ex = []
    ex.append(("g.all_keys", []))

    # Every canonical gate name
    for g in gen.ALL_GATES:
        ex.append(("g.data_props", [g]))
        ex.append(("g.data_ctor", [g]))
        if g not in TABLEAU_EXCLUDED:
            ex.append(("g.data_tableau", [g]))

    # Every alias, lowercased, and mixed case
    for a in ALL_ALIASES:
        ex.append(("g.data_props", [a]))
        ex.append(("g.data_ctor", [a.lower()]))
        ex.append(("g.data_props", [_mixed_case(a)]))

    # Invalid gate names
    for bad in INVALID_GATE_NAMES:
        ex.append(("g.data_props", [bad]))
        ex.append(("g.data_ctor", [bad]))
        ex.append(("g.data_tableau", [bad]))

    # GateData equality pairs: every gate vs every alias (lowercased) + distinct/invalid pairs
    for g in gen.ALL_GATES:
        for a in gen.GD[g].aliases:
            ex.append(("g.data_eq", [g, a.lower()]))
    for a, b_ in [
        ("H", "X"), ("CX", "CNOT"), ("CX", "CY"), ("S", "S_DAG"), ("M", "MX"),
        ("SPP", "SPP_DAG"), ("H", "NOPE"), ("NOPE", "H"), ("NOPE", "NOPE"),
    ]:
        ex.append(("g.data_eq", [a, b_]))

    # GateTarget basics
    ex.append(("g.t_combiner", []))
    for n in BOUNDARY_U32_SAFE:
        ex.append(("g.t_from_int", [n]))
        ex.append(("g.t_sweep", [n]))
    for n in BOUNDARY_U32:
        ex.append(("g.t_inv_int", [n]))
        for axis in ("x", "y", "z"):
            for inv in ("False", "True"):
                ex.append(("g.t_xyz_int", [axis, n, inv]))

    for s in VALID_TARGET_STRS + INVALID_TARGET_STRS:
        ex.append(("g.t_from_str", [s]))

    for tok in VALID_TARGET_STRS:
        ex.append(("g.t_from_target", [tok]))
        ex.append(("g.t_inv_target", [tok]))
        for axis in ("x", "y", "z"):
            for inv in ("False", "True"):
                ex.append(("g.t_xyz_target", [axis, tok, inv]))

    for lb in BOUNDARY_REC:
        ex.append(("g.t_rec", [lb]))

    # target_pauli exhaustive spellings + boundary qubit values
    for p in PAULI_STR_SPELLINGS:
        for inv in ("False", "True"):
            ex.append(("g.t_pauli_str", [5, p, inv]))
    for q in BOUNDARY_U32:
        ex.append(("g.t_pauli_str", [q, "X", "False"]))
        ex.append(("g.t_pauli_str", [q, "I", "True"]))
    for p in PAULI_INT_SPELLINGS:
        for inv in ("False", "True"):
            ex.append(("g.t_pauli_int", [5, p, inv]))
    for q in BOUNDARY_U32:
        ex.append(("g.t_pauli_int", [q, 2, "True"]))

    # target_combined_paulis from PauliString
    for ps in [
        "", "_", "____", "-____", "+i_", "-i_", "+iX", "-iZ", "+X", "-X", "+Y", "-Y", "+Z", "-Z",
        "XYZ", "-XY_Z", "+_Z_Y_X_", "-__Y__",
        "-" + "_" * 299 + "Y", "+" + "_" * 128 + "X" + "_" * 128 + "Z",
        "bad_ps",
    ]:
        for inv in ("False", "True"):
            ex.append(("g.t_combined_ps", [ps, inv]))

    # target_combined_paulis from target lists
    for toks in [
        "",
        "X0", "!X0", "Y5", "!Z16777215",
        "X0 Y1 Z2", "!X0 Y1 Z2", "X0 !Y1 Z2", "!X0 !Y1 Z2", "!X0 !Y1 !Z2",
        "X5 Z5", "X0 X0",
        "0", "!0", "rec[-1]", "sweep[0]", "*",
        "X0 1", "X0 !1", "X0 rec[-1]", "X0 sweep[2]", "X0 *",
    ]:
        for inv in ("False", "True"):
            ex.append(("g.t_combined_list", [toks, inv]))

    # GateTarget equality pairs
    for a, b_ in [
        ("5", "5"), ("5", "005"), ("5", "!5"), ("5", "X5"), ("X5", "x5"), ("!Y3", "!y3"),
        ("rec[-1]", "rec[-1]"), ("rec[-1]", "rec[-2]"), ("sweep[0]", "0"),
        ("*", "*"), ("*", "0"), ("16777215", "16777215"),
    ]:
        ex.append(("g.t_eq", [a, b_]))

    return ex


def rand_gate_name(rng, allow_spp=True):
    k = rng.random()
    gates = gen.ALL_GATES if allow_spp else TABLEAU_GATES
    aliases = ALL_ALIASES if allow_spp else TABLEAU_ALIASES
    if k < 0.45:
        return rng.choice(gates)
    if k < 0.75:
        name = rng.choice(aliases)
        c_mode = rng.randrange(3)
        if c_mode == 1:
            return name.lower()
        if c_mode == 2:
            return _mixed_case(name)
        return name
    if k < 0.9:
        return rng.choice(INVALID_GATE_NAMES)
    # Random mutated / garbage non-empty string to fuzz hash table lookup
    if rng.random() < 0.5:
        base = rng.choice(aliases)
        pos = rng.randrange(len(base) + 1)
        s = base[:pos] + rng.choice(["_", "X", "2", " ", "!"]) + base[pos:]
        return s
    alpha = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_! "
    return "".join(rng.choice(alpha) for _ in range(rng.randint(1, 16)))


def rand_target_tok(rng, valid_only=True):
    k = rng.random()
    q = rng.choice([0, 1, rng.randint(0, 1000), rng.randint(0, (1 << 24) - 1), (1 << 24) - 1])
    if not valid_only and k < 0.2:
        if rng.random() < 0.6:
            return rng.choice(INVALID_TARGET_STRS)
        # Random mutated string
        base = rng.choice(VALID_TARGET_STRS)
        i = rng.randrange(len(base) + 1)
        return base[:i] + rng.choice(["", "!", " ", "X", "-", "9", "]", "*"]) + base[i:]
    inv = "!" if rng.random() < 0.35 else ""
    kind = rng.random()
    if kind < 0.25:
        return f"{inv}{q}"
    if kind < 0.65:
        axis = rng.choice("XYZxyz")
        return f"{inv}{axis}{q}"
    if kind < 0.8:
        lb = rng.choice([1, rng.randint(1, 500), (1 << 24) - 1])
        return f"rec[-{lb}]"
    if kind < 0.92:
        return f"sweep[{q}]"
    return "*"


def rand_u32_candidate(rng, safe_only=False):
    k = rng.random()
    if k < 0.5:
        return rng.randint(0, (1 << 24) - 1)
    if k < 0.7:
        return rng.choice([0, 1, (1 << 24) - 2, (1 << 24) - 1])
    return rng.choice(BOUNDARY_U32_SAFE if safe_only else BOUNDARY_U32)


def rand_case(rng):
    op = rng.choice(sorted(PY))
    if op == "g.all_keys":
        return op, []
    if op in ("g.data_props", "g.data_ctor"):
        return op, [rand_gate_name(rng, allow_spp=True)]
    if op == "g.data_tableau":
        return op, [rand_gate_name(rng, allow_spp=False)]
    if op == "g.data_eq":
        a = rand_gate_name(rng, allow_spp=True)
        z = a if rng.random() < 0.25 else rand_gate_name(rng, allow_spp=True)
        return op, [a, z]
    if op in ("g.t_from_int", "g.t_sweep"):
        return op, [rand_u32_candidate(rng, safe_only=True)]
    if op == "g.t_inv_int":
        return op, [rand_u32_candidate(rng, safe_only=False)]
    if op == "g.t_from_str":
        return op, [rand_target_tok(rng, valid_only=False)]
    if op in ("g.t_from_target", "g.t_inv_target"):
        return op, [rand_target_tok(rng, valid_only=True)]
    if op == "g.t_eq":
        a = rand_target_tok(rng, valid_only=True)
        z = a if rng.random() < 0.3 else rand_target_tok(rng, valid_only=True)
        return op, [a, z]
    if op == "g.t_combiner":
        return op, []
    if op == "g.t_rec":
        if rng.random() < 0.6:
            return op, [-rng.randint(1, (1 << 24) - 1)]
        return op, [rng.choice(BOUNDARY_REC + [rng.randint(-100, 100)])]
    if op == "g.t_xyz_int":
        return op, [rng.choice(["x", "y", "z"]), rand_u32_candidate(rng, safe_only=False), rng.choice(["False", "True"])]
    if op == "g.t_xyz_target":
        return op, [rng.choice(["x", "y", "z"]), rand_target_tok(rng, valid_only=True), rng.choice(["False", "True"])]
    if op == "g.t_pauli_str":
        return op, [rand_u32_candidate(rng, safe_only=False), rng.choice(PAULI_STR_SPELLINGS), rng.choice(["False", "True"])]
    if op == "g.t_pauli_int":
        return op, [rand_u32_candidate(rng, safe_only=False), rng.choice(PAULI_INT_SPELLINGS), rng.choice(["False", "True"])]
    if op == "g.t_combined_ps":
        ps = gen.random_pauli_string(rng, n=rng.randint(0, 10), sign=True)
        return op, [ps, rng.choice(["False", "True"])]
    if op == "g.t_combined_list":
        length = rng.randint(0, 6)
        toks = []
        for _ in range(length):
            if rng.random() < 0.85:
                inv = "!" if rng.random() < 0.3 else ""
                q = rng.choice([rng.randint(0, 50), (1 << 24) - 1])
                toks.append(f"{inv}{rng.choice('XYZxyz')}{q}")
            else:
                toks.append(rand_target_tok(rng, valid_only=True))
        return op, [" ".join(toks), rng.choice(["False", "True"])]
    raise AssertionError(op)


def cases(rng, n):
    ex = exhaustive_cases()
    if n <= len(ex):
        for item in rng.sample(ex, n):
            yield item
        return
    for item in ex:
        yield item
    for _ in range(n - len(ex)):
        yield rand_case(rng)
