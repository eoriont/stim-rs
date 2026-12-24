#!/bin/bash
# Run cargo (usually `test --no-fail-fast`) with AddressSanitizer + UBSan on the C++ side.
#
#   tools/asan_test.sh test --no-fail-fast
#
# Uses a separate target dir (target-asan) so sanitized objects never mix with normal ones.
# On the cluster, wrap it in srun (it is heavy).  Needs gcc's libasan/libubsan.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
export STIM_RS_SIMD_WIDTH=${STIM_RS_SIMD_WIDTH:-256}
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$root/target-asan}
san="-fsanitize=address,undefined -fno-omit-frame-pointer -g"
# _GLIBCXX_ASSERTIONS turns on the bounds checks in libstdc++ that GCC 15 enables by default at -O0.
export CFLAGS="$san" CXXFLAGS="$san -D_GLIBCXX_ASSERTIONS"
# rustc links with -nodefaultlibs, so the sanitizer runtimes must be named explicitly.
link="-Clink-arg=-fsanitize=address,undefined -Clink-arg=-lasan -Clink-arg=-lubsan"
export RUSTFLAGS="$link" RUSTDOCFLAGS="$link"
export ASAN_OPTIONS=${ASAN_OPTIONS:-verify_asan_link_order=0:detect_leaks=1:abort_on_error=1:detect_stack_use_after_return=1}
export UBSAN_OPTIONS=${UBSAN_OPTIONS:-print_stacktrace=1:halt_on_error=1}
# The ASan runtime must be first in load order; preload it through a cargo runner
# (cargo also uses the runner for doctests).
cxx=${CXX:-c++}
asan=$($cxx -print-file-name=libasan.so)
ubsan=$($cxx -print-file-name=libubsan.so)
runner="$CARGO_TARGET_DIR/asan-runner.sh"
mkdir -p "$CARGO_TARGET_DIR"
printf '#!/bin/sh\nLD_PRELOAD="%s %s" exec "$@"\n' "$asan" "$ubsan" > "$runner"
chmod +x "$runner"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER="$runner"
exec cargo "$@"
