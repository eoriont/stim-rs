#!/usr/bin/env bash
# Runs a command for CI and, when it fails, repeats the relevant part of its output as GitHub
# error annotations, so the cause is visible on the run's summary page and through the API
# without opening the log.
#
# usage: tools/ci_run.sh <command> [args...]
set -o pipefail
log="$(mktemp)"
"$@" 2>&1 | tee "$log"
status=${PIPESTATUS[0]}
if [ "$status" -ne 0 ]; then
    python=$(command -v python3 || command -v python)
    "$python" - "$log" <<'PY' || true
import re, sys

log = re.sub(r"\x1b\[[0-9;]*m", "", open(sys.argv[1], errors="replace").read())
lines = log.splitlines()
# Split the log at each test binary and keep the ones that did not end in "test result: ok",
# without their passing tests. Anything before the first binary is build output.
sections, current = [], []
for line in lines:
    if re.match(r"\s*(Running|Doc-tests) ", line):
        sections.append(current)
        current = []
    current.append(line)
sections.append(current)
ran_tests = len(sections) > 1
picked = []
for k, section in enumerate(sections):
    if k == 0 and ran_tests and not any("error" in line for line in section):
        continue
    if any(line.startswith("test result: ok") for line in section):
        continue
    picked += [
        line
        for line in section
        if line.strip()
        and not line.rstrip().endswith("... ok")
        and not re.match(r"\s*(Compiling|Downloaded|Downloading|Updating|Locking) ", line)
    ]
text = "\n".join(picked[-400:]) + "\n--- last lines ---\n" + "\n".join(lines[-12:])


def emit(title, body):
    body = body.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")
    print(f"::error title={title}::{body}")


chunk, size, part = [], 0, 1
for line in text.splitlines():
    line = line[:400]
    if size + len(line) > 3500 and chunk:
        emit(f"Failure output (part {part})", "\n".join(chunk))
        chunk, size, part = [], 0, part + 1
        if part > 9:
            break
    chunk.append(line)
    size += len(line) + 1
if chunk and part <= 9:
    emit(f"Failure output (part {part})", "\n".join(chunk))
PY
fi
rm -f "$log"
exit "$status"
