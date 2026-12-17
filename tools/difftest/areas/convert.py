"""Circuit conversion, Flow, and Diagram ops (area: convert, prefix: cv.)."""
import math

import stim

import gen
from common import L, b, ints, no_coord_ub


def fmt_flow(fl):
    return "|".join([
        str(fl),
        str(fl.input_copy()),
        str(fl.output_copy()),
        ints(fl.measurements_copy()),
        ints(fl.included_observables_copy()),
    ])


def parse_flows(s):
    if not s:
        return []
    return [stim.Flow(line) for line in s.split("\n")]


def parse_target_tok(tok):
    if tok == "*":
        return stim.target_combiner()
    inv = tok.startswith("!")
    t = tok[1:] if inv else tok
    if t.startswith("rec["):
        return stim.target_rec(int(t[4:-1]))
    if t.startswith("sweep["):
        return stim.target_sweep_bit(int(t[6:-1]))
    if t and t[0] in "XYZ":
        return stim.target_pauli(int(t[1:]), t[0], invert=inv)
    q = int(t)
    return stim.target_inv(q) if inv else stim.GateTarget(q)


def parse_pauli_targets(s):
    if not s:
        return []
    return [parse_target_tok(tok) for tok in s.split()]


def _flow_new(inp, out, meas_spec, obs_spec):
    if inp == "None" and out == "None" and not meas_spec and not obs_spec:
        return fmt_flow(stim.Flow())
    kw = {}
    if inp != "None":
        kw["input"] = stim.PauliString(inp)
    if out != "None":
        kw["output"] = stim.PauliString(out)
    if meas_spec:
        ms = []
        for tok in meas_spec.split():
            if tok.startswith("t:"):
                ms.append(parse_target_tok(tok[2:]))
            else:
                ms.append(int(tok))
        kw["measurements"] = ms
    if obs_spec:
        kw["included_observables"] = [int(x) for x in obs_spec.split()]
    return fmt_flow(stim.Flow(**kw))


def _flow_eq(f1, f2):
    a, c = stim.Flow(f1), stim.Flow(f2)
    return b(a == c) + b(a != c)


def _solve_flow_measurements(circ_text, flows_nl):
    # One at a time, because python gives wrong answers for some batches (see INTENDED.md).
    c = stim.Circuit(circ_text)
    flows = parse_flows(flows_nl)
    # The widest flow comes along because the number of qubits affects which solution is picked.
    widest = max(flows, key=lambda w: max(len(w.input_copy()), len(w.output_copy())), default=None)
    res = [c.solve_flow_measurements([flow, widest])[0] for flow in flows]
    return L("None" if x is None else ints(x) for x in res)


def _time_reversed_for_flows(circ_text, flows_nl, dont_turn):
    inv_c, inv_fs = stim.Circuit(circ_text).time_reversed_for_flows(
        parse_flows(flows_nl),
        dont_turn_measurements_into_resets=(dont_turn == "True"),
    )
    return str(inv_c) + "\n###\n" + L(fmt_flow(f) for f in inv_fs)


def _to_crumble_url(circ_text, skip_detectors, marks_spec):
    c = stim.Circuit(circ_text)
    if not marks_spec:
        return c.to_crumble_url(skip_detectors=(skip_detectors == "True"))
    mark_dict = {}
    for entry in marks_spec.split(";"):
        idx_s, fl_s, mo_s, sf_s = entry.split("|")
        idx = int(idx_s)
        flipped = [
            stim.GateTargetWithCoords(gate_target=t, coords=[])
            for t in parse_pauli_targets(fl_s)
        ]
        meas_obs = [
            stim.GateTargetWithCoords(gate_target=t, coords=[])
            for t in parse_pauli_targets(mo_s)
        ]
        flipped_meas = (
            stim.FlippedMeasurement(record_index=None, observable=meas_obs)
            if meas_obs
            else None
        )
        frames = []
        if sf_s:
            for pair in sf_s.split():
                off_s, it_s = pair.split(":")
                frames.append(
                    stim.CircuitErrorLocationStackFrame(
                        instruction_offset=int(off_s),
                        iteration_index=int(it_s),
                        instruction_repetitions_arg=0,
                    )
                )
        loc = stim.CircuitErrorLocation(
            tick_offset=0,
            flipped_pauli_product=flipped,
            flipped_measurement=flipped_meas,
            instruction_targets=stim.CircuitTargetsInsideInstruction(
                gate="",
                args=[],
                target_range_start=0,
                target_range_end=0,
                targets_in_range=[],
            ),
            stack_frames=frames,
        )
        err = stim.ExplainedError(dem_error_terms=[], circuit_error_locations=[loc])
        mark_dict.setdefault(idx, []).append(err)
    return c.to_crumble_url(skip_detectors=(skip_detectors == "True"), mark=mark_dict)


def _to_crumble_url_sge(circ_text, skip_detectors, mark_idx, canonicalize):
    c = stim.Circuit(circ_text)
    no_coord_ub(str(c))
    errs = c.shortest_graphlike_error(canonicalize_circuit_errors=(canonicalize == "True"))
    return c.to_crumble_url(
        skip_detectors=(skip_detectors == "True"),
        mark={int(mark_idx): errs},
    )


def parse_tick(s):
    if s == "None":
        return None
    if s.startswith("int:"):
        return int(s[4:])
    if s.startswith("range:"):
        _, a, z = s.split(":")
        return range(int(a), int(z))
    raise ValueError(f"bad tick spec: {s}")


def parse_filter_coords(s):
    if s == "None":
        return None
    out = []
    for item in s.split(";"):
        if item == "empty":
            out.append(())
        elif item.startswith("str:"):
            out.append(item[4:])
        elif item.startswith("det:"):
            out.append(stim.target_relative_detector_id(int(item[4:])))
        elif item.startswith("obs:"):
            out.append(stim.target_logical_observable_id(int(item[4:])))
        elif item == "sep":
            out.append(stim.target_separator())
        elif item.startswith("coords:"):
            body = item[7:]
            if not body:
                out.append(())
            else:
                vals = []
                for p in body.split(","):
                    p = p.strip()
                    vals.append(math.nan if p == "*" else float(p))
                out.append(vals)
        else:
            raise ValueError(f"bad filter spec: {item}")
    return out


def _circuit_diagram(circ_text, dtype, tick_spec, rows_spec, filter_spec):
    c = stim.Circuit(circ_text)
    tick = parse_tick(tick_spec)
    rows = None if rows_spec == "None" else int(rows_spec)
    fc = parse_filter_coords(filter_spec)
    if dtype not in ("timeline-text", "timeline", "timeline-svg", "timeline-html", "timeline-svg-html"):
        no_coord_ub(str(c))
    return str(c.diagram(dtype, tick=tick, rows=rows, filter_coords=fc))


PY = {
    "cv.flow_parse": lambda s: fmt_flow(stim.Flow(s)),
    "cv.flow_new": _flow_new,
    "cv.flow_eq": _flow_eq,
    "cv.flow_mul": lambda f1, f2: fmt_flow(stim.Flow(f1) * stim.Flow(f2)),
    "cv.has_flow": lambda c, f, u: b(stim.Circuit(c).has_flow(stim.Flow(f), unsigned=(u == "True"))),
    "cv.has_all_flows": lambda c, fs, u: b(
        stim.Circuit(c).has_all_flows(parse_flows(fs), unsigned=(u == "True"))
    ),
    "cv.flow_generators": lambda c: L(fmt_flow(f) for f in stim.Circuit(c).flow_generators()),
    "cv.solve_flow_measurements": _solve_flow_measurements,
    "cv.time_reversed_for_flows": _time_reversed_for_flows,
    "cv.to_tableau": lambda c, n, m, r: str(
        stim.Circuit(c).to_tableau(
            ignore_noise=(n == "True"),
            ignore_measurement=(m == "True"),
            ignore_reset=(r == "True"),
        )
    ),
    "cv.inverse": lambda c: str(stim.Circuit(c).inverse()),
    "cv.to_qasm": lambda c, v, s: stim.Circuit(c).to_qasm(
        open_qasm_version=int(v), skip_dets_and_obs=(s == "True")
    ),
    "cv.to_quirk_url": lambda c: stim.Circuit(c).to_quirk_url(),
    "cv.to_crumble_url": _to_crumble_url,
    "cv.to_crumble_url_sge": _to_crumble_url_sge,
    "cv.circuit_diagram": _circuit_diagram,
    "cv.dem_diagram": lambda d, t: str(stim.DetectorErrorModel(d).diagram(t)),
}


# ---- generators ----

CANONICAL_CIRCUIT_DIAGRAM_TYPES = [
    "timeline-text",
    "timeline-svg",
    "timeline-svg-html",
    "timeline-3d",
    "timeline-3d-html",
    "detslice-text",
    "detslice-svg",
    "detslice-svg-html",
    "matchgraph-svg",
    "matchgraph-svg-html",
    "matchgraph-3d",
    "matchgraph-3d-html",
    "timeslice-svg",
    "timeslice-svg-html",
    "detslice-with-ops-svg",
    "detslice-with-ops-svg-html",
    "interactive",
    "interactive-html",
]

ALIAS_CIRCUIT_DIAGRAM_TYPES = [
    "timeline",
    "timeline-html",
    "detector-slice-text",
    "detslice",
    "detector-slice-svg",
    "detector-slice",
    "detslice-html",
    "time-slice-svg",
    "timeslice",
    "time-slice",
    "timeslice-html",
    "time-slice-html",
    "time-slice-svg-html",
    "detslice-with-ops",
    "detslice-with-ops-html",
    "time+detector-slice-svg",
    "match-graph-svg",
    "match-graph-svg-html",
    "match-graph-3d",
    "match-graph-3d-html",
    "matchgraph-html",
    "match-graph-html",
]

DEM_DIAGRAM_TYPES = [
    "matchgraph-svg",
    "matchgraph-svg-html",
    "matchgraph-3d",
    "matchgraph-3d-html",
    "match-graph-svg",
    "match-graph-svg-html",
    "match-graph-3d",
    "match-graph-3d-html",
    "matchgraph-html",
    "match-graph-html",
    "timeline-text",
    "detslice-svg",
    "interactive",
    "bogus",
    "",
]


def rand_pauli_side(rng, nq=None, allow_imag=False, allow_sparse=True):
    if rng.random() < 0.15:
        return rng.choice(["1", "I", "+1", "-1", "_"])
    if allow_sparse and rng.random() < 0.45:
        sign = rng.choice(["", "+", "-", "+i", "-i"] if allow_imag else ["", "+", "-"])
        k = rng.randint(1, 3)
        qs = rng.sample(range(nq or 6), min(k, nq or 6))
        ps = [(rng.choice("XYZ"), q) for q in qs]
        body = "*".join(f"{p}{q}" for p, q in ps)
        if rng.random() < 0.2:
            # duplicate cancelling term
            p0, q0 = ps[0]
            body += f"*{p0}{q0}"
        return sign + body
    n = nq if nq is not None else rng.randint(1, 5)
    sign = rng.choice(["", "+", "-", "+i", "-i"] if allow_imag else ["", "+", "-"])
    return sign + "".join(rng.choice("_XYZ") for _ in range(n))


def rand_flow_text(rng, nq=None, nmeas=4, allow_invalid=False):
    if allow_invalid and rng.random() < 0.22:
        return rng.choice([
            "",
            "X",
            "X -> Y -> Z",
            "+iX -> Z",
            "X -> -iZ",
            "X -> Y xor",
            "X -> Y xor rec[abc]",
            "X -> Y xor obs[-1]",
            "X -> Q0",
            "-> X",
            "X ->",
            "X -> Y xor foo[0]",
            "2X -> Z",
            "X0* -> Z0",
            "X -> Y xor rec[]",
            "X -> Y xor obs[]",
        ])
    imag_both = rng.random() < 0.1
    if imag_both:
        s1 = rng.choice(["+i", "-i"])
        s2 = rng.choice(["+i", "-i"])
        lhs = s1 + "".join(rng.choice("_XYZ") for _ in range(rng.randint(1, 4)))
        rhs = s2 + "".join(rng.choice("_XYZ") for _ in range(rng.randint(1, 4)))
    else:
        lhs = rand_pauli_side(rng, nq=nq, allow_imag=False)
        rhs = rand_pauli_side(rng, nq=nq, allow_imag=False)
    extras = []
    if nmeas > 0 and rng.random() < 0.5:
        for _ in range(rng.randint(1, 3)):
            if rng.random() < 0.5:
                extras.append(f"rec[-{rng.randint(1, max(1, nmeas))}]")
            else:
                extras.append(f"rec[{rng.randint(0, max(0, nmeas - 1))}]")
    if rng.random() < 0.25:
        for _ in range(rng.randint(1, 2)):
            extras.append(f"obs[{rng.randint(0, 3)}]")
    if extras:
        if rng.random() < 0.3 and rhs in ("1", "I"):
            rhs = " xor ".join(extras)
        else:
            rhs = rhs + " xor " + " xor ".join(extras)
    return f"{lhs} -> {rhs}"


def flip_flow_sign(flow):
    inp = flow.input_copy()
    out = flow.output_copy()
    if len(out) > 0:
        out = -out
    else:
        inp = -inp
    return stim.Flow(
        input=inp,
        output=out,
        measurements=flow.measurements_copy(),
        included_observables=flow.included_observables_copy(),
    )


def perturb_flow(rng, flow, nq, nmeas):
    kind = rng.choice(["sign", "pauli", "meas", "obs", "oob_rec", "extra_q"])
    if kind == "sign":
        return str(flip_flow_sign(flow))
    if kind == "pauli":
        out = flow.output_copy()
        n = max(len(out), nq, 1)
        out = stim.PauliString(n) if len(out) == 0 else out
        if len(out) < n:
            out = out + stim.PauliString(n - len(out))
        q = rng.randrange(len(out))
        out[q] = rng.choice(["_", "X", "Y", "Z"])
        return str(
            stim.Flow(
                input=flow.input_copy(),
                output=out,
                measurements=flow.measurements_copy(),
                included_observables=flow.included_observables_copy(),
            )
        )
    if kind == "meas":
        ms = list(flow.measurements_copy())
        if nmeas > 0:
            ms.append(rng.choice([rng.randint(0, nmeas - 1), -rng.randint(1, nmeas)]))
        return str(
            stim.Flow(
                input=flow.input_copy(),
                output=flow.output_copy(),
                measurements=ms,
                included_observables=flow.included_observables_copy(),
            )
        )
    if kind == "obs":
        obs = list(flow.included_observables_copy()) + [rng.randint(0, 2)]
        return str(
            stim.Flow(
                input=flow.input_copy(),
                output=flow.output_copy(),
                measurements=flow.measurements_copy(),
                included_observables=obs,
            )
        )
    if kind == "oob_rec":
        ms = list(flow.measurements_copy()) + [rng.choice([nmeas + 1, -(nmeas + 2), 999, -999])]
        return str(
            stim.Flow(
                input=flow.input_copy(),
                output=flow.output_copy(),
                measurements=ms,
                included_observables=flow.included_observables_copy(),
            )
        )
    # extra_q: pad with identity/pauli on high qubit
    q = max(nq, 4) + rng.randint(1, 5)
    p = rng.choice("XYZ")
    try:
        return str(flow * stim.Flow(f"{p}{q} -> {p}{q}"))
    except ValueError:
        return str(flow)


def small_generated_circuit(rng, noisy=True):
    task = rng.choice([
        "repetition_code:memory",
        "surface_code:rotated_memory_x",
        "surface_code:rotated_memory_z",
        "surface_code:unrotated_memory_x",
        "color_code:memory_xyz",
    ])
    d = 2 if task.startswith("rep") else rng.choice([2, 3])
    r = rng.randint(1, 2)
    if task.startswith("color"):
        d = 3
        r = 2
    kw = {}
    if noisy:
        for k in [
            "after_clifford_depolarization",
            "before_round_data_depolarization",
            "before_measure_flip_probability",
            "after_reset_flip_probability",
        ]:
            if rng.random() < 0.5:
                kw[k] = gen.rand_prob(rng, 0.001, 0.05)
    return stim.Circuit.generated(task, distance=d, rounds=r, **kw)


def rand_flow_circuit(rng, allow_feedback=True, allow_sweep=False):
    k = rng.random()
    if k < 0.04:
        return ""
    if k < 0.16:
        return gen.detector_circuit(rng, max_ops=8, small=True)
    if k < 0.26:
        return str(small_generated_circuit(rng, noisy=rng.random() < 0.5))
    if k < 0.36:
        # Circuit with OBSERVABLE_INCLUDE (both rec and Pauli targets)
        nq = rng.randint(1, 4)
        base = gen.random_circuit(
            rng, num_qubits=nq, noise=False, feedback=False, meas=True, sweep=False, repeat=False, max_ops=5
        )
        obs_q = rng.randrange(nq)
        inv = "!" if rng.random() < 0.3 else ""
        p = rng.choice("XYZ")
        return base + f"\nOBSERVABLE_INCLUDE({rng.randint(0, 2)}) {inv}{p}{obs_q}"
    if k < 0.5:
        return gen.random_circuit(
            rng, num_qubits=rng.randint(1, 4), unitary_only=True, max_ops=8, repeat=rng.random() < 0.3
        )
    return gen.random_circuit(
        rng,
        num_qubits=rng.randint(1, 4),
        noise=rng.random() < 0.5,
        feedback=allow_feedback and rng.random() < 0.4,
        meas=rng.random() < 0.85,
        sweep=allow_sweep and rng.random() < 0.3,
        repeat=rng.random() < 0.3,
        max_ops=8,
    )


def circuit_flows_sample(rng, c_text, count=1, allow_bad=True):
    """Generates `count` flows for `c_text`: mix of true generators, products, and perturbations."""
    c = stim.Circuit(c_text)
    nq = max(c.num_qubits, 1)
    nmeas = c.num_measurements
    try:
        gens = c.flow_generators()
    except Exception:
        gens = []
    out = []
    for _ in range(count):
        if gens and rng.random() < 0.7:
            f = rng.choice(gens)
            if len(gens) >= 2 and rng.random() < 0.35:
                f2 = rng.choice(gens)
                try:
                    f = f * f2
                except ValueError:
                    pass
            if allow_bad and rng.random() < 0.45:
                out.append(perturb_flow(rng, f, nq, nmeas))
            else:
                out.append(str(f))
        else:
            out.append(rand_flow_text(rng, nq=nq, nmeas=nmeas, allow_invalid=False))
    return out


def rand_invertible_or_not_circuit(rng):
    k = rng.random()
    if k < 0.55:
        # Valid invertible: optional leading QUBIT_COORDS + unitary/TICK/SHIFT_COORDS/REPEAT/SPP
        lines = []
        nq = rng.randint(1, 5)
        if rng.random() < 0.5:
            for q in range(nq):
                if rng.random() < 0.6:
                    lines.append(f"QUBIT_COORDS({rng.randint(0, 4)}, {rng.randint(0, 4)}) {q}")
        body = gen.random_circuit(
            rng, num_qubits=nq, unitary_only=True, max_ops=8, repeat=rng.random() < 0.4, coords=False
        )
        lines.append(body)
        if rng.random() < 0.3:
            lines.append(f"SPP {gen.rand_pauli_product(rng, list(range(nq)))}")
        if rng.random() < 0.3:
            lines.append("TICK")
        if rng.random() < 0.25:
            lines.append(f"SHIFT_COORDS({rng.randint(-2, 2)}, {rng.randint(-2, 2)})")
        return "\n".join(lines)
    # Mix of non-invertible (meas, reset, noise, mid-circuit QUBIT_COORDS, det)
    return gen.random_circuit(rng, num_qubits=rng.randint(1, 4), max_ops=8)


def rand_qasm_circuit(rng):
    k = rng.random()
    if k < 0.25:
        return str(small_generated_circuit(rng, noisy=False))
    if k < 0.45:
        return str(stim.Circuit(gen.detector_circuit(rng, max_ops=8, small=True)).without_noise())
    if k < 0.8:
        return gen.random_circuit(
            rng,
            num_qubits=rng.randint(1, 4),
            noise=False,
            feedback=rng.random() < 0.4,
            meas=True,
            sweep=False,
            heralded=False,
            mpp=rng.random() < 0.4,
            repeat=rng.random() < 0.35,
            max_ops=8,
        )
    # Include noise / sweep / invalid ops to test error paths
    return gen.random_circuit(rng, num_qubits=rng.randint(1, 4), noise=True, max_ops=6)


def rand_diagram_circuit(rng, dtype):
    if rng.random() < 0.04:
        return ""
    if "match" in dtype:
        if rng.random() < 0.45:
            return str(small_generated_circuit(rng, noisy=True))
        if rng.random() < 0.85:
            return gen.detector_circuit(rng, max_ops=8, small=True)
        # Non-DEM-safe circuit to exercise error paths
        return gen.random_circuit(rng, num_qubits=rng.randint(1, 4), max_ops=6)
    if dtype in ("interactive", "interactive-html"):
        if rng.random() < 0.4:
            return str(small_generated_circuit(rng, noisy=rng.random() < 0.5))
        return gen.random_circuit(rng, num_qubits=rng.randint(1, 4), max_ops=6, repeat=rng.random() < 0.3)
    k = rng.random()
    if k < 0.35:
        return str(small_generated_circuit(rng, noisy=rng.random() < 0.5))
    if k < 0.65:
        c = gen.detector_circuit(rng, max_ops=10, small=True)
        # Sprinkle a couple of TICKs so slices are interesting
        lines = c.split("\n")
        if len(lines) >= 2 and "TICK" not in c:
            pos = rng.randint(1, len(lines) - 1)
            lines.insert(pos, "TICK")
        return "\n".join(lines)
    return gen.random_circuit(
        rng,
        num_qubits=rng.randint(1, 4),
        noise=rng.random() < 0.6,
        feedback=rng.random() < 0.3,
        meas=True,
        repeat=rng.random() < 0.35,
        max_ops=8,
    )


def rand_tick_spec(rng, dtype, num_ticks, ends_with_tick=False):
    if dtype == "timeline-text":
        # Usually None; occasionally pass a tick to exercise the error path
        if rng.random() < 0.85:
            return "None"
        return f"int:{rng.randint(0, 2)}"
    # Upstream stim divides by zero (SIGFPE) in timeslice/detslice-with-ops when
    # tick_slice_start leaves 0 remaining ticks (e.g. tick > num_ticks, or tick == num_ticks
    # when the circuit ends with TICK). python crashes there (recorded as `pycrash`); stim-rs
    # must return an error instead, so such ticks are generated occasionally.
    is_slice = ("slice" in dtype)
    max_start = max(0, num_ticks - (1 if ends_with_tick else 0)) if is_slice else (num_ticks + 2)
    if is_slice and rng.random() < 0.05:
        max_start += 2
    choice = rng.random()
    if choice < 0.4:
        return "None"
    if choice < 0.7:
        return f"int:{rng.randint(0, max_start)}"
    if choice < 0.92:
        a = rng.randint(0, max_start)
        b_end = a + rng.randint(1, 4)
        return f"range:{a}:{b_end}"
    # Invalid range (stop <= start) to test error path
    a = rng.randint(0, 4)
    b_end = rng.randint(0, a)
    return f"range:{a}:{b_end}"


def rand_filter_spec(rng, num_dets, num_obs):
    if rng.random() < 0.45:
        return "None"
    items = []
    for _ in range(rng.randint(1, 3)):
        k = rng.random()
        if k < 0.15:
            items.append("empty")
        elif k < 0.35:
            items.append(f"str:D{rng.randint(0, max(num_dets, 2))}")
        elif k < 0.5:
            items.append(f"str:L{rng.randint(0, max(num_obs, 1))}")
        elif k < 0.62:
            items.append(f"det:{rng.randint(0, max(num_dets, 2))}")
        elif k < 0.72:
            items.append(f"obs:{rng.randint(0, max(num_obs, 1))}")
        elif k < 0.77:
            items.append("sep")
        elif k < 0.90:
            coords = [str(rng.choice([0, 1, 2, 3, 1.5, "*"])) for _ in range(rng.randint(1, 3))]
            items.append("coords:" + ",".join(coords))
        elif k < 0.95:
            items.append("coords:")
        else:
            # Invalid string filter to exercise error path
            items.append(rng.choice(["str:bogus", "str:D", "str:L"]))
    return ";".join(items)


def rand_crumble_marks(rng, c_text):
    c = stim.Circuit(c_text)
    if len(c) == 0 or rng.random() < 0.35:
        return ""
    nq = max(c.num_qubits, 1)
    entries = []
    for _ in range(rng.randint(1, 3)):
        mark_idx = rng.choice([0, 1, 2, 5, -1])
        fl = []
        if rng.random() < 0.7:
            for q in rng.sample(range(nq), rng.randint(1, min(2, nq))):
                fl.append(f"{rng.choice('XYZ')}{q}")
        mo = []
        if not fl or rng.random() < 0.35:
            q = rng.randrange(nq)
            mo.append(f"{rng.choice('XYZ')}{q}")
        # Build a valid stack frame pointing into the circuit (possibly into a REPEAT block)
        off = rng.randrange(len(c))
        item = c[off]
        frames = []
        if isinstance(item, stim.CircuitRepeatBlock) and len(item.body_copy()) > 0 and rng.random() < 0.7:
            body = item.body_copy()
            inner_off = rng.randrange(len(body))
            it_idx = rng.randrange(max(1, item.repeat_count))
            # Stim stack_frames are inner-most first, popped from back (outer-most at back)
            frames.append(f"{inner_off}:0")
            frames.append(f"{off}:{it_idx}")
        else:
            frames.append(f"{off}:0")
        entries.append(f"{mark_idx}|{' '.join(fl)}|{' '.join(mo)}|{' '.join(frames)}")
    return ";".join(entries)


def cases(rng, n):
    ops = sorted(PY)
    # Give diagram ops slightly higher weight since there are 18+ types and many option combos
    weights = [3 if op == "cv.circuit_diagram" else 2 if op in ("cv.has_flow", "cv.time_reversed_for_flows", "cv.dem_diagram") else 1 for op in ops]
    for _ in range(n):
        op = rng.choices(ops, weights=weights, k=1)[0]
        if op == "cv.flow_parse":
            yield op, [rand_flow_text(rng, allow_invalid=True)]
        elif op == "cv.flow_new":
            if rng.random() < 0.08:
                yield op, ["None", "None", "", ""]
                continue
            inp = "None" if rng.random() < 0.25 else gen.random_pauli_string(rng, sign=True)
            out = "None" if rng.random() < 0.25 else gen.random_pauli_string(rng, sign=True)
            ms = []
            if rng.random() < 0.6:
                for _ in range(rng.randint(1, 3)):
                    r = rng.random()
                    if r < 0.55:
                        ms.append(str(rng.randint(-4, 4)))
                    elif r < 0.85:
                        ms.append(f"t:rec[-{rng.randint(1, 4)}]")
                    else:
                        # Non-rec GateTarget -> tests error path in both Python & Rust
                        ms.append(rng.choice(["t:0", "t:X0", "t:sweep[0]", "t:*"]))
            obs = []
            if rng.random() < 0.4:
                obs = [str(rng.randint(0, 4)) for _ in range(rng.randint(1, 3))]
            yield op, [inp, out, " ".join(ms), " ".join(obs)]
        elif op == "cv.flow_eq":
            f1 = rand_flow_text(rng, allow_invalid=False)
            r = rng.random()
            if r < 0.25:
                f2 = f1
            elif r < 0.55:
                # Re-canonicalized / rewritten equivalent form
                fl = stim.Flow(f1)
                f2 = str(fl)
            elif r < 0.75:
                fl = stim.Flow(f1)
                f2 = str(flip_flow_sign(fl))
            else:
                f2 = rand_flow_text(rng, allow_invalid=False)
            yield op, [f1, f2]
        elif op == "cv.flow_mul":
            yield op, [rand_flow_text(rng, allow_invalid=False), rand_flow_text(rng, allow_invalid=False)]
        elif op == "cv.has_flow":
            c = rand_flow_circuit(rng, allow_feedback=True)
            f = circuit_flows_sample(rng, c, count=1, allow_bad=True)[0]
            yield op, [c, f, rng.choice(["True", "False"])]
        elif op == "cv.has_all_flows":
            c = rand_flow_circuit(rng, allow_feedback=True)
            k = rng.choice([0, 1, 2, 3])
            fs = circuit_flows_sample(rng, c, count=k, allow_bad=(rng.random() < 0.5))
            yield op, [c, "\n".join(fs), rng.choice(["True", "False"])]
        elif op == "cv.flow_generators":
            c = rand_flow_circuit(rng, allow_feedback=True, allow_sweep=True)
            yield op, [c]
        elif op == "cv.solve_flow_measurements":
            c = rand_flow_circuit(rng, allow_feedback=True)
            k = rng.choice([0, 1, 2, 3])
            fs = circuit_flows_sample(rng, c, count=k, allow_bad=True)
            if rng.random() < 0.12:
                fs.append("1 -> 1")  # error path: identity input and output
            yield op, [c, "\n".join(fs)]
        elif op == "cv.time_reversed_for_flows":
            # Mostly feedback-free valid cases; some feedback/invalid-flow error cases
            allow_fb = rng.random() < 0.15
            c = rand_flow_circuit(rng, allow_feedback=allow_fb, allow_sweep=False)
            k = rng.choice([0, 0, 1, 2])
            fs = circuit_flows_sample(rng, c, count=k, allow_bad=(rng.random() < 0.2))
            yield op, [c, "\n".join(fs), rng.choice(["True", "False"])]
        elif op == "cv.to_tableau":
            c = gen.random_circuit(
                rng,
                num_qubits=rng.randint(1, 5),
                noise=rng.random() < 0.5,
                feedback=rng.random() < 0.15,
                meas=rng.random() < 0.5,
                sweep=False,
                repeat=rng.random() < 0.35,
                max_ops=8,
            )
            yield op, [c, rng.choice(["True", "False"]), rng.choice(["True", "False"]), rng.choice(["True", "False"])]
        elif op == "cv.inverse":
            yield op, [rand_invertible_or_not_circuit(rng)]
        elif op == "cv.to_qasm":
            c = rand_qasm_circuit(rng)
            ver = rng.choice([2, 2, 3, 3, 3, 0, 1, 4])
            yield op, [c, str(ver), rng.choice(["True", "False"])]
        elif op == "cv.to_quirk_url":
            if rng.random() < 0.1:
                # > 16 qubits to test error path
                c = f"H 0\nCX 0 {rng.randint(16, 20)}"
            elif rng.random() < 0.2:
                c = str(small_generated_circuit(rng, noisy=rng.random() < 0.5))
            else:
                c = gen.random_circuit(
                    rng, num_qubits=rng.randint(1, 6), max_ops=8, repeat=rng.random() < 0.3
                )
            yield op, [c]
        elif op == "cv.to_crumble_url":
            if rng.random() < 0.25:
                c = str(small_generated_circuit(rng, noisy=rng.random() < 0.5))
            else:
                c = gen.random_circuit(
                    rng, num_qubits=rng.randint(1, 5), max_ops=8, repeat=rng.random() < 0.4
                )
            marks = rand_crumble_marks(rng, c)
            yield op, [c, rng.choice(["True", "False"]), marks]
        elif op == "cv.to_crumble_url_sge":
            c = (
                str(small_generated_circuit(rng, noisy=True))
                if rng.random() < 0.5
                else gen.detector_circuit(rng, max_ops=10, small=True)
            )
            yield op, [
                c,
                rng.choice(["True", "False"]),
                str(rng.choice([0, 1, 2])),
                rng.choice(["True", "False"]),
            ]
        elif op == "cv.circuit_diagram":
            r = rng.random()
            if r < 0.72:
                dtype = rng.choice(CANONICAL_CIRCUIT_DIAGRAM_TYPES)
            elif r < 0.93:
                dtype = rng.choice(ALIAS_CIRCUIT_DIAGRAM_TYPES)
            else:
                dtype = rng.choice(["bogus", "", "timeline-pdf", "matchgraph-text"])
            c = rand_diagram_circuit(rng, dtype)
            circ_obj = stim.Circuit(c)
            ends_with_tick = len(circ_obj) > 0 and circ_obj[-1].name == "TICK"
            tick_spec = rand_tick_spec(rng, dtype, circ_obj.num_ticks, ends_with_tick)
            rows_spec = rng.choice(["None", "None", "0", "1", "2", "3"])
            filter_spec = rand_filter_spec(rng, circ_obj.num_detectors, circ_obj.num_observables)
            yield op, [c, dtype, tick_spec, rows_spec, filter_spec]
        elif op == "cv.dem_diagram":
            r = rng.random()
            if r < 0.35:
                d = gen.random_dem(rng, max_ops=8)
            elif r < 0.7:
                c = stim.Circuit(gen.detector_circuit(rng, max_ops=8, small=True))
                d = str(c.detector_error_model(approximate_disjoint_errors=True))
            elif r < 0.92:
                c = small_generated_circuit(rng, noisy=True)
                d = str(c.detector_error_model())
            else:
                d = ""
            dtype = rng.choice(DEM_DIAGRAM_TYPES)
            yield op, [d, dtype]
        else:
            raise AssertionError(op)
