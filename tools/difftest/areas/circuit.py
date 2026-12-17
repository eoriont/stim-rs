"""Circuit structure ops: parse/print, counts, flatten/decompose/inverse, slicing, editing, etc."""
import stim

import gen
from common import L, SkipCase, b, bits, coords, f, fl, ints


def parse_target(tok):
    inv = tok.startswith("!")
    t = tok[1:] if inv else tok
    if tok == "*":
        return stim.target_combiner()
    if t.startswith("rec["):
        return stim.target_rec(int(t[4:-1]))
    if t.startswith("sweep["):
        return stim.target_sweep_bit(int(t[6:-1]))
    if t[0] in "XYZ":
        return stim.target_pauli(int(t[1:]), t[0], invert=inv)
    return stim.target_inv(int(t)) if inv else int(t)


def parse_targets(s):
    return [parse_target(tok) for tok in s.split()]


def fmt_item(item):
    if isinstance(item, stim.CircuitRepeatBlock):
        return "|".join(["REPEAT", str(item.repeat_count), item.tag, str(item.num_measurements),
                         item.name, str(item.body_copy())])
    return "|".join([str(item), item.name, item.tag, fl(item.gate_args_copy()),
                     L(repr(t) for t in item.targets_copy()), str(item.num_measurements),
                     L(L(repr(t) for t in g) for g in item.target_groups())])


def counts(c):
    return ",".join(str(x) for x in [c.num_qubits, c.num_measurements, c.num_detectors,
                                     c.num_observables, c.num_sweep_bits, c.num_ticks, len(c)])


def no_rec0(t):
    """python stim reads out of bounds for `rec[-0]` in reference_detector_and_observable_signs
    (returns arbitrary bits); stim-rs raises an error instead. No defined expected value -> skip."""
    c = stim.Circuit(t)
    for inst in c.flattened():
        if isinstance(inst, stim.CircuitInstruction):
            if any(tg.is_measurement_record_target and tg.value == 0 for tg in inst.targets_copy()):
                raise SkipCase("rec[-0]: python reads out of bounds")
    return c


def no_coord_ub(t):
    """Mirrors upstream get_final_qubit_coords_helper and skips inputs where upstream reads past the
    end of `gain_per_iteration` (undefined behavior; python returns heap garbage)."""
    c = stim.Circuit(t)

    def helper(circ, reps, shift, out):
        initial = list(shift)
        new = {}
        for inst in circ:
            if isinstance(inst, stim.CircuitRepeatBlock):
                helper(inst.body_copy(), inst.repeat_count, shift, new)
            elif inst.name == "SHIFT_COORDS":
                a = inst.gate_args_copy()
                while len(shift) < len(a):
                    shift.append(0)
                for k, v in enumerate(a):
                    shift[k] += v
            elif inst.name == "QUBIT_COORDS":
                a = inst.gate_args_copy()
                while len(shift) < len(a):
                    shift.append(0)
                for tg in inst.targets_copy():
                    if tg.is_qubit_target:
                        new.setdefault(tg.value, []).extend(a)
        if reps > 1 and shift != initial:
            for v in new.values():
                if len(v) > len(shift):
                    raise SkipCase("python get_final_qubit_coordinates reads out of bounds")
        out.update(new)

    helper(c, 1, [], {})
    return c


def no_repeat(name):
    """Intended difference: python builds a bodiless `CircuitInstruction('REPEAT', [])` (which can't
    be appended anywhere); stim-rs rejects REPEAT in CircuitInstruction::new by design."""
    if name.upper() == "REPEAT":
        raise SkipCase("CircuitInstruction('REPEAT') is rejected by stim-rs by design")
    return name


def opt(s):
    return None if s == "None" else int(s)


PY = {
    "c.parse": lambda t: str(stim.Circuit(t)),
    "c.counts": lambda t: counts(stim.Circuit(t)),
    "c.flattened": lambda t: str(stim.Circuit(t).flattened()),
    "c.decomposed": lambda t: str(stim.Circuit(t).decomposed()),
    "c.inverse": lambda t: str(stim.Circuit(t).inverse()),
    "c.without_noise": lambda t: str(stim.Circuit(t).without_noise()),
    "c.without_tags": lambda t: str(stim.Circuit(t).without_tags()),
    "c.inlined_feedback": lambda t: str(stim.Circuit(t).with_inlined_feedback()),
    "c.missing_detectors": lambda t, u: str(stim.Circuit(t).missing_detectors(unknown_input=u == "True")),
    "c.count_determined": lambda t, u: str(stim.Circuit(t).count_determined_measurements(unknown_input=u == "True")),
    "c.reference_sample": lambda t: bits(stim.Circuit(t).reference_sample()),
    "c.reference_sample_packed": lambda t: stim.Circuit(t).reference_sample(bit_packed=True).tobytes().hex(),
    "c.reference_signs": lambda t: "|".join(bits(x) for x in no_rec0(t).reference_detector_and_observable_signs()),
    "c.reference_signs_packed": lambda t: "|".join(x.tobytes().hex() for x in no_rec0(t).reference_detector_and_observable_signs(bit_packed=True)),
    "c.final_qubit_coords": lambda t: coords(no_coord_ub(t).get_final_qubit_coordinates()),
    "c.detector_coords": lambda t, only: coords(stim.Circuit(t).get_detector_coordinates(
        None if only == "None" else [int(x) for x in only.split()])),
    "c.getitem": lambda t, i: fmt_item(stim.Circuit(t)[int(i)]),
    "c.slice": lambda t, a, z, s: str(stim.Circuit(t)[opt(a):opt(z):opt(s)]),
    "c.pop": lambda t, i: _pop(t, i),
    "c.insert": lambda t, i, kind, x: _insert(t, int(i), kind, x),
    "c.append": lambda t, name, targets, args, tag: _append(t, name, targets, args, tag),
    "c.append_text": lambda t, x: _append_text(t, x),
    "c.add": lambda t, u: str(stim.Circuit(t) + stim.Circuit(u)),
    "c.iadd": lambda t, u: _iadd(t, u),
    "c.mul": lambda t, k: str(stim.Circuit(t) * int(k)),
    "c.rmul": lambda t, k: str(int(k) * stim.Circuit(t)),
    "c.imul": lambda t, k: _imul(t, k),
    "c.eq": lambda t, u: b(stim.Circuit(t) == stim.Circuit(u)) + b(stim.Circuit(t) != stim.Circuit(u)),
    "c.approx_equals": lambda t, u, atol: b(stim.Circuit(t).approx_equals(stim.Circuit(u), atol=float(atol))),
    "c.generated": lambda task, d, r, p1, p2, p3, p4: str(stim.Circuit.generated(
        task, distance=int(d), rounds=int(r), after_clifford_depolarization=float(p1),
        before_round_data_depolarization=float(p2), before_measure_flip_probability=float(p3),
        after_reset_flip_probability=float(p4))),
    "c.instruction": lambda name, targets, args, tag: fmt_item(stim.CircuitInstruction(
        no_repeat(name), parse_targets(targets), [float(x) for x in args.split()], tag=tag)),
    "c.repeat_block": lambda k, body, tag: fmt_item(stim.CircuitRepeatBlock(int(k), stim.Circuit(body), tag=tag)),
    "c.clear": lambda t: _clear(t),
    "c.iter": lambda t: L(fmt_item(x) for x in stim.Circuit(t)),
    "c.file_roundtrip": lambda t: _file_roundtrip(t),
}


def _pop(t, i):
    c = stim.Circuit(t)
    item = c.pop() if i == "None" else c.pop(int(i))
    return fmt_item(item) + "\n#\n" + str(c)


def _insert(t, i, kind, x):
    c = stim.Circuit(t)
    if kind == "circuit":
        c.insert(i, stim.Circuit(x))
    else:
        c.insert(i, stim.Circuit(x)[0])
    return str(c)


def _append(t, name, targets, args, tag):
    c = stim.Circuit(t)
    c.append(name, parse_targets(targets), [float(x) for x in args.split()], tag=tag)
    return str(c)


def _append_text(t, x):
    c = stim.Circuit(t)
    c.append_from_stim_program_text(x)
    return str(c)


def _iadd(t, u):
    c = stim.Circuit(t)
    c += stim.Circuit(u)
    return str(c)


def _imul(t, k):
    c = stim.Circuit(t)
    c *= int(k)
    return str(c)


def _clear(t):
    c = stim.Circuit(t)
    c.clear()
    return str(c) + "|" + str(len(c))


def _file_roundtrip(t):
    import os
    import tempfile
    c = stim.Circuit(t)
    with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as d:
        p = os.path.join(d, "c.stim")
        c.to_file(p)
        return open(p).read() + "#" + str(stim.Circuit.from_file(p))


def mutate(rng, text):
    """Randomly corrupts circuit text so that error paths get compared too."""
    k = rng.random()
    if k < 0.25:
        return text + "\n" + rng.choice(["H", "CX 0", "M(2) 0", "DETECTOR rec[-1000]", "REPEAT 0 {\n}",
                                         "FOO 1", "X_ERROR(1.5) 0", "MPP X0*", "H rec[-1]", "CX 0 0",
                                         "QUBIT_COORDS 0", "DEPOLARIZE2(0.1) 0 1 2", "TICK 0",
                                         "OBSERVABLE_INCLUDE 0", "E(0.1) X0 X0", "MPAD 2", "H !0",
                                         "REPEAT 2 {\nH 0", "}", "H 0 # ok", "h 0", "cnot 0 1",
                                         "SPP X0*Z0", "SQRT_XX 0 1 1", "PAULI_CHANNEL_1(0.5,0.5,0.5) 0",
                                         "MXX !0 !1", "M 4294967296", "DETECTOR(1.5e300) rec[-1]",
                                         "HERALDED_ERASE(0.1) 0", "H[unterminated 0", "H[a]b 0"])
    if k < 0.5 and text:
        i = rng.randrange(len(text))
        return text[:i] + rng.choice(["", " ", "(", "]", "!", "rec[-1]", "\n", "*", "0", "{", "}"]) + text[i + 1:]
    return text


def rand_targets(rng, n):
    toks = []
    for _ in range(rng.randint(0, 4)):
        k = rng.random()
        q = rng.randrange(n)
        if k < 0.5:
            toks.append(str(q))
        elif k < 0.6:
            toks.append(f"!{q}")
        elif k < 0.75:
            toks.append(f"{rng.choice('XYZ')}{q}")
        elif k < 0.8:
            toks.append("*")
        elif k < 0.9:
            toks.append(f"rec[-{rng.randint(1, 3)}]")
        else:
            toks.append(f"sweep[{rng.randint(0, 3)}]")
    return " ".join(toks)


def rand_circ(rng):
    k = rng.random()
    if k < 0.15:
        return gen.detector_circuit(rng)
    if k < 0.25:
        return gen.random_circuit(rng, unitary_only=True)
    return gen.random_circuit(rng)


def cases(rng, n):
    for _ in range(n):
        t = rand_circ(rng)
        if rng.random() < 0.15:
            t = mutate(rng, t)
        op = rng.choice(sorted(PY))
        if op in ("c.parse", "c.counts", "c.flattened", "c.decomposed", "c.without_noise",
                  "c.without_tags", "c.inlined_feedback", "c.reference_sample",
                  "c.reference_sample_packed", "c.final_qubit_coords", "c.clear", "c.iter",
                  "c.file_roundtrip", "c.reference_signs", "c.reference_signs_packed"):
            yield op, [t]
        elif op == "c.inverse":
            unitary = rng.random() < 0.6
            yield op, [gen.random_circuit(rng, noise=not unitary and rng.random() < 0.5, feedback=False,
                                          meas=not unitary and rng.random() < 0.5, sweep=False,
                                          unitary_only=unitary, coords=rng.random() < 0.3)]
        elif op in ("c.missing_detectors", "c.count_determined"):
            yield op, [t, rng.choice(["True", "False"])]
        elif op == "c.detector_coords":
            only = "None" if rng.random() < 0.5 else " ".join(str(rng.randint(0, 5)) for _ in range(rng.randint(0, 3)))
            yield op, [t, only]
        elif op == "c.getitem":
            yield op, [t, rng.randint(-5, 8)]
        elif op == "c.slice":
            r = lambda: "None" if rng.random() < 0.3 else str(rng.randint(-6, 6))  # noqa: E731
            yield op, [t, r(), r(), r()]
        elif op == "c.pop":
            yield op, [t, "None" if rng.random() < 0.3 else rng.randint(-6, 6)]
        elif op == "c.insert":
            kind = rng.choice(["circuit", "item"])
            yield op, [t, rng.randint(-6, 6), kind, gen.random_circuit(rng, max_ops=3)]
        elif op in ("c.append", "c.instruction"):
            name = rng.choice(gen.ALL_GATES + ["CNOT", "MPP", "MPP", "DETECTOR", "OBSERVABLE_INCLUDE", "NOPE"])
            nargs = rng.choice([0, 0, 1, 1, 2, 3, 15])
            args = " ".join(gen.fmt_num(rng.choice([0, 0.1, 0.25, 1, 2, -1, 0.5])) for _ in range(nargs))
            row = [name, rand_targets(rng, 4), args, rng.choice(["", "", "tg", "a]b"])]
            yield op, ([t] + row if op == "c.append" else row)
        elif op == "c.append_text":
            yield op, [t, mutate(rng, gen.random_circuit(rng, max_ops=4))]
        elif op in ("c.add", "c.iadd", "c.eq"):
            u = t if rng.random() < 0.3 else rand_circ(rng)
            yield op, [t, u]
        elif op == "c.approx_equals":
            u = t
            if rng.random() < 0.7:
                u = t.replace("0.0", "0.00").replace("(0.1", "(0.1001").replace("(0.2", "(0.21")
            yield op, [t, u, rng.choice([0, 1e-6, 1e-3, 0.01, 0.5])]
        elif op in ("c.mul", "c.rmul", "c.imul"):
            yield op, [t, rng.choice([0, 1, 2, 3, 5])]
        elif op == "c.generated":
            task = rng.choice(["repetition_code:memory", "surface_code:rotated_memory_x",
                               "surface_code:rotated_memory_z", "surface_code:unrotated_memory_x",
                               "surface_code:unrotated_memory_z", "color_code:memory_xyz", "bad:task"])
            ps = [rng.choice([0, 0, 0.001, 0.01, 0.123, 1.5]) for _ in range(4)]
            yield op, [task, rng.randint(1, 6), rng.randint(0, 4)] + ps
        elif op == "c.repeat_block":
            yield op, [rng.randint(0, 3), gen.random_circuit(rng, max_ops=3), rng.choice(["", "rb"])]
        else:
            raise AssertionError(op)
