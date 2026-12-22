#include "stim_rs/dem_ops.h"

#include "stim-rs/src/ffi/base.rs.h"
#include "stim-rs/src/ffi/dem_ops.rs.h"

#include <algorithm>
#include <array>
#include <cctype>
#include <cmath>
#include <cstring>
#include <limits>
#include <set>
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

#include "stim/io/raii_file.h"
#include "stim/io/stim_data_formats.h"
#include "stim/mem/simd_util.h"
#include "stim/search/search.h"

#ifdef __clang__
#pragma clang diagnostic pop
#endif

namespace stimrs {

namespace {

constexpr uint8_t KIND_TARGET_RELATIVE_DETECTOR = 0;
constexpr uint8_t KIND_TARGET_OBSERVABLE = 1;
constexpr uint8_t KIND_TARGET_SEPARATOR = 2;

constexpr uint8_t KIND_INST_ERROR = 0;
constexpr uint8_t KIND_INST_SHIFT_DETECTORS = 1;
constexpr uint8_t KIND_INST_DETECTOR = 2;
constexpr uint8_t KIND_INST_LOGICAL_OBSERVABLE = 3;
constexpr uint8_t KIND_INST_REPEAT_BLOCK = 4;

std::string_view to_sv(rust::Str s) {
    return std::string_view(s.data(), s.size());
}

void check_valid_path(std::string_view path, const char *role) {
    if (path.empty()) {
        throw std::invalid_argument(std::string("Empty file path for ") + role + ".");
    }
    if (path.find('\0') != std::string_view::npos) {
        throw std::invalid_argument(std::string("File path for ") + role + " contains a NUL byte.");
    }
}

DemOpsTarget from_stim_target(const stim::DemTarget &t) {
    if (t.is_separator()) {
        return DemOpsTarget{KIND_TARGET_SEPARATOR, 0};
    }
    if (t.is_relative_detector_id()) {
        return DemOpsTarget{KIND_TARGET_RELATIVE_DETECTOR, t.val()};
    }
    if (t.is_observable_id()) {
        return DemOpsTarget{KIND_TARGET_OBSERVABLE, t.val()};
    }
    throw std::invalid_argument("Unrecognized DemTarget.");
}

stim::DemTarget to_stim_target(const DemOpsTarget &t) {
    switch (t.kind) {
        case KIND_TARGET_RELATIVE_DETECTOR:
            return stim::DemTarget::relative_detector_id(t.value);
        case KIND_TARGET_OBSERVABLE:
            return stim::DemTarget::observable_id(t.value);
        case KIND_TARGET_SEPARATOR:
            return stim::DemTarget::separator();
        default:
            throw std::invalid_argument("Unknown DemTarget kind.");
    }
}

uint8_t from_stim_inst_type(stim::DemInstructionType type) {
    switch (type) {
        case stim::DemInstructionType::DEM_ERROR:
            return KIND_INST_ERROR;
        case stim::DemInstructionType::DEM_SHIFT_DETECTORS:
            return KIND_INST_SHIFT_DETECTORS;
        case stim::DemInstructionType::DEM_DETECTOR:
            return KIND_INST_DETECTOR;
        case stim::DemInstructionType::DEM_LOGICAL_OBSERVABLE:
            return KIND_INST_LOGICAL_OBSERVABLE;
        case stim::DemInstructionType::DEM_REPEAT_BLOCK:
            return KIND_INST_REPEAT_BLOCK;
        default:
            throw std::invalid_argument("Unknown DemInstructionType.");
    }
}

stim::DemInstructionType to_stim_inst_type(uint8_t kind) {
    switch (kind) {
        case KIND_INST_ERROR:
            return stim::DemInstructionType::DEM_ERROR;
        case KIND_INST_SHIFT_DETECTORS:
            return stim::DemInstructionType::DEM_SHIFT_DETECTORS;
        case KIND_INST_DETECTOR:
            return stim::DemInstructionType::DEM_DETECTOR;
        case KIND_INST_LOGICAL_OBSERVABLE:
            return stim::DemInstructionType::DEM_LOGICAL_OBSERVABLE;
        case KIND_INST_REPEAT_BLOCK:
            return stim::DemInstructionType::DEM_REPEAT_BLOCK;
        default:
            throw std::invalid_argument("Unknown DemInstructionKind.");
    }
}

DemOpsInstruction convert_instruction(
    const stim::DetectorErrorModel &host, const stim::DemInstruction &inst) {
    DemOpsInstruction out;
    out.kind = from_stim_inst_type(inst.type);
    out.args.reserve(inst.arg_data.size());
    for (double a : inst.arg_data) {
        out.args.push_back(a);
    }
    if (inst.type == stim::DemInstructionType::DEM_SHIFT_DETECTORS) {
        out.shift_targets.reserve(inst.target_data.size());
        for (const auto &t : inst.target_data) {
            out.shift_targets.push_back(t.data);
        }
    } else if (inst.type == stim::DemInstructionType::DEM_REPEAT_BLOCK) {
        out.repeat_count = inst.repeat_block_rep_count();
        const auto &block = inst.repeat_block_body(host);
        out.body.reserve(block.instructions.size());
        for (const auto &child : block.instructions) {
            out.body.push_back(convert_instruction(block, child));
        }
    } else {
        out.targets.reserve(inst.target_data.size());
        for (const auto &t : inst.target_data) {
            out.targets.push_back(from_stim_target(t));
        }
    }
    out.tag.reserve(inst.tag.size());
    for (char c : inst.tag) {
        out.tag.push_back(static_cast<uint8_t>(c));
    }
    if (inst.type != stim::DemInstructionType::DEM_REPEAT_BLOCK) {
        out.repeat_count = 0;
    }
    return out;
}

stim::SampleFormat parse_sample_format(std::string_view format) {
    const auto &map = stim::format_name_to_enum_map();
    auto it = map.find(format);
    if (it == map.end()) {
        std::stringstream msg;
        msg << "Unrecognized output format: '" << format << "'. Recognized formats are:\n";
        for (const auto &kv : map) {
            msg << "    " << kv.first << "\n";
        }
        throw std::invalid_argument(msg.str());
    }
    return it->second.id;
}

size_t expect_size_t(uint64_t value, const char *what) {
    if (value > std::numeric_limits<size_t>::max()) {
        throw std::overflow_error(std::string(what) + " exceeds platform size_t range.");
    }
    return static_cast<size_t>(value);
}

// Verifies that flattening detector shifts cannot overflow stim::MAX_DET (2^62 - 1),
// which would otherwise silently turn detector targets into observable/separator targets
// or cause validation failures inside Stim's flattened() / iter_flatten_error_instructions().
/// Detector shift and largest detector id (relative to the start) of a DEM, computed in one
/// linear pass. Values saturate at 2^100 so that 2^64 x 2^64 products can't wrap.
struct DetectorShiftSummary {
    unsigned __int128 shift = 0;
    bool has_detector = false;
    unsigned __int128 max_detector = 0;
};

unsigned __int128 shift_sat(unsigned __int128 v) {
    constexpr unsigned __int128 cap = static_cast<unsigned __int128>(1) << 100;
    return v > cap ? cap : v;
}

DetectorShiftSummary summarize_detector_shifts(const stim::DetectorErrorModel &model) {
    DetectorShiftSummary out;
    auto see = [&](unsigned __int128 id) {
        id = shift_sat(id);
        if (!out.has_detector || id > out.max_detector) {
            out.max_detector = id;
        }
        out.has_detector = true;
    };
    for (const auto &op : model.instructions) {
        switch (op.type) {
            case stim::DemInstructionType::DEM_SHIFT_DETECTORS:
                if (!op.target_data.empty()) {
                    out.shift = shift_sat(out.shift + op.target_data[0].data);
                }
                break;
            case stim::DemInstructionType::DEM_DETECTOR:
            case stim::DemInstructionType::DEM_ERROR:
                for (const auto &t : op.target_data) {
                    if (t.is_relative_detector_id()) {
                        see(out.shift + t.raw_id());
                    }
                }
                break;
            case stim::DemInstructionType::DEM_REPEAT_BLOCK: {
                uint64_t reps = op.repeat_block_rep_count();
                if (reps == 0) {
                    break;
                }
                DetectorShiftSummary body = summarize_detector_shifts(op.repeat_block_body(model));
                if (body.has_detector) {
                    // The last iteration starts after (reps - 1) body shifts.
                    see(out.shift + shift_sat(body.shift * (reps - 1)) + body.max_detector);
                }
                out.shift = shift_sat(out.shift + shift_sat(body.shift * reps));
                break;
            }
            case stim::DemInstructionType::DEM_LOGICAL_OBSERVABLE:
                break;
            default:
                throw std::invalid_argument("Unrecognized DEM instruction type.");
        }
    }
    return out;
}

/// Throws if flattening `model` starting at detector offset `cur_shift` would produce a detector
/// id or shift above stim::MAX_DET; otherwise advances `cur_shift` past the model. Shifts are
/// non-negative, so the largest shift seen is the final one.
void check_detector_shift_bounds(const stim::DetectorErrorModel &model, uint64_t &cur_shift) {
    DetectorShiftSummary summary = summarize_detector_shifts(model);
    unsigned __int128 end_shift = static_cast<unsigned __int128>(cur_shift) + summary.shift;
    if (end_shift > stim::MAX_DET) {
        throw std::overflow_error("Detector index shift exceeds maximum detector id (2^62 - 1).");
    }
    if (summary.has_detector && static_cast<unsigned __int128>(cur_shift) + summary.max_detector > stim::MAX_DET) {
        throw std::overflow_error("Shifted detector index exceeds maximum detector id (2^62 - 1).");
    }
    cur_shift = static_cast<uint64_t>(end_shift);
}

/// Number of error instructions after flattening, saturating at UINT64_MAX. Upstream's
/// `count_errors` multiplies repeat counts without an overflow check, so nested repeats can wrap
/// the count (and the sampler's error buffer) down to almost nothing.
uint64_t count_errors_saturating(const stim::DetectorErrorModel &model) {
    uint64_t total = 0;
    for (const auto &op : model.instructions) {
        if (op.type == stim::DemInstructionType::DEM_ERROR) {
            total = stimrs::guard::sat_add(total, 1);
        } else if (op.type == stim::DemInstructionType::DEM_REPEAT_BLOCK) {
            total = stimrs::guard::sat_add(
                total,
                stimrs::guard::sat_mul(op.repeat_block_rep_count(), count_errors_saturating(op.repeat_block_body(model))));
        }
    }
    return total;
}

/// Throws unless the DEM sampler's three bit tables can be allocated for `stripes` shots.
void check_dem_sampler_tables(
    uint64_t num_detectors, uint64_t num_observables, uint64_t num_errors, uint64_t stripes) {
    stimrs::guard::check_table(num_detectors, stripes, "The detector sample buffer");
    stimrs::guard::check_table(num_observables, stripes, "The observable sample buffer");
    stimrs::guard::check_table(num_errors, stripes, "The error sample buffer");
}

std::string format_coord_list(const std::vector<double> &coords) {
    std::stringstream ss;
    ss << "[";
    bool first = true;
    for (double value : coords) {
        if (!first) {
            ss << ", ";
        }
        ss << value;
        first = false;
    }
    ss << "]";
    return ss.str();
}

// Transposes a (num_items, num_stripes) simd_bit_table directly into a caller-provided
// shot-major bit-packed buffer of shape (shots, ceil(num_items / 8)) (little-endian bit order).
void transpose_table_into_bit_packed(
    const stim::simd_bit_table<W> &table,
    size_t num_items,
    size_t shots,
    rust::Slice<uint8_t> out) {
    size_t row_bytes = (num_items + 7) / 8;
    size_t total_bytes = shots * row_bytes;
    if (out.size() != total_bytes) {
        std::stringstream ss;
        ss << "Expected output buffer of " << total_bytes << " bytes, got " << out.size() << ".";
        throw std::invalid_argument(ss.str());
    }
    if (num_items == 0 || shots == 0) {
        return;
    }

    uint8_t *base = out.data();
    std::array<uint64_t, 64> transpose_buffer;
    for (size_t b0 = 0; b0 < num_items; b0 += 64) {
        size_t n0 = std::min(size_t{64}, num_items - b0);
        for (size_t b1 = 0; b1 < shots; b1 += 64) {
            size_t n1 = std::min(size_t{64}, shots - b1);

            for (size_t d0 = 0; d0 < n0; ++d0) {
                transpose_buffer[d0] = table[b0 + d0].u64[b1 / 64];
            }
            for (size_t d0 = n0; d0 < 64; ++d0) {
                transpose_buffer[d0] = 0;
            }

            stim::inplace_transpose_64x64(transpose_buffer.data(), 1);

            uint8_t *row_out = base + b1 * row_bytes + (b0 / 8);
#if defined(__BYTE_ORDER__) && __BYTE_ORDER__ == __ORDER_LITTLE_ENDIAN__
            if (n0 == 64) {
                for (size_t d1 = 0; d1 < n1; ++d1) {
                    std::memcpy(row_out, &transpose_buffer[d1], 8);
                    row_out += row_bytes;
                }
            } else
#endif
            {
                for (size_t d1 = 0; d1 < n1; ++d1) {
                    uint8_t *cell_out = row_out;
                    uint64_t word = transpose_buffer[d1];
                    for (size_t d0 = 0; d0 < n0; d0 += 8) {
                        *cell_out++ = static_cast<uint8_t>((word >> d0) & 0xFF);
                    }
                    row_out += row_bytes;
                }
            }
        }
    }
}

void build_stim_targets(
    stim::DemInstructionType type,
    rust::Slice<const DemOpsTarget> targets,
    rust::Slice<const uint64_t> shift_targets,
    std::vector<stim::DemTarget> &out) {
    if (type == stim::DemInstructionType::DEM_SHIFT_DETECTORS) {
        out.reserve(shift_targets.size());
        for (uint64_t s : shift_targets) {
            out.push_back(stim::DemTarget{s});
        }
    } else {
        out.reserve(targets.size());
        for (const auto &t : targets) {
            out.push_back(to_stim_target(t));
        }
    }
}

void check_finite_probability(stim::DemInstructionType type, rust::Slice<const double> args) {
    if (type == stim::DemInstructionType::DEM_ERROR && args.size() == 1) {
        double p = args[0];
        if (!(p >= 0.0 && p <= 1.0)) {
            throw std::invalid_argument(
                "'error' instruction argument must be a probability (0 to 1) but got " +
                std::to_string(p));
        }
    }
}

}  // namespace

DemSamplerHandle::DemSamplerHandle(stim::DemSampler<W> sampler) : sampler(std::move(sampler)) {
}

DemOpsTarget dem_ops_target_from_text(rust::Str text) {
    return from_stim_target(stim::DemTarget::from_text(to_sv(text)));
}

DemOpsTarget dem_ops_target_relative_detector_id(uint64_t id) {
    return from_stim_target(stim::DemTarget::relative_detector_id(id));
}

DemOpsTarget dem_ops_target_logical_observable_id(uint64_t id) {
    return from_stim_target(stim::DemTarget::observable_id(id));
}

DemOpsInstruction dem_ops_instruction_from_text(rust::Str text) {
    guard::check_text_nesting(text.data(), text.size(), "Instruction text");
    stim::DetectorErrorModel host;
    host.append_from_text(to_sv(text));
    if (host.instructions.size() != 1 ||
        host.instructions[0].type == stim::DemInstructionType::DEM_REPEAT_BLOCK) {
        throw std::invalid_argument("Given text didn't parse to a single DemInstruction.");
    }
    return convert_instruction(host, host.instructions[0]);
}

DemOpsInstruction dem_ops_instruction_validate(
    rust::Str name,
    rust::Slice<const double> args,
    rust::Slice<const DemOpsTarget> targets,
    rust::Slice<const uint64_t> shift_targets,
    bool has_non_shift_targets,
    bool has_shift_targets,
    rust::Str tag) {
    std::string lower;
    lower.reserve(name.size());
    for (char c : to_sv(name)) {
        lower.push_back(static_cast<char>(std::tolower(static_cast<unsigned char>(c))));
    }
    stim::DemInstructionType type;
    if (lower == "error") {
        type = stim::DemInstructionType::DEM_ERROR;
    } else if (lower == "shift_detectors") {
        type = stim::DemInstructionType::DEM_SHIFT_DETECTORS;
    } else if (lower == "detector") {
        type = stim::DemInstructionType::DEM_DETECTOR;
    } else if (lower == "logical_observable") {
        type = stim::DemInstructionType::DEM_LOGICAL_OBSERVABLE;
    } else {
        throw std::invalid_argument("Unrecognized instruction name '" + lower + "'.");
    }

    if (type == stim::DemInstructionType::DEM_SHIFT_DETECTORS) {
        if (has_non_shift_targets) {
            throw std::invalid_argument(
                "Instruction '" + lower + "' only takes unsigned integer targets.");
        }
    } else {
        if (has_shift_targets) {
            throw std::invalid_argument(
                "Instruction '" + lower +
                "' only takes stim.target_relative_detector_id(k), "
                "stim.target_logical_observable_id(k), "
                "stim.target_separator() targets.");
        }
    }

    check_finite_probability(type, args);

    std::vector<double> arg_vec(args.begin(), args.end());
    std::vector<stim::DemTarget> target_vec;
    build_stim_targets(type, targets, shift_targets, target_vec);
    std::string_view tag_sv = to_sv(tag);
    stim::DemInstruction inst{arg_vec, target_vec, tag_sv, type};
    inst.validate();

    stim::DetectorErrorModel dummy;
    return convert_instruction(dummy, inst);
}

rust::String dem_ops_instruction_str(
    uint8_t kind,
    rust::Slice<const double> args,
    rust::Slice<const DemOpsTarget> targets,
    rust::Slice<const uint64_t> shift_targets,
    rust::Str tag) {
    stim::DemInstructionType type = to_stim_inst_type(kind);
    if (type == stim::DemInstructionType::DEM_REPEAT_BLOCK) {
        throw std::invalid_argument("Cannot format repeat block as a single DemInstruction.");
    }
    std::vector<double> arg_vec(args.begin(), args.end());
    std::vector<stim::DemTarget> target_vec;
    build_stim_targets(type, targets, shift_targets, target_vec);
    stim::DemInstruction inst{arg_vec, target_vec, to_sv(tag), type};
    return rust::String(inst.str());
}

size_t dem_ops_len(const DetectorErrorModelHandle &model) {
    return model.dem.instructions.size();
}

uint64_t dem_ops_num_detectors(const DetectorErrorModelHandle &model) {
    return model.dem.count_detectors();
}

uint64_t dem_ops_num_observables(const DetectorErrorModelHandle &model) {
    return model.dem.count_observables();
}

uint64_t dem_ops_num_errors(const DetectorErrorModelHandle &model) {
    return model.dem.count_errors();
}

uint64_t dem_ops_total_detector_shift(const DetectorErrorModelHandle &model) {
    return model.dem.total_detector_shift();
}

void dem_ops_clear(DetectorErrorModelHandle &model) {
    model.dem.clear();
}

bool dem_ops_item_is_repeat(const DetectorErrorModelHandle &model, size_t index) {
    if (index >= model.dem.instructions.size()) {
        throw std::out_of_range(
            "Index " + std::to_string(index) + " not in range for detector error model of length " +
            std::to_string(model.dem.instructions.size()) + ".");
    }
    return model.dem.instructions[index].type == stim::DemInstructionType::DEM_REPEAT_BLOCK;
}

DemOpsInstruction dem_ops_get_instruction(const DetectorErrorModelHandle &model, size_t index) {
    if (index >= model.dem.instructions.size()) {
        throw std::out_of_range(
            "Index " + std::to_string(index) + " not in range for detector error model of length " +
            std::to_string(model.dem.instructions.size()) + ".");
    }
    const auto &op = model.dem.instructions[index];
    if (op.type == stim::DemInstructionType::DEM_REPEAT_BLOCK) {
        throw std::invalid_argument("Entry at index is a repeat block, not a DemInstruction.");
    }
    return convert_instruction(model.dem, op);
}

DemOpsRepeatMeta dem_ops_get_repeat_meta(const DetectorErrorModelHandle &model, size_t index) {
    if (index >= model.dem.instructions.size()) {
        throw std::out_of_range(
            "Index " + std::to_string(index) + " not in range for detector error model of length " +
            std::to_string(model.dem.instructions.size()) + ".");
    }
    const auto &op = model.dem.instructions[index];
    if (op.type != stim::DemInstructionType::DEM_REPEAT_BLOCK) {
        throw std::invalid_argument("Entry at index is not a repeat block.");
    }
    DemOpsRepeatMeta meta;
    meta.repeat_count = op.repeat_block_rep_count();
    meta.tag.reserve(op.tag.size());
    for (char c : op.tag) {
        meta.tag.push_back(static_cast<uint8_t>(c));
    }
    return meta;
}

std::unique_ptr<DetectorErrorModelHandle> dem_ops_get_repeat_body(
    const DetectorErrorModelHandle &model, size_t index) {
    if (index >= model.dem.instructions.size()) {
        throw std::out_of_range(
            "Index " + std::to_string(index) + " not in range for detector error model of length " +
            std::to_string(model.dem.instructions.size()) + ".");
    }
    const auto &op = model.dem.instructions[index];
    if (op.type != stim::DemInstructionType::DEM_REPEAT_BLOCK) {
        throw std::invalid_argument("Entry at index is not a repeat block.");
    }
    return std::make_unique<DetectorErrorModelHandle>(op.repeat_block_body(model.dem));
}

std::unique_ptr<DetectorErrorModelHandle> dem_ops_slice(
    const DetectorErrorModelHandle &model, int64_t start, int64_t step, int64_t slice_length) {
    if (slice_length < 0) {
        throw std::invalid_argument("Slice length cannot be negative.");
    }
    if (slice_length == 0) {
        return std::make_unique<DetectorErrorModelHandle>(stim::DetectorErrorModel());
    }
    size_t len = model.dem.instructions.size();
    if (start < 0 || static_cast<size_t>(start) >= len) {
        throw std::out_of_range("Slice start index out of range.");
    }
    __int128 last = static_cast<__int128>(start) +
                    static_cast<__int128>(step) * static_cast<__int128>(slice_length - 1);
    if (last < 0 || static_cast<unsigned __int128>(last) >= len) {
        throw std::out_of_range("Slice end index out of range.");
    }
    return std::make_unique<DetectorErrorModelHandle>(model.dem.py_get_slice(start, step, slice_length));
}

std::unique_ptr<DetectorErrorModelHandle> dem_ops_add(
    const DetectorErrorModelHandle &lhs, const DetectorErrorModelHandle &rhs) {
    return std::make_unique<DetectorErrorModelHandle>(lhs.dem + rhs.dem);
}

void dem_ops_iadd(DetectorErrorModelHandle &lhs, const DetectorErrorModelHandle &rhs) {
    lhs.dem += rhs.dem;
}

std::unique_ptr<DetectorErrorModelHandle> dem_ops_mul(const DetectorErrorModelHandle &model, uint64_t reps) {
    size_t r = expect_size_t(reps, "repetition count");
    if (r > 1) {
        guard::check_circuit_depth(guard::dem_depth(model.dem) + 1, "Repeating this detector error model");
    }
    return std::make_unique<DetectorErrorModelHandle>(model.dem * r);
}

void dem_ops_imul(DetectorErrorModelHandle &model, uint64_t reps) {
    size_t r = expect_size_t(reps, "repetition count");
    if (r > 1) {
        guard::check_circuit_depth(guard::dem_depth(model.dem) + 1, "Repeating this detector error model");
    }
    model.dem *= r;
}

std::unique_ptr<DetectorErrorModelHandle> dem_ops_without_tags(const DetectorErrorModelHandle &model) {
    return std::make_unique<DetectorErrorModelHandle>(model.dem.without_tags());
}

std::unique_ptr<DetectorErrorModelHandle> dem_ops_flattened(const DetectorErrorModelHandle &model) {
    uint64_t cur_shift = 0;
    check_detector_shift_bounds(model.dem, cur_shift);
    return std::make_unique<DetectorErrorModelHandle>(model.dem.flattened());
}

std::unique_ptr<DetectorErrorModelHandle> dem_ops_rounded(const DetectorErrorModelHandle &model, uint8_t digits) {
    return std::make_unique<DetectorErrorModelHandle>(model.dem.rounded(digits));
}

rust::Vec<DemOpsInstruction> dem_ops_instructions(const DetectorErrorModelHandle &model) {
    rust::Vec<DemOpsInstruction> out;
    out.reserve(model.dem.instructions.size());
    for (const auto &inst : model.dem.instructions) {
        out.push_back(convert_instruction(model.dem, inst));
    }
    return out;
}

rust::Vec<DemOpsInstruction> dem_ops_flattened_instructions(const DetectorErrorModelHandle &model) {
    uint64_t cur_shift = 0;
    check_detector_shift_bounds(model.dem, cur_shift);
    rust::Vec<DemOpsInstruction> out;
    model.dem.iter_flatten_error_instructions([&](const stim::DemInstruction &inst) {
        out.push_back(convert_instruction(model.dem, inst));
    });
    return out;
}

rust::Vec<DemOpsDetectorCoordinates> dem_ops_get_detector_coordinates(
    const DetectorErrorModelHandle &model, rust::Slice<const uint64_t> only, bool has_only) {
    std::set<uint64_t> indices;
    if (!has_only) {
        uint64_t total = model.dem.count_detectors();
        stimrs::guard::check_index_set(total, "Listing the coordinates of every detector");
        for (uint64_t k = 0; k < total; ++k) {
            indices.insert(k);
        }
    } else {
        for (uint64_t idx : only) {
            indices.insert(idx);
        }
    }
    auto coords = model.dem.get_detector_coordinates(indices);
    rust::Vec<DemOpsDetectorCoordinates> out;
    out.reserve(coords.size());
    for (auto &entry : coords) {
        DemOpsDetectorCoordinates row;
        row.detector = entry.first;
        row.coords.reserve(entry.second.size());
        for (double v : entry.second) {
            row.coords.push_back(v);
        }
        out.push_back(std::move(row));
    }
    return out;
}

DemOpsFinalShift dem_ops_final_detector_and_coord_shift(const DetectorErrorModelHandle &model) {
    auto result = model.dem.final_detector_and_coord_shift();
    DemOpsFinalShift shift;
    shift.detector_shift = result.first;
    shift.coord_shift.reserve(result.second.size());
    for (double v : result.second) {
        shift.coord_shift.push_back(v);
    }
    return shift;
}

rust::String dem_ops_layout_str(const DetectorErrorModelHandle &model) {
    std::stringstream ss;
    ss << "# detector layout\n";
    std::set<uint64_t> include;
    uint64_t total = model.dem.count_detectors();
    stimrs::guard::check_index_set(total, "Listing the coordinates of every detector");
    for (uint64_t k = 0; k < total; ++k) {
        include.insert(k);
    }
    auto coords = model.dem.get_detector_coordinates(include);
    if (coords.empty()) {
        ss << "# (no detectors)\n";
    } else {
        for (const auto &entry : coords) {
            ss << "D" << entry.first << " " << format_coord_list(entry.second) << "\n";
        }
    }
    return rust::String(ss.str());
}

rust::String dem_ops_hint_str(const DetectorErrorModelHandle &model) {
    auto result = model.dem.final_detector_and_coord_shift();
    std::stringstream ss;
    ss << "# total_detectors " << model.dem.count_detectors() << "\n";
    ss << "# detector_shift " << result.first << "\n";
    ss << "# coord_shift " << format_coord_list(result.second) << "\n";
    return rust::String(ss.str());
}

std::unique_ptr<DetectorErrorModelHandle> dem_ops_shortest_graphlike_error(
    const DetectorErrorModelHandle &model, bool ignore_ungraphlike_errors) {
    return std::make_unique<DetectorErrorModelHandle>(
        stim::shortest_graphlike_undetectable_logical_error(model.dem, ignore_ungraphlike_errors));
}



void dem_ops_append_instruction(
    DetectorErrorModelHandle &model,
    uint8_t kind,
    rust::Slice<const double> args,
    rust::Slice<const DemOpsTarget> targets,
    rust::Slice<const uint64_t> shift_targets,
    rust::Str tag) {
    stim::DemInstructionType type = to_stim_inst_type(kind);
    if (type == stim::DemInstructionType::DEM_REPEAT_BLOCK) {
        throw std::invalid_argument("Cannot append repeat block via append_instruction.");
    }
    check_finite_probability(type, args);
    std::vector<double> arg_vec(args.begin(), args.end());
    std::vector<stim::DemTarget> target_vec;
    build_stim_targets(type, targets, shift_targets, target_vec);
    model.dem.append_dem_instruction(stim::DemInstruction{arg_vec, target_vec, to_sv(tag), type});
}

std::unique_ptr<DemSamplerHandle> dem_ops_sampler_create(
    const DetectorErrorModelHandle &model, uint64_t seed, bool use_seed) {
    uint64_t start_shift = 0;
    check_detector_shift_bounds(model.dem, start_shift);
    check_dem_sampler_tables(
        model.dem.count_detectors(), model.dem.count_observables(), count_errors_saturating(model.dem), 1024);
    expect_size_t(model.dem.count_detectors(), "num_detectors");
    expect_size_t(model.dem.count_observables(), "num_observables");
    expect_size_t(model.dem.count_errors(), "num_errors");
    return std::make_unique<DemSamplerHandle>(
        stim::DemSampler<W>(model.dem, make_rng(seed, use_seed), 1024));
}

uint64_t dem_ops_sampler_num_detectors(const DemSamplerHandle &sampler) {
    return sampler.sampler.num_detectors;
}

uint64_t dem_ops_sampler_num_observables(const DemSamplerHandle &sampler) {
    return sampler.sampler.num_observables;
}

uint64_t dem_ops_sampler_num_errors(const DemSamplerHandle &sampler) {
    return sampler.sampler.num_errors;
}

void dem_ops_sampler_sample_into_packed(
    DemSamplerHandle &handle,
    size_t shots,
    bool return_errors,
    bool has_replay,
    rust::Slice<const uint8_t> replay_bytes,
    size_t replay_rows,
    size_t replay_cols,
    rust::Slice<uint8_t> det_out,
    rust::Slice<uint8_t> obs_out,
    rust::Slice<uint8_t> err_out) {
    auto &s = handle.sampler;
    size_t num_det = static_cast<size_t>(s.num_detectors);
    size_t num_obs = static_cast<size_t>(s.num_observables);
    size_t num_err = static_cast<size_t>(s.num_errors);

    if (has_replay) {
        if (replay_rows != shots) {
            throw std::invalid_argument("recorded_errors_to_replay.shape[0] != shots");
        }
        if (replay_cols != num_err) {
            std::stringstream ss;
            ss << "Expected " << num_err << " errors per shot, but recorded_errors_to_replay has "
               << replay_cols << " columns.";
            throw std::invalid_argument(ss.str());
        }
        size_t expected_row_bytes = (num_err + 7) / 8;
        if (shots > 0 && expected_row_bytes > 0 &&
            (shots > std::numeric_limits<size_t>::max() / expected_row_bytes ||
             replay_bytes.size() != shots * expected_row_bytes)) {
            throw std::invalid_argument("recorded_errors_to_replay byte buffer has unexpected length.");
        }
    }

    check_dem_sampler_tables(num_det, num_obs, num_err, shots);
    s.set_min_stripes(shots);
    if (has_replay) {
        s.err_buffer.clear();
        size_t row_bytes = (num_err + 7) / 8;
        for (size_t shot = 0; shot < shots; ++shot) {
            const uint8_t *row_ptr = replay_bytes.data() + shot * row_bytes;
            for (size_t b = 0; b < row_bytes; ++b) {
                uint8_t v = row_ptr[b];
                if (v == 0) {
                    continue;
                }
                for (size_t bit = 0; bit < 8; ++bit) {
                    size_t err_idx = b * 8 + bit;
                    if (err_idx >= num_err) {
                        break;
                    }
                    if ((v >> bit) & 1) {
                        s.err_buffer[err_idx][shot] = true;
                    }
                }
            }
        }
    }

    s.resample(has_replay);

    transpose_table_into_bit_packed(s.det_buffer, num_det, shots, det_out);
    transpose_table_into_bit_packed(s.obs_buffer, num_obs, shots, obs_out);
    if (return_errors) {
        transpose_table_into_bit_packed(s.err_buffer, num_err, shots, err_out);
    }
}

void dem_ops_sampler_sample_write(
    DemSamplerHandle &handle,
    size_t shots,
    rust::Str det_out_file,
    bool has_det_out,
    rust::Str det_out_format,
    rust::Str obs_out_file,
    bool has_obs_out,
    rust::Str obs_out_format,
    rust::Str err_out_file,
    bool has_err_out,
    rust::Str err_out_format,
    rust::Str replay_err_in_file,
    bool has_replay_err_in,
    rust::Str replay_err_in_format) {
    stim::SampleFormat det_fmt = parse_sample_format(to_sv(det_out_format));
    stim::SampleFormat obs_fmt = parse_sample_format(to_sv(obs_out_format));
    stim::SampleFormat err_fmt = parse_sample_format(to_sv(err_out_format));
    stim::SampleFormat replay_fmt = parse_sample_format(to_sv(replay_err_in_format));

    if (has_det_out) {
        check_valid_path(to_sv(det_out_file), "det_out_file");
    }
    if (has_obs_out) {
        check_valid_path(to_sv(obs_out_file), "obs_out_file");
    }
    if (has_err_out) {
        check_valid_path(to_sv(err_out_file), "err_out_file");
    }
    if (has_replay_err_in) {
        check_valid_path(to_sv(replay_err_in_file), "replay_err_in_file");
        guard::check_hits_file(to_sv(replay_err_in_file), replay_fmt, handle.sampler.num_errors, shots);
    }

    stim::RaiiFile fd = has_det_out ? stim::RaiiFile(to_sv(det_out_file), "wb") : stim::RaiiFile(nullptr);
    stim::RaiiFile fo = has_obs_out ? stim::RaiiFile(to_sv(obs_out_file), "wb") : stim::RaiiFile(nullptr);
    stim::RaiiFile feo = has_err_out ? stim::RaiiFile(to_sv(err_out_file), "wb") : stim::RaiiFile(nullptr);
    stim::RaiiFile fei =
        has_replay_err_in ? stim::RaiiFile(to_sv(replay_err_in_file), "rb") : stim::RaiiFile(nullptr);

    if (shots > 0 && handle.sampler.num_stripes == 0) {
        handle.sampler.set_min_stripes(1024);
    }

    handle.sampler.sample_write(
        shots,
        fd.f,
        det_fmt,
        fo.f,
        obs_fmt,
        feo.f,
        err_fmt,
        fei.f,
        replay_fmt);
}

}  // namespace stimrs
