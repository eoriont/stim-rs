#pragma once

// Size guards for buffers that Stim allocates from user-controlled sizes.
//
// Stim does not check its own size arithmetic: `min_bits_to_num_bits_padded` wraps to 0 near
// SIZE_MAX, `simd_bit_table` multiplies two padded sizes without an overflow check, and
// `malloc_aligned_padded_zeroed` memsets whatever `aligned_malloc` returned, including NULL. A huge
// qubit count, shot count or bit count therefore turns into a heap overflow or a NULL write instead
// of an error. Every bridge entry point that lets a caller choose such a size calls one of these
// checks first, so the request fails with a C++ exception (a Rust `Err`) before Stim sees it.

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <stdexcept>
#include <string>
#include <string_view>

#include "stim/circuit/circuit.h"
#include "stim/dem/detector_error_model.h"
#include "stim/io/stim_data_formats.h"
#include "stim/mem/simd_word.h"

namespace stimrs {
namespace guard {

/// Largest single buffer (in bytes) that the guards allow. This is the machine's physical memory,
/// further limited by RLIMIT_AS / RLIMIT_DATA and the process's cgroup memory limit when set. A larger request could not be
/// satisfied anyway, and Linux's default overcommit heuristic refuses it, which Stim turns into a
/// NULL write.
uint64_t max_buffer_bytes();

/// Saturating arithmetic on sizes (saturates at UINT64_MAX).
inline uint64_t sat_add(uint64_t a, uint64_t b) {
    uint64_t r = a + b;
    return r < a ? UINT64_MAX : r;
}
inline uint64_t sat_mul(uint64_t a, uint64_t b) {
    if (a != 0 && b > UINT64_MAX / a) {
        return UINT64_MAX;
    }
    return a * b;
}

/// Whether the last index of a slice, `start + step * (length - 1)`, lies in `[0, n)`. False when
/// `start` itself is outside `[0, n)` or `length` is zero. Computed without wrapping.
inline bool slice_end_in_range(int64_t start, int64_t step, uint64_t length, uint64_t n) {
    if (start < 0 || static_cast<uint64_t>(start) >= n || length == 0) {
        return false;
    }
    uint64_t steps = length - 1;
    if (steps == 0 || step == 0) {
        return true;
    }
    uint64_t magnitude = step < 0 ? uint64_t{0} - static_cast<uint64_t>(step) : static_cast<uint64_t>(step);
    if (steps > UINT64_MAX / magnitude) {
        return false;
    }
    uint64_t distance = magnitude * steps;
    if (step < 0) {
        return distance <= static_cast<uint64_t>(start);
    }
    return distance < n - static_cast<uint64_t>(start);
}

/// Bits that Stim actually allocates for `bits` requested bits (rounded up to a whole SIMD word),
/// saturating instead of wrapping.
inline uint64_t padded_bits(uint64_t bits) {
    constexpr uint64_t word = stim::MAX_BITWORD_WIDTH;
    uint64_t r = sat_add(bits, word - 1);
    if (r == UINT64_MAX) {
        return UINT64_MAX;
    }
    return r / word * word;
}

/// Throws unless `bytes` bytes fit within `max_buffer_bytes()`.
void check_bytes(uint64_t bytes, const char *what);

/// Throws unless a `simd_bits` of `bits` bits can be allocated.
inline void check_bits(uint64_t bits, const char *what) {
    check_bytes(padded_bits(bits) / 8, what);
}

/// Throws unless a `simd_bit_table` of `major` x `minor` bits can be allocated.
inline void check_table(uint64_t major, uint64_t minor, const char *what) {
    check_bytes(sat_mul(padded_bits(major), padded_bits(minor)) / 8, what);
}

/// Throws unless a `Tableau` over `num_qubits` qubits can be allocated (four n x n bit tables).
/// Also allows for the 1.1x padding that `Tableau::expand` adds when a simulator grows.
inline void check_tableau(uint64_t num_qubits, const char *what) {
    uint64_t padded_n = sat_add(num_qubits, num_qubits / 10 + 1);
    check_bytes(sat_mul(sat_mul(padded_bits(padded_n), padded_bits(padded_n)) / 8, 4), what);
}

/// Throws unless the flow generators of a circuit over `num_qubits` qubits can be stored: 2n flows,
/// each with an input and an output Pauli string of n qubits.
inline void check_flow_table(uint64_t num_qubits, const char *what) {
    uint64_t per_flow = sat_add(sat_mul(padded_bits(num_qubits) / 8, 4), 128);
    check_bytes(sat_mul(sat_mul(num_qubits, 2), per_flow), what);
}

/// Throws unless a `std::set` holding `entries` indices can be stored (about 48 bytes a node).
inline void check_index_set(uint64_t entries, const char *what) {
    check_bytes(sat_mul(entries, 48), what);
}

/// Throws unless `rows` separately allocated bit vectors of `bits` bits each can be stored.
inline void check_rows(uint64_t rows, uint64_t bits, const char *what) {
    check_bytes(sat_mul(rows, sat_add(padded_bits(bits) / 8, 64)), what);
}

/// Throws unless a `PauliString`/`FlexPauliString` of `num_qubits` qubits can be allocated.
inline void check_pauli(uint64_t num_qubits, const char *what) {
    check_bytes(sat_mul(padded_bits(num_qubits) / 8, 2), what);
}

/// Throws unless a `CliffordString` of `num_qubits` qubits can be allocated (six bit vectors).
inline void check_clifford(uint64_t num_qubits, const char *what) {
    check_bytes(sat_mul(padded_bits(num_qubits) / 8, 6), what);
}

/// Throws if `text` (Stim circuit or DEM text) nests REPEAT blocks deeper than `MAX_NESTING`.
/// Stim parses, copies, prints and frees nested blocks recursively, so unbounded depth is a stack
/// overflow. Comments and `[tags]` are skipped.
constexpr size_t MAX_NESTING = 200;
void check_text_nesting(const char *data, size_t size, const char *what);

/// REPEAT-block nesting depth of a circuit / DEM (0 when there are no blocks).
size_t circuit_depth(const stim::Circuit &circuit);
size_t dem_depth(const stim::DetectorErrorModel &model);
/// Throws unless a FrameSimulator batch of `batch_size` shots over a circuit with these counts can be
/// allocated (one bit table per qubit / measurement / detector / observable times the batch).
void check_frame_simulation(
    uint64_t num_qubits, uint64_t num_measurements, uint64_t num_detectors, uint64_t num_observables,
    uint64_t batch_size, const char *what);
void check_frame_simulation(const stim::Circuit &circuit, uint64_t batch_size, const char *what);
/// Throws if an OBSERVABLE_INCLUDE argument is too large for the integer casts Stim applies to it.
void check_circuit_args(const stim::Circuit &circuit, const char *what);
/// Throws if the circuit uses an observable index of 2^31 or more (cast to int32 by analyses).
void check_observable_indices(const stim::Circuit &circuit);
/// Throws if a sparse Pauli string text ("X5*Z7") names an index above TARGET_VALUE_MASK.
void check_sparse_pauli_text(const char *data, size_t size);
/// Throws if simulating a reference sample of the circuit would need an absurdly large tableau.
void check_reference_sample(const stim::Circuit &circuit);
/// Throws if testing signed flows would need an absurdly large tableau. The signed test simulates the
/// circuit, widened to the widest flow, plus one ancilla. The unsigned test is sparse and needs no check.
template <typename Flows>
inline void check_flow_test(const stim::Circuit &circuit, const Flows &flows, bool unsigned_only) {
    if (unsigned_only) {
        return;
    }
    uint64_t n = circuit.count_qubits();
    for (const auto &flow : flows) {
        n = std::max<uint64_t>(n, flow.input.num_qubits);
        n = std::max<uint64_t>(n, flow.output.num_qubits);
    }
    check_tableau(sat_add(n, 1), "Testing a flow over this many qubits");
}
/// Throws if a DETECTOR or OBSERVABLE_INCLUDE refers to a measurement before the start of the circuit.
void check_annotation_lookbacks(const stim::Circuit &circuit);
/// Throws if one of the first `max_records` lines of a `hits` file names a bit at or past
/// `bits_per_record`. Stim's batch readers don't check this and write out of bounds. The file must be a
/// regular file, because it is read twice. Does nothing for other formats.
void check_hits_file(std::string_view path, stim::SampleFormat format, uint64_t bits_per_record, uint64_t max_records);
/// Throws if `depth` exceeds `MAX_NESTING`.
void check_circuit_depth(size_t depth, const char *what);

/// Returns true if `stim::Circuit::get_final_qubit_coords` would read out of bounds. That happens when
/// QUBIT_COORDS instructions inside a REPEAT block give one qubit more coordinates in total than the
/// coordinate shift vector has entries (e.g. by listing the same qubit twice).
bool has_unsafe_qubit_coords(const stim::Circuit &circuit);
/// Throws if `has_unsafe_qubit_coords`. For operations whose result includes qubit coordinates.
void check_qubit_coords(const stim::Circuit &circuit);
/// For error analysis, where qubit coordinates only decorate failure messages: returns `circuit`, or
/// when its coordinates are unsafe, a copy stored in `storage` with the coordinates blanked.
const stim::Circuit &with_safe_qubit_coords(const stim::Circuit &circuit, stim::Circuit &storage);

}  // namespace guard
}  // namespace stimrs
