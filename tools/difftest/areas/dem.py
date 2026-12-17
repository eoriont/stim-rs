"""DetectorErrorModel, DemInstruction, DemRepeatBlock, DemTarget, and CompiledDemSampler ops."""
import os
import tempfile

import numpy as np
import stim

import gen
from common import L, b, bitrows, coords, fl, packed


FORMATS = ["01", "b8", "r8", "ptb64", "hits", "dets"]


def opt(s):
    return None if s == "None" else int(s)


def parse_args_list(s):
    return [float(x) for x in s.split()]


def parse_target_tok(tok):
    if tok == "^":
        return stim.target_separator()
    if tok.startswith("D"):
        return stim.target_relative_detector_id(int(tok[1:]))
    if tok.startswith("L"):
        return stim.target_logical_observable_id(int(tok[1:]))
    return int(tok)


def parse_targets(s):
    return [parse_target_tok(tok) for tok in s.split()]


def fmt_target(t):
    try:
        v = str(t.val)
    except Exception:
        v = "ERR"
    return (
        f"{t}:{b(t.is_relative_detector_id())}"
        f"{b(t.is_logical_observable_id())}"
        f"{b(t.is_separator())}:{v}"
    )


def fmt_inst_target(t):
    if isinstance(t, stim.DemTarget):
        return "T:" + fmt_target(t)
    return f"S:{int(t)}"


def fmt_inst(inst):
    return "|".join([
        str(inst),
        inst.type,
        inst.tag,
        fl(inst.args_copy()),
        L(fmt_inst_target(t) for t in inst.targets_copy()),
        L(L(fmt_target(t) for t in g) for g in inst.target_groups()),
    ])


def fmt_repeat(rb):
    return "|".join([
        "REPEAT",
        str(rb.repeat_count),
        rb.type,
        str(rb.body_copy()),
    ])


def fmt_item(item):
    if isinstance(item, stim.DemRepeatBlock):
        return fmt_repeat(item)
    return fmt_inst(item)


def fmt_table(arr, bit_packed):
    arr = np.asarray(arr)
    if bit_packed:
        return f"{arr.shape[0]}x{arr.shape[1]}:{packed(arr)}"
    return f"{arr.shape[0]}x{arr.shape[1]}:{bitrows(arr)}"


def fmt_batch(det, obs, err, bit_packed):
    parts = [
        fmt_table(det, bit_packed),
        fmt_table(obs, bit_packed),
        "None" if err is None else fmt_table(err, bit_packed),
    ]
    return "#".join(parts)


def _counts(t):
    d = stim.DetectorErrorModel(t)
    return f"{len(d)},{d.num_detectors},{d.num_errors},{d.num_observables}"


def _iadd(t, u):
    d = stim.DetectorErrorModel(t)
    d += stim.DetectorErrorModel(u)
    return str(d)


def _imul(t, k):
    d = stim.DetectorErrorModel(t)
    d *= int(k)
    return str(d)


def _copy(t):
    d = stim.DetectorErrorModel(t)
    c = d.copy()
    eq = c == d
    c.clear()
    return f"{b(eq)}|{d}|{c}"


def _clear(t):
    d = stim.DetectorErrorModel(t)
    d.clear()
    return f"{d}|{len(d)}"


def _file_roundtrip(t):
    d = stim.DetectorErrorModel(t)
    with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as td:
        p = os.path.join(td, "m.dem")
        d.to_file(p)
        with open(p, "r", encoding="utf-8") as fh:
            raw = fh.read()
        back = stim.DetectorErrorModel.from_file(p)
        return raw + "#" + str(back)


def _from_file_bad(content, missing):
    with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as td:
        p = os.path.join(td, "bad.dem")
        if missing != "True":
            with open(p, "w", encoding="utf-8") as fh:
                fh.write(content)
        return str(stim.DetectorErrorModel.from_file(p))


def _append_inst(t, inst_text):
    d = stim.DetectorErrorModel(t)
    d.append(stim.DemInstruction(inst_text))
    return str(d)


def _append_repeat(t, k, body):
    d = stim.DetectorErrorModel(t)
    d.append(stim.DemRepeatBlock(int(k), stim.DetectorErrorModel(body)))
    return str(d)


def _append_dem(t, other):
    d = stim.DetectorErrorModel(t)
    d.append(stim.DetectorErrorModel(other))
    return str(d)


def _append_item(t, other, idx):
    d = stim.DetectorErrorModel(t)
    o = stim.DetectorErrorModel(other)
    d.append(o[int(idx)])
    return str(d)


def _append_by_name(t, name, args, targets, tag):
    d = stim.DetectorErrorModel(t)
    d.append(name, parse_args_list(args), parse_targets(targets), tag=tag)
    return str(d)


def _inst_new(type_name, args, targets, tag):
    inst = stim.DemInstruction(type_name, parse_args_list(args), parse_targets(targets), tag=tag)
    return fmt_inst(inst)


def _inst_eq(t1, t2):
    a = stim.DemInstruction(t1)
    b_ = stim.DemInstruction(t2)
    return b(a == b_) + b(a != b_)


def _repeat_new(k, body):
    rb = stim.DemRepeatBlock(int(k), stim.DetectorErrorModel(body))
    return fmt_repeat(rb)


def _repeat_eq(k1, b1, k2, b2):
    r1 = stim.DemRepeatBlock(int(k1), stim.DetectorErrorModel(b1))
    r2 = stim.DemRepeatBlock(int(k2), stim.DetectorErrorModel(b2))
    return b(r1 == r2) + b(r1 != r2)


def _target_det(val):
    k = int(val)
    t1 = stim.DemTarget.relative_detector_id(k)
    t2 = stim.target_relative_detector_id(k)
    return fmt_target(t1) + "|" + fmt_target(t2)


def _target_obs(val):
    k = int(val)
    t1 = stim.DemTarget.logical_observable_id(k)
    t2 = stim.target_logical_observable_id(k)
    return fmt_target(t1) + "|" + fmt_target(t2)


def _target_sep():
    t1 = stim.DemTarget.separator()
    t2 = stim.target_separator()
    return fmt_target(t1) + "|" + fmt_target(t2)


def _target_eq(t1, t2):
    a = stim.DemTarget(t1)
    b_ = stim.DemTarget(t2)
    return b(a == b_) + b(a != b_)


def _sample(t, seed, shots, bit_packed, return_errors):
    d = stim.DetectorErrorModel(t)
    bp = bit_packed == "True"
    re = return_errors == "True"
    s = d.compile_sampler(seed=int(seed))
    det, obs, err = s.sample(int(shots), bit_packed=bp, return_errors=re)
    return fmt_batch(det, obs, err, bp)


def _sample_multi(t, seed, shots1, shots2, bit_packed, return_errors):
    d = stim.DetectorErrorModel(t)
    bp = bit_packed == "True"
    re = return_errors == "True"
    s = d.compile_sampler(seed=int(seed))
    det1, obs1, err1 = s.sample(int(shots1), bit_packed=bp, return_errors=re)
    det2, obs2, err2 = s.sample(int(shots2), bit_packed=bp, return_errors=re)
    return fmt_batch(det1, obs1, err1, bp) + "||" + fmt_batch(det2, obs2, err2, bp)


def _sample_replay(t, seed, shots1, shots2, col_delta, bit_packed, return_errors, packed_replay):
    d = stim.DetectorErrorModel(t)
    bp = bit_packed == "True"
    re = return_errors == "True"
    pr = packed_replay == "True"
    s1 = int(shots1)
    s2 = int(shots2)
    cd = int(col_delta)
    sampler = d.compile_sampler(seed=int(seed))
    _, _, err = sampler.sample(s1, bit_packed=pr, return_errors=True)
    if cd != 0:
        ne = max(0, d.num_errors + cd)
        if pr:
            cols = (ne + 7) // 8
            err = np.zeros((s1, cols), dtype=np.uint8)
        else:
            err = np.zeros((s1, ne), dtype=np.bool_)
    det, obs, err_out = sampler.sample(
        s2, bit_packed=bp, return_errors=re, recorded_errors_to_replay=err
    )
    det_after, obs_after, _ = sampler.sample(5, bit_packed=bp, return_errors=False)
    return fmt_batch(det, obs, err_out, bp) + "||" + fmt_batch(det_after, obs_after, None, bp)


def _sample_write(t, seed, shots, use_det, det_fmt, use_obs, obs_fmt, use_err, err_fmt):
    d = stim.DetectorErrorModel(t)
    s = d.compile_sampler(seed=int(seed))
    with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as td:
        p_det = os.path.join(td, "det") if use_det == "True" else None
        p_obs = os.path.join(td, "obs") if use_obs == "True" else None
        p_err = os.path.join(td, "err") if use_err == "True" else None
        s.sample_write(
            int(shots),
            det_out_file=p_det,
            det_out_format=det_fmt,
            obs_out_file=p_obs,
            obs_out_format=obs_fmt,
            err_out_file=p_err,
            err_out_format=err_fmt,
        )
        out = []
        for p in (p_det, p_obs, p_err):
            if p is None:
                out.append("-")
            else:
                with open(p, "rb") as fh:
                    out.append(fh.read().hex())
        return "|".join(out)


def _sample_write_replay(t, seed, shots, replay_shots, det_fmt, obs_fmt, err_fmt, replay_fmt, missing_rep):
    d = stim.DetectorErrorModel(t)
    with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as td:
        p_rep = os.path.join(td, "rep")
        if missing_rep != "True":
            s1 = d.compile_sampler(seed=int(seed))
            s1.sample_write(
                int(replay_shots),
                det_out_file=None,
                obs_out_file=None,
                err_out_file=p_rep,
                err_out_format=replay_fmt,
            )
        p_det = os.path.join(td, "det")
        p_obs = os.path.join(td, "obs")
        p_err = os.path.join(td, "err")
        s2 = d.compile_sampler(seed=int(seed) + 1)
        s2.sample_write(
            int(shots),
            det_out_file=p_det,
            det_out_format=det_fmt,
            obs_out_file=p_obs,
            obs_out_format=obs_fmt,
            err_out_file=p_err,
            err_out_format=err_fmt,
            replay_err_in_file=p_rep,
            replay_err_in_format=replay_fmt,
        )
        out = []
        for p in (p_det, p_obs, p_err):
            with open(p, "rb") as fh:
                out.append(fh.read().hex())
        return "|".join(out)


def _sample_then_write(t, seed, shots1, shots2, det_fmt, obs_fmt, err_fmt):
    d = stim.DetectorErrorModel(t)
    s = d.compile_sampler(seed=int(seed))
    det1, obs1, err1 = s.sample(int(shots1), bit_packed=True, return_errors=True)
    with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as td:
        p_det = os.path.join(td, "det")
        p_obs = os.path.join(td, "obs")
        p_err = os.path.join(td, "err")
        s.sample_write(
            int(shots2),
            det_out_file=p_det,
            det_out_format=det_fmt,
            obs_out_file=p_obs,
            obs_out_format=obs_fmt,
            err_out_file=p_err,
            err_out_format=err_fmt,
        )
        out = []
        for p in (p_det, p_obs, p_err):
            with open(p, "rb") as fh:
                out.append(fh.read().hex())
        return fmt_batch(det1, obs1, err1, True) + "||" + "|".join(out)


PY = {
    "d.parse": lambda t: str(stim.DetectorErrorModel(t)),
    "d.counts": _counts,
    "d.eq": lambda t, u: b(stim.DetectorErrorModel(t) == stim.DetectorErrorModel(u))
    + b(stim.DetectorErrorModel(t) != stim.DetectorErrorModel(u)),
    "d.approx_equals": lambda t, u, atol: b(
        stim.DetectorErrorModel(t).approx_equals(stim.DetectorErrorModel(u), atol=float(atol))
    ),
    "d.add": lambda t, u: str(stim.DetectorErrorModel(t) + stim.DetectorErrorModel(u)),
    "d.iadd": _iadd,
    "d.mul": lambda t, k: str(stim.DetectorErrorModel(t) * int(k)),
    "d.rmul": lambda t, k: str(int(k) * stim.DetectorErrorModel(t)),
    "d.imul": _imul,
    "d.getitem": lambda t, i: fmt_item(stim.DetectorErrorModel(t)[int(i)]),
    "d.slice": lambda t, a, z, s: str(stim.DetectorErrorModel(t)[opt(a):opt(z):opt(s)]),
    "d.iter": lambda t: L(fmt_item(x) for x in stim.DetectorErrorModel(t)),
    "d.copy": _copy,
    "d.clear": _clear,
    "d.flattened": lambda t: str(stim.DetectorErrorModel(t).flattened()),
    "d.rounded": lambda t, digits: str(stim.DetectorErrorModel(t).rounded(int(digits))),
    "d.without_tags": lambda t: str(stim.DetectorErrorModel(t).without_tags()),
    "d.detector_coords": lambda t, only: coords(
        stim.DetectorErrorModel(t).get_detector_coordinates(
            None if only == "None" else [int(x) for x in only.split()]
        )
    ),
    "d.shortest_graphlike": lambda t, ign: str(
        stim.DetectorErrorModel(t).shortest_graphlike_error(
            ignore_ungraphlike_errors=ign == "True"
        )
    ),
    "d.file_roundtrip": _file_roundtrip,
    "d.from_file_bad": _from_file_bad,
    "d.append_inst": _append_inst,
    "d.append_repeat": _append_repeat,
    "d.append_dem": _append_dem,
    "d.append_item": _append_item,
    "d.append_by_name": _append_by_name,
    "d.inst_parse": lambda t: fmt_inst(stim.DemInstruction(t)),
    "d.inst_new": _inst_new,
    "d.inst_eq": _inst_eq,
    "d.repeat_new": _repeat_new,
    "d.repeat_eq": _repeat_eq,
    "d.target_parse": lambda t: fmt_target(stim.DemTarget(t)),
    "d.target_det": _target_det,
    "d.target_obs": _target_obs,
    "d.target_sep": _target_sep,
    "d.target_eq": _target_eq,
    "d.sample": _sample,
    "d.sample_multi": _sample_multi,
    "d.sample_replay": _sample_replay,
    "d.sample_write": _sample_write,
    "d.sample_write_replay": _sample_write_replay,
    "d.sample_then_write": _sample_then_write,
}


def rich_dem(rng, depth=0, max_ops=10, tag_repeats=True):
    """Generates rich DEMs with tags, nested repeats, separators, coords, shifts, etc."""
    if depth == 0 and rng.random() < 0.08:
        return ""
    lines = []
    nd = rng.randint(0, 8)
    n_ops = rng.randint(1, max_ops)
    for _ in range(n_ops):
        k = rng.random()
        t = gen.rand_tag(rng, 0.25)
        if k < 0.42:
            p_choice = rng.random()
            if p_choice < 0.1:
                p = 0
            elif p_choice < 0.15:
                p = 1
            else:
                p = gen.rand_prob(rng, 0.001, 0.4)
            if nd == 0 or rng.random() < 0.08:
                targets_str = ""
                if rng.random() < 0.5:
                    targets_str = f" L{rng.randint(0, 3)}"
            else:
                parts = []
                for _ in range(rng.randint(1, 3)):
                    tg = [f"D{d}" for d in rng.sample(range(nd), rng.randint(1, min(3, nd)))]
                    if rng.random() < 0.35:
                        tg.append(f"L{rng.randint(0, 3)}")
                    parts.append(" ".join(tg))
                targets_str = " " + " ^ ".join(parts)
            kw = rng.choice(["error", "error", "error", "ERROR"])
            comment = " # c" if rng.random() < 0.08 else ""
            lines.append(f"{kw}{t}({gen.fmt_num(p)}){targets_str}{comment}")
        elif k < 0.58:
            nc = rng.randint(0, 4)
            cs = [
                round(rng.uniform(-5, 5), 2) if rng.random() < 0.4 else rng.randint(-3, 6)
                for _ in range(nc)
            ]
            kw = rng.choice(["detector", "detector", "DETECTOR"])
            lines.append(f"{kw}{t}{gen.args_str(cs)} D{rng.randint(0, max(nd, 1))}")
        elif k < 0.70:
            kw = rng.choice(["logical_observable", "logical_observable", "LOGICAL_OBSERVABLE"])
            lines.append(f"{kw}{t} L{rng.randint(0, 4)}")
        elif k < 0.82:
            nc = rng.randint(0, 3)
            cs = [
                round(rng.uniform(-2, 2), 2) if rng.random() < 0.3 else rng.randint(-2, 4)
                for _ in range(nc)
            ]
            kw = rng.choice(["shift_detectors", "shift_detectors", "SHIFT_DETECTORS"])
            lines.append(f"{kw}{t}{gen.args_str(cs)} {rng.randint(0, 4)}")
        elif depth < 2:
            body_text = rich_dem(rng, depth=depth + 1, max_ops=4, tag_repeats=tag_repeats)
            body_lines = ["    " + ln for ln in body_text.split("\n") if ln]
            reps = rng.randint(1, 4)
            kw = rng.choice(["repeat", "repeat", "REPEAT"])
            rt = t if tag_repeats else ""
            lines += [f"{kw}{rt} {reps} {{"] + body_lines + ["}"]
        else:
            lines.append(f"error{t}({gen.rand_prob(rng, 0.01, 0.3)}) D{rng.randint(0, max(nd, 1))}")
    return "\n".join(lines)


def circuit_dem(rng):
    circ_text = gen.detector_circuit(rng, small=rng.random() < 0.5)
    c = stim.Circuit(circ_text)
    decompose = rng.random() < 0.5
    flatten = rng.random() < 0.4
    try:
        dem = c.detector_error_model(
            decompose_errors=decompose,
            flatten_loops=flatten,
            approximate_disjoint_errors=True,
            ignore_decomposition_failures=True,
        )
        return str(dem)
    except ValueError:
        return gen.random_dem(rng)


def rand_dem(rng, allow_invalid=False):
    k = rng.random()
    if k < 0.35:
        t = gen.random_dem(rng)
    elif k < 0.75:
        t = rich_dem(rng)
    else:
        t = circuit_dem(rng)
    if allow_invalid and rng.random() < 0.18:
        t = mutate_dem(rng, t)
    return t


def mutate_dem(rng, text):
    k = rng.random()
    if k < 0.55:
        bad = rng.choice([
            "error(1.5) D0",
            "error(-0.1) D0",
            "error D0",
            "error(0.1, 0.2) D0",
            "error(0.1) ^ D0",
            "error(0.1) D0 ^",
            "error(0.1) D0 ^ ^ D1",
            "error(0.1) X0",
            "error(0.1) D-1",
            "error(0.1) L4294967296",
            "detector L0",
            "detector D0 D1",
            "detector",
            "logical_observable D0",
            "logical_observable(1) L0",
            "logical_observable L0 L1",
            "logical_observable",
            "shift_detectors D0",
            "shift_detectors 1 2",
            "shift_detectors",
            "shift_detectors -1",
            "repeat 0 {\n    error(0.1) D0\n}",
            "repeat -1 {\n    error(0.1) D0\n}",
            "repeat 2 {\n    error(0.1) D0",
            "}",
            "unknown(0.1) D0",
            "error[unterminated(0.1) D0",
            "error[a]b(0.1) D0",
            "error(nan) D0",
            "error(inf) D0",
        ])
        return (text + "\n" + bad) if text and rng.random() < 0.5 else bad
    if text:
        i = rng.randrange(len(text))
        return text[:i] + rng.choice(["", "(", ")", "[", "]", "{", "}", "^", "D", "L", "!", "\n"]) + text[i + 1:]
    return "bogus"


def rand_inst_text(rng):
    if rng.random() < 0.2:
        return mutate_dem(rng, "")
    k = rng.random()
    tag = gen.rand_tag(rng, 0.2)
    if k < 0.4:
        p = gen.rand_prob(rng, 0.0, 0.5)
        n_t = rng.randint(0, 4)
        toks = []
        for _ in range(n_t):
            if rng.random() < 0.7:
                toks.append(f"D{rng.randint(0, 6)}")
            else:
                toks.append(f"L{rng.randint(0, 3)}")
        if len(toks) >= 2 and rng.random() < 0.4:
            pos = rng.randint(1, len(toks) - 1)
            toks.insert(pos, "^")
        return f"error{tag}({gen.fmt_num(p)})" + (" " + " ".join(toks) if toks else "")
    if k < 0.65:
        cs = [rng.randint(-2, 5) for _ in range(rng.randint(0, 3))]
        return f"detector{tag}{gen.args_str(cs)} D{rng.randint(0, 6)}"
    if k < 0.82:
        return f"logical_observable{tag} L{rng.randint(0, 4)}"
    if k < 0.95:
        cs = [rng.randint(-2, 3) for _ in range(rng.randint(0, 2))]
        return f"shift_detectors{tag}{gen.args_str(cs)} {rng.randint(0, 5)}"
    return rng.choice([
        "repeat 2 {\n error(0.1) D0\n}",
        "error(0.1) D0\nerror(0.2) D1",
        "",
    ])


def rand_inst_parts(rng, allow_empty_targets=True):
    tag = rng.choice(["", "", "t1", "tag with space", "a:b", "x\\By", "a]b", "line1\nline2"])
    if rng.random() < 0.55:
        # Generate valid structured instructions half the time.
        kind = rng.choice(["error", "ERROR", "detector", "DETECTOR", "logical_observable", "shift_detectors"])
        low = kind.lower()
        if low == "error":
            args = gen.fmt_num(rng.choice([0, 0.001, 0.125, 0.5, 1]))
            nt = rng.randint(0 if allow_empty_targets else 1, 3)
            toks = [f"D{rng.randint(0, 5)}" if rng.random() < 0.7 else f"L{rng.randint(0, 2)}" for _ in range(nt)]
            if len(toks) >= 2 and rng.random() < 0.4:
                toks.insert(rng.randint(1, len(toks) - 1), "^")
            return kind, args, " ".join(toks), tag
        if low == "detector":
            args = " ".join(gen.fmt_num(rng.choice([-2.5, 0, 1, 3.25])) for _ in range(rng.randint(0, 3)))
            return kind, args, f"D{rng.randint(0, 6)}", tag
        if low == "logical_observable":
            return kind, "", f"L{rng.randint(0, 4)}", tag
        args = " ".join(gen.fmt_num(rng.choice([-1.5, 0, 1, 2])) for _ in range(rng.randint(0, 2)))
        shift = rng.choice([0, 1, 5, (1 << 62) - 1])
        return kind, args, str(shift), tag
    # Random / invalid combinations (exclude NaN probability for 'error': stim-rs
    # deliberately rejects NaN probabilities as a safety check, while upstream C++
    # DemInstruction::validate only checks p < 0 || p > 1).
    name = rng.choice([
        "error", "detector", "logical_observable", "shift_detectors", "repeat", "bogus",
    ])
    nargs = rng.choice([0, 0, 1, 1, 2, 3])
    arg_pool = [0, 0.0, 0.125, 0.5, 1.0, -0.1, 1.5, 2.5, -3.0, float("inf"), float("-inf")]
    if name != "error":
        arg_pool.append(float("nan"))
    args = " ".join(repr(rng.choice(arg_pool)) for _ in range(nargs))
    ntargs = rng.choice([0, 1, 1, 2, 3] if allow_empty_targets else [1, 1, 2, 3])
    toks = []
    for _ in range(ntargs):
        c = rng.random()
        if c < 0.45:
            toks.append(f"D{rng.randint(0, 6)}")
        elif c < 0.65:
            toks.append(f"L{rng.randint(0, 3)}")
        elif c < 0.75:
            toks.append("^")
        else:
            toks.append(str(rng.randint(0, 5)))
    return name, args, " ".join(toks), tag


def rand_target_str(rng):
    return rng.choice([
        "D0", "D1", "D42", "D4611686018427387903",
        "L0", "L1", "L99", "L4294967295",
        "^",
        "", "D", "L", "d0", "l0", "D-1", "L-1", "D4611686018427387904",
        "L4294967296", "X0", "^^", " D0", "D0 ", "D+1", "0", "foo",
    ])


SHOT_CHOICES = [0, 1, 2, 7, 8, 9, 13, 63, 64, 65, 100, 127, 128, 129, 255, 256, 257, 300]


def rand_sample_dem(rng):
    if rng.random() < 0.3:
        return circuit_dem(rng)
    return rich_dem(rng, max_ops=8)


def cases(rng, n):
    ops = sorted(PY)
    for _ in range(n):
        op = rng.choice(ops)
        if op in ("d.parse", "d.counts", "d.iter", "d.copy", "d.clear",
                  "d.flattened", "d.without_tags", "d.file_roundtrip"):
            yield op, [rand_dem(rng, allow_invalid=True)]
        elif op in ("d.eq", "d.add", "d.iadd"):
            t = rand_dem(rng, allow_invalid=True)
            u = t if rng.random() < 0.3 else rand_dem(rng, allow_invalid=True)
            yield op, [t, u]
        elif op == "d.approx_equals":
            t = rand_dem(rng, allow_invalid=True)
            if rng.random() < 0.6:
                u = t.replace("0.1", "0.1001").replace("0.2", "0.21").replace("0.01", "0.0105")
            else:
                u = rand_dem(rng, allow_invalid=True)
            atol = rng.choice([0, 0.0, 1e-6, 1e-3, 0.01, 0.5, -0.1, float("nan"), float("inf")])
            yield op, [t, u, repr(atol)]
        elif op in ("d.mul", "d.rmul", "d.imul"):
            yield op, [rand_dem(rng, allow_invalid=True), rng.choice([0, 1, 2, 3, 5])]
        elif op == "d.getitem":
            yield op, [rand_dem(rng, allow_invalid=True), rng.randint(-6, 10)]
        elif op == "d.slice":
            r = lambda: "None" if rng.random() < 0.3 else str(rng.randint(-8, 8))  # noqa: E731
            yield op, [rand_dem(rng, allow_invalid=True), r(), r(), r()]
        elif op == "d.rounded":
            yield op, [rand_dem(rng, allow_invalid=True), rng.choice([0, 1, 2, 3, 5, 10, 20, 255])]
        elif op == "d.detector_coords":
            t = rand_dem(rng, allow_invalid=True)
            if rng.random() < 0.4:
                only = "None"
            else:
                only = " ".join(str(rng.randint(0, 6)) for _ in range(rng.randint(0, 4)))
            yield op, [t, only]
        elif op == "d.shortest_graphlike":
            t = circuit_dem(rng) if rng.random() < 0.5 else rand_dem(rng, allow_invalid=True)
            yield op, [t, rng.choice(["True", "False"])]
        elif op == "d.from_file_bad":
            missing = rng.choice(["True", "False"])
            content = rand_dem(rng, allow_invalid=True) if missing == "False" else ""
            yield op, [content, missing]
        elif op == "d.append_inst":
            yield op, [rand_dem(rng, allow_invalid=False), rand_inst_text(rng)]
        elif op == "d.append_repeat":
            yield op, [rand_dem(rng, allow_invalid=False), rng.choice([0, 1, 2, 3, 5]), rich_dem(rng, max_ops=4)]
        elif op == "d.append_dem":
            yield op, [rand_dem(rng, allow_invalid=True), rand_dem(rng, allow_invalid=True)]
        elif op == "d.append_item":
            # Exclude tagged repeat blocks: upstream Python DetectorErrorModel.__getitem__ drops
            # repeat block tags while stim-rs preserves DemRepeatBlock::tag().
            other = rich_dem(rng, max_ops=5, tag_repeats=False)
            yield op, [rand_dem(rng, allow_invalid=False), other, rng.randint(-3, 4)]
        elif op == "d.append_by_name":
            # Exclude empty targets: Python's overloaded append(name, args, targets=()) rejects
            # targets=[] as omitted, whereas Rust's typed append_instruction accepts empty slices.
            name, args, targets, tag = rand_inst_parts(rng, allow_empty_targets=False)
            yield op, [rand_dem(rng, allow_invalid=False), name, args, targets, tag]
        elif op == "d.inst_parse":
            yield op, [rand_inst_text(rng)]
        elif op == "d.inst_new":
            name, args, targets, tag = rand_inst_parts(rng, allow_empty_targets=True)
            yield op, [name, args, targets, tag]
        elif op == "d.inst_eq":
            a = rand_inst_text(rng)
            b_ = a if rng.random() < 0.35 else rand_inst_text(rng)
            yield op, [a, b_]
        elif op == "d.repeat_new":
            yield op, [rng.choice([0, 1, 2, 5, 100]), rich_dem(rng, max_ops=4)]
        elif op == "d.repeat_eq":
            k1 = rng.choice([0, 1, 2, 5])
            b1 = rich_dem(rng, max_ops=4)
            k2 = k1 if rng.random() < 0.5 else rng.choice([0, 1, 2, 5])
            b2 = b1 if rng.random() < 0.5 else rich_dem(rng, max_ops=4)
            yield op, [k1, b1, k2, b2]
        elif op == "d.target_parse":
            yield op, [rand_target_str(rng)]
        elif op == "d.target_det":
            yield op, [rng.choice([0, 1, 7, 1000, (1 << 32), (1 << 62) - 1, (1 << 62), (1 << 63)])]
        elif op == "d.target_obs":
            yield op, [rng.choice([0, 1, 7, 1000, 0xFFFF_FFFF, 0x1_0000_0000, (1 << 62)])]
        elif op == "d.target_sep":
            yield op, []
        elif op == "d.target_eq":
            t1 = rand_target_str(rng)
            t2 = t1 if rng.random() < 0.35 else rand_target_str(rng)
            yield op, [t1, t2]
        elif op == "d.sample":
            shots = rng.choice(SHOT_CHOICES + [1025])
            yield op, [
                rand_sample_dem(rng),
                rng.randint(0, 10**9),
                shots,
                rng.choice(["True", "False"]),
                rng.choice(["True", "False"]),
            ]
        elif op == "d.sample_multi":
            yield op, [
                rand_sample_dem(rng),
                rng.randint(0, 10**9),
                rng.choice(SHOT_CHOICES),
                rng.choice(SHOT_CHOICES),
                rng.choice(["True", "False"]),
                rng.choice(["True", "False"]),
            ]
        elif op == "d.sample_replay":
            s1 = rng.choice([0, 1, 7, 13, 64, 129, 257])
            s2 = s1 if rng.random() < 0.75 else rng.choice([0, 1, 5, 65])
            pr = rng.choice(["True", "False"])
            if rng.random() < 0.8:
                col_delta = 0
            elif pr == "True":
                col_delta = 8
            else:
                col_delta = rng.choice([-1, 1, 8])
            yield op, [
                rand_sample_dem(rng),
                rng.randint(0, 10**9),
                s1,
                s2,
                col_delta,
                rng.choice(["True", "False"]),
                rng.choice(["True", "False"]),
                pr,
            ]
        elif op == "d.sample_write":
            fmts = FORMATS + ["badfmt"]
            det_fmt = rng.choice(FORMATS if rng.random() < 0.92 else fmts)
            obs_fmt = rng.choice(FORMATS if rng.random() < 0.92 else fmts)
            err_fmt = rng.choice(FORMATS if rng.random() < 0.92 else fmts)
            yield op, [
                rand_sample_dem(rng),
                rng.randint(0, 10**9),
                rng.choice(SHOT_CHOICES + [1025]),
                rng.choice(["True", "True", "False"]),
                det_fmt,
                rng.choice(["True", "True", "False"]),
                obs_fmt,
                rng.choice(["True", "False"]),
                err_fmt,
            ]
        elif op == "d.sample_write_replay":
            shots = rng.choice([0, 1, 7, 8, 64, 65, 128, 129, 257, 1025])
            rep_shots = shots if rng.random() < 0.8 else max(0, shots - rng.randint(1, 5))
            missing_rep = "True" if rng.random() < 0.1 else "False"
            rep_fmt = rng.choice(FORMATS if rng.random() < 0.95 else FORMATS + ["badfmt"])
            yield op, [
                rand_sample_dem(rng),
                rng.randint(0, 10**9),
                shots,
                rep_shots,
                rng.choice(FORMATS),
                rng.choice(FORMATS),
                rng.choice(FORMATS),
                rep_fmt,
                missing_rep,
            ]
        elif op == "d.sample_then_write":
            yield op, [
                rand_sample_dem(rng),
                rng.randint(0, 10**9),
                rng.choice([1, 7, 64, 129, 257]),
                rng.choice([0, 1, 13, 128, 200, 300]),
                rng.choice(FORMATS),
                rng.choice(FORMATS),
                rng.choice(FORMATS),
            ]
        else:
            raise AssertionError(op)
