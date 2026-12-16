"""Random input generators shared by all difftest areas.

Everything here uses only a `random.Random` instance so runs are reproducible from a seed.
Python stim is only used to *construct* inputs (e.g. to find deterministic detectors); the
expected values always come from python stim in the area modules.
"""
import random

import stim

ALL_GATES = sorted(stim.gate_data().keys())
GD = {name: stim.gate_data(name) for name in ALL_GATES}

UNITARY_1 = [g for g in ALL_GATES if GD[g].is_unitary and GD[g].is_single_qubit_gate]
UNITARY_2 = [g for g in ALL_GATES if GD[g].is_unitary and GD[g].is_two_qubit_gate]
CTRL_FEEDBACK = ["CX", "CY", "CZ", "XCZ", "YCZ"]  # gates that accept rec/sweep controls
NOISE_1 = ["X_ERROR", "Y_ERROR", "Z_ERROR", "DEPOLARIZE1", "PAULI_CHANNEL_1", "I_ERROR",
           "HERALDED_ERASE", "HERALDED_PAULI_CHANNEL_1"]
NOISE_2 = ["DEPOLARIZE2", "PAULI_CHANNEL_2", "II_ERROR"]
MEAS_1 = ["M", "MX", "MY", "MR", "MRX", "MRY"]
MEAS_2 = ["MXX", "MYY", "MZZ"]
RESETS = ["R", "RX", "RY"]


def rand_prob(rng, lo=0.0, hi=0.2):
    choice = rng.random()
    if choice < 0.1:
        return 0
    if choice < 0.2:
        return round(rng.uniform(lo, hi), 2)
    return round(rng.uniform(lo, hi), 4)


def fmt_num(x):
    if isinstance(x, float) and x == int(x) and abs(x) < 1e15:
        return str(int(x))
    return repr(x)


def args_str(args):
    if not args:
        return ""
    return "(" + ", ".join(fmt_num(a) for a in args) + ")"


def rand_tag(rng, p=0.15):
    if rng.random() >= p:
        return ""
    return "[" + rng.choice(["a", "tag", "x y", "t1", "q\\Bz", "noise:1", "", "\\r\\n"]) + "]"


def rand_pauli_product(rng, qubits, max_len=3):
    k = rng.randint(1, min(max_len, len(qubits)))
    qs = rng.sample(qubits, k)
    parts = []
    for q in qs:
        inv = "!" if rng.random() < 0.15 else ""
        parts.append(f"{inv}{rng.choice('XYZ')}{q}")
    return "*".join(parts)


class CircuitGen:
    """Generates random (valid, mostly) stim circuits as text."""

    def __init__(self, rng, num_qubits=None, noise=True, feedback=True, meas=True, tags=True,
                 repeat=True, annotations=True, max_ops=12, unitary_only=False, sweep=True,
                 heralded=True, mpp=True, coords=True):
        self.rng = rng
        self.n = num_qubits if num_qubits is not None else rng.randint(1, 6)
        self.noise = noise and not unitary_only
        self.feedback = feedback and not unitary_only
        self.meas = meas and not unitary_only
        self.tags = tags
        self.repeat = repeat
        self.annotations = annotations and not unitary_only
        self.max_ops = max_ops
        self.sweep = sweep and not unitary_only
        self.heralded = heralded
        self.mpp = mpp and not unitary_only
        self.coords = coords
        self.num_meas = 0

    def qubits(self, k):
        k = min(k, self.n)
        return self.rng.sample(range(self.n), k)

    def pairs(self, max_pairs=3):
        if self.n < 2:
            return []
        out = []
        for _ in range(self.rng.randint(1, max_pairs)):
            a, b = self.rng.sample(range(self.n), 2)
            out += [a, b]
        return out

    def ctrl(self, t, c):
        g = self.rng.choice(CTRL_FEEDBACK)
        q = self.rng.randrange(self.n)
        if g in ("XCZ", "YCZ"):
            return f"{g}{t} {q} {c}"
        return f"{g}{t} {c} {q}"

    def tag(self):
        return rand_tag(self.rng) if self.tags else ""

    def line(self):
        rng = self.rng
        kinds = ["u1", "u2"]
        if self.noise:
            kinds += ["n1", "n2", "corr"]
        if self.meas:
            kinds += ["m1", "m2", "reset", "m1", "mpad"]
            if self.mpp:
                kinds += ["mpp", "spp"]
        if self.feedback and self.num_meas:
            kinds += ["fb"]
        if self.sweep:
            kinds += ["sweep"]
        if self.annotations:
            kinds += ["tick", "det", "obs", "shift"]
        if self.coords:
            kinds += ["qc"]
        k = rng.choice(kinds)
        t = self.tag()
        if k == "u1":
            g = rng.choice(UNITARY_1)
            return f"{g}{t} " + " ".join(map(str, self.qubits(rng.randint(1, 3))))
        if k == "u2":
            ps = self.pairs()
            if not ps:
                return f"H{t} 0"
            return f"{rng.choice(UNITARY_2)}{t} " + " ".join(map(str, ps))
        if k == "n1":
            g = rng.choice([x for x in NOISE_1 if self.heralded or "HERALD" not in x])
            qs = " ".join(map(str, self.qubits(rng.randint(1, 3))))
            if g == "PAULI_CHANNEL_1":
                a = [rand_prob(rng, 0, 0.1) for _ in range(3)]
            elif g == "HERALDED_PAULI_CHANNEL_1":
                a = [rand_prob(rng, 0, 0.05) for _ in range(4)]
            elif g == "I_ERROR":
                a = [rand_prob(rng) for _ in range(rng.randint(0, 2))]
            else:
                a = [rand_prob(rng)]
            if "HERALD" in g:
                self.num_meas += len(qs.split())
            return f"{g}{t}{args_str(a)} {qs}"
        if k == "n2":
            ps = self.pairs()
            if not ps:
                return f"X_ERROR{t}(0.1) 0"
            g = rng.choice(NOISE_2)
            if g == "PAULI_CHANNEL_2":
                a = [rand_prob(rng, 0, 0.02) for _ in range(15)]
            elif g == "II_ERROR":
                a = [rand_prob(rng) for _ in range(rng.randint(0, 2))]
            else:
                a = [rand_prob(rng)]
            return f"{g}{t}{args_str(a)} " + " ".join(map(str, ps))
        if k == "corr":
            lines = [f"E{t}({rand_prob(rng)}) {rand_pauli_product(rng, list(range(self.n)))}"]
            for _ in range(rng.randint(0, 2)):
                lines.append(f"ELSE_CORRELATED_ERROR({rand_prob(rng)}) "
                             f"{rand_pauli_product(rng, list(range(self.n)))}")
            return "\n".join(lines)
        if k == "m1":
            g = rng.choice(MEAS_1)
            qs = self.qubits(rng.randint(1, 3))
            self.num_meas += len(qs)
            a = f"({rand_prob(rng, 0, 0.1)})" if self.noise and rng.random() < 0.3 else ""
            return f"{g}{t}{a} " + " ".join(("!" if rng.random() < 0.15 else "") + str(q) for q in qs)
        if k == "m2":
            ps = self.pairs(2)
            if not ps:
                self.num_meas += 1
                return f"M{t} 0"
            self.num_meas += len(ps) // 2
            a = f"({rand_prob(rng, 0, 0.1)})" if self.noise and rng.random() < 0.3 else ""
            return f"{rng.choice(MEAS_2)}{t}{a} " + " ".join(map(str, ps))
        if k == "mpad":
            vals = [rng.randint(0, 1) for _ in range(rng.randint(1, 2))]
            self.num_meas += len(vals)
            return f"MPAD{t} " + " ".join(map(str, vals))
        if k == "mpp":
            prods = [rand_pauli_product(rng, list(range(self.n))) for _ in range(rng.randint(1, 2))]
            self.num_meas += len(prods)
            a = f"({rand_prob(rng, 0, 0.1)})" if self.noise and rng.random() < 0.3 else ""
            return f"MPP{t}{a} " + " ".join(prods)
        if k == "spp":
            prods = [rand_pauli_product(rng, list(range(self.n))) for _ in range(rng.randint(1, 2))]
            return f"{rng.choice(['SPP', 'SPP_DAG'])}{t} " + " ".join(prods)
        if k == "reset":
            return f"{rng.choice(RESETS)}{t} " + " ".join(map(str, self.qubits(rng.randint(1, 3))))
        if k == "fb":
            lb = rng.randint(1, min(self.num_meas, 6))
            return self.ctrl(t, f"rec[-{lb}]")
        if k == "sweep":
            return self.ctrl(t, f"sweep[{rng.randint(0, 3)}]")
        if k == "tick":
            return f"TICK{t}"
        if k == "det":
            if not self.num_meas:
                return f"DETECTOR{t}({rng.randint(0, 3)}, {rng.randint(0, 3)})"
            lbs = rng.sample(range(1, min(self.num_meas, 5) + 1), rng.randint(1, min(2, self.num_meas)))
            c = args_str([rng.randint(-2, 5) for _ in range(rng.randint(0, 3))])
            return f"DETECTOR{t}{c} " + " ".join(f"rec[-{x}]" for x in lbs)
        if k == "obs":
            idx = rng.randint(0, 2)
            if self.num_meas and rng.random() < 0.7:
                return f"OBSERVABLE_INCLUDE{t}({idx}) rec[-{rng.randint(1, min(self.num_meas, 4))}]"
            return f"OBSERVABLE_INCLUDE{t}({idx}) {rand_pauli_product(rng, list(range(self.n))).replace('*', ' ').replace('!', '')}"
        if k == "shift":
            return f"SHIFT_COORDS{t}" + args_str([rng.randint(-1, 2) for _ in range(rng.randint(1, 3))])
        if k == "qc":
            return f"QUBIT_COORDS{t}" + args_str([rng.randint(0, 4) for _ in range(rng.randint(1, 3))]) + f" {rng.randrange(self.n)}"
        raise AssertionError(k)

    def block(self, depth=0, max_ops=None):
        rng = self.rng
        lines = []
        for _ in range(rng.randint(1, max_ops or self.max_ops)):
            if self.repeat and depth < 2 and rng.random() < 0.08:
                reps = rng.randint(1, 4)
                before = self.num_meas
                body = self.block(depth + 1, max_ops=4)
                # Measurements inside repeated bodies count once per iteration.
                self.num_meas = before + (self.num_meas - before) * reps
                lines.append(f"REPEAT{self.tag()} {reps} {{")
                lines += ["    " + x for x in body]
                lines.append("}")
            else:
                lines += self.line().split("\n")
        return lines

    def text(self):
        return "\n".join(self.block())


def random_circuit(rng, **kw):
    return CircuitGen(rng, **kw).text()


def generated_circuit(rng, noisy=True):
    task = rng.choice(["repetition_code:memory", "surface_code:rotated_memory_x",
                       "surface_code:rotated_memory_z", "surface_code:unrotated_memory_x",
                       "surface_code:unrotated_memory_z", "color_code:memory_xyz"])
    d = rng.choice([3, 3, 5]) if not task.startswith("rep") else rng.randint(2, 5)
    r = rng.randint(2, 3)
    kw = {}
    if noisy:
        for k in ["after_clifford_depolarization", "before_round_data_depolarization",
                  "before_measure_flip_probability", "after_reset_flip_probability"]:
            if rng.random() < 0.6:
                kw[k] = rand_prob(rng, 0, 0.05)
    return stim.Circuit.generated(task, distance=d, rounds=r, **kw)


def detector_circuit(rng, max_ops=14, small=False):
    for _ in range(10):
        t = _detector_circuit(rng, max_ops, small)
        try:
            stim.Circuit(t).detector_error_model(allow_gauge_detectors=False, approximate_disjoint_errors=True)
            return t
        except ValueError:
            pass
    return str(generated_circuit(rng))


def _detector_circuit(rng, max_ops, small):
    """A random circuit whose detectors and observables are deterministic (DEM-safe).

    Built by generating a noiseless random circuit, asking python stim for the missing detectors,
    and then sprinkling noise between instructions.
    """
    if rng.random() < 0.3 and not small:
        return str(generated_circuit(rng))
    for _ in range(20):
        g = CircuitGen(rng, num_qubits=rng.randint(1, 5), noise=False, feedback=rng.random() < 0.5,
                       annotations=False, max_ops=max_ops, sweep=False, heralded=False,
                       repeat=rng.random() < 0.5)
        base = stim.Circuit(g.text())
        if base.num_measurements == 0:
            continue
        missing = base.missing_detectors()
        if len(missing) == 0:
            continue
        dets = [inst for inst in missing]
        out = base.copy()
        # turn some detectors into observables
        for i, inst in enumerate(dets):
            if i > 0 and rng.random() < 0.25:
                out.append("OBSERVABLE_INCLUDE", inst.targets_copy(), [rng.randint(0, 1)])
            else:
                coords = [rng.randint(0, 4) for _ in range(rng.randint(0, 2))]
                out.append("DETECTOR", inst.targets_copy(), coords)
        break
    else:
        return str(generated_circuit(rng))
    # Add noise: insert noise lines before random top-level instructions.
    lines = str(out).split("\n")
    noisy = []
    nq = max(out.num_qubits, 1)
    depth = 0
    for line in lines:
        if line.strip().startswith("}"):
            depth -= 1
        if rng.random() < 0.35 and not line.strip().startswith("}"):
            q = rng.randrange(nq)
            choice = rng.random()
            if choice < 0.3:
                noisy.append(f"{rng.choice(['X_ERROR', 'Y_ERROR', 'Z_ERROR', 'DEPOLARIZE1'])}({rand_prob(rng, 0.001, 0.1)}) {q}")
            elif choice < 0.45 and nq > 1:
                a, b = rng.sample(range(nq), 2)
                noisy.append(f"DEPOLARIZE2({rand_prob(rng, 0.001, 0.1)}) {a} {b}")
            elif choice < 0.6:
                noisy.append(f"PAULI_CHANNEL_1({rand_prob(rng, 0, 0.05)}, {rand_prob(rng, 0, 0.05)}, {rand_prob(rng, 0, 0.05)}) {q}")
            elif choice < 0.75:
                noisy.append(f"E({rand_prob(rng, 0.001, 0.1)}) {rand_pauli_product(rng, list(range(nq)))}")
            elif choice < 0.85:
                noisy.append(f"PAULI_CHANNEL_2({', '.join(str(rand_prob(rng, 0, 0.01)) for _ in range(15))}) {q} {(q + 1) % nq}" if nq > 1 else f"Y_ERROR(0.01) {q}")
            else:
                noisy.append(f"X_ERROR[tagged]({rand_prob(rng, 0.001, 0.1)}) {q}")
        noisy.append(line)
        if line.strip().endswith("{"):
            depth += 1
    text = "\n".join(noisy)
    try:
        stim.Circuit(text).detector_error_model(allow_gauge_detectors=False, approximate_disjoint_errors=True)
        return text
    except ValueError:
        # Heralded erasure shifts measurement indices; fall back to the noiseless-annotated version.
        return str(out)


def random_pauli_string(rng, n=None, sign=True):
    n = rng.randint(0, 6) if n is None else n
    s = rng.choice(["+", "-", "+i", "-i"] if sign else ["+", "-"])
    return s + "".join(rng.choice("_XYZ") for _ in range(n))


def random_dem(rng, max_ops=10):
    lines = []
    nd = rng.randint(0, 6)
    for _ in range(rng.randint(1, max_ops)):
        k = rng.random()
        t = rand_tag(rng, 0.1)
        if k < 0.55 and nd:
            parts = []
            for _ in range(rng.randint(1, 2)):
                tg = [f"D{d}" for d in rng.sample(range(nd), rng.randint(1, min(3, nd)))]
                if rng.random() < 0.3:
                    tg.append(f"L{rng.randint(0, 1)}")
                parts.append(" ".join(tg))
            lines.append(f"error{t}({rand_prob(rng, 0.001, 0.3)}) " + " ^ ".join(parts))
        elif k < 0.7:
            lines.append(f"detector{t}" + args_str([rng.randint(0, 3) for _ in range(rng.randint(0, 3))]) + f" D{rng.randint(0, max(nd, 1))}")
        elif k < 0.8:
            lines.append(f"logical_observable{t} L{rng.randint(0, 2)}")
        elif k < 0.9:
            lines.append(f"shift_detectors{t}" + args_str([rng.randint(0, 2) for _ in range(rng.randint(0, 2))]) + f" {rng.randint(0, 3)}")
        elif nd:
            body = [f"    error({rand_prob(rng, 0.001, 0.3)}) D{rng.randrange(nd)}", "    shift_detectors 1"]
            lines += [f"repeat{t} {rng.randint(1, 3)} {{"] + body + ["}"]
    return "\n".join(lines)
