#include "stim_rs/sampling.h"

#include "stim-rs/src/ffi/base.rs.h"
#include "stim-rs/src/ffi/sampling.rs.h"

#include <algorithm>
#include <array>
#include <cstring>
#include <limits>
#include <sstream>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

#ifdef __clang__
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-copy-with-user-provided-copy"
#pragma clang diagnostic ignored "-Wunused-parameter"
#endif

#include "stim/io/measure_record_reader.h"
#include "stim/io/measure_record_writer.h"
#include "stim/io/raii_file.h"
#include "stim/io/stim_data_formats.h"
#include "stim/main_namespaced.h"
#include "stim/mem/simd_bit_table.h"
#include "stim/mem/simd_util.h"
#include "stim/simulators/frame_simulator_util.h"
#include "stim/simulators/measurements_to_detection_events.h"
#include "stim/simulators/tableau_simulator.h"

#ifdef __clang__
#pragma clang diagnostic pop
#endif

namespace stimrs {

namespace {

size_t sampling_checked_add(size_t a, size_t b) {
    if (b > std::numeric_limits<size_t>::max() - a) {
        throw std::overflow_error("Integer addition overflow.");
    }
    return a + b;
}

size_t sampling_checked_mul(size_t a, size_t b) {
    if (a != 0 && b > std::numeric_limits<size_t>::max() / a) {
        throw std::overflow_error("Integer multiplication overflow.");
    }
    return a * b;
}

size_t sampling_div_ceil_8(size_t bits) {
    return bits == 0 ? 0 : (bits - 1) / 8 + 1;
}

std::string_view sampling_to_sv(rust::Str s) {
    return std::string_view(s.data(), s.size());
}

void sampling_require_non_empty_path(std::string_view path, const char *label) {
    if (path.empty()) {
        throw std::invalid_argument(std::string(label) + " must not be empty.");
    }
    if (path.find('\0') != std::string_view::npos) {
        throw std::invalid_argument(std::string(label) + " must not contain interior NUL bytes.");
    }
}

stim::SampleFormat sampling_format_to_enum(std::string_view format) {
    const auto &map = stim::format_name_to_enum_map();
    auto found = map.find(format);
    if (found == map.end()) {
        std::stringstream msg;
        msg << "Unrecognized output format: '" << format << "'. Recognized formats are:\n";
        for (const auto &kv : map) {
            msg << "    " << kv.first << "\n";
        }
        throw std::invalid_argument(msg.str());
    }
    return found->second.id;
}

/// Bulk-copies a `(num_major, num_minor)` simd_bit_table directly into row-major packed bytes
/// of shape `(num_major, ceil(num_minor / 8))` (little-endian bit order within each byte).
void sampling_copy_table_direct_packed(
    const stim::simd_bit_table<W> &table,
    size_t num_major,
    size_t num_minor,
    uint8_t *dst,
    size_t dst_len) {
    size_t num_minor_bytes = sampling_div_ceil_8(num_minor);
    size_t required = sampling_checked_mul(num_major, num_minor_bytes);
    if (dst_len != required) {
        std::stringstream ss;
        ss << "Expected output buffer of " << required << " bytes, got " << dst_len << ".";
        throw std::invalid_argument(ss.str());
    }
    if (num_major == 0 || num_minor == 0) {
        return;
    }

    uint8_t mask = 0xFF;
    if (num_minor & 7) {
        mask = static_cast<uint8_t>((1u << (num_minor & 7)) - 1u);
    }

    for (size_t major = 0; major < num_major; major++) {
        auto row = table[major];
        uint8_t *row_dst = dst + major * num_minor_bytes;
        std::memcpy(row_dst, row.u8, num_minor_bytes);
        row_dst[num_minor_bytes - 1] &= mask;
    }
}

/// Fast 64x64 block transpose from `(table_shape0, table_shape1)` simd_bit_table into row-major
/// packed bytes of shape `(table_shape1, ceil(table_shape0 / 8))` (matches upstream #1117).
void sampling_copy_table_transposed_packed(
    const stim::simd_bit_table<W> &table,
    size_t table_shape0,
    size_t table_shape1,
    uint8_t *dst,
    size_t dst_len) {
    size_t num_major_bytes_in = sampling_div_ceil_8(table_shape0);
    size_t required = sampling_checked_mul(table_shape1, num_major_bytes_in);
    if (dst_len != required) {
        std::stringstream ss;
        ss << "Expected output buffer of " << required << " bytes, got " << dst_len << ".";
        throw std::invalid_argument(ss.str());
    }
    if (table_shape0 == 0 || table_shape1 == 0) {
        return;
    }

    std::array<uint64_t, 64> transpose_buffer;
    for (size_t b0 = 0; b0 < table_shape0; b0 += 64) {
        for (size_t b1 = 0; b1 < table_shape1; b1 += 64) {
            size_t n0 = std::min(size_t{64}, table_shape0 - b0);
            size_t n1 = std::min(size_t{64}, table_shape1 - b1);

            for (size_t d0 = 0; d0 < n0; d0++) {
                transpose_buffer[d0] = table[b0 + d0].u64[b1 / 64];
            }
            for (size_t d0 = n0; d0 < 64; d0++) {
                transpose_buffer[d0] = 0;
            }

            stim::inplace_transpose_64x64(transpose_buffer.data(), 1);

            uint8_t *row_out = dst + num_major_bytes_in * b1 + (b0 / 8);
#if defined(__BYTE_ORDER__) && __BYTE_ORDER__ == __ORDER_LITTLE_ENDIAN__
            if (n0 == 64) {
                for (size_t d1 = 0; d1 < n1; d1++) {
                    std::memcpy(row_out, &transpose_buffer[d1], 8);
                    row_out += num_major_bytes_in;
                }
            } else
#endif
            {
                for (size_t d1 = 0; d1 < n1; d1++) {
                    uint8_t *cell_out = row_out;
                    uint64_t word = transpose_buffer[d1];
                    for (size_t d0 = 0; d0 < n0; d0 += 8) {
                        *cell_out++ = static_cast<uint8_t>((word >> d0) & 0xFFu);
                    }
                    row_out += num_major_bytes_in;
                }
            }
        }
    }
}

/// Fast 64x64 block transpose from `(table_shape0, table_shape1)` simd_bit_table into row-major
/// packed bytes of shape `(table_shape1, ceil(table_shape0 / 8))`, XORing each row with `ref_sample`.
void sampling_copy_table_transposed_packed_xor_ref(
    const stim::simd_bit_table<W> &table,
    size_t table_shape0,
    size_t table_shape1,
    const stim::simd_bits<W> &ref_sample,
    uint8_t *dst,
    size_t dst_len) {
    size_t num_major_bytes_in = sampling_div_ceil_8(table_shape0);
    size_t required = sampling_checked_mul(table_shape1, num_major_bytes_in);
    if (dst_len != required) {
        std::stringstream ss;
        ss << "Expected output buffer of " << required << " bytes, got " << dst_len << ".";
        throw std::invalid_argument(ss.str());
    }
    if (table_shape0 == 0 || table_shape1 == 0) {
        return;
    }

    std::array<uint64_t, 64> transpose_buffer;
    for (size_t b0 = 0; b0 < table_shape0; b0 += 64) {
        size_t n0 = std::min(size_t{64}, table_shape0 - b0);
        uint64_t ref_word = ref_sample.u64[b0 / 64];
        if (n0 < 64) {
            ref_word &= (uint64_t{1} << n0) - 1u;
        }
        for (size_t b1 = 0; b1 < table_shape1; b1 += 64) {
            size_t n1 = std::min(size_t{64}, table_shape1 - b1);

            for (size_t d0 = 0; d0 < n0; d0++) {
                transpose_buffer[d0] = table[b0 + d0].u64[b1 / 64];
            }
            for (size_t d0 = n0; d0 < 64; d0++) {
                transpose_buffer[d0] = 0;
            }

            stim::inplace_transpose_64x64(transpose_buffer.data(), 1);

            uint8_t *row_out = dst + num_major_bytes_in * b1 + (b0 / 8);
#if defined(__BYTE_ORDER__) && __BYTE_ORDER__ == __ORDER_LITTLE_ENDIAN__
            if (n0 == 64) {
                for (size_t d1 = 0; d1 < n1; d1++) {
                    uint64_t word = transpose_buffer[d1] ^ ref_word;
                    std::memcpy(row_out, &word, 8);
                    row_out += num_major_bytes_in;
                }
            } else
#endif
            {
                for (size_t d1 = 0; d1 < n1; d1++) {
                    uint8_t *cell_out = row_out;
                    uint64_t word = transpose_buffer[d1] ^ ref_word;
                    for (size_t d0 = 0; d0 < n0; d0 += 8) {
                        *cell_out++ = static_cast<uint8_t>((word >> d0) & 0xFFu);
                    }
                    row_out += num_major_bytes_in;
                }
            }
        }
    }
}

/// Fast 64x64 block transpose from row-major packed `(num_shots, num_bits)` bytes into Stim's
/// `(num_bits, num_shots)` simd_bit_table.
stim::simd_bit_table<W> sampling_packed_row_major_to_transposed_simd_table(
    rust::Slice<const uint8_t> data, size_t num_shots, size_t num_bits) {
    size_t row_stride = sampling_div_ceil_8(num_bits);
    size_t expected_len = sampling_checked_mul(num_shots, row_stride);
    if (data.size() != expected_len) {
        std::stringstream ss;
        ss << "Expected " << expected_len << " packed bytes for (" << num_shots << ", " << num_bits
           << "), got " << data.size() << ".";
        throw std::invalid_argument(ss.str());
    }

    stim::simd_bit_table<W> result(num_bits, num_shots);
    if (num_shots == 0 || num_bits == 0) {
        return result;
    }

    const uint8_t *src = data.data();
    std::array<uint64_t, 64> transpose_buffer;
    for (size_t s0 = 0; s0 < num_shots; s0 += 64) {
        size_t ns = std::min(size_t{64}, num_shots - s0);
        for (size_t b0 = 0; b0 < num_bits; b0 += 64) {
            size_t nb = std::min(size_t{64}, num_bits - b0);
            size_t nbytes = sampling_div_ceil_8(nb);
            size_t byte_off = b0 / 8;

            for (size_t ds = 0; ds < ns; ds++) {
                const uint8_t *row_ptr = src + (s0 + ds) * row_stride + byte_off;
                uint64_t word = 0;
                for (size_t bi = 0; bi < nbytes; bi++) {
                    word |= static_cast<uint64_t>(row_ptr[bi]) << (bi * 8);
                }
                transpose_buffer[ds] = word;
            }
            for (size_t ds = ns; ds < 64; ds++) {
                transpose_buffer[ds] = 0;
            }

            stim::inplace_transpose_64x64(transpose_buffer.data(), 1);

            for (size_t db = 0; db < nb; db++) {
                result[b0 + db].u64[s0 / 64] = transpose_buffer[db];
            }
        }
    }

    return result;
}

/// Extracts a bit range `[bit_offset, bit_offset + bit_length)` from each shot in a packed buffer.
rust::Vec<uint8_t> sampling_extract_bit_slice_packed(
    const std::vector<uint8_t> &src,
    size_t num_shots,
    size_t src_stride_bytes,
    size_t bit_offset,
    size_t bit_length) {
    size_t dst_stride_bytes = sampling_div_ceil_8(bit_length);
    size_t total = sampling_checked_mul(num_shots, dst_stride_bytes);
    rust::Vec<uint8_t> out;
    out.reserve(total);
    if (num_shots == 0 || bit_length == 0) {
        return out;
    }

    std::vector<uint8_t> tmp(total, 0);
    uint8_t tail_mask = 0xFF;
    if (bit_length & 7) {
        tail_mask = static_cast<uint8_t>((1u << (bit_length & 7)) - 1u);
    }

    size_t byte_offset = bit_offset / 8;
    size_t bit_shift = bit_offset % 8;

    if (bit_shift == 0) {
        for (size_t s = 0; s < num_shots; s++) {
            uint8_t *row_dst = tmp.data() + s * dst_stride_bytes;
            const uint8_t *row_src = src.data() + s * src_stride_bytes + byte_offset;
            std::memcpy(row_dst, row_src, dst_stride_bytes);
            row_dst[dst_stride_bytes - 1] &= tail_mask;
        }
    } else {
        size_t inv_shift = 8 - bit_shift;
        for (size_t s = 0; s < num_shots; s++) {
            uint8_t *row_dst = tmp.data() + s * dst_stride_bytes;
            const uint8_t *row_src = src.data() + s * src_stride_bytes;
            for (size_t bi = 0; bi < dst_stride_bytes; bi++) {
                size_t src_idx = byte_offset + bi;
                uint8_t lo = row_src[src_idx] >> bit_shift;
                uint8_t hi = (src_idx + 1 < src_stride_bytes)
                                 ? static_cast<uint8_t>(row_src[src_idx + 1] << inv_shift)
                                 : 0;
                row_dst[bi] = static_cast<uint8_t>(lo | hi);
            }
            row_dst[dst_stride_bytes - 1] &= tail_mask;
        }
    }

    for (uint8_t b : tmp) {
        out.push_back(b);
    }
    return out;
}

}  // namespace

// ============================================================================
// CompiledMeasurementSampler
// ============================================================================

CompiledMeasurementSamplerHandle::CompiledMeasurementSamplerHandle(
    stim::simd_bits<W> ref_sample,
    stim::Circuit init_circuit,
    bool skip_reference_sample,
    std::mt19937_64 &&rng)
    : ref_sample(std::move(ref_sample)),
      circuit_stats(init_circuit.compute_stats()),
      circuit(std::move(init_circuit)),
      skip_reference_sample(skip_reference_sample),
      frame_sim(circuit_stats, stim::FrameSimulatorMode::STORE_MEASUREMENTS_TO_MEMORY, 0, std::move(rng)) {
}

std::unique_ptr<CompiledMeasurementSamplerHandle> sampling_measurement_sampler_new(
    const CircuitHandle &circuit,
    bool skip_reference_sample,
    uint64_t seed,
    bool use_seed,
    bool use_custom_ref,
    bool ref_is_packed,
    rust::Slice<const uint8_t> ref_bytes) {
    uint64_t num_bits = circuit.circuit.count_measurements();
    guard::check_bits(num_bits, "A reference sample of this many measurements");
    if (!skip_reference_sample) {
        guard::check_reference_sample(circuit.circuit);
    }
    if (!use_custom_ref) {
        stim::simd_bits<W> ref_sample =
            skip_reference_sample ? stim::simd_bits<W>(num_bits)
                                  : stim::TableauSimulator<W>::reference_sample_circuit(circuit.circuit);
        return std::make_unique<CompiledMeasurementSamplerHandle>(
            std::move(ref_sample), circuit.circuit, skip_reference_sample, make_rng(seed, use_seed));
    }

    if (skip_reference_sample) {
        throw std::invalid_argument("skip_reference_sample is true but reference_sample was provided.");
    }

    stim::simd_bits<W> ref_sample(num_bits);
    if (ref_is_packed) {
        size_t expected_bytes = sampling_div_ceil_8(num_bits);
        if (ref_bytes.size() != expected_bytes) {
            std::stringstream ss;
            ss << "Expected " << expected_bytes << " bit-packed bytes for " << num_bits
               << " measurements, got " << ref_bytes.size() << ".";
            throw std::invalid_argument(ss.str());
        }
        if (expected_bytes > 0) {
            std::memcpy(ref_sample.u8, ref_bytes.data(), expected_bytes);
            if (num_bits & 7) {
                ref_sample.u8[expected_bytes - 1] &= static_cast<uint8_t>((1u << (num_bits & 7)) - 1u);
            }
        }
    } else {
        if (ref_bytes.size() != num_bits) {
            std::stringstream ss;
            ss << "Expected " << num_bits << " reference sample bits, got " << ref_bytes.size() << ".";
            throw std::invalid_argument(ss.str());
        }
        for (size_t k = 0; k < num_bits; k++) {
            ref_sample[k] = ref_bytes[k] != 0;
        }
    }

    return std::make_unique<CompiledMeasurementSamplerHandle>(
        std::move(ref_sample), circuit.circuit, false, make_rng(seed, use_seed));
}

size_t sampling_measurement_sampler_num_measurements(const CompiledMeasurementSamplerHandle &sampler) {
    return sampler.circuit_stats.num_measurements;
}

bool sampling_measurement_sampler_skip_reference_sample(const CompiledMeasurementSamplerHandle &sampler) {
    return sampler.skip_reference_sample;
}

rust::String sampling_measurement_sampler_circuit_str(const CompiledMeasurementSamplerHandle &sampler) {
    return rust::String(sampler.circuit.str());
}

void sampling_measurement_sampler_sample_into_packed(
    CompiledMeasurementSamplerHandle &sampler, size_t shots, rust::Slice<uint8_t> out) {
    size_t num_measurements = sampler.circuit_stats.num_measurements;
    size_t required = sampling_checked_mul(shots, sampling_div_ceil_8(num_measurements));
    if (out.size() != required) {
        std::stringstream ss;
        ss << "Expected output buffer of " << required << " bytes, got " << out.size() << ".";
        throw std::invalid_argument(ss.str());
    }
    guard::check_frame_simulation(sampler.circuit, shots, "Sampling this many shots");

    sampler.frame_sim.configure_for(
        sampler.circuit_stats, stim::FrameSimulatorMode::STORE_MEASUREMENTS_TO_MEMORY, shots);
    sampler.frame_sim.reset_all();
    sampler.frame_sim.do_circuit(sampler.circuit);

    const auto &meas_data = sampler.frame_sim.m_record.storage;
    if (sampler.ref_sample.not_zero()) {
        sampling_copy_table_transposed_packed_xor_ref(
            meas_data, num_measurements, shots, sampler.ref_sample, out.data(), out.size());
    } else {
        sampling_copy_table_transposed_packed(
            meas_data, num_measurements, shots, out.data(), out.size());
    }
}

void sampling_measurement_sampler_sample_write(
    CompiledMeasurementSamplerHandle &sampler,
    size_t shots,
    rust::Str filepath,
    rust::Str format) {
    auto path_sv = sampling_to_sv(filepath);
    sampling_require_non_empty_path(path_sv, "filepath");
    auto fmt = sampling_format_to_enum(sampling_to_sv(format));
    stim::RaiiFile out(path_sv, "wb");
    stim::sample_batch_measurements_writing_results_to_disk<W>(
        sampler.circuit, sampler.ref_sample, shots, out.f, fmt, sampler.frame_sim.rng);
}

// ============================================================================
// CompiledDetectorSampler
// ============================================================================

CompiledDetectorSamplerHandle::CompiledDetectorSamplerHandle(
    stim::Circuit init_circuit, std::mt19937_64 &&rng)
    : circuit_stats(init_circuit.compute_stats()),
      circuit(std::move(init_circuit)),
      frame_sim(circuit_stats, stim::FrameSimulatorMode::STORE_DETECTIONS_TO_MEMORY, 0, std::move(rng)) {
}

std::unique_ptr<CompiledDetectorSamplerHandle> sampling_detector_sampler_new(
    const CircuitHandle &circuit, uint64_t seed, bool use_seed) {
    return std::make_unique<CompiledDetectorSamplerHandle>(circuit.circuit, make_rng(seed, use_seed));
}

size_t sampling_detector_sampler_num_detectors(const CompiledDetectorSamplerHandle &sampler) {
    return sampler.circuit_stats.num_detectors;
}

size_t sampling_detector_sampler_num_observables(const CompiledDetectorSamplerHandle &sampler) {
    return sampler.circuit_stats.num_observables;
}

rust::String sampling_detector_sampler_circuit_str(const CompiledDetectorSamplerHandle &sampler) {
    return rust::String(sampler.circuit.str());
}

void sampling_detector_sampler_sample_into_packed(
    CompiledDetectorSamplerHandle &sampler,
    size_t shots,
    bool prepend_observables,
    bool append_observables,
    bool transposed,
    rust::Slice<uint8_t> dets_out,
    bool write_obs,
    rust::Slice<uint8_t> obs_out) {
    size_t num_det_bits = sampler.circuit_stats.num_detectors;
    if (prepend_observables) {
        num_det_bits = sampling_checked_add(num_det_bits, sampler.circuit_stats.num_observables);
    }
    if (append_observables) {
        num_det_bits = sampling_checked_add(num_det_bits, sampler.circuit_stats.num_observables);
    }

    size_t expected_dets_bytes = transposed
                                     ? sampling_checked_mul(num_det_bits, sampling_div_ceil_8(shots))
                                     : sampling_checked_mul(shots, sampling_div_ceil_8(num_det_bits));
    if (dets_out.size() != expected_dets_bytes) {
        std::stringstream ss;
        ss << "dets_out byte length mismatch: expected " << expected_dets_bytes << ", got " << dets_out.size() << ".";
        throw std::invalid_argument(ss.str());
    }

    if (write_obs) {
        size_t num_obs = sampler.circuit_stats.num_observables;
        size_t expected_obs_bytes = transposed
                                        ? sampling_checked_mul(num_obs, sampling_div_ceil_8(shots))
                                        : sampling_checked_mul(shots, sampling_div_ceil_8(num_obs));
        if (obs_out.size() != expected_obs_bytes) {
            std::stringstream ss;
            ss << "obs_out byte length mismatch: expected " << expected_obs_bytes << ", got " << obs_out.size() << ".";
            throw std::invalid_argument(ss.str());
        }
    }

    guard::check_frame_simulation(
        sampler.circuit_stats.num_qubits,
        sampler.circuit_stats.max_lookback,
        sampler.circuit_stats.num_detectors,
        sampler.circuit_stats.num_observables,
        shots,
        "Sampling this many shots");
    sampler.frame_sim.configure_for(
        sampler.circuit_stats, stim::FrameSimulatorMode::STORE_DETECTIONS_TO_MEMORY, shots);
    sampler.frame_sim.reset_all();
    sampler.frame_sim.do_circuit(sampler.circuit);

    const auto &det_data = sampler.frame_sim.det_record.storage;
    const auto &obs_data = sampler.frame_sim.obs_record;

    // Stim's internal layout is (detector, shot).
    // Public API transposed=false wants (shot, detector) => 64x64 block transpose.
    // Public API transposed=true wants (detector, shot) => direct bulk row memcpy.
    if (write_obs) {
        if (transposed) {
            sampling_copy_table_direct_packed(
                obs_data, sampler.circuit_stats.num_observables, shots, obs_out.data(), obs_out.size());
        } else {
            sampling_copy_table_transposed_packed(
                obs_data, sampler.circuit_stats.num_observables, shots, obs_out.data(), obs_out.size());
        }
    }

    if (append_observables || prepend_observables) {
        size_t num_concat = sampler.circuit_stats.num_detectors;
        stim::simd_bit_table<W> concat_data = det_data;
        if (append_observables) {
            concat_data = concat_data.concat_major(obs_data, num_concat, sampler.circuit_stats.num_observables);
            num_concat += sampler.circuit_stats.num_observables;
        }
        if (prepend_observables) {
            concat_data = obs_data.concat_major(concat_data, sampler.circuit_stats.num_observables, num_concat);
            num_concat += sampler.circuit_stats.num_observables;
        }
        if (transposed) {
            sampling_copy_table_direct_packed(concat_data, num_concat, shots, dets_out.data(), dets_out.size());
        } else {
            sampling_copy_table_transposed_packed(concat_data, num_concat, shots, dets_out.data(), dets_out.size());
        }
    } else {
        if (transposed) {
            sampling_copy_table_direct_packed(
                det_data, sampler.circuit_stats.num_detectors, shots, dets_out.data(), dets_out.size());
        } else {
            sampling_copy_table_transposed_packed(
                det_data, sampler.circuit_stats.num_detectors, shots, dets_out.data(), dets_out.size());
        }
    }
}

void sampling_detector_sampler_sample_write(
    CompiledDetectorSamplerHandle &sampler,
    size_t shots,
    rust::Str filepath,
    rust::Str format,
    bool prepend_observables,
    bool append_observables,
    bool has_obs_out,
    rust::Str obs_out_filepath,
    rust::Str obs_out_format) {
    auto path_sv = sampling_to_sv(filepath);
    sampling_require_non_empty_path(path_sv, "filepath");
    auto fmt = sampling_format_to_enum(sampling_to_sv(format));
    auto parsed_obs_fmt = sampling_format_to_enum(sampling_to_sv(obs_out_format));

    std::string_view obs_path_sv;
    if (has_obs_out) {
        obs_path_sv = sampling_to_sv(obs_out_filepath);
        sampling_require_non_empty_path(obs_path_sv, "obs_out_filepath");
    }

    // Upstream falls back to streaming in batches of one word when a full batch is too large, but
    // still keeps one row per qubit and per observable (and per output bit when observables are
    // joined to the detectors).
    const auto &stats = sampler.circuit_stats;
    guard::check_table(stats.num_qubits, W, "Sampling a circuit with this many qubits");
    guard::check_table(stats.num_observables, W, "Sampling a circuit with this many observables");
    if (prepend_observables || append_observables) {
        guard::check_table(
            guard::sat_add(stats.num_detectors, stats.num_observables), W,
            "Sampling a circuit with this many detectors and observables");
    }
    stim::RaiiFile out(path_sv, "wb");
    stim::RaiiFile obs_out(obs_path_sv, "wb");
    stim::sample_batch_detection_events_writing_results_to_disk<W>(
        sampler.circuit,
        shots,
        prepend_observables,
        append_observables,
        out.f,
        fmt,
        sampler.frame_sim.rng,
        obs_out.f,
        parsed_obs_fmt);
}

// ============================================================================
// CompiledMeasurementsToDetectionEventsConverter
// ============================================================================

CompiledM2dConverterHandle::CompiledM2dConverterHandle(
    stim::simd_bits<W> ref_sample,
    stim::Circuit circuit,
    bool skip_reference_sample)
    : skip_reference_sample(skip_reference_sample),
      ref_sample(std::move(ref_sample)),
      circuit_stats(circuit.compute_stats()),
      circuit(std::move(circuit)) {
}

std::unique_ptr<CompiledM2dConverterHandle> sampling_m2d_new(
    const CircuitHandle &circuit, bool skip_reference_sample) {
    guard::check_bits(circuit.circuit.count_measurements(), "A reference sample of this many measurements");
    if (!skip_reference_sample) {
        guard::check_reference_sample(circuit.circuit);
    }
    stim::simd_bits<W> ref_sample =
        skip_reference_sample ? stim::simd_bits<W>(circuit.circuit.count_measurements())
                              : stim::TableauSimulator<W>::reference_sample_circuit(circuit.circuit);
    return std::make_unique<CompiledM2dConverterHandle>(
        std::move(ref_sample), circuit.circuit, skip_reference_sample);
}

size_t sampling_m2d_num_measurements(const CompiledM2dConverterHandle &converter) {
    return converter.circuit_stats.num_measurements;
}

size_t sampling_m2d_num_detectors(const CompiledM2dConverterHandle &converter) {
    return converter.circuit_stats.num_detectors;
}

size_t sampling_m2d_num_observables(const CompiledM2dConverterHandle &converter) {
    return converter.circuit_stats.num_observables;
}

size_t sampling_m2d_num_sweep_bits(const CompiledM2dConverterHandle &converter) {
    return converter.circuit_stats.num_sweep_bits;
}

bool sampling_m2d_skip_reference_sample(const CompiledM2dConverterHandle &converter) {
    return converter.skip_reference_sample;
}

rust::String sampling_m2d_circuit_str(const CompiledM2dConverterHandle &converter) {
    return rust::String(converter.circuit.str());
}

void sampling_m2d_convert_into_packed(
    const CompiledM2dConverterHandle &converter,
    size_t num_shots,
    rust::Slice<const uint8_t> measurements,
    bool has_sweep_bits,
    rust::Slice<const uint8_t> sweep_bits,
    bool append_observables,
    rust::Slice<uint8_t> dets_out,
    bool separate_observables,
    rust::Slice<uint8_t> obs_out) {
    size_t num_det = converter.circuit_stats.num_detectors;
    size_t num_obs = converter.circuit_stats.num_observables;
    size_t num_det_out = append_observables ? sampling_checked_add(num_det, num_obs) : num_det;
    size_t expected_det_bytes = sampling_checked_mul(num_shots, sampling_div_ceil_8(num_det_out));
    if (dets_out.size() != expected_det_bytes) {
        std::stringstream ss;
        ss << "dets_out byte length mismatch: expected " << expected_det_bytes << ", got " << dets_out.size() << ".";
        throw std::invalid_argument(ss.str());
    }
    if (separate_observables) {
        size_t expected_obs_bytes = sampling_checked_mul(num_shots, sampling_div_ceil_8(num_obs));
        if (obs_out.size() != expected_obs_bytes) {
            std::stringstream ss;
            ss << "obs_out byte length mismatch: expected " << expected_obs_bytes << ", got " << obs_out.size() << ".";
            throw std::invalid_argument(ss.str());
        }
    }

    guard::check_frame_simulation(
        std::max<uint64_t>(converter.circuit_stats.num_qubits, converter.circuit_stats.num_sweep_bits),
        converter.circuit_stats.num_measurements,
        num_det,
        num_obs,
        num_shots,
        "Converting this many shots");
    stim::simd_bit_table<W> meas_table = sampling_packed_row_major_to_transposed_simd_table(
        measurements, num_shots, converter.circuit_stats.num_measurements);

    stim::simd_bit_table<W> sweep_table(0, num_shots);
    if (has_sweep_bits) {
        sweep_table = sampling_packed_row_major_to_transposed_simd_table(
            sweep_bits, num_shots, converter.circuit_stats.num_sweep_bits);
    }

    bool compute_obs = append_observables || separate_observables;
    size_t num_intermediate = compute_obs ? sampling_checked_add(num_det, num_obs) : num_det;
    stim::simd_bit_table<W> out_table(num_intermediate, num_shots);
    stim::measurements_to_detection_events_helper<W>(
        meas_table,
        sweep_table,
        out_table,
        converter.circuit.aliased_noiseless_circuit(),
        converter.circuit_stats,
        converter.ref_sample,
        compute_obs);

    if (separate_observables) {
        stim::simd_bit_table<W> obs_table(num_obs, num_shots);
        for (size_t obs = 0; obs < num_obs; obs++) {
            auto obs_slice = out_table[num_det + obs];
            obs_table[obs] = obs_slice;
            if (!append_observables) {
                obs_slice.clear();
            }
        }
        sampling_copy_table_transposed_packed(obs_table, num_obs, num_shots, obs_out.data(), obs_out.size());
    }

    sampling_copy_table_transposed_packed(out_table, num_det_out, num_shots, dets_out.data(), dets_out.size());
}

void sampling_m2d_convert_file(
    const CompiledM2dConverterHandle &converter,
    rust::Str measurements_filepath,
    rust::Str measurements_format,
    bool has_sweep_bits,
    rust::Str sweep_bits_filepath,
    rust::Str sweep_bits_format,
    rust::Str detection_events_filepath,
    rust::Str detection_events_format,
    bool append_observables,
    bool has_obs_out,
    rust::Str obs_out_filepath,
    rust::Str obs_out_format) {
    auto meas_path_sv = sampling_to_sv(measurements_filepath);
    auto det_path_sv = sampling_to_sv(detection_events_filepath);
    sampling_require_non_empty_path(meas_path_sv, "measurements_filepath");
    sampling_require_non_empty_path(det_path_sv, "detection_events_filepath");

    std::string_view sweep_path_sv;
    if (has_sweep_bits) {
        sweep_path_sv = sampling_to_sv(sweep_bits_filepath);
        sampling_require_non_empty_path(sweep_path_sv, "sweep_bits_filepath");
    }

    std::string_view obs_path_sv;
    if (has_obs_out) {
        obs_path_sv = sampling_to_sv(obs_out_filepath);
        sampling_require_non_empty_path(obs_path_sv, "obs_out_filepath");
    }

    auto format_in = sampling_format_to_enum(sampling_to_sv(measurements_format));
    auto format_sweep = sampling_format_to_enum(sampling_to_sv(sweep_bits_format));
    auto format_out = sampling_format_to_enum(sampling_to_sv(detection_events_format));
    auto format_obs_out = sampling_format_to_enum(sampling_to_sv(obs_out_format));

    guard::check_hits_file(meas_path_sv, format_in, converter.circuit_stats.num_measurements, UINT64_MAX);
    if (has_sweep_bits) {
        guard::check_hits_file(sweep_path_sv, format_sweep, converter.circuit_stats.num_sweep_bits, UINT64_MAX);
    }
    // Upstream converts in batches of 1024 shots held in memory.
    guard::check_frame_simulation(
        converter.circuit_stats.num_qubits, converter.circuit_stats.num_measurements,
        guard::sat_add(converter.circuit_stats.num_detectors, converter.circuit_stats.num_observables),
        converter.circuit_stats.num_observables, 1024, "Converting measurements of this circuit");
    guard::check_table(converter.circuit_stats.num_sweep_bits, 1024, "Converting this many sweep bits");
    stim::RaiiFile file_in(meas_path_sv, "rb");
    stim::RaiiFile obs_out(obs_path_sv, "wb");
    stim::RaiiFile sweep_in(sweep_path_sv, "rb");
    stim::RaiiFile detections_out(det_path_sv, "wb");

    // Copy ref_sample locally so converter stays strictly immutable (thread-safe).
    stim::simd_bits<W> ref_copy = converter.ref_sample;
    stim::stream_measurements_to_detection_events_helper<W>(
        file_in.f,
        format_in,
        sweep_in.f,
        format_sweep,
        detections_out.f,
        format_out,
        converter.circuit.aliased_noiseless_circuit(),
        converter.circuit_stats,
        append_observables,
        ref_copy,
        obs_out.f,
        format_obs_out);
}

// ============================================================================
// Shot data file I/O
// ============================================================================

SamplingShotReadResult sampling_read_shot_data_file(
    rust::Str path,
    rust::Str format,
    size_t num_measurements,
    size_t num_detectors,
    size_t num_observables) {
    auto path_sv = sampling_to_sv(path);
    sampling_require_non_empty_path(path_sv, "path");
    auto parsed_format = sampling_format_to_enum(sampling_to_sv(format));

    size_t num_bits_per_shot =
        sampling_checked_add(sampling_checked_add(num_measurements, num_detectors), num_observables);
    size_t num_bytes_per_shot = sampling_div_ceil_8(num_bits_per_shot);
    uint8_t tail_mask = 0xFF;
    if (num_bits_per_shot & 7) {
        tail_mask = static_cast<uint8_t>((1u << (num_bits_per_shot & 7)) - 1u);
    }

    guard::check_bits(num_bits_per_shot, "A shot of this many bits");
    rust::Vec<uint8_t> out;
    size_t num_shots = 0;
    {
        stim::RaiiFile f(path_sv, "rb");
        auto reader = stim::MeasureRecordReader<W>::make(
            f.f, parsed_format, num_measurements, num_detectors, num_observables);
        stim::simd_bits<W> buffer(num_bits_per_shot);
        while (reader->start_and_read_entire_record(buffer)) {
            if (num_bytes_per_shot > 0) {
                buffer.u8[num_bytes_per_shot - 1] &= tail_mask;
                for (size_t i = 0; i < num_bytes_per_shot; i++) {
                    out.push_back(buffer.u8[i]);
                }
            }
            num_shots++;
        }
    }

    SamplingShotReadResult result;
    result.num_shots = num_shots;
    result.data = std::move(out);
    return result;
}

SamplingShotReadSeparateResult sampling_read_shot_data_file_separate(
    rust::Str path,
    rust::Str format,
    size_t num_measurements,
    size_t num_detectors,
    size_t num_observables) {
    auto path_sv = sampling_to_sv(path);
    sampling_require_non_empty_path(path_sv, "path");
    auto parsed_format = sampling_format_to_enum(sampling_to_sv(format));

    size_t det_bits = sampling_checked_add(num_measurements, num_detectors);
    size_t num_bits_per_shot = sampling_checked_add(det_bits, num_observables);
    size_t num_bytes_per_shot = sampling_div_ceil_8(num_bits_per_shot);

    guard::check_bits(num_bits_per_shot, "A shot of this many bits");
    std::vector<uint8_t> full_buffer;
    size_t num_shots = 0;
    {
        stim::RaiiFile f(path_sv, "rb");
        auto reader = stim::MeasureRecordReader<W>::make(
            f.f, parsed_format, num_measurements, num_detectors, num_observables);
        stim::simd_bits<W> buffer(num_bits_per_shot);
        while (reader->start_and_read_entire_record(buffer)) {
            if (num_bytes_per_shot > 0) {
                full_buffer.insert(full_buffer.end(), buffer.u8, buffer.u8 + num_bytes_per_shot);
            }
            num_shots++;
        }
    }

    SamplingShotReadSeparateResult result;
    result.num_shots = num_shots;
    result.dets = sampling_extract_bit_slice_packed(full_buffer, num_shots, num_bytes_per_shot, 0, det_bits);
    result.obs = sampling_extract_bit_slice_packed(
        full_buffer, num_shots, num_bytes_per_shot, det_bits, num_observables);
    return result;
}

void sampling_write_shot_data_file(
    size_t num_shots,
    rust::Slice<const uint8_t> data,
    rust::Str path,
    rust::Str format,
    size_t num_measurements,
    size_t num_detectors,
    size_t num_observables) {
    auto path_sv = sampling_to_sv(path);
    sampling_require_non_empty_path(path_sv, "path");
    auto parsed_format = sampling_format_to_enum(sampling_to_sv(format));

    if (num_measurements != 0 && (num_detectors != 0 || num_observables != 0)) {
        throw std::invalid_argument("Cannot specify both num_measurements and (num_detectors or num_observables).");
    }

    size_t num_bits_per_shot =
        sampling_checked_add(sampling_checked_add(num_measurements, num_detectors), num_observables);
    guard::check_table(num_bits_per_shot, num_shots, "Writing this many shots");
    stim::simd_bit_table<W> buffer =
        sampling_packed_row_major_to_transposed_simd_table(data, num_shots, num_bits_per_shot);

    stim::RaiiFile f(path_sv, "wb");
    stim::simd_bits<W> unused(0);
    stim::write_table_data<W>(
        f.f,
        num_shots,
        num_bits_per_shot,
        unused,
        buffer,
        parsed_format,
        num_measurements == 0 ? 'D' : 'M',
        num_measurements == 0 ? 'L' : 'M',
        num_measurements + num_detectors);
}

// ============================================================================
// CLI main
// ============================================================================

int32_t sampling_main(rust::Slice<const rust::String> args) {
    if (args.size() >= static_cast<size_t>(std::numeric_limits<int>::max())) {
        throw std::invalid_argument("Too many command line arguments.");
    }
    std::vector<std::string> owned;
    owned.reserve(args.size());
    for (const auto &arg : args) {
        std::string_view sv(arg.data(), arg.size());
        if (sv.find('\0') != std::string_view::npos) {
            throw std::invalid_argument("Command line argument must not contain interior NUL bytes.");
        }
        owned.emplace_back(sv);
    }

    std::vector<const char *> argv;
    argv.reserve(owned.size() + 1);
    argv.push_back("stim");
    for (const auto &s : owned) {
        argv.push_back(s.c_str());
    }
    return static_cast<int32_t>(stim::main(static_cast<int>(argv.size()), argv.data()));
}

}  // namespace stimrs
