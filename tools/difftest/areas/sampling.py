"""Sampling, m2d conversion, shot data file I/O, and CLI main differential tests."""
import ctypes
import os
import sys
import tempfile

import numpy as np
import stim

import gen
from common import b, bitrows, bits, no_coord_ub, packed

FORMATS = ["01", "b8", "r8", "ptb64", "hits", "dets"]
SHOT_COUNTS = [0, 1, 2, 3, 5, 7, 8, 9, 13, 15, 16, 17, 31, 32, 33, 63, 64, 65, 127, 128, 129, 255, 256, 257, 311]
SMALL_SHOTS = [0, 1, 2, 3, 7, 8, 9, 15, 16, 17, 33, 63, 64, 65, 127, 128, 129]

_LIBC = ctypes.CDLL(None)


def _tmpdir():
    return tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR"))


def _fmt_arr(arr, bit_packed):
    arr = np.asarray(arr)
    if bit_packed:
        return f"{arr.shape[0]}x{arr.shape[1]}:" + packed(arr)
    return f"{arr.shape[0]}x{arr.shape[1]}:" + bitrows(arr)


def _unpack_hex(num_rows, num_cols, hex_str):
    raw = bytes.fromhex(hex_str)
    stride = (num_cols + 7) // 8
    if num_rows == 0 or num_cols == 0:
        return np.zeros((num_rows, num_cols), dtype=np.bool_)
    arr = np.frombuffer(raw, dtype=np.uint8).reshape((num_rows, stride))
    unpacked = np.unpackbits(arr, axis=1, bitorder="little")[:, :num_cols]
    return unpacked.astype(np.bool_)


def _packed_hex_arr(num_rows, num_cols, hex_str):
    raw = bytes.fromhex(hex_str)
    stride = (num_cols + 7) // 8
    if num_rows == 0 or stride == 0:
        return np.zeros((num_rows, stride), dtype=np.uint8)
    return np.frombuffer(raw, dtype=np.uint8).reshape((num_rows, stride)).copy()


def _ms_build(circ_text, skip_ref_s, seed_s, ref_mode, ref_data):
    c = stim.Circuit(circ_text)
    skip_ref = skip_ref_s == "True"
    seed = None if seed_s == "None" else int(seed_s)
    if ref_mode == "none":
        ref = None
    elif ref_mode == "bits":
        ref = np.array([ch == "1" for ch in ref_data], dtype=np.bool_)
    elif ref_mode == "packed":
        ref = np.frombuffer(bytes.fromhex(ref_data), dtype=np.uint8).copy()
    else:
        raise AssertionError(ref_mode)
    return c.compile_sampler(skip_reference_sample=skip_ref, seed=seed, reference_sample=ref)


def _ms_sample(circ_text, skip_ref_s, seed_s, ref_mode, ref_data, shots_s, bit_packed_s):
    s = _ms_build(circ_text, skip_ref_s, seed_s, ref_mode, ref_data)
    bp = bit_packed_s == "True"
    arr = s.sample(int(shots_s), bit_packed=bp)
    return _fmt_arr(arr, bp)


def _ms_sample_bp(circ_text, skip_ref_s, seed_s, shots_s):
    c = stim.Circuit(circ_text)
    s = c.compile_sampler(skip_reference_sample=skip_ref_s == "True", seed=int(seed_s))
    arr = s.sample_bit_packed(int(shots_s))
    return _fmt_arr(arr, True)


def _ms_multi(circ_text, skip_ref_s, seed_s, shots1_s, shots2_s):
    c = stim.Circuit(circ_text)
    s = c.compile_sampler(skip_reference_sample=skip_ref_s == "True", seed=int(seed_s))
    a = s.sample(int(shots1_s), bit_packed=True)
    b_arr = s.sample(int(shots2_s), bit_packed=False)
    return _fmt_arr(a, True) + "#" + _fmt_arr(b_arr, False)


def _ms_write(circ_text, skip_ref_s, seed_s, shots_s, fmt, bad_path_s):
    c = stim.Circuit(circ_text)
    s = c.compile_sampler(skip_reference_sample=skip_ref_s == "True", seed=int(seed_s))
    with _tmpdir() as d:
        p = os.path.join(d, "no_such_dir", "out.dat") if bad_path_s == "True" else os.path.join(d, "out.dat")
        s.sample_write(int(shots_s), filepath=p, format=fmt)
        return open(p, "rb").read().hex()


def _legacy_sampler(circ_text, skip_ref_s, seed_s, shots_s, bit_packed_s):
    c = stim.Circuit(circ_text)
    s = c.compile_sampler(skip_reference_sample=skip_ref_s == "True", seed=int(seed_s))
    bp = bit_packed_s == "True"
    arr = s.sample(int(shots_s), bit_packed=bp)
    return _fmt_arr(arr, bp)


def _ds_sample(circ_text, seed_s, shots_s, prepend_s, append_s, separate_s, bp_s, trans_s):
    c = stim.Circuit(circ_text)
    s = c.compile_detector_sampler(seed=None if seed_s == "None" else int(seed_s))
    sep = separate_s == "True"
    bp = bp_s == "True"
    res = s.sample(
        int(shots_s),
        prepend_observables=prepend_s == "True",
        append_observables=append_s == "True",
        separate_observables=sep,
        bit_packed=bp,
        transposed=trans_s == "True",
    )
    if sep:
        dets, obs = res
        return _fmt_arr(dets, bp) + "#" + _fmt_arr(obs, bp)
    return _fmt_arr(res, bp)


def _ds_sample_into(circ_text, seed_s, shots_s, prepend_s, append_s, trans_s, with_obs_s, bad_shape):
    c = stim.Circuit(circ_text)
    s = c.compile_detector_sampler(seed=int(seed_s))
    shots = int(shots_s)
    prep = prepend_s == "True"
    app = append_s == "True"
    trans = trans_s == "True"
    with_obs = with_obs_s == "True"
    nd = c.num_detectors + (c.num_observables if prep else 0) + (c.num_observables if app else 0)
    no = c.num_observables
    det_rows, det_cols = (nd, shots) if trans else (shots, nd)
    obs_rows, obs_cols = (no, shots) if trans else (shots, no)
    if bad_shape == "det_rows":
        det_rows += 1
    elif bad_shape == "det_cols":
        det_cols += 8
    elif bad_shape == "obs_rows":
        obs_rows += 1
    elif bad_shape == "obs_cols":
        obs_cols += 8
    dets_arr = np.full((det_rows, (det_cols + 7) // 8), 0xFF, dtype=np.uint8)
    obs_arr = np.full((obs_rows, (obs_cols + 7) // 8), 0xFF, dtype=np.uint8) if with_obs else None
    s.sample(
        shots,
        prepend_observables=prep,
        append_observables=app,
        separate_observables=False,
        bit_packed=True,
        transposed=trans,
        dets_out=dets_arr,
        obs_out=obs_arr,
    )
    out = _fmt_arr(dets_arr, True)
    if with_obs:
        out += "#" + _fmt_arr(obs_arr, True)
    return out


def _ds_sample_bp(circ_text, seed_s, shots_s, prepend_s, append_s):
    c = stim.Circuit(circ_text)
    s = c.compile_detector_sampler(seed=int(seed_s))
    arr = s.sample_bit_packed(
        int(shots_s),
        prepend_observables=prepend_s == "True",
        append_observables=append_s == "True",
    )
    return _fmt_arr(arr, True)


def _ds_multi(circ_text, seed_s, shots1_s, shots2_s):
    c = stim.Circuit(circ_text)
    s = c.compile_detector_sampler(seed=int(seed_s))
    d1, o1 = s.sample(int(shots1_s), separate_observables=True, bit_packed=True)
    d2 = s.sample(int(shots2_s), append_observables=True, bit_packed=False, transposed=True)
    return _fmt_arr(d1, True) + "#" + _fmt_arr(o1, True) + "#" + _fmt_arr(d2, False)


def _ds_write(circ_text, seed_s, shots_s, fmt, prepend_s, append_s, with_obs_s, obs_fmt, bad_path_s):
    c = stim.Circuit(circ_text)
    s = c.compile_detector_sampler(seed=int(seed_s))
    with_obs = with_obs_s == "True"
    with _tmpdir() as d:
        p = os.path.join(d, "no_such_dir", "det.dat") if bad_path_s == "True" else os.path.join(d, "det.dat")
        op = os.path.join(d, "obs.dat") if with_obs else None
        s.sample_write(
            int(shots_s),
            filepath=p,
            format=fmt,
            prepend_observables=prepend_s == "True",
            append_observables=append_s == "True",
            obs_out_filepath=op,
            obs_out_format=obs_fmt,
        )
        out = open(p, "rb").read().hex()
        if with_obs:
            out += "#" + open(op, "rb").read().hex()
        return out


def _m2d_convert(circ_text, skip_ref_s, num_shots_s, meas_cols_s, meas_hex,
                 has_sweep_s, sweep_shots_s, sweep_cols_s, sweep_hex,
                 sep_obs_s, app_obs_s, in_packed_s, out_packed_s):
    c = stim.Circuit(circ_text)
    conv = c.compile_m2d_converter(skip_reference_sample=skip_ref_s == "True")
    num_shots = int(num_shots_s)
    meas_cols = int(meas_cols_s)
    in_packed = in_packed_s == "True"
    out_packed = out_packed_s == "True"
    sep = sep_obs_s == "True"
    app = app_obs_s == "True"
    meas = _packed_hex_arr(num_shots, meas_cols, meas_hex) if in_packed else _unpack_hex(num_shots, meas_cols, meas_hex)
    if has_sweep_s == "True":
        sw_shots = int(sweep_shots_s)
        sw_cols = int(sweep_cols_s)
        sweep = _packed_hex_arr(sw_shots, sw_cols, sweep_hex) if in_packed else _unpack_hex(sw_shots, sw_cols, sweep_hex)
    else:
        sweep = None
    res = conv.convert(
        measurements=meas,
        sweep_bits=sweep,
        separate_observables=sep,
        append_observables=app,
        bit_packed=out_packed,
    )
    if sep:
        dets, obs = res
        return _fmt_arr(dets, out_packed) + "#" + _fmt_arr(obs, out_packed)
    return _fmt_arr(res, out_packed)


def _m2d_convert_file(circ_text, skip_ref_s, meas_fmt, meas_hex,
                      has_sweep_s, sweep_fmt, sweep_hex,
                      det_fmt, app_obs_s, has_obs_s, obs_fmt, missing_in_s):
    c = stim.Circuit(circ_text)
    conv = c.compile_m2d_converter(skip_reference_sample=skip_ref_s == "True")
    has_sweep = has_sweep_s == "True"
    has_obs = has_obs_s == "True"
    with _tmpdir() as d:
        mp = os.path.join(d, "missing.in") if missing_in_s == "True" else os.path.join(d, "meas.in")
        if missing_in_s != "True":
            with open(mp, "wb") as fh:
                fh.write(bytes.fromhex(meas_hex))
        sp = None
        if has_sweep:
            sp = os.path.join(d, "sweep.in")
            with open(sp, "wb") as fh:
                fh.write(bytes.fromhex(sweep_hex))
        dp = os.path.join(d, "dets.out")
        op = os.path.join(d, "obs.out") if has_obs else None
        conv.convert_file(
            measurements_filepath=mp,
            measurements_format=meas_fmt,
            sweep_bits_filepath=sp,
            sweep_bits_format=sweep_fmt,
            detection_events_filepath=dp,
            detection_events_format=det_fmt,
            append_observables=app_obs_s == "True",
            obs_out_filepath=op,
            obs_out_format=obs_fmt,
        )
        out = open(dp, "rb").read().hex()
        if has_obs:
            out += "#" + open(op, "rb").read().hex()
        return out


def _io_read(fmt, raw_hex, nm_s, nd_s, no_s, sep_obs_s, bp_s, missing_s):
    nm, nd, no = int(nm_s), int(nd_s), int(no_s)
    sep = sep_obs_s == "True"
    bp = bp_s == "True"
    with _tmpdir() as d:
        p = os.path.join(d, "missing.dat") if missing_s == "True" else os.path.join(d, "in.dat")
        if missing_s != "True":
            with open(p, "wb") as fh:
                fh.write(bytes.fromhex(raw_hex))
        res = stim.read_shot_data_file(
            path=p,
            format=fmt,
            num_measurements=nm,
            num_detectors=nd,
            num_observables=no,
            separate_observables=sep,
            bit_packed=bp,
        )
        if sep:
            dets, obs = res
            return _fmt_arr(dets, bp) + "#" + _fmt_arr(obs, bp)
        return _fmt_arr(res, bp)


def _io_write(fmt, num_shots_s, cols_s, data_hex, nm_s, nd_s, no_s, in_packed_s):
    num_shots, cols = int(num_shots_s), int(cols_s)
    nm, nd, no = int(nm_s), int(nd_s), int(no_s)
    arr = _packed_hex_arr(num_shots, cols, data_hex) if in_packed_s == "True" else _unpack_hex(num_shots, cols, data_hex)
    with _tmpdir() as d:
        p = os.path.join(d, "out.dat")
        stim.write_shot_data_file(
            data=arr,
            path=p,
            format=fmt,
            num_measurements=nm,
            num_detectors=nd,
            num_observables=no,
        )
        return open(p, "rb").read().hex()


def _cli(argv_enc, files_in_enc, out_files_enc, stdin_hex, check_stdout_s):
    argv_tmpl = [] if argv_enc == "<EMPTY>" else argv_enc.split("\n")
    if argv_tmpl and argv_tmpl[0] in ("explain_errors", "diagram"):
        for line in files_in_enc.split("\n"):
            name, _, h = line.partition("=")
            if name.endswith(".stim"):
                try:
                    no_coord_ub(bytes.fromhex(h).decode())
                except ValueError:
                    pass  # Not a valid circuit; both sides should report that.
    out_files = [x for x in out_files_enc.split(",") if x]
    check_stdout = check_stdout_s == "1"
    with _tmpdir() as d:
        if files_in_enc:
            for line in files_in_enc.split("\n"):
                name, _, h = line.partition("=")
                with open(os.path.join(d, name), "wb") as fh:
                    fh.write(bytes.fromhex(h))
        argv = [tok.replace("{D}", d) for tok in argv_tmpl]
        in_path = os.path.join(d, "__stdin")
        out_path = os.path.join(d, "__stdout")
        err_path = os.path.join(d, "__stderr")
        status_path = os.path.join(d, "__status")
        if stdin_hex != "NONE":
            with open(in_path, "wb") as fh:
                fh.write(bytes.fromhex(stdin_hex))
        sys.stdout.flush()
        sys.stderr.flush()
        _LIBC.fflush(None)
        pid = os.fork()
        if pid == 0:
            try:
                if stdin_hex != "NONE":
                    fd_in = os.open(in_path, os.O_RDONLY)
                else:
                    fd_in = os.open("/dev/null", os.O_RDONLY)
                fd_out = os.open(out_path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
                fd_err = os.open(err_path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
                os.dup2(fd_in, 0)
                os.dup2(fd_out, 1)
                os.dup2(fd_err, 2)
                os.close(fd_in)
                os.close(fd_out)
                os.close(fd_err)
                rc = stim.main(command_line_args=argv)
                sys.stdout.flush()
                sys.stderr.flush()
                _LIBC.fflush(None)
                with open(status_path, "w") as sf:
                    sf.write(f"OK\n{rc}")
            except Exception as ex:  # noqa: BLE001
                with open(status_path, "w") as sf:
                    sf.write(f"ERR\n{type(ex).__name__}: {ex}")
            finally:
                os._exit(0)
        _, wstatus = os.waitpid(pid, 0)
        if not os.WIFEXITED(wstatus) or os.WEXITSTATUS(wstatus) != 0:
            raise RuntimeError(f"cli child terminated abnormally: {wstatus}")
        status_txt = open(status_path).read()
        kind, _, rest = status_txt.partition("\n")
        if kind == "ERR":
            raise ValueError(rest)
        rc = int(rest.strip())
        stdout_hex = open(out_path, "rb").read().hex() if check_stdout else ""
        parts = []
        for name in out_files:
            p = os.path.join(d, name)
            if os.path.exists(p):
                parts.append(name + ":" + open(p, "rb").read().hex())
            else:
                parts.append(name + ":MISSING")
        return f"{rc}|{stdout_hex}|" + ",".join(parts)


PY = {
    "sp.ms.sample": _ms_sample,
    "sp.ms.sample_bit_packed": _ms_sample_bp,
    "sp.ms.multi_sample": _ms_multi,
    "sp.ms.sample_write": _ms_write,
    "sp.legacy_sampler": _legacy_sampler,
    "sp.ds.sample": _ds_sample,
    "sp.ds.sample_into": _ds_sample_into,
    "sp.ds.sample_bit_packed": _ds_sample_bp,
    "sp.ds.multi_sample": _ds_multi,
    "sp.ds.sample_write": _ds_write,
    "sp.m2d.convert": _m2d_convert,
    "sp.m2d.convert_file": _m2d_convert_file,
    "sp.io.read": _io_read,
    "sp.io.write": _io_write,
    "sp.cli": _cli,
}


# ---- Input generators ----


def _rand_packed_hex(rng, rows, cols, dirty_tail=False):
    stride = (cols + 7) // 8
    total = rows * stride
    if total == 0:
        return ""
    raw = bytearray(rng.getrandbits(8) for _ in range(total))
    rem = cols & 7
    if rem and not dirty_tail:
        mask = (1 << rem) - 1
        for r in range(rows):
            raw[(r + 1) * stride - 1] &= mask
    return bytes(raw).hex()


def _rand_sampling_circuit(rng, need_detectors=False, allow_sweep=True):
    k = rng.random()
    if need_detectors:
        if k < 0.35:
            return str(gen.generated_circuit(rng))
        if k < 0.72:
            return gen.detector_circuit(rng)
        if k < 0.82:
            # Arbitrary circuit (may have gauge detectors, 0 dets + >0 obs, or 0 obs + >0 dets)
            r3 = rng.random()
            if r3 < 0.4:
                return gen.random_circuit(rng, annotations=True, sweep=allow_sweep, max_ops=8)
            if r3 < 0.7:
                return "R 0 1\nX_ERROR(0.2) 0 1\nM 0 1\nOBSERVABLE_INCLUDE(0) rec[-1]\nOBSERVABLE_INCLUDE(1) rec[-2]"
            return "DETECTOR(1, 2)\nDETECTOR(3, 4)\nOBSERVABLE_INCLUDE(0)"
        if k < 0.9:
            # Circuit with zero detectors/observables or many detectors/observables (>64)
            r2 = rng.random()
            if r2 < 0.35:
                return gen.random_circuit(rng, annotations=False, sweep=allow_sweep, max_ops=6)
            if r2 < 0.7:
                return (
                    f"REPEAT {rng.choice([65, 70, 130])} {{\n"
                    "    R 0\n    X_ERROR(0.1) 0\n    M 0\n    DETECTOR rec[-1]\n}\n"
                    f"OBSERVABLE_INCLUDE({rng.choice([0, 7, 65])}) rec[-1]"
                )
            return (
                "R 0 1\nX_ERROR(0.15) 0 1\nM 0 1\n"
                "DETECTOR rec[-1]\nDETECTOR rec[-2]\n"
                "OBSERVABLE_INCLUDE(0) rec[-1]\n"
                "OBSERVABLE_INCLUDE(65) rec[-2]\n"
                "OBSERVABLE_INCLUDE(70) rec[-1] rec[-2]"
            )
        if allow_sweep:
            return _sweep_detector_circuit(rng)
        return gen.detector_circuit(rng)
    if k < 0.25:
        return str(gen.generated_circuit(rng))
    if k < 0.5:
        return gen.detector_circuit(rng)
    if k < 0.6:
        # Zero measurements or >64 measurements
        if rng.random() < 0.4:
            return gen.random_circuit(rng, meas=False, annotations=False, heralded=False, max_ops=5)
        return f"REPEAT {rng.choice([65, 70, 130])} {{\n    H 0\n    M(0.2) 0\n}}"
    if k < 0.75 and allow_sweep:
        return _sweep_detector_circuit(rng)
    return gen.random_circuit(rng, sweep=allow_sweep)


def _sweep_detector_circuit(rng):
    n = rng.randint(2, 4)
    ns = rng.choice([1, 2, 3, 4, 9, 67])
    lines = ["R " + " ".join(str(i) for i in range(n))]
    # Ensure sweep[ns-1] is referenced so num_sweep_bits == ns.
    lines.append(f"CX sweep[{ns - 1}] 0")
    for _ in range(rng.randint(1, 5)):
        s = rng.randrange(ns)
        q = rng.randrange(n)
        g = rng.choice(["CX", "CY", "CZ"])
        lines.append(f"{g} sweep[{s}] {q}")
    if rng.random() < 0.7:
        lines.append(f"DEPOLARIZE1({gen.rand_prob(rng, 0.01, 0.15)}) " + " ".join(str(i) for i in range(n)))
    lines.append("M " + " ".join(str(i) for i in range(n)))
    if rng.random() < 0.5:
        # Feedback from measurement
        lines.append(f"CX rec[-1] 0")
        lines.append("M 0")
        lines.append("DETECTOR rec[-1] rec[-2]")
    else:
        for i in range(1, n + 1):
            lines.append(f"DETECTOR rec[-{i}]")
    lines.append("OBSERVABLE_INCLUDE(0) rec[-1]")
    if rng.random() < 0.4:
        lines.append("OBSERVABLE_INCLUDE(2) rec[-2]")
    return "\n".join(lines)


def _deterministic_repl_circuit(rng):
    n = rng.randint(1, 5)
    lines = []
    for _ in range(rng.randint(2, 8)):
        k = rng.random()
        if k < 0.3:
            lines.append("X " + " ".join(str(q) for q in rng.sample(range(n), rng.randint(1, n))))
        elif k < 0.5 and n >= 2:
            a, bq = rng.sample(range(n), 2)
            lines.append(f"CX {a} {bq}")
        elif k < 0.7:
            lines.append("M " + " ".join(str(q) for q in rng.sample(range(n), rng.randint(1, n))))
        elif k < 0.85:
            lines.append("MR " + " ".join(str(q) for q in rng.sample(range(n), rng.randint(1, n))))
        else:
            lines.append("R " + " ".join(str(q) for q in rng.sample(range(n), rng.randint(1, n))))
    lines.append("M " + " ".join(str(i) for i in range(n)))
    return "\n".join(lines) + "\n"


def _write_shot_bytes(arr, fmt, nm=0, nd=0, no=0):
    with _tmpdir() as d:
        p = os.path.join(d, "tmp.dat")
        stim.write_shot_data_file(
            data=arr, path=p, format=fmt,
            num_measurements=nm, num_detectors=nd, num_observables=no,
        )
        return open(p, "rb").read()


def _corrupt_shot_bytes(rng, fmt, data):
    choice = rng.random()
    if fmt == "01":
        return rng.choice([b"012\n", b"01\n0\n", b"01010101010101010101010\n", b"abc\n", b"01\r\n", data[:-1] if data else b"x"])
    if fmt == "b8":
        return data[:-1] if len(data) > 0 else b"\xff"
    if fmt == "ptb64":
        return data[:-1] if len(data) > 0 else b"\x01\x02\x03"
    if fmt == "r8":
        return rng.choice([b"\xff\xff\xff", b"\xfe", data + b"\x05" if data else b"\xfe"])
    if fmt == "hits":
        return rng.choice([b"99999\n", b"-1\n", b"a,b\n", b"0,,1\n", b"0,1,999\n"])
    if fmt == "dets":
        return rng.choice([b"D0\n", b"shot D99999\n", b"shot L99999\n", b"shot X0\n", b"bad\n", b"shot M99999\n"])
    return b"bad" if choice < 0.5 else data + b"!"


def _gen_cli_case(rng):
    cmd = rng.choice([
        "sample", "detect", "m2d", "analyze_errors", "gen",
        "convert", "diagram", "explain_errors", "sample_dem",
        "repl", "help", "invalid",
    ])
    seed = rng.randint(0, 2**62)
    if cmd == "sample":
        c_text = _rand_sampling_circuit(rng, need_detectors=False, allow_sweep=False)
        shots = rng.choice([1025, 1088]) if rng.random() < 0.08 else rng.choice(SMALL_SHOTS)
        fmt = rng.choice(FORMATS + (["badfmt"] if rng.random() < 0.08 else []))
        argv = ["sample", "--in", "{D}/c.stim", "--out", "{D}/out", f"--shots={shots}", f"--seed={seed}", f"--out_format={fmt}"]
        if rng.random() < 0.35:
            argv.append("--skip_reference_sample")
        if rng.random() < 0.2:
            argv.append("--skip_loop_folding")
        return ["\n".join(argv), "c.stim=" + c_text.encode().hex(), "out", "NONE", "0"]

    if cmd == "detect":
        c_text = _rand_sampling_circuit(rng, need_detectors=True, allow_sweep=False)
        shots = rng.choice([1025, 1088]) if rng.random() < 0.08 else rng.choice(SMALL_SHOTS)
        fmt = rng.choice(FORMATS)
        argv = ["detect", "--in", "{D}/c.stim", "--out", "{D}/out", f"--shots={shots}", f"--seed={seed}", f"--out_format={fmt}"]
        out_files = ["out"]
        mode = rng.choice(["none", "append", "prepend", "obs_out", "invalid_combo"])
        if mode == "append":
            argv.append("--append_observables")
        elif mode == "prepend":
            argv.append("--prepend_observables")
        elif mode == "obs_out":
            ofmt = rng.choice(FORMATS)
            argv += ["--obs_out", "{D}/obs", f"--obs_out_format={ofmt}"]
            out_files.append("obs")
        elif mode == "invalid_combo":
            argv += ["--append_observables", "--obs_out", "{D}/obs"]
            out_files.append("obs")
        return ["\n".join(argv), "c.stim=" + c_text.encode().hex(), ",".join(out_files), "NONE", "0"]

    if cmd == "m2d":
        c_text = _rand_sampling_circuit(rng, need_detectors=True, allow_sweep=True)
        c = stim.Circuit(c_text)
        mfmt = rng.choice(FORMATS)
        dfmt = rng.choice(FORMATS)
        sfmt = rng.choice(FORMATS)
        has_sw = c.num_sweep_bits > 0 and rng.random() < 0.6
        if mfmt == "ptb64" or (has_sw and sfmt == "ptb64"):
            shots = rng.choice([0, 64, 128])
        else:
            shots = rng.choice([0, 1, 2, 7, 8, 9, 17, 64, 65])
        if rng.random() < 0.5:
            meas = c.compile_sampler(seed=rng.randint(0, 10000)).sample(shots)
        else:
            meas = _unpack_hex(shots, c.num_measurements, _rand_packed_hex(rng, shots, c.num_measurements))
        m_bytes = _write_shot_bytes(meas, mfmt, nm=c.num_measurements)
        files_in = ["c.stim=" + c_text.encode().hex(), "m.in=" + m_bytes.hex()]
        argv = ["m2d", "--circuit", "{D}/c.stim", "--in", "{D}/m.in", f"--in_format={mfmt}",
                "--out", "{D}/d.out", f"--out_format={dfmt}"]
        out_files = ["d.out"]
        if rng.random() < 0.3:
            argv.append("--skip_reference_sample")
        if rng.random() < 0.35:
            argv.append("--append_observables")
        if rng.random() < 0.25:
            argv.append("--ran_without_feedback")
        if has_sw:
            sw = _unpack_hex(shots, c.num_sweep_bits, _rand_packed_hex(rng, shots, c.num_sweep_bits))
            sw_bytes = _write_shot_bytes(sw, sfmt, nm=c.num_sweep_bits)
            files_in.append("sw.in=" + sw_bytes.hex())
            argv += ["--sweep", "{D}/sw.in", f"--sweep_format={sfmt}"]
        if rng.random() < 0.35:
            ofmt = rng.choice(FORMATS)
            argv += ["--obs_out", "{D}/obs.out", f"--obs_out_format={ofmt}"]
            out_files.append("obs.out")
        return ["\n".join(argv), "\n".join(files_in), ",".join(out_files), "NONE", "0"]

    if cmd == "analyze_errors":
        c_text = gen.detector_circuit(rng) if rng.random() < 0.85 else gen.random_circuit(rng)
        argv = ["analyze_errors", "--in", "{D}/c.stim", "--out", "{D}/out.dem"]
        if rng.random() < 0.4:
            argv.append("--decompose_errors")
        if rng.random() < 0.3:
            argv.append("--fold_loops")
        if rng.random() < 0.3:
            argv.append("--allow_gauge_detectors")
        if rng.random() < 0.3:
            argv.append("--ignore_decomposition_failures")
        if rng.random() < 0.4:
            argv.append("--approximate_disjoint_errors")
        return ["\n".join(argv), "c.stim=" + c_text.encode().hex(), "out.dem", "NONE", "0"]

    if cmd == "gen":
        code, task = rng.choice([
            ("repetition_code", "memory"),
            ("surface_code", "rotated_memory_x"),
            ("surface_code", "rotated_memory_z"),
            ("surface_code", "unrotated_memory_x"),
            ("surface_code", "unrotated_memory_z"),
            ("color_code", "memory_xyz"),
            ("bad_code", "memory"),
        ])
        d = rng.choice([2, 3, 5]) if code == "repetition_code" else rng.choice([3, 5])
        r = rng.randint(1, 3)
        argv = ["gen", f"--code={code}", f"--task={task}", f"--distance={d}", f"--rounds={r}", "--out", "{D}/out.stim"]
        for flag in ["--after_clifford_depolarization", "--before_round_data_depolarization",
                     "--before_measure_flip_probability", "--after_reset_flip_probability"]:
            if rng.random() < 0.4:
                argv.append(f"{flag}={gen.rand_prob(rng, 0, 0.05)}")
        return ["\n".join(argv), "", "out.stim", "NONE", "0"]

    if cmd == "convert":
        in_fmt = rng.choice(FORMATS)
        out_fmt = rng.choice(FORMATS)
        shots = rng.choice([0, 64, 128]) if in_fmt == "ptb64" else rng.choice([0, 1, 2, 7, 8, 9, 17, 64, 65])
        mode = rng.choice(["bits", "meas", "dets_obs", "circuit"])
        files_in = []
        argv = ["convert", "--in", "{D}/in.dat", f"--in_format={in_fmt}", "--out", "{D}/out.dat", f"--out_format={out_fmt}"]
        out_files = ["out.dat"]
        if mode == "bits":
            nb = rng.choice([1, 4, 8, 13, 65])
            arr = _unpack_hex(shots, nb, _rand_packed_hex(rng, shots, nb))
            raw = _write_shot_bytes(arr, in_fmt, nm=nb)
            files_in.append("in.dat=" + raw.hex())
            argv += [f"--bits_per_shot={nb}"]
        elif mode == "meas":
            nm = rng.choice([1, 5, 9, 20])
            arr = _unpack_hex(shots, nm, _rand_packed_hex(rng, shots, nm))
            raw = _write_shot_bytes(arr, in_fmt, nm=nm)
            files_in.append("in.dat=" + raw.hex())
            argv += [f"--num_measurements={nm}"]
        elif mode == "dets_obs":
            nd = rng.choice([1, 5, 9])
            no = rng.choice([0, 1, 3])
            arr = _unpack_hex(shots, nd + no, _rand_packed_hex(rng, shots, nd + no))
            raw = _write_shot_bytes(arr, in_fmt, nd=nd, no=no)
            files_in.append("in.dat=" + raw.hex())
            argv += [f"--num_detectors={nd}", f"--num_observables={no}"]
            if no > 0 and rng.random() < 0.4:
                ofmt = rng.choice(FORMATS)
                argv += ["--obs_out", "{D}/obs.dat", f"--obs_out_format={ofmt}"]
                out_files.append("obs.dat")
        else:
            c_text = str(gen.generated_circuit(rng))
            c = stim.Circuit(c_text)
            dets = c.compile_detector_sampler(seed=rng.randint(0, 10000)).sample(shots, append_observables=True)
            raw = _write_shot_bytes(dets, in_fmt, nd=c.num_detectors, no=c.num_observables)
            files_in.append("c.stim=" + c_text.encode().hex())
            files_in.append("in.dat=" + raw.hex())
            argv += ["--circuit", "{D}/c.stim", "--types=DL"]
        return ["\n".join(argv), "\n".join(files_in), ",".join(out_files), "NONE", "0"]

    if cmd == "diagram":
        c_text = str(gen.generated_circuit(rng)) if rng.random() < 0.5 else gen.detector_circuit(rng)
        dtype = rng.choice([
            "timeline-text", "timeline-svg", "timeslice-svg",
            "detslice-text", "detslice-svg", "detslice-with-ops-svg",
            "matchgraph-svg", "timeline-3d", "matchgraph-3d", "bad-type",
        ])
        argv = ["diagram", "--in", "{D}/c.stim", "--out", "{D}/out", f"--type={dtype}"]
        if dtype in ("timeslice-svg", "detslice-text", "detslice-svg", "detslice-with-ops-svg") and rng.random() < 0.5:
            argv.append(f"--tick={rng.choice(['0', '1', '0:2'])}")
        if rng.random() < 0.25:
            argv.append("--remove_noise")
        return ["\n".join(argv), "c.stim=" + c_text.encode().hex(), "out", "NONE", "0"]

    if cmd == "explain_errors":
        c_text = str(gen.generated_circuit(rng)) if rng.random() < 0.5 else gen.detector_circuit(rng)
        files_in = ["c.stim=" + c_text.encode().hex()]
        argv = ["explain_errors", "--in", "{D}/c.stim", "--out", "{D}/out"]
        if rng.random() < 0.4:
            argv.append("--single")
        if rng.random() < 0.5:
            try:
                dem = stim.Circuit(c_text).detector_error_model(approximate_disjoint_errors=True)
                files_in.append("f.dem=" + str(dem).encode().hex())
                argv += ["--dem_filter", "{D}/f.dem"]
            except ValueError:
                pass
        return ["\n".join(argv), "\n".join(files_in), "out", "NONE", "0"]

    if cmd == "sample_dem":
        if rng.random() < 0.5:
            dem_text = str(gen.generated_circuit(rng).detector_error_model(approximate_disjoint_errors=True))
        else:
            dem_text = gen.random_dem(rng)
        shots = rng.choice([1025, 1088]) if rng.random() < 0.08 else rng.choice(SMALL_SHOTS)
        fmt = rng.choice(FORMATS)
        files_in = ["d.dem=" + dem_text.encode().hex()]
        argv = ["sample_dem", "--in", "{D}/d.dem", "--out", "{D}/out", f"--shots={shots}", f"--seed={seed}", f"--out_format={fmt}"]
        out_files = ["out"]
        if rng.random() < 0.4:
            argv += ["--obs_out", "{D}/obs", f"--obs_out_format={rng.choice(FORMATS)}"]
            out_files.append("obs")
        if rng.random() < 0.35:
            argv += ["--err_out", "{D}/err", f"--err_out_format={rng.choice(FORMATS)}"]
            out_files.append("err")
        elif rng.random() < 0.35:
            try:
                dem = stim.DetectorErrorModel(dem_text)
                nerr = dem.num_errors
                efmt = rng.choice([x for x in FORMATS if x != "ptb64" or shots % 64 == 0])
                err_arr = _unpack_hex(shots, nerr, _rand_packed_hex(rng, shots, nerr))
                err_bytes = _write_shot_bytes(err_arr, efmt, nm=nerr)
                files_in.append("err.in=" + err_bytes.hex())
                argv += ["--replay_err_in", "{D}/err.in", f"--replay_err_in_format={efmt}"]
            except ValueError:
                pass
        return ["\n".join(argv), "\n".join(files_in), ",".join(out_files), "NONE", "0"]

    if cmd == "repl":
        circ = _deterministic_repl_circuit(rng)
        return ["repl", "", "", circ.encode().hex(), "1"]

    if cmd == "help":
        topic = rng.choice(["", "sample", "detect", "m2d", "H", "CX", "M", "b8", "01", "dets", "commands", "gates", "formats", "unknown_xyz"])
        if topic == "":
            argv = rng.choice([["help"], ["--help"]])
        else:
            argv = rng.choice([["help", topic], ["--help", topic]])
        return ["\n".join(argv), "", "", "NONE", "1"]

    # invalid flags / modes
    argv = rng.choice([
        [],
        ["--unknown_flag"],
        ["sample", "--unknown_flag"],
        ["--sample", "--detect"],
        ["detect", "--shots=-1"],
        ["sample", "--seed=-5"],
        ["gen", "--rounds=0", "--distance=3", "--code=repetition_code", "--task=memory"],
        ["m2d", "--circuit", "{D}/missing.stim"],
    ])
    argv_enc = "<EMPTY>" if not argv else "\n".join(argv)
    return [argv_enc, "", "", "NONE", "1"]


def cases(rng, n):
    ops = sorted(PY)
    # Weight ops so CLI, samplers, m2d, and shot_data all get rich coverage.
    weights = {
        "sp.ms.sample": 12,
        "sp.ms.sample_bit_packed": 5,
        "sp.ms.multi_sample": 5,
        "sp.ms.sample_write": 10,
        "sp.legacy_sampler": 4,
        "sp.ds.sample": 14,
        "sp.ds.sample_into": 10,
        "sp.ds.sample_bit_packed": 5,
        "sp.ds.multi_sample": 5,
        "sp.ds.sample_write": 10,
        "sp.m2d.convert": 14,
        "sp.m2d.convert_file": 10,
        "sp.io.read": 12,
        "sp.io.write": 10,
        "sp.cli": 18,
    }
    pool = [op for op in ops for _ in range(weights[op])]

    for _ in range(n):
        op = rng.choice(pool)
        seed = rng.randint(0, 2**64 - 1)

        if op == "sp.ms.sample":
            c_text = _rand_sampling_circuit(rng, need_detectors=False, allow_sweep=True)
            c = stim.Circuit(c_text)
            nm = c.num_measurements
            shots = rng.choice(SHOT_COUNTS)
            bp = rng.choice(["True", "False"])
            r = rng.random()
            if r < 0.4:
                yield op, [c_text, "False", seed, "none", "", shots, bp]
            elif r < 0.6:
                yield op, [c_text, "True", seed, "none", "", shots, bp]
            elif r < 0.75:
                # Valid unpacked reference_sample
                ref_bits = "".join(rng.choice("01") for _ in range(nm))
                yield op, [c_text, "False", seed, "bits", ref_bits, shots, bp]
            elif r < 0.9:
                # Valid packed reference_sample (sometimes with dirty tail bits!)
                ref_hex = _rand_packed_hex(rng, 1, nm, dirty_tail=rng.random() < 0.4)
                yield op, [c_text, "False", seed, "packed", ref_hex, shots, bp]
            elif r < 0.95:
                # Invalid: skip_reference_sample=True AND reference_sample provided
                ref_bits = "".join("0" for _ in range(nm))
                yield op, [c_text, "True", seed, "bits", ref_bits, shots, bp]
            else:
                # Deterministic circuit with seed=None
                det_c = _deterministic_repl_circuit(rng).strip()
                yield op, [det_c, rng.choice(["True", "False"]), "None", "none", "", rng.choice(SMALL_SHOTS), bp]

        elif op == "sp.ms.sample_bit_packed":
            c_text = _rand_sampling_circuit(rng)
            yield op, [c_text, rng.choice(["True", "False"]), seed, rng.choice(SHOT_COUNTS)]

        elif op == "sp.ms.multi_sample":
            c_text = _rand_sampling_circuit(rng)
            yield op, [c_text, rng.choice(["True", "False"]), seed, rng.choice(SMALL_SHOTS), rng.choice(SMALL_SHOTS)]

        elif op == "sp.ms.sample_write":
            c_text = _rand_sampling_circuit(rng)
            fmt = rng.choice(FORMATS + (["nope"] if rng.random() < 0.1 else []))
            bad_path = "True" if rng.random() < 0.05 else "False"
            shots = rng.choice([1025, 1088]) if rng.random() < 0.06 else rng.choice(SHOT_COUNTS)
            yield op, [c_text, rng.choice(["True", "False"]), seed, shots, fmt, bad_path]

        elif op == "sp.legacy_sampler":
            c_text = _rand_sampling_circuit(rng)
            yield op, [c_text, rng.choice(["True", "False"]), seed, rng.choice(SHOT_COUNTS), rng.choice(["True", "False"])]

        elif op == "sp.ds.sample":
            if rng.random() < 0.05:
                c_text = "R 0 1\nX_ERROR(1) 0\nM 0 1\nDETECTOR rec[-1]\nDETECTOR rec[-2]\nOBSERVABLE_INCLUDE(0) rec[-2]"
                use_seed = "None"
            else:
                c_text = _rand_sampling_circuit(rng, need_detectors=True)
                use_seed = seed
            shots = rng.choice(SHOT_COUNTS)
            sep = rng.choice(["True", "False"])
            if sep == "True":
                prep, app = "False", "False"
            else:
                prep = rng.choice(["True", "False"])
                app = rng.choice(["True", "False"])
            yield op, [c_text, use_seed, shots, prep, app, sep, rng.choice(["True", "False"]), rng.choice(["True", "False"])]

        elif op == "sp.ds.sample_into":
            c_text = _rand_sampling_circuit(rng, need_detectors=True)
            shots = rng.choice(SHOT_COUNTS)
            prep = rng.choice(["True", "False"])
            app = rng.choice(["True", "False"])
            trans = rng.choice(["True", "False"])
            with_obs = rng.choice(["True", "False"])
            if rng.random() < 0.2:
                choices = ["det_rows", "det_cols"] + (["obs_rows", "obs_cols"] if with_obs == "True" else [])
                bad = rng.choice(choices)
            else:
                bad = "none"
            yield op, [c_text, seed, shots, prep, app, trans, with_obs, bad]

        elif op == "sp.ds.sample_bit_packed":
            c_text = _rand_sampling_circuit(rng, need_detectors=True)
            yield op, [c_text, seed, rng.choice(SHOT_COUNTS), rng.choice(["True", "False"]), rng.choice(["True", "False"])]

        elif op == "sp.ds.multi_sample":
            c_text = _rand_sampling_circuit(rng, need_detectors=True)
            yield op, [c_text, seed, rng.choice(SMALL_SHOTS), rng.choice(SMALL_SHOTS)]

        elif op == "sp.ds.sample_write":
            c_text = _rand_sampling_circuit(rng, need_detectors=True)
            shots = rng.choice([1025, 1088]) if rng.random() < 0.06 else rng.choice(SHOT_COUNTS)
            fmt = rng.choice(FORMATS + (["badfmt"] if rng.random() < 0.08 else []))
            obs_fmt = rng.choice(FORMATS + (["badfmt"] if rng.random() < 0.05 else []))
            mode = rng.choice(["none", "prepend", "append", "obs_out", "bad_combo1", "bad_combo2"])
            if mode == "none":
                prep, app, wo = "False", "False", "False"
            elif mode == "prepend":
                prep, app, wo = "True", "False", "False"
            elif mode == "append":
                prep, app, wo = "False", "True", "False"
            elif mode == "obs_out":
                prep, app, wo = "False", "False", "True"
            elif mode == "bad_combo1":
                prep, app, wo = "True", "True", "False"
            else:
                prep, app, wo = "False", "True", "True"
            bad_path = "True" if rng.random() < 0.05 else "False"
            yield op, [c_text, seed, shots, fmt, prep, app, wo, obs_fmt, bad_path]

        elif op == "sp.m2d.convert":
            c_text = _rand_sampling_circuit(rng, need_detectors=True, allow_sweep=True)
            c = stim.Circuit(c_text)
            nm = c.num_measurements
            ns = c.num_sweep_bits
            shots = rng.choice(SMALL_SHOTS)
            skip_ref = rng.choice(["True", "False"])
            sep = rng.choice(["True", "False"])
            app = rng.choice(["True", "False"])
            in_packed = rng.choice(["True", "False"])
            out_packed = rng.choice(["True", "False"])
            has_sweep = "True" if (ns > 0 and rng.random() < 0.7) or rng.random() < 0.15 else "False"
            meas_cols = nm
            sw_shots = shots
            sw_cols = ns
            if rng.random() < 0.15:
                # Error case: wrong cols or wrong sweep shot count
                err_kind = rng.choice(["bad_meas_cols", "bad_sw_cols", "bad_sw_shots"])
                if err_kind == "bad_meas_cols":
                    meas_cols = nm + (8 if in_packed == "True" else rng.choice([1, 8]))
                elif err_kind == "bad_sw_cols" and has_sweep == "True":
                    sw_cols = ns + (8 if in_packed == "True" else rng.choice([1, 8]))
                elif err_kind == "bad_sw_shots" and has_sweep == "True":
                    sw_shots = shots + 1
            dirty = in_packed == "True" and rng.random() < 0.3
            meas_hex = _rand_packed_hex(rng, shots, meas_cols, dirty_tail=dirty)
            sweep_hex = _rand_packed_hex(rng, sw_shots, sw_cols, dirty_tail=dirty) if has_sweep == "True" else ""
            yield op, [c_text, skip_ref, shots, meas_cols, meas_hex,
                       has_sweep, sw_shots, sw_cols, sweep_hex,
                       sep, app, in_packed, out_packed]

        elif op == "sp.m2d.convert_file":
            c_text = _rand_sampling_circuit(rng, need_detectors=True, allow_sweep=True)
            c = stim.Circuit(c_text)
            nm = c.num_measurements
            ns = c.num_sweep_bits
            skip_ref = rng.choice(["True", "False"])
            mfmt = rng.choice(FORMATS)
            sfmt = rng.choice(FORMATS)
            dfmt = rng.choice(FORMATS + (["badfmt"] if rng.random() < 0.05 else []))
            ofmt = rng.choice(FORMATS + (["badfmt"] if rng.random() < 0.05 else []))
            has_sweep = "True" if (ns > 0 and rng.random() < 0.6) else "False"
            if mfmt == "ptb64" or (has_sweep == "True" and sfmt == "ptb64"):
                shots = rng.choice([0, 64, 128])
            else:
                shots = rng.choice([0, 1, 2, 7, 8, 9, 17, 64, 65])
            app = rng.choice(["True", "False"])
            has_obs = rng.choice(["True", "False"])
            meas_arr = _unpack_hex(shots, nm, _rand_packed_hex(rng, shots, nm))
            meas_bytes = _write_shot_bytes(meas_arr, mfmt, nm=nm)
            if rng.random() < 0.1:
                meas_bytes = _corrupt_shot_bytes(rng, mfmt, meas_bytes)
            sw_bytes = b""
            if has_sweep == "True":
                sw_shots = shots + (64 if sfmt == "ptb64" else 1) if rng.random() < 0.1 else shots
                sw_arr = _unpack_hex(sw_shots, ns, _rand_packed_hex(rng, sw_shots, ns))
                sw_bytes = _write_shot_bytes(sw_arr, sfmt, nm=ns)
            missing = "True" if rng.random() < 0.05 else "False"
            yield op, [c_text, skip_ref, mfmt, meas_bytes.hex(),
                       has_sweep, sfmt, sw_bytes.hex(),
                       dfmt, app, has_obs, ofmt, missing]

        elif op == "sp.io.read":
            fmt = rng.choice(FORMATS + (["badfmt"] if rng.random() < 0.06 else []))
            shots = rng.choice([0, 64, 128, 256]) if fmt == "ptb64" else rng.choice(SHOT_COUNTS)
            split_kind = rng.choice(["meas", "dets", "dets_obs", "obs_only", "zero", "conflict"])
            if split_kind == "meas":
                nm, nd, no = rng.choice([1, 3, 7, 8, 9, 16, 17, 65]), 0, 0
            elif split_kind == "dets":
                nm, nd, no = 0, rng.choice([1, 3, 7, 8, 9, 17, 65]), 0
            elif split_kind == "dets_obs":
                nm, nd, no = 0, rng.choice([1, 3, 7, 8, 9, 17, 67]), rng.choice([1, 2, 7, 8, 9, 66])
            elif split_kind == "obs_only":
                nm, nd, no = 0, 0, rng.choice([1, 3, 8, 9])
            elif split_kind == "zero":
                nm, nd, no = 0, 0, 0
            else:
                nm, nd, no = rng.randint(1, 4), rng.randint(1, 4), rng.randint(0, 2)
            sep = rng.choice(["True", "False"])
            bp = rng.choice(["True", "False"])
            missing = "True" if rng.random() < 0.05 else "False"
            if fmt in FORMATS and split_kind != "conflict":
                total = nm + nd + no
                arr = _unpack_hex(shots, total, _rand_packed_hex(rng, shots, total))
                raw = _write_shot_bytes(arr, fmt, nm=nm, nd=nd, no=no)
                if rng.random() < 0.2:
                    raw = _corrupt_shot_bytes(rng, fmt, raw)
            else:
                raw = b"0101\n1010\n"
            yield op, [fmt, raw.hex(), nm, nd, no, sep, bp, missing]

        elif op == "sp.io.write":
            fmt = rng.choice(FORMATS + (["badfmt"] if rng.random() < 0.06 else []))
            shots = rng.choice(SHOT_COUNTS)
            in_packed = rng.choice(["True", "False"])
            split_kind = rng.choice(["meas", "dets", "dets_obs", "obs_only", "zero", "conflict"])
            if split_kind == "meas":
                nm, nd, no = rng.choice([1, 3, 7, 8, 9, 17, 65]), 0, 0
            elif split_kind == "dets":
                nm, nd, no = 0, rng.choice([1, 3, 7, 8, 9, 17, 65]), 0
            elif split_kind == "dets_obs":
                nm, nd, no = 0, rng.choice([1, 3, 7, 8, 9, 17, 67]), rng.choice([1, 2, 7, 8, 9, 66])
            elif split_kind == "obs_only":
                nm, nd, no = 0, 0, rng.choice([1, 3, 8, 9])
            elif split_kind == "zero":
                nm, nd, no = 0, 0, 0
            else:
                nm, nd, no = rng.randint(1, 4), rng.randint(1, 4), rng.randint(0, 2)
            cols = nm + nd + no
            if rng.random() < 0.12:
                cols += 8 if in_packed == "True" else rng.choice([1, 8])
            dirty = in_packed == "True" and rng.random() < 0.3
            data_hex = _rand_packed_hex(rng, shots, cols, dirty_tail=dirty)
            yield op, [fmt, shots, cols, data_hex, nm, nd, no, in_packed]

        elif op == "sp.cli":
            yield op, _gen_cli_case(rng)

        else:
            raise AssertionError(op)
