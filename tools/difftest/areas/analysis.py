"""Circuit analysis ops: DEM, shortest_graphlike_error, search_for_undetectable_logical_errors,
SAT problems, explain_detector_error_model_errors, detecting_regions, matched_error types."""
import stim

import gen
from common import L, b, fl, no_coord_ub

# ---- target / matched_error parsing & canonical formatting ----


def parse_gate_target(tok):
    inv = tok.startswith("!")
    t = tok[1:] if inv else tok
    if tok == "*":
        return stim.target_combiner()
    if t.startswith("rec["):
        return stim.target_rec(int(t[4:-1]))
    if t.startswith("sweep["):
        return stim.target_sweep_bit(int(t[6:-1]))
    if t and t[0] in "XYZ":
        return stim.target_pauli(int(t[1:]), t[0], invert=inv)
    return stim.target_inv(int(t)) if inv else stim.GateTarget(int(t))


def parse_floats(s):
    if not s.strip():
        return []
    return [float(x) for x in s.replace(",", " ").split()]


def parse_gtwc_list(s):
    if not s:
        return []
    out = []
    for item in s.split(";"):
        gt_s, _, cs = item.partition("|")
        out.append(stim.GateTargetWithCoords(parse_gate_target(gt_s), parse_floats(cs)))
    return out


def parse_dtwc_list(s):
    if not s:
        return []
    out = []
    for item in s.split(";"):
        dt_s, _, cs = item.partition("|")
        out.append(stim.DemTargetWithCoords(stim.DemTarget(dt_s), parse_floats(cs)))
    return out


def parse_stack_frames(s):
    if not s:
        return []
    out = []
    for item in s.split(";"):
        o, i, r = item.split(",")
        out.append(
            stim.CircuitErrorLocationStackFrame(
                instruction_offset=int(o),
                iteration_index=int(i),
                instruction_repetitions_arg=int(r),
            )
        )
    return out


def parse_error_loc(args, off):
    tick_offset = int(args[off])
    flipped_pauli = parse_gtwc_list(args[off + 1])
    fm_present = args[off + 2]
    fm_rec_s = args[off + 3]
    fm_obs = parse_gtwc_list(args[off + 4])
    if fm_present == "None":
        fm = None
    else:
        rec = None if fm_rec_s == "None" else int(fm_rec_s)
        fm = stim.FlippedMeasurement(record_index=rec, observable=fm_obs)
    it = stim.CircuitTargetsInsideInstruction(
        gate=args[off + 5],
        tag=args[off + 6],
        args=parse_floats(args[off + 7]),
        target_range_start=int(args[off + 8]),
        target_range_end=int(args[off + 9]),
        targets_in_range=parse_gtwc_list(args[off + 10]),
    )
    frames = parse_stack_frames(args[off + 11])
    noise_tag = args[off + 12]
    return stim.CircuitErrorLocation(
        tick_offset=tick_offset,
        flipped_pauli_product=flipped_pauli,
        flipped_measurement=fm,
        instruction_targets=it,
        stack_frames=frames,
        noise_tag=noise_tag,
    )


def fmt_gtwc(x):
    return "|".join([str(x), repr(x.gate_target), fl(x.coords)])


def fmt_dtwc(x):
    return "|".join([str(x), str(x.dem_target), fl(x.coords)])


def fmt_stack_frame(x):
    return f"{x.instruction_offset},{x.iteration_index},{x.instruction_repetitions_arg}"


def fmt_flipped_meas(x):
    if x is None:
        return "None"
    return f"{x.record_index}|{L(fmt_gtwc(g) for g in x.observable)}"


def fmt_targets_inside(x):
    gate_s = "None" if x.gate is None else x.gate
    return "|".join(
        [
            str(x),
            gate_s,
            x.tag,
            fl(x.args),
            str(x.target_range_start),
            str(x.target_range_end),
            L(fmt_gtwc(g) for g in x.targets_in_range),
        ]
    )


def fmt_error_loc(x):
    return "|".join(
        [
            str(x),
            str(x.tick_offset),
            x.noise_tag,
            L(fmt_gtwc(g) for g in x.flipped_pauli_product),
            fmt_flipped_meas(x.flipped_measurement),
            fmt_targets_inside(x.instruction_targets),
            L(fmt_stack_frame(sf) for sf in x.stack_frames),
        ]
    )


def fmt_explained_error(x):
    return "|".join(
        [
            str(x),
            L(fmt_dtwc(t) for t in x.dem_error_terms),
            L(fmt_error_loc(loc) for loc in x.circuit_error_locations),
        ]
    )


def fmt_explained_errors(xs):
    return L(fmt_explained_error(e) for e in xs)


def dem_target_sort_key(t):
    if t.is_relative_detector_id():
        return (0, t.val)
    if t.is_logical_observable_id():
        return (1, t.val)
    return (2, 0)


def fmt_detecting_regions(d):
    parts = []
    for target, tick_map in sorted(d.items(), key=lambda kv: dem_target_sort_key(kv[0])):
        inner = ",".join(f"{tk}:{ps}" for tk, ps in sorted(tick_map.items()))
        parts.append(f"{target}:{{{inner}}}")
    return "{" + ",".join(parts) + "}"


# ---- PY op implementations ----


def _dem(t, decomp, flat, gauge, approx_s, ignore_df, block_rem):
    c = stim.Circuit(t)
    if approx_s == "False":
        approx = False
    elif approx_s == "True":
        approx = True
    else:
        approx = float(approx_s)
    dem = c.detector_error_model(
        decompose_errors=decomp == "True",
        flatten_loops=flat == "True",
        allow_gauge_detectors=gauge == "True",
        approximate_disjoint_errors=approx,
        ignore_decomposition_failures=ignore_df == "True",
        block_decomposition_from_introducing_remnant_edges=block_rem == "True",
    )
    return str(dem)


def _shortest_graphlike(t, ignore_ungraphlike, canon):
    c = stim.Circuit(t)
    no_coord_ub(str(c))
    res = c.shortest_graphlike_error(
        ignore_ungraphlike_errors=ignore_ungraphlike == "True",
        canonicalize_circuit_errors=canon == "True",
    )
    return fmt_explained_errors(res)


def _search_logical(t, max_det, max_deg, dont_inc, canon):
    c = stim.Circuit(t)
    no_coord_ub(str(c))
    res = c.search_for_undetectable_logical_errors(
        dont_explore_detection_event_sets_with_size_above=int(max_det),
        dont_explore_edges_with_degree_above=int(max_deg),
        dont_explore_edges_increasing_symptom_degree=dont_inc == "True",
        canonicalize_circuit_errors=canon == "True",
    )
    return fmt_explained_errors(res)


def _shortest_sat(t, fmt):
    return stim.Circuit(t).shortest_error_sat_problem(format=fmt)


def _likeliest_sat(t, q, fmt):
    return stim.Circuit(t).likeliest_error_sat_problem(quantization=int(q), format=fmt)


def _explain_errors(t, dem_s, reduce_one):
    c = stim.Circuit(t)
    dem_filter = None if dem_s == "None" else stim.DetectorErrorModel(dem_s)
    no_coord_ub(str(c))
    res = c.explain_detector_error_model_errors(
        dem_filter=dem_filter,
        reduce_to_one_representative_error=reduce_one == "True",
    )
    return fmt_explained_errors(res)


def _detecting_regions(t, targets_s, ticks_s, ignore_anti):
    c = stim.Circuit(t)
    if targets_s == "None":
        targets = None
    elif targets_s == "":
        targets = []
    else:
        targets = []
        for tok in targets_s.split(";"):
            kind, _, val = tok.partition(":")
            if kind == "T":
                targets.append(stim.DemTarget(val))
            elif kind == "S":
                targets.append(val)
            elif kind == "A":
                targets.append(val)  # "D" or "L"
            elif kind == "C":
                targets.append(parse_floats(val))
            else:
                raise AssertionError(f"bad target filter token {tok!r}")
    if ticks_s == "None":
        ticks = None
    elif ticks_s == "":
        ticks = []
    else:
        ticks = [int(x) for x in ticks_s.split()]
    res = c.detecting_regions(
        targets=targets,
        ticks=ticks,
        ignore_anticommutation_errors=ignore_anti == "True",
    )
    return fmt_detecting_regions(res)


def _stack_frame(o1, i1, r1, o2, i2, r2):
    a = stim.CircuitErrorLocationStackFrame(
        instruction_offset=int(o1),
        iteration_index=int(i1),
        instruction_repetitions_arg=int(r1),
    )
    x = stim.CircuitErrorLocationStackFrame(
        instruction_offset=int(o2),
        iteration_index=int(i2),
        instruction_repetitions_arg=int(r2),
    )
    return "|".join([fmt_stack_frame(a), b(a == x), b(a != x), b(a == a)])


def _gate_target_with_coords(gt1, c1, gt2, c2):
    a = stim.GateTargetWithCoords(parse_gate_target(gt1), parse_floats(c1))
    x = stim.GateTargetWithCoords(parse_gate_target(gt2), parse_floats(c2))
    return "|".join([fmt_gtwc(a), b(a == x), b(a != x), b(a == a)])


def _dem_target_with_coords(dt1, c1, dt2, c2):
    a = stim.DemTargetWithCoords(stim.DemTarget(dt1), parse_floats(c1))
    x = stim.DemTargetWithCoords(stim.DemTarget(dt2), parse_floats(c2))
    return "|".join([fmt_dtwc(a), b(a == x), b(a != x), b(a == a)])


def _flipped_measurement(rec1, obs1, rec2, obs2):
    a = stim.FlippedMeasurement(
        record_index=None if rec1 == "None" else int(rec1),
        observable=parse_gtwc_list(obs1),
    )
    x = stim.FlippedMeasurement(
        record_index=None if rec2 == "None" else int(rec2),
        observable=parse_gtwc_list(obs2),
    )
    return "|".join([fmt_flipped_meas(a), b(a == x), b(a != x), b(a == a)])


def _targets_inside(g1, t1, a1, s1, e1, r1, g2, t2, a2, s2, e2, r2):
    a = stim.CircuitTargetsInsideInstruction(
        gate=g1,
        tag=t1,
        args=parse_floats(a1),
        target_range_start=int(s1),
        target_range_end=int(e1),
        targets_in_range=parse_gtwc_list(r1),
    )
    x = stim.CircuitTargetsInsideInstruction(
        gate=g2,
        tag=t2,
        args=parse_floats(a2),
        target_range_start=int(s2),
        target_range_end=int(e2),
        targets_in_range=parse_gtwc_list(r2),
    )
    return "|".join([fmt_targets_inside(a), b(a == x), b(a != x), b(a == a)])


def _error_location(*args):
    a = parse_error_loc(args, 0)
    x = parse_error_loc(args, 13)
    return "|".join([fmt_error_loc(a), b(a == x), b(a != x), b(a == a)])


def _explained_error(*args):
    terms1 = parse_dtwc_list(args[0])
    n1 = int(args[1])
    locs1 = [parse_error_loc(args, 2)] if n1 else []
    terms2 = parse_dtwc_list(args[15])
    n2 = int(args[16])
    locs2 = [parse_error_loc(args, 17)] if n2 else []
    a = stim.ExplainedError(dem_error_terms=terms1, circuit_error_locations=locs1)
    x = stim.ExplainedError(dem_error_terms=terms2, circuit_error_locations=locs2)
    return "|".join([fmt_explained_error(a), b(a == x), b(a != x), b(a == a)])


PY = {
    "an.dem": _dem,
    "an.shortest_graphlike": _shortest_graphlike,
    "an.search_logical": _search_logical,
    "an.shortest_sat": _shortest_sat,
    "an.likeliest_sat": _likeliest_sat,
    "an.explain_errors": _explain_errors,
    "an.detecting_regions": _detecting_regions,
    "an.stack_frame": _stack_frame,
    "an.gate_target_with_coords": _gate_target_with_coords,
    "an.dem_target_with_coords": _dem_target_with_coords,
    "an.flipped_measurement": _flipped_measurement,
    "an.targets_inside": _targets_inside,
    "an.error_location": _error_location,
    "an.explained_error": _explained_error,
}


# ---- random case generation ----

EDGE_CIRCUITS = [
    "",
    "R 0\nTICK\nY_ERROR[tag1](0.125) 0\nM 0\nOBSERVABLE_INCLUDE(0) rec[-1]",
    "M(0.25) 1 10\nOBSERVABLE_INCLUDE(0) rec[-1]",
    "X_ERROR(0.125) 0\nCORRELATED_ERROR(0.25) X0 X1\nM 0 1\nDETECTOR rec[-1]\nDETECTOR rec[-1]\nDETECTOR rec[-2]\nDETECTOR rec[-2]",
    "R 0\nMX 0\nDETECTOR rec[-1]\nMX 0\nDETECTOR rec[-1]",
    "PAULI_CHANNEL_1(0.1, 0.2, 0.0) 0\nM 0\nDETECTOR rec[-1]",
    "E(0.1) X0\nELSE_CORRELATED_ERROR(0.2) Z0\nM 0\nDETECTOR rec[-1]",
    "REPEAT 5 {\n    R 0\n    TICK\n    Y_ERROR[loop-tag](0.125) 0\n    M 0\n    DETECTOR(0, 1) rec[-1]\n    SHIFT_COORDS(0, 1)\n}\nOBSERVABLE_INCLUDE(0) rec[-1]",
    "REPEAT 30 {\n    R 0\n    X_ERROR(0.05) 0\n    M 0\n    DETECTOR(1, 0) rec[-1]\n    SHIFT_COORDS(0, 1)\n}",
    "QUBIT_COORDS(1, 2) 0\nQUBIT_COORDS(3, 4) 1\nR 0 1\nTICK\nDEPOLARIZE2(0.05) 0 1\nTICK\nM(0.02) 0 1\nDETECTOR(1, 2) rec[-2]\nDETECTOR(3, 4) rec[-1]\nOBSERVABLE_INCLUDE(0) rec[-1] rec[-2]",
    "TICK\nMZZ(0.05) 0 1 1 2\nTICK\nM 2\nDETECTOR rec[-1]\nOBSERVABLE_INCLUDE(0) rec[-2]",
    "MPP(0.05) X0*Z1 Z1*X2\nDETECTOR rec[-1]\nOBSERVABLE_INCLUDE(0) rec[-2]",
    "M(0.1) 0\nDETECTOR rec[-1]\nDETECTOR rec[-1]\nDETECTOR rec[-1]\nOBSERVABLE_INCLUDE(0) rec[-1]",
    "R 0\nTICK\nMX 0\nDETECTOR rec[-1]",
    "DETECTOR rec[-1]",
    "R 0 1\nTICK\nHERALDED_ERASE(0.1) 0\nTICK\nM 0 1\nDETECTOR rec[-3]\nDETECTOR rec[-2]\nOBSERVABLE_INCLUDE(0) rec[-2]",
    "R 0\nTICK\nHERALDED_PAULI_CHANNEL_1(0.01, 0.02, 0.03, 0.04) 0\nM 0\nDETECTOR rec[-2]\nOBSERVABLE_INCLUDE(0) rec[-1]",
    "R 0\nTICK\nX_ERROR(0.75) 0\nM 0\nOBSERVABLE_INCLUDE(0) rec[-1]\nX_ERROR(0.5) 0\nM 0\nDETECTOR rec[-1] rec[-2]",
    "R 0\nX_ERROR(1) 0\nM 0\nOBSERVABLE_INCLUDE(0) rec[-1]",
    "R 0 1\nTICK\nH 0\nCX 0 1\nTICK\nOBSERVABLE_INCLUDE(0) X0 X1\nTICK\nM 0 1\nDETECTOR rec[-1] rec[-2]",
    "R 0 1\nTICK\nMR(0.05) 0\nCX rec[-1] 1\nTICK\nM 1\nDETECTOR rec[-1] rec[-2]\nOBSERVABLE_INCLUDE(0) rec[-1]",
    "R 0 1\nPAULI_CHANNEL_2(0.001, 0.002, 0.001, 0.002, 0.001, 0.002, 0.001, 0.002, 0.001, 0.002, 0.001, 0.002, 0.001, 0.002, 0.001) 0 1\nM 0 1\nDETECTOR rec[-2]\nDETECTOR rec[-1]\nOBSERVABLE_INCLUDE(0) rec[-1]",
]


def small_generated_circuit(rng):
    task = rng.choice(
        [
            "repetition_code:memory",
            "surface_code:rotated_memory_x",
            "surface_code:rotated_memory_z",
            "surface_code:unrotated_memory_x",
            "surface_code:unrotated_memory_z",
            "color_code:memory_xyz",
        ]
    )
    if task.startswith("rep"):
        d = rng.randint(2, 4)
        r = rng.randint(2, 3)
    else:
        d = 3
        r = 2
    kw = {}
    for k in [
        "after_clifford_depolarization",
        "before_round_data_depolarization",
        "before_measure_flip_probability",
        "after_reset_flip_probability",
    ]:
        if rng.random() < 0.65:
            kw[k] = gen.rand_prob(rng, 0.001, 0.05)
    return str(stim.Circuit.generated(task, distance=d, rounds=r, **kw))


def add_ticks_and_coords(rng, text):
    lines = text.split("\n")
    out = []
    if rng.random() < 0.4:
        for q in range(rng.randint(1, 3)):
            out.append(f"QUBIT_COORDS({rng.randint(0, 3)}, {rng.randint(0, 3)}) {q}")
    for line in lines:
        if rng.random() < 0.25 and not line.strip().startswith("}"):
            out.append("TICK")
        out.append(line)
    return "\n".join(out)


def _sanitize_repeat_qubit_coords(text):
    """Avoid upstream Stim UB in Circuit::get_final_qubit_coords() (circuit.cc:1035),
    which appends instead of replacing coords for repeated QUBIT_COORDS on the same qubit
    inside a REPEAT > 1 block and then reads past gain_per_iteration."""
    out = []
    depth = 0
    seen_in_repeat = set()
    for line in text.split("\n"):
        s = line.strip()
        if s.startswith("}"):
            depth = max(0, depth - 1)
            if depth == 0:
                seen_in_repeat.clear()
            out.append(line)
            continue
        if depth > 0 and s.startswith("QUBIT_COORDS"):
            # Targets follow the closing ')' (or gate name if no parens).
            rest = s.split(")", 1)[-1] if ")" in s else s.split(None, 1)[-1]
            qs = rest.split()
            if any(q in seen_in_repeat for q in qs) or len(set(qs)) != len(qs):
                continue
            seen_in_repeat.update(qs)
        out.append(line)
        if s.endswith("{"):
            depth += 1
    return "\n".join(out)


def analysis_circuit(rng, allow_invalid=True, allow_large=False):
    k = rng.random()
    if k < 0.12:
        t = rng.choice(EDGE_CIRCUITS)
    elif k < 0.38:
        t = small_generated_circuit(rng)
    elif k < 0.78:
        t = gen.detector_circuit(rng, max_ops=12 if not allow_large else 14, small=not allow_large)
        if rng.random() < 0.5:
            t = add_ticks_and_coords(rng, t)
    elif allow_invalid:
        t = gen.random_circuit(rng, max_ops=8, num_qubits=rng.randint(1, 4))
    else:
        t = small_generated_circuit(rng)
    return _sanitize_repeat_qubit_coords(t)


def rand_gate_target_str(rng):
    k = rng.random()
    q = rng.randint(0, 12)
    if k < 0.3:
        return str(q)
    if k < 0.45:
        return f"!{q}"
    if k < 0.75:
        inv = "!" if rng.random() < 0.25 else ""
        return f"{inv}{rng.choice('XYZ')}{q}"
    if k < 0.85:
        return f"rec[-{rng.randint(1, 5)}]"
    if k < 0.93:
        return f"sweep[{rng.randint(0, 4)}]"
    return "*"


def rand_coords_str(rng):
    k = rng.randint(0, 3)
    vals = [rng.choice([0, 1, 2, -1, 1.5, 2.25, 0.0, 3.5]) for _ in range(k)]
    return ",".join(gen.fmt_num(v) for v in vals)


def rand_gtwc_list_str(rng, max_len=3):
    n = rng.randint(0, max_len)
    return ";".join(f"{rand_gate_target_str(rng)}|{rand_coords_str(rng)}" for _ in range(n))


def rand_dem_target_str(rng):
    k = rng.random()
    if k < 0.5:
        return f"D{rng.randint(0, 10)}"
    if k < 0.85:
        return f"L{rng.randint(0, 5)}"
    return "^"


def rand_dtwc_list_str(rng, max_len=3):
    n = rng.randint(0, max_len)
    return ";".join(f"{rand_dem_target_str(rng)}|{rand_coords_str(rng)}" for _ in range(n))


def rand_stack_frames_str(rng, max_len=3):
    n = rng.randint(0, max_len)
    return ";".join(
        f"{rng.randint(0, 10)},{rng.randint(0, 5)},{rng.choice([0, 0, 1, 3, 5])}"
        for _ in range(n)
    )


def rand_tag_value(rng):
    return rng.choice(["", "", "tag1", "a b", "x:y", "noise-1", "q\\Bz", "a]b"])


def rand_gate_name(rng, allow_bad=True):
    pool = ["X_ERROR", "Y_ERROR", "Z_ERROR", "DEPOLARIZE1", "DEPOLARIZE2", "M", "MX", "MPP", "CNOT", "H", "CX"]
    if allow_bad:
        pool += ["", "NOPE", "cnot", "x_error", "REPEAT"]
    return rng.choice(pool)


def rand_error_loc_args(rng):
    tick = str(rng.randint(0, 10))
    pauli = rand_gtwc_list_str(rng, max_len=2)
    fm_kind = rng.random()
    if fm_kind < 0.35:
        # Unset flipped measurement: pass FlippedMeasurement(None, []) rather than None
        # because Python's CircuitErrorLocation(flipped_measurement=None) stores record_index=0.
        fm_present = "Some"
        fm_rec = "None"
        fm_obs = ""
    elif fm_kind < 0.55:
        # Heralded-style: record_index set, observable empty -> flipped_measurement is None, str prints index.
        fm_present = "Some"
        fm_rec = str(rng.randint(0, 10))
        fm_obs = ""
    else:
        fm_present = "Some"
        fm_rec = str(rng.randint(0, 10))
        fm_obs = rand_gtwc_list_str(rng, max_len=2)
    it_gate = rng.choice(["X_ERROR", "Y_ERROR", "Z_ERROR", "DEPOLARIZE1", "DEPOLARIZE2",
                          "M", "MX", "MPP", "CNOT", "H", "CX", ""])
    it_tag = rand_tag_value(rng)
    it_args = " ".join(gen.fmt_num(rng.choice([0.0, 0.125, 0.25, 0.5])) for _ in range(rng.randint(0, 2)))
    s = rng.randint(0, 5)
    e = s + rng.randint(0, 3)
    it_tir = rand_gtwc_list_str(rng, max_len=2)
    frames = rand_stack_frames_str(rng, max_len=2)
    # Match instruction_targets.tag so eq doesn't hit upstream C++ CircuitErrorLocation::operator==
    # omitting noise_tag while Rust's derived PartialEq compares it.
    noise_tag = it_tag
    return [tick, pauli, fm_present, fm_rec, fm_obs, it_gate, it_tag, it_args, str(s), str(e), it_tir, frames, noise_tag]


def rand_dem_filter(rng, circ_text):
    k = rng.random()
    if k < 0.35:
        return "None"
    if k < 0.5:
        return ""
    if k < 0.75:
        try:
            dem = stim.Circuit(circ_text).detector_error_model(
                decompose_errors=rng.random() < 0.5,
                allow_gauge_detectors=True,
                approximate_disjoint_errors=True,
                ignore_decomposition_failures=True,
            )
            lines = [ln for ln in str(dem).split("\n") if ln.strip()]
            if lines and rng.random() < 0.6:
                flat_lines = [ln for ln in str(dem.flattened()).split("\n") if ln.strip().startswith("error")]
                if flat_lines:
                    sub = rng.sample(flat_lines, rng.randint(1, min(3, len(flat_lines))))
                    return "\n".join(sub)
            return str(dem)
        except Exception:
            pass
    if k < 0.9:
        return gen.random_dem(rng, max_ops=5)
    return rng.choice(["error(1) D0 L0", "error(0.5) D0 D1", "error(0.1) D99"])


def rand_detecting_region_targets(rng, circ_text):
    if rng.random() < 0.3:
        return "None"
    if rng.random() < 0.12:
        return ""
    nd, no = 3, 1
    det_coords = []
    try:
        c = stim.Circuit(circ_text)
        nd = c.num_detectors
        no = c.num_observables
        det_coords = list(c.get_detector_coordinates().values())
    except Exception:
        pass
    toks = []
    for _ in range(rng.randint(1, 4)):
        k = rng.random()
        if k < 0.2:
            d = rng.choice([rng.randint(0, max(nd, 2)), 9999]) if rng.random() < 0.1 else rng.randint(0, max(nd, 2))
            toks.append(f"T:D{d}")
        elif k < 0.32:
            l = rng.choice([rng.randint(0, max(no, 1)), 9999]) if rng.random() < 0.1 else rng.randint(0, max(no, 1))
            toks.append(f"T:L{l}")
        elif k < 0.36:
            toks.append("T:^")
        elif k < 0.48:
            toks.append(rng.choice(["A:D", "A:L"]))
        elif k < 0.66:
            d = rng.randint(0, max(nd, 2))
            l = rng.randint(0, max(no, 1))
            toks.append(rng.choice(["S:D", "S:L", f"S:D{d}", f"S:L{l}"]))
        elif k < 0.88:
            if det_coords and rng.random() < 0.7:
                coord = rng.choice(det_coords)
                plen = rng.randint(0, len(coord))
                pref = ",".join(gen.fmt_num(x) for x in coord[:plen])
                toks.append(f"C:{pref}")
            else:
                toks.append(f"C:{rand_coords_str(rng)}")
        else:
            toks.append("S:" + rng.choice(["X0", "Dabc", "", "L-1", "D-1", "^", "d0", "D0 extra"]))
    return ";".join(toks)


def rand_detecting_region_ticks(rng, circ_text):
    if rng.random() < 0.35:
        return "None"
    if rng.random() < 0.15:
        return ""
    nt = 4
    try:
        nt = max(stim.Circuit(circ_text).num_ticks, 1)
    except Exception:
        pass
    vals = [str(rng.randint(0, nt + 2)) for _ in range(rng.randint(1, 5))]
    return " ".join(vals)


# Weighted op pool: emphasize the 7 core circuit analysis methods, plus all 7 matched_error types.
OP_WEIGHTS = [
    ("an.dem", 22),
    ("an.shortest_graphlike", 14),
    ("an.search_logical", 12),
    ("an.shortest_sat", 10),
    ("an.likeliest_sat", 10),
    ("an.explain_errors", 14),
    ("an.detecting_regions", 16),
    ("an.stack_frame", 4),
    ("an.gate_target_with_coords", 4),
    ("an.dem_target_with_coords", 4),
    ("an.flipped_measurement", 4),
    ("an.targets_inside", 5),
    ("an.error_location", 6),
    ("an.explained_error", 5),
]
OPS = [op for op, _ in OP_WEIGHTS]
WEIGHTS = [w for _, w in OP_WEIGHTS]


def cases(rng, n):
    for _ in range(n):
        op = rng.choices(OPS, weights=WEIGHTS, k=1)[0]
        if op == "an.dem":
            t = analysis_circuit(rng, allow_invalid=True, allow_large=True)
            decomp = rng.choice(["True", "False"])
            flat = rng.choice(["True", "False"])
            gauge = rng.choice(["True", "False"])
            approx = rng.choice(["False", "True", "0.0", "0.05", "0.15", "0.25", "0.5", "1.0"])
            ignore_df = rng.choice(["True", "False"])
            block_rem = rng.choice(["True", "False"])
            yield op, [t, decomp, flat, gauge, approx, ignore_df, block_rem]
        elif op == "an.shortest_graphlike":
            t = analysis_circuit(rng, allow_invalid=True, allow_large=False)
            yield op, [t, rng.choice(["True", "False"]), rng.choice(["True", "False"])]
        elif op == "an.search_logical":
            t = analysis_circuit(rng, allow_invalid=True, allow_large=False)
            max_det = str(rng.choice([0, 1, 2, 3, 4]))
            max_deg = str(rng.choice([0, 1, 2, 3, 4]))
            dont_inc = rng.choice(["True", "False"])
            canon = rng.choice(["True", "False"])
            yield op, [t, max_det, max_deg, dont_inc, canon]
        elif op == "an.shortest_sat":
            t = analysis_circuit(rng, allow_invalid=True, allow_large=False)
            fmt = rng.choice(["WDIMACS", "WDIMACS", "WDIMACS", "WDIMACS", "", "wdimacs", "DIMACS", "bad"])
            yield op, [t, fmt]
        elif op == "an.likeliest_sat":
            t = analysis_circuit(rng, allow_invalid=True, allow_large=False)
            q = str(rng.choice([1, 2, 10, 100, 1000, 100000, 0, -1, -50]))
            fmt = rng.choice(["WDIMACS", "WDIMACS", "WDIMACS", "WDIMACS", "", "wdimacs", "bad"])
            yield op, [t, q, fmt]
        elif op == "an.explain_errors":
            t = analysis_circuit(rng, allow_invalid=True, allow_large=False)
            dem_s = rand_dem_filter(rng, t)
            yield op, [t, dem_s, rng.choice(["True", "False"])]
        elif op == "an.detecting_regions":
            t = analysis_circuit(rng, allow_invalid=True, allow_large=False)
            targets_s = rand_detecting_region_targets(rng, t)
            ticks_s = rand_detecting_region_ticks(rng, t)
            ignore_anti = rng.choice(["True", "False"])
            yield op, [t, targets_s, ticks_s, ignore_anti]
        elif op == "an.stack_frame":
            a = [str(rng.randint(0, 10)), str(rng.randint(0, 10)), str(rng.choice([0, 1, 3, 5]))]
            x = list(a) if rng.random() < 0.35 else [str(rng.randint(0, 10)), str(rng.randint(0, 10)), str(rng.choice([0, 1, 3, 5]))]
            yield op, a + x
        elif op == "an.gate_target_with_coords":
            a = [rand_gate_target_str(rng), rand_coords_str(rng)]
            x = list(a) if rng.random() < 0.35 else [rand_gate_target_str(rng), rand_coords_str(rng)]
            yield op, a + x
        elif op == "an.dem_target_with_coords":
            a = [rand_dem_target_str(rng), rand_coords_str(rng)]
            x = list(a) if rng.random() < 0.35 else [rand_dem_target_str(rng), rand_coords_str(rng)]
            yield op, a + x
        elif op == "an.flipped_measurement":
            rec1 = str(rng.randint(0, 10))
            obs1 = rand_gtwc_list_str(rng, max_len=2)
            if rng.random() < 0.35:
                rec2, obs2 = rec1, obs1
            else:
                rec2 = str(rng.randint(0, 10))
                obs2 = rand_gtwc_list_str(rng, max_len=2)
            yield op, [rec1, obs1, rec2, obs2]
        elif op == "an.targets_inside":
            s1 = rng.randint(0, 5)
            e1 = s1 + rng.randint(0, 3)
            a = [
                rand_gate_name(rng, allow_bad=True),
                rand_tag_value(rng),
                " ".join(gen.fmt_num(rng.choice([0.0, 0.125, 0.25])) for _ in range(rng.randint(0, 2))),
                str(s1),
                str(e1),
                rand_gtwc_list_str(rng, max_len=2),
            ]
            if rng.random() < 0.35:
                x = list(a)
            else:
                s2 = rng.randint(0, 5)
                e2 = s2 + rng.randint(0, 3)
                x = [
                    rand_gate_name(rng, allow_bad=True),
                    rand_tag_value(rng),
                    " ".join(gen.fmt_num(rng.choice([0.0, 0.125, 0.25])) for _ in range(rng.randint(0, 2))),
                    str(s2),
                    str(e2),
                    rand_gtwc_list_str(rng, max_len=2),
                ]
            yield op, a + x
        elif op == "an.error_location":
            a = rand_error_loc_args(rng)
            if rng.random() < 0.35:
                x = list(a)
            elif rng.random() < 0.35:
                x = list(a)
                idx = rng.choice([0, 1, 6])
                if idx == 0:
                    x[0] = str(rng.randint(0, 10))
                elif idx == 6:
                    tag = rand_tag_value(rng)
                    x[6] = tag
                    x[12] = tag
                else:
                    x = rand_error_loc_args(rng)
            else:
                x = rand_error_loc_args(rng)
            yield op, a + x
        elif op == "an.explained_error":
            t1 = rand_dtwc_list_str(rng, max_len=2)
            n1 = rng.choice(["0", "1"])
            l1 = rand_error_loc_args(rng)
            if rng.random() < 0.35:
                t2, n2, l2 = t1, n1, list(l1)
            else:
                t2 = rand_dtwc_list_str(rng, max_len=2)
                n2 = rng.choice(["0", "1"])
                l2 = rand_error_loc_args(rng)
            yield op, [t1, n1] + l1 + [t2, n2] + l2
        else:
            raise AssertionError(op)
