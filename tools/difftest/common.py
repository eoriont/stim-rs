"""Canonical result formatting shared by the python side of every area.

The Rust side (examples/difftest/common.rs) implements the same functions, so both libraries
produce byte-identical strings whenever they agree.

    b(x)      -> "1" / "0"
    bits(xs)  -> "0110"                      (bools, numpy bool arrays)
    f(x)      -> 16 hex digits of the IEEE-754 f64 bit pattern (exact float compare)
    fl(xs)    -> "[f,f,...]"
    c(z)      -> "f+f"                       (complex: real bits '+' imag bits)
    L(xs)     -> "[a,b,...]"                 (already-formatted strings)
    coords(d) -> "{k:[f,..],...}"            (dict int -> list of floats, sorted by key)
"""
import struct
import stim


class SkipCase(Exception):
    """Raised by a python-side op when upstream python stim has undefined behavior on this input
    (so there is no well-defined expected value). Counted as `skip`, never compared."""

import numpy as np


def b(x):
    return "1" if bool(x) else "0"


def bits(xs):
    return "".join("1" if bool(x) else "0" for x in xs)


def f(x):
    return "%016x" % struct.unpack("<Q", struct.pack("<d", float(x)))[0]


def fl(xs):
    return "[" + ",".join(f(x) for x in xs) + "]"


def c(z):
    z = complex(z)
    return f(z.real) + "+" + f(z.imag)


def cl(xs):
    return "[" + ",".join(c(z) for z in xs) + "]"


def L(xs):
    return "[" + ",".join(xs) + "]"


def ints(xs):
    return "[" + ",".join(str(int(x)) for x in xs) + "]"


def coords(d):
    return "{" + ",".join(f"{k}:{fl(v)}" for k, v in sorted(d.items())) + "}"


def packed(arr):
    """uint8 numpy array (any shape) -> hex string per row joined by '|'."""
    arr = np.asarray(arr, dtype=np.uint8)
    if arr.ndim == 1:
        return arr.tobytes().hex()
    return "|".join(row.tobytes().hex() for row in arr)


def bitrows(arr):
    """2d bool array -> rows of '0'/'1' joined by '|'."""
    arr = np.asarray(arr)
    if arr.ndim == 1:
        return bits(arr)
    return "|".join(bits(row) for row in arr)


def esc(s):
    return s.replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n").replace("\r", "\\r")


def unesc(s):
    out = []
    i = 0
    while i < len(s):
        ch = s[i]
        if ch == "\\" and i + 1 < len(s):
            nxt = s[i + 1]
            out.append({"\\": "\\", "t": "\t", "n": "\n", "r": "\r"}.get(nxt, nxt))
            i += 2
        else:
            out.append(ch)
            i += 1
    return "".join(out)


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
