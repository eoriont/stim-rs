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
    python3 - "$log" <<'PY' || true
import re, sys

lines = open(sys.argv[1], errors="replace").read().splitlines()
key = re.compile(
    r"panicked at|FAILED|^failures:|^    \S+$|^error|error:|signal: |SIGKILL|SIGSEGV|SIGABRT"
    r"|could not compile|undefined|ld: |Sanitizer|runtime error|^test result: F|Running "
)
keep = set()
for i, line in enumerate(lines):
    if key.search(line) and "... ok" not in line:
        keep.update(range(max(0, i - 1), min(len(lines), i + 6)))
picked = [lines[i] for i in sorted(keep)]
# The last "Running" line names the test binary that failed, so keep only what follows the
# passing ones when the selection is long.
text = "\n".join(picked[-150:]) + "\n--- last lines ---\n" + "\n".join(lines[-40:])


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
