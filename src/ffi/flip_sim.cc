#include "stim_rs/flip_sim.h"

#include "stim-rs/src/ffi/base.rs.h"
#include "stim-rs/src/ffi/flip_sim.rs.h"

#include <algorithm>
#include <array>
#include <cstdint>
#include <cstring>
#include <limits>
#include <sstream>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#ifdef __clang__
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-copy-with-user-provided-copy"
#pragma clang diagnostic ignored "-Wunused-parameter"
#endif

#include "stim/circuit/circuit_instruction.h"
#include "stim/gates/gates.h"
#include "stim/mem/simd_util.h"
#include "stim/util_bot/probability_util.h"

#ifdef __clang__
#pragma clang diagnostic pop
#endif

namespace {

void check_probability(float p) {
    if (!(p >= 0.0f && p <= 1.0f)) {
        std::stringstream ss;
        ss << "Invalid probability: " << p << " (expected 0 <= p <= 1).";
        throw std::invalid_argument(ss.str());
    }
}

void generate_biased_samples_bit_packed_contiguous(
    uint8_t *out, size_t num_bytes, float p, std::mt19937_64 &rng) {
    if (num_bytes == 0) {
        uint64_t dummy = 0;
        stim::biased_randomize_bits(p, &dummy, &dummy, rng);
        return;
    }
    uintptr_t start = reinterpret_cast<uintptr_t>(out);
    uintptr_t end = start + num_bytes;
    uintptr_t aligned64_start = start & ~uintptr_t{7};
    uintptr_t aligned64_end = end & ~uintptr_t{7};
    if (aligned64_start != start) {
        aligned64_start += 8;
    }
    if (aligned64_start > aligned64_end) {
        // The unaligned slice is strictly smaller than 8 bytes and spans no 64-bit aligned word.
        uint64_t pad = 0;
        stim::biased_randomize_bits(p, &pad, &pad + 1, rng);
        for (size_t k = 0; k < num_bytes; k++) {
            out[k] = static_cast<uint8_t>(pad & 0xFFu);
            pad >>= 8;
        }
        return;
    }
    stim::biased_randomize_bits(
        p, reinterpret_cast<uint64_t *>(aligned64_start), reinterpret_cast<uint64_t *>(aligned64_end), rng);
    if (start < aligned64_start) {
        uint64_t pad = 0;
        stim::biased_randomize_bits(p, &pad, &pad + 1, rng);
        for (size_t k = 0; k < aligned64_start - start; k++) {
            out[k] = static_cast<uint8_t>(pad & 0xFFu);
            pad >>= 8;
        }
    }
    if (aligned64_end < end) {
        uint64_t pad = 0;
        stim::biased_randomize_bits(p, &pad, &pad + 1, rng);
        while (aligned64_end < end) {
            *reinterpret_cast<uint8_t *>(aligned64_end) = static_cast<uint8_t>(pad & 0xFFu);
            aligned64_end++;
            pad >>= 8;
        }
    }
}

void pack_simd_table_into(
    const stim::simd_bit_table<stimrs::W> &table,
    size_t num_major,
    size_t num_minor,
    bool transpose,
    rust::Slice<uint8_t> out) {
    if (!transpose) {
        size_t row_bytes = (num_minor + 7) / 8;
        if (row_bytes > 0 && num_major > std::numeric_limits<size_t>::max() / row_bytes) {
            throw std::overflow_error("Output bit table size overflow.");
        }
        size_t total = num_major * row_bytes;
        if (out.size() != total) {
            throw std::invalid_argument("Output bit table buffer size mismatch.");
        }
        if (total == 0) {
            return;
        }
        uint8_t tail_mask = (num_minor & 7) ? static_cast<uint8_t>((1u << (num_minor & 7)) - 1) : 0xFFu;
        uint8_t *dst = out.data();
        for (size_t major = 0; major < num_major; major++) {
            const auto row = table[major];
            std::memcpy(dst, row.u8, row_bytes);
            dst[row_bytes - 1] &= tail_mask;
            dst += row_bytes;
        }
        return;
    }

    size_t row_bytes = (num_major + 7) / 8;
    if (row_bytes > 0 && num_minor > std::numeric_limits<size_t>::max() / row_bytes) {
        throw std::overflow_error("Output bit table size overflow.");
    }
    size_t total = num_minor * row_bytes;
    if (out.size() != total) {
        throw std::invalid_argument("Output bit table buffer size mismatch.");
    }
    if (total == 0) {
        return;
    }
    std::array<uint64_t, 64> transpose_buffer;
    uint8_t *dst = out.data();

    for (size_t b0 = 0; b0 < num_major; b0 += 64) {
        for (size_t b1 = 0; b1 < num_minor; b1 += 64) {
            size_t n0 = std::min(size_t{64}, num_major - b0);
            size_t n1 = std::min(size_t{64}, num_minor - b1);

            for (size_t d0 = 0; d0 < n0; d0++) {
                transpose_buffer[d0] = table[b0 + d0].u64[b1 / 64];
            }
            for (size_t d0 = n0; d0 < 64; d0++) {
                transpose_buffer[d0] = 0;
            }

            stim::inplace_transpose_64x64(transpose_buffer.data(), 1);

            uint8_t *row_out = dst + b1 * row_bytes + (b0 / 8);
            for (size_t d1 = 0; d1 < n1; d1++) {
                uint8_t *cell_out = row_out;
                for (size_t d0 = 0; d0 < n0; d0 += 8) {
                    *cell_out = static_cast<uint8_t>((transpose_buffer[d1] >> d0) & 0xFFu);
                    cell_out++;
                }
                row_out += row_bytes;
            }
        }
    }
}

/// Checks that `ensure_safe_to_do_circuit_with_stats(stats)` can allocate what it would grow to.
/// Upstream doubles each record's size and multiplies by the batch size without overflow checks.
void check_flip_growth(const stim::FrameSimulator<stimrs::W> &sim, const stim::CircuitStats &stats) {
    using namespace stimrs::guard;
    uint64_t measurements = sat_add(sim.m_record.stored, stats.num_measurements);
    uint64_t detectors = sat_add(sim.det_record.stored, stats.num_detectors);
    if (measurements > (uint64_t{1} << 62) || detectors > (uint64_t{1} << 62)) {
        throw std::invalid_argument("Too many measurements or detectors for the flip simulator.");
    }
    check_frame_simulation(
        sat_mul(stats.num_qubits, 2),
        sat_mul(measurements, 2),
        sim.keeping_detection_data ? sat_mul(detectors, 2) : 0,
        sim.keeping_detection_data ? sat_mul(stats.num_observables, 2) : 0,
        sim.batch_size,
        "Growing the flip simulator this much");
}

}  // namespace

namespace stimrs {

std::unique_ptr<FlipSimulatorHandle> flip_sim_new(
    size_t batch_size, bool disable_stabilizer_randomization, uint32_t num_qubits, uint64_t seed, bool use_seed) {
    guard::check_frame_simulation(num_qubits, 0, 0, 0, batch_size, "A flip simulator with this batch size");
    stim::FrameSimulator<W> sim(
        stim::CircuitStats{
            0,  // num_detectors
            0,  // num_observables
            0,  // num_measurements
            num_qubits,
            0,                                  // num_ticks
            static_cast<uint32_t>(1u << 24),    // max_lookback
            0,                                  // num_sweep_bits
        },
        stim::FrameSimulatorMode::STORE_EVERYTHING_TO_MEMORY,
        batch_size,
        make_rng(seed, use_seed));
    sim.guarantee_anticommutation_via_frame_randomization = !disable_stabilizer_randomization;
    sim.reset_all();
    return std::make_unique<FlipSimulatorHandle>(FlipSimulatorHandle{std::move(sim)});
}

size_t flip_sim_batch_size(const FlipSimulatorHandle &sim) {
    return sim.sim.batch_size;
}

size_t flip_sim_num_qubits(const FlipSimulatorHandle &sim) {
    return sim.sim.num_qubits;
}

uint64_t flip_sim_num_observables(const FlipSimulatorHandle &sim) {
    return sim.sim.num_observables;
}

size_t flip_sim_num_measurements(const FlipSimulatorHandle &sim) {
    return sim.sim.m_record.stored;
}

size_t flip_sim_num_detectors(const FlipSimulatorHandle &sim) {
    return sim.sim.det_record.stored;
}

void flip_sim_clear(FlipSimulatorHandle &sim) {
    sim.sim.reset_all();
}

std::unique_ptr<FlipSimulatorHandle> flip_sim_copy(
    const FlipSimulatorHandle &sim, bool copy_rng, uint64_t seed, bool use_seed) {
    if (copy_rng && use_seed) {
        throw std::invalid_argument("seed and copy_rng are incompatible");
    }
    stim::FrameSimulator<W> copy = sim.sim;
    if (!copy_rng || use_seed) {
        copy.rng = make_rng(seed, use_seed);
    }
    return std::make_unique<FlipSimulatorHandle>(FlipSimulatorHandle{std::move(copy)});
}

void flip_sim_do_circuit(FlipSimulatorHandle &sim, const CircuitHandle &circuit) {
    check_flip_growth(sim.sim, circuit.circuit.compute_stats());
    sim.sim.safe_do_circuit(circuit.circuit);
}

void flip_sim_do_circuit_repeated(FlipSimulatorHandle &sim, const CircuitHandle &circuit, uint64_t repetitions) {
    if (repetitions > 0) {
        auto stats = circuit.circuit.compute_stats();
        if (stats.num_measurements > 0 &&
            repetitions > (std::numeric_limits<uint64_t>::max() - sim.sim.m_record.stored) / stats.num_measurements) {
            throw std::overflow_error("Measurement count overflow in repeated circuit.");
        }
        if (stats.num_detectors > 0 &&
            repetitions > (std::numeric_limits<uint64_t>::max() - sim.sim.det_record.stored) / stats.num_detectors) {
            throw std::overflow_error("Detector count overflow in repeated circuit.");
        }
        check_flip_growth(sim.sim, stats.repeated(repetitions));
    }
    sim.sim.safe_do_circuit(circuit.circuit, repetitions);
}

void flip_sim_do_instruction(FlipSimulatorHandle &sim, const RawInstruction &instruction) {
    std::string_view name(instruction.name.data(), instruction.name.size());
    const stim::Gate &gate = stim::GATE_DATA.at(name);
    if (gate.id == stim::GateType::REPEAT) {
        throw std::invalid_argument("REPEAT blocks can't be executed as a plain instruction.");
    }
    std::vector<stim::GateTarget> targets;
    targets.reserve(instruction.targets.size());
    for (uint32_t t : instruction.targets) {
        targets.push_back(stim::GateTarget{t});
    }
    std::vector<double> args(instruction.args.begin(), instruction.args.end());
    stim::CircuitInstruction inst(
        gate.id, args, targets, std::string_view(instruction.tag.data(), instruction.tag.size()));
    inst.validate();
    check_flip_growth(sim.sim, inst.compute_stats(nullptr));
    sim.sim.safe_do_instruction(inst);
}

void flip_sim_set_pauli_flip(FlipSimulatorHandle &sim, uint8_t pauli, uint32_t qubit_index, size_t instance_index) {
    if (pauli >= 4) {
        throw std::invalid_argument("Need pauli in ['I', 'X', 'Y', 'Z', 0, 1, 2, 3, '_'].");
    }
    if (qubit_index == std::numeric_limits<uint32_t>::max()) {
        throw std::out_of_range("qubit_index exceeds maximum supported qubit index.");
    }
    if (instance_index >= sim.sim.batch_size) {
        throw std::out_of_range("instance_index out of range.");
    }
    if (qubit_index >= sim.sim.num_qubits) {
        stim::CircuitStats stats{};
        stats.num_qubits = qubit_index + 1;
        check_flip_growth(sim.sim, stats);
        sim.sim.ensure_safe_to_do_circuit_with_stats(stats);
    }
    uint8_t p = pauli ^ (pauli >> 1);
    sim.sim.x_table[qubit_index][instance_index] = (p & 1) != 0;
    sim.sim.z_table[qubit_index][instance_index] = (p & 2) != 0;
}

std::unique_ptr<PauliStringHandle> flip_sim_peek_pauli_flip(const FlipSimulatorHandle &sim, size_t instance_index) {
    if (instance_index >= sim.sim.batch_size) {
        throw std::out_of_range("instance_index out of range.");
    }
    return std::make_unique<PauliStringHandle>(
        PauliStringHandle{stim::FlexPauliString(sim.sim.get_frame(instance_index))});
}

void flip_sim_broadcast_pauli_errors(
    FlipSimulatorHandle &sim,
    uint8_t pauli,
    size_t mask_rows,
    size_t mask_cols,
    rust::Slice<const uint8_t> mask_packed,
    float p) {
    if (pauli >= 4) {
        throw std::invalid_argument("Need pauli in ['I', 'X', 'Y', 'Z', 0, 1, 2, 3, '_'].");
    }
    check_probability(p);
    if (mask_cols != sim.sim.batch_size) {
        throw std::invalid_argument("Need mask.cols() == flip_sim.batch_size()");
    }
    if (mask_rows > std::numeric_limits<uint32_t>::max()) {
        throw std::invalid_argument("Mask exceeds maximum number of simulated qubits.");
    }
    size_t row_stride = (mask_cols + 7) / 8;
    if (row_stride > 0 && mask_rows > std::numeric_limits<size_t>::max() / row_stride) {
        throw std::invalid_argument("Mask size overflow.");
    }
    if (mask_packed.size() != mask_rows * row_stride) {
        throw std::invalid_argument("Mask packed byte length mismatch.");
    }

    uint32_t mask_num_qubits = static_cast<uint32_t>(mask_rows);
    size_t mask_batch_size = mask_cols;
    stim::CircuitStats stats{};
    stats.num_qubits = mask_num_qubits;
    check_flip_growth(sim.sim, stats);
    sim.sim.ensure_safe_to_do_circuit_with_stats(stats);

    bool p_x = ((0b0110u >> pauli) & 1u) != 0;
    bool p_z = (pauli & 2u) != 0;

    uint8_t tail_mask = (mask_batch_size & 7) ? static_cast<uint8_t>((1u << (mask_batch_size & 7)) - 1) : 0xFFu;
    if (p != 1.0f && p != 0.0f) {
        for (size_t i = 0; i < mask_num_qubits; i++) {
            stim::biased_randomize_bits(
                p, sim.sim.rng_buffer.u64, sim.sim.rng_buffer.u64 + ((mask_batch_size + 63) / 64), sim.sim.rng);
            if (mask_batch_size == 0) {
                continue;
            }
            const uint8_t *row_bytes = mask_packed.data() + i * row_stride;
            auto x_row = sim.sim.x_table[i];
            auto z_row = sim.sim.z_table[i];
            for (size_t b = 0; b < row_stride; b++) {
                uint8_t m = row_bytes[b] & (b + 1 == row_stride ? tail_mask : 0xFFu);
                uint8_t flip = m & sim.sim.rng_buffer.u8[b];
                if (p_x) {
                    x_row.u8[b] ^= flip;
                }
                if (p_z) {
                    z_row.u8[b] ^= flip;
                }
            }
        }
    } else if (p == 1.0f && mask_batch_size > 0) {
        for (size_t i = 0; i < mask_num_qubits; i++) {
            const uint8_t *row_bytes = mask_packed.data() + i * row_stride;
            auto x_row = sim.sim.x_table[i];
            auto z_row = sim.sim.z_table[i];
            for (size_t b = 0; b < row_stride; b++) {
                uint8_t flip = row_bytes[b] & (b + 1 == row_stride ? tail_mask : 0xFFu);
                if (p_x) {
                    x_row.u8[b] ^= flip;
                }
                if (p_z) {
                    z_row.u8[b] ^= flip;
                }
            }
        }
    }
}

void flip_sim_append_measurement_flips(
    FlipSimulatorHandle &sim, size_t num_measurements, rust::Slice<const uint8_t> packed) {
    size_t batch_size = sim.sim.batch_size;
    size_t row_bytes = (batch_size + 7) / 8;
    if (row_bytes > 0 && num_measurements > std::numeric_limits<size_t>::max() / row_bytes) {
        throw std::invalid_argument("Measurement flip buffer size overflow.");
    }
    if (packed.size() != num_measurements * row_bytes) {
        throw std::invalid_argument("Measurement flip packed byte length mismatch.");
    }
    stim::CircuitStats stats{};
    stats.num_measurements = num_measurements;
    check_flip_growth(sim.sim, stats);
    uint8_t tail_mask = (batch_size & 7) ? static_cast<uint8_t>((1u << (batch_size & 7)) - 1) : 0xFFu;
    for (size_t k = 0; k < num_measurements; k++) {
        auto r = sim.sim.m_record.record_zero_result_to_edit();
        if (row_bytes > 0) {
            std::memcpy(r.u8, packed.data() + k * row_bytes, row_bytes);
            r.u8[row_bytes - 1] &= tail_mask;
        }
    }
}

rust::Vec<uint8_t> flip_sim_get_flips(
    const FlipSimulatorHandle &sim,
    uint8_t table_kind,
    bool has_major,
    size_t major_index,
    bool has_minor,
    size_t minor_index) {
    const stim::simd_bit_table<W> *table = nullptr;
    size_t num_major = 0;
    const char *major_name = "";
    switch (table_kind) {
        case 0:
            table = &sim.sim.m_record.storage;
            num_major = sim.sim.m_record.stored;
            major_name = "record_index";
            break;
        case 1:
            table = &sim.sim.det_record.storage;
            num_major = sim.sim.det_record.stored;
            major_name = "detector_index";
            break;
        case 2:
            table = &sim.sim.obs_record;
            num_major = static_cast<size_t>(sim.sim.num_observables);
            major_name = "observable_index";
            break;
        default:
            throw std::invalid_argument("Unknown flip table kind.");
    }
    size_t num_minor = sim.sim.batch_size;
    if (has_major && major_index >= num_major) {
        std::stringstream ss;
        ss << major_name << "=" << major_index << " out of range (len=" << num_major << ").";
        throw std::out_of_range(ss.str());
    }
    if (has_minor && minor_index >= num_minor) {
        std::stringstream ss;
        ss << "instance_index=" << minor_index << " out of range (batch_size=" << num_minor << ").";
        throw std::out_of_range(ss.str());
    }

    if (has_major && has_minor) {
        rust::Vec<uint8_t> out;
        out.push_back((*table)[major_index][minor_index] ? 1 : 0);
        return out;
    }
    if (has_major) {
        rust::Vec<uint8_t> out;
        size_t row_bytes = (num_minor + 7) / 8;
        if (row_bytes == 0) {
            return out;
        }
        out.reserve(row_bytes);
        const auto row = (*table)[major_index];
        uint8_t tail_mask = (num_minor & 7) ? static_cast<uint8_t>((1u << (num_minor & 7)) - 1) : 0xFFu;
        for (size_t b = 0; b + 1 < row_bytes; b++) {
            out.push_back(row.u8[b]);
        }
        out.push_back(row.u8[row_bytes - 1] & tail_mask);
        return out;
    }
    if (has_minor) {
        rust::Vec<uint8_t> out;
        out.reserve(num_major);
        for (size_t r = 0; r < num_major; r++) {
            out.push_back((*table)[r][minor_index] ? 1 : 0);
        }
        return out;
    }
    rust::Vec<uint8_t> out;
    size_t row_bytes = (num_minor + 7) / 8;
    if (num_major == 0 || row_bytes == 0) {
        return out;
    }
    if (num_major > std::numeric_limits<size_t>::max() / row_bytes) {
        throw std::overflow_error("Output bit table size overflow.");
    }
    out.reserve(num_major * row_bytes);
    uint8_t tail_mask = (num_minor & 7) ? static_cast<uint8_t>((1u << (num_minor & 7)) - 1) : 0xFFu;
    for (size_t major = 0; major < num_major; major++) {
        const auto row = (*table)[major];
        for (size_t b = 0; b + 1 < row_bytes; b++) {
            out.push_back(row.u8[b]);
        }
        out.push_back(row.u8[row_bytes - 1] & tail_mask);
    }
    return out;
}

void flip_sim_export_table_into(
    const FlipSimulatorHandle &sim, uint8_t table_kind, bool transpose, rust::Slice<uint8_t> out) {
    switch (table_kind) {
        case 0:
            pack_simd_table_into(sim.sim.x_table, sim.sim.num_qubits, sim.sim.batch_size, transpose, out);
            return;
        case 1:
            pack_simd_table_into(sim.sim.z_table, sim.sim.num_qubits, sim.sim.batch_size, transpose, out);
            return;
        case 2:
            pack_simd_table_into(
                sim.sim.m_record.storage, sim.sim.m_record.stored, sim.sim.batch_size, transpose, out);
            return;
        case 3:
            pack_simd_table_into(
                sim.sim.det_record.storage, sim.sim.det_record.stored, sim.sim.batch_size, transpose, out);
            return;
        case 4:
            pack_simd_table_into(
                sim.sim.obs_record, static_cast<size_t>(sim.sim.num_observables), sim.sim.batch_size, transpose, out);
            return;
        default:
            throw std::invalid_argument("Unknown export table kind.");
    }
}

rust::Vec<uint8_t> flip_sim_generate_bernoulli_unpacked(FlipSimulatorHandle &sim, size_t num_samples, float p) {
    check_probability(p);
    guard::check_bytes(num_samples, "This many samples");
    rust::Vec<uint8_t> out;
    out.reserve(num_samples);
    uint64_t stack[64];
    for (size_t k1 = 0; k1 < num_samples; k1 += 64 * 64) {
        size_t n2 = std::min(num_samples - k1, size_t{64 * 64});
        stim::biased_randomize_bits(p, stack, stack + (n2 + 63) / 64, sim.sim.rng);
        for (size_t k2 = 0; k2 < n2; k2++) {
            out.push_back(static_cast<uint8_t>((stack[k2 / 64] >> (k2 & 63)) & 1u));
        }
    }
    return out;
}

rust::Vec<uint8_t> flip_sim_generate_bernoulli_bit_packed(FlipSimulatorHandle &sim, size_t num_samples, float p) {
    check_probability(p);
    guard::check_bits(num_samples, "This many samples");
    size_t num_bytes = (num_samples + 7) / 8;
    rust::Vec<uint8_t> out;
    if (num_bytes == 0) {
        generate_biased_samples_bit_packed_contiguous(nullptr, 0, p, sim.sim.rng);
        return out;
    }
    std::vector<uint64_t> aligned_buf((num_bytes + 7) / 8, 0);
    uint8_t *raw = reinterpret_cast<uint8_t *>(aligned_buf.data());
    generate_biased_samples_bit_packed_contiguous(raw, num_bytes, p, sim.sim.rng);
    if (num_samples & 7) {
        raw[num_bytes - 1] &= static_cast<uint8_t>((1u << (num_samples & 7)) - 1);
    }
    out.reserve(num_bytes);
    for (size_t k = 0; k < num_bytes; k++) {
        out.push_back(raw[k]);
    }
    return out;
}

void flip_sim_generate_bernoulli_bit_packed_into(
    FlipSimulatorHandle &sim, size_t num_samples, float p, rust::Slice<uint8_t> out) {
    check_probability(p);
    guard::check_bits(num_samples, "This many samples");
    size_t num_bytes = (num_samples + 7) / 8;
    if (out.size() != num_bytes) {
        std::stringstream ss;
        ss << "Expected output buffer to have size " << num_bytes << " but its size is " << out.size() << ".";
        throw std::invalid_argument(ss.str());
    }
    if (num_bytes == 0) {
        generate_biased_samples_bit_packed_contiguous(nullptr, 0, p, sim.sim.rng);
        return;
    }
    generate_biased_samples_bit_packed_contiguous(out.data(), num_bytes, p, sim.sim.rng);
    if (num_samples & 7) {
        out[num_bytes - 1] &= static_cast<uint8_t>((1u << (num_samples & 7)) - 1);
    }
}

}  // namespace stimrs
