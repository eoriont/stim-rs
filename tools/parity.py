#!/usr/bin/env python3
"""Checks stim-rs API coverage against upstream's stim/doc/stim.pyi.

Every public python symbol must be listed in exactly one parity/*.tsv line:
    <python symbol>\t<rust symbol>            e.g. Tableau.then    Tableau::then
    <python symbol>\tn/a: <reason>
Rust symbols are `Type::method`, `Type: Trait`, `Type` or `function`, and must exist in src/.
Usage: tools/parity.py [--missing PREFIX]
"""
import ast, glob, os, re, sys

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SKIP = {"__init_subclass__"}
want = []
for n in ast.parse(open(f"{root}/stim/doc/stim.pyi").read()).body:
    if isinstance(n, ast.FunctionDef):
        want.append(n.name)
    elif isinstance(n, ast.ClassDef):
        want += [f"{n.name}.{f.name}" for f in n.body if isinstance(f, ast.FunctionDef) and f.name not in SKIP]
want = list(dict.fromkeys(want))

src = "\n".join(open(f).read() for f in glob.glob(f"{root}/src/*.rs"))
# Collect `impl X { .. }` bodies by brace matching.
methods, traits = {}, set()
for m in re.finditer(r"^impl(?:<[^{]*?>)?\s+([^{]+?)\s*\{", src, re.M):
    depth, i = 1, m.end()
    while depth and i < len(src):
        depth += {"{": 1, "}": -1}.get(src[i], 0)
        i += 1
    body, head = src[m.end():i], re.sub(r"\s+", " ", m.group(1))
    if " for " in head:
        tr, ty = head.split(" for ", 1)
        ty = re.sub(r"<.*", "", ty.split(" where")[0].strip().lstrip("&").replace("mut ", "").replace("'_ ", ""))
        traits.add((ty.strip(), re.sub(r"<.*", "", tr).split("::")[-1]))
    else:
        ty = re.sub(r"<.*", "", head).strip()
        methods.setdefault(ty, set()).update(re.findall(r"pub (?:const )?fn (\w+)", body))
types = set(re.findall(r"^pub (?:struct|enum|type) (\w+)", src, re.M))
for m in re.finditer(r"((?:#\[[^\]]*\]\s*)+)pub (?:struct|enum) (\w+)", src):
    for d in re.findall(r"derive\(([^)]*)\)", m.group(1)):
        traits.update((m.group(2), t.strip()) for t in d.split(","))
for m in re.finditer(r"^pub struct (\w+)[^{;]*\{(.*?)^\}", src, re.M | re.S):
    methods.setdefault(m.group(1), set()).update(re.findall(r"^\s+pub (\w+):", m.group(2), re.M))
fns = set(re.findall(r"^pub fn (\w+)", src, re.M))

def exists(r):
    if ": " in r:
        ty, tr = r.split(": ", 1)
        return (ty, tr) in traits
    if "::" in r:
        ty, f = r.split("::", 1)
        return f in methods.get(ty, ())
    return r in types or r in fns

seen, bad = {}, []
for path in sorted(glob.glob(f"{root}/parity/*.tsv")):
    for k, line in enumerate(open(path), 1):
        line = line.rstrip("\n")
        if not line or line.startswith("#"):
            continue
        where = f"{os.path.basename(path)}:{k}"
        py, _, rust = line.partition("\t")
        if py not in want:
            bad.append(f"{where}: unknown python symbol {py}")
        if py in seen:
            bad.append(f"{where}: {py} already listed at {seen[py][0]}")
        if not rust.startswith("n/a: ") and not exists(rust.strip()):
            bad.append(f"{where}: rust symbol not found: {rust!r}")
        seen[py] = (where, rust)
missing = [w for w in want if w not in seen]
na = sum(r.startswith("n/a") for _, r in seen.values())
if "--missing" in sys.argv:
    pre = sys.argv[sys.argv.index("--missing") + 1] if sys.argv[-1] != "--missing" else ""
    print("\n".join(m for m in missing if m.startswith(pre)))
print("\n".join(bad))
print(f"{len(want)} python symbols: {len(seen) - na} mapped, {na} n/a, {len(missing)} missing, {len(bad)} bad lines")
sys.exit(bool(missing or bad))
