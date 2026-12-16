#!/usr/bin/env python3
"""Differential tester: runs randomized cases through python stim and stim-rs and compares.

Usage (see README.md):
    python tools/difftest/difftest.py --bin target128/release/examples/difftest --n 500 --seed 1
"""
import argparse
import collections
import importlib
import os
import random
import subprocess
import sys
import time
import traceback
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import esc, unesc  # noqa: E402

AREAS = ["circuit", "analysis", "convert", "dem", "algebra", "gates", "sim", "sampling"]


def run_py(fn, args):
    try:
        out = fn(*args)
        assert isinstance(out, str), f"python side returned {type(out)}"
        return "OK", out
    except Exception as ex:  # noqa: BLE001 - errors are compared, not raised
        if isinstance(ex, AssertionError) or isinstance(ex, NameError):
            return "PYBUG", "".join(traceback.format_exception(ex))[-2000:]
        return "ERR", f"{type(ex).__name__}: {ex}"


def run_rust(binary, lines, timeout):
    """Runs all case lines through the Rust binary, restarting after crashes."""
    results = []
    i = 0
    while i < len(lines):
        payload = "".join(line + "\n" for line in lines[i:])
        try:
            proc = subprocess.run([binary], input=payload.encode(), stdout=subprocess.PIPE,
                                  stderr=subprocess.PIPE, timeout=timeout)
            out = proc.stdout.decode(errors="replace").split("\n")
        except subprocess.TimeoutExpired as ex:
            out = (ex.stdout or b"").decode(errors="replace").split("\n")
            proc = None
        got = [x for x in out if x][: len(lines) - i]
        for line in got:
            status, _, rest = line.partition("\t")
            results.append((status, unesc(rest)))
        i += len(got)
        if i < len(lines):
            err = "timeout" if proc is None else proc.stderr.decode(errors="replace")[-500:]
            results.append(("CRASH", err))
            i += 1
    return results


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", required=True)
    ap.add_argument("--areas", default=",".join(AREAS))
    ap.add_argument("--n", type=int, default=200, help="cases per area")
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--out", default="difftest_out")
    ap.add_argument("--timeout", type=float, default=1800)
    ap.add_argument("--show", type=int, default=3, help="mismatches printed per op")
    args = ap.parse_args()
    os.makedirs(args.out, exist_ok=True)
    total_bad = 0
    summary = []
    for area in args.areas.split(","):
        mod = importlib.import_module(f"areas.{area}")
        rng = random.Random(args.seed * 1_000_003 + zlib.crc32(area.encode()))
        t0 = time.time()
        cases = list(mod.cases(rng, args.n))
        py = []
        for op, cargs in cases:
            cargs = [str(x) for x in cargs]
            py.append(run_py(mod.PY[op], cargs))
        t1 = time.time()
        lines = ["\t".join([esc(op)] + [esc(str(x)) for x in cargs]) for op, cargs in cases]
        rs = run_rust(args.bin, lines, args.timeout)
        t2 = time.time()
        stats = collections.defaultdict(collections.Counter)
        bad_path = os.path.join(args.out, f"mismatch_{area}_s{args.seed}.txt")
        shown = collections.Counter()
        with open(bad_path, "w") as bad:
            for (op, cargs), (ps, pv), (rs_s, rv) in zip(cases, py, rs):
                if ps == "PYBUG":
                    kind = "pybug"
                elif ps == "OK" and rs_s == "OK":
                    kind = "match" if pv == rv else "MISMATCH"
                elif ps == "ERR" and rs_s == "ERR":
                    kind = "both_err"
                else:
                    kind = "MISMATCH"
                stats[op][kind] += 1
                if kind in ("MISMATCH", "pybug"):
                    total_bad += 1
                    bad.write(f"=== {area}.{op} seed={args.seed}\n")
                    for k, a in enumerate(cargs):
                        bad.write(f"--- arg{k}:\n{a}\n")
                    bad.write(f"--- python [{ps}]:\n{pv}\n--- rust [{rs_s}]:\n{rv}\n\n")
                    if shown[op] < args.show:
                        shown[op] += 1
                        print(f"[{area}.{op}] {kind}: py[{ps}]={pv[:300]!r} rs[{rs_s}]={rv[:300]!r}"
                              f" args={[str(a)[:200] for a in cargs]!r}")
        n_match = sum(s["match"] + s["both_err"] for s in stats.values())
        line = (f"area={area} cases={len(cases)} agree={n_match} "
                f"bad={len(cases) - n_match} py={t1 - t0:.1f}s rs={t2 - t1:.1f}s")
        print(line, flush=True)
        for op in sorted(stats):
            s = stats[op]
            print(f"    {op}: " + " ".join(f"{k}={v}" for k, v in sorted(s.items())))
        summary.append(line)
    print("TOTAL_BAD", total_bad)
    return 1 if total_bad else 0


if __name__ == "__main__":
    sys.exit(main())
