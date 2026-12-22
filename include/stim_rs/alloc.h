// Accounting for Stim's bit-vector allocations. `build.rs` copies this file into its patched copy of
// the Stim sources as `stim/mem/stim_rs_alloc.h` and patches `simd_bits` to call it, so that every
// allocation Stim makes for bit vectors and tables is checked in one place:
//
// - the total size of live allocations may not exceed `limit_bytes` (the memory available to the
//   process, set when the bindings are loaded), and
// - a failed allocation throws instead of being written to.
//
// Upstream writes zeros to whatever `malloc` returns, including NULL.
#ifndef STIM_RS_ALLOC_H
#define STIM_RS_ALLOC_H

#include <atomic>
#include <cstddef>
#include <cstdint>
#include <new>

namespace stim_rs_alloc {

struct out_of_memory : std::bad_alloc {
    const char *what() const noexcept override {
        return "Stim needed more memory than is available.";
    }
};

inline std::atomic<uint64_t> live_bytes{0};
inline std::atomic<uint64_t> limit_bytes{UINT64_MAX};

/// Counts `bytes` as allocated, or throws if that would pass the limit.
inline void reserve(size_t bytes) {
    uint64_t limit = limit_bytes.load(std::memory_order_relaxed);
    uint64_t before = live_bytes.fetch_add(bytes, std::memory_order_relaxed);
    if (before > limit || bytes > limit - before) {
        live_bytes.fetch_sub(bytes, std::memory_order_relaxed);
        throw out_of_memory();
    }
}

inline void release(size_t bytes) noexcept {
    live_bytes.fetch_sub(bytes, std::memory_order_relaxed);
}

}  // namespace stim_rs_alloc

#endif
