#include "stim_rs/circuit_ops.h"

#include "stim-rs/src/ffi/base.rs.h"
#include "stim-rs/src/ffi/circuit_ops.rs.h"

#include <cmath>
#include <cstdint>
#include <limits>
#include <map>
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

#include "stim/circuit/circuit.h"
#include "stim/circuit/circuit_instruction.h"
#include "stim/circuit/gate_target.h"
#include "stim/gates/gates.h"
#include "stim/gen/circuit_gen_params.h"
#include "stim/gen/gen_color_code.h"
#include "stim/gen/gen_rep_code.h"
#include "stim/gen/gen_surface_code.h"
#include "stim/mem/bit_ref.h"
#include "stim/mem/simd_bits.h"
#include "stim/simulators/tableau_simulator.h"
#include "stim/util_top/count_determined_measurements.h"
#include "stim/util_top/simplified_circuit.h"
#include "stim/util_top/transform_without_feedback.h"

#ifdef __clang__
#pragma clang diagnostic pop
#endif

namespace {

std::string_view to_sv(rust::Str s) {
    return std::string_view(s.data(), s.size());
}

std::string_view to_sv(const rust::String &s) {
    return std::string_view(s.data(), s.size());
}

void validate_unsigned_int_args_finite(const stim::Gate &gate, stim::SpanRef<const double> args) {
    if (gate.flags & stim::GATE_ARGS_ARE_UNSIGNED_INTEGERS) {
        for (double p : args) {
            if (!std::isfinite(p) || p < 0.0 || p > static_cast<double>(UINT64_MAX >> 1)) {
                throw std::invalid_argument(
                    "Gate " + std::string(gate.name) +
                    " only takes finite non-negative integer arguments.");
            }
        }
    }
}

stimrs::RawInstruction to_raw_instruction(const stim::CircuitInstruction &op) {
    stimrs::RawInstruction raw;
    std::string_view gate_name = stim::GATE_DATA[op.gate_type].name;
    raw.name = rust::String(gate_name.data(), gate_name.size());
    raw.targets.reserve(op.targets.size());
    for (const auto &t : op.targets) {
        raw.targets.push_back(t.data);
    }
    raw.args.reserve(op.args.size());
    for (double a : op.args) {
        raw.args.push_back(a);
    }
    raw.tag = rust::String(op.tag.data(), op.tag.size());
    return raw;
}

struct OwnedStimInstruction {
    stim::GateType gate_type;
    std::vector<stim::GateTarget> targets;
    std::vector<double> args;
    std::string tag;

    stim::CircuitInstruction as_ref() const {
        return stim::CircuitInstruction(gate_type, args, targets, tag);
    }
};

OwnedStimInstruction from_raw_instruction(const stimrs::RawInstruction &raw) {
    const stim::Gate &gate = stim::GATE_DATA.at(to_sv(raw.name));
    if (gate.id == stim::GateType::REPEAT) {
        throw std::invalid_argument(
            "REPEAT blocks cannot be represented as a CircuitInstruction; use CircuitRepeatBlock.");
    }
    OwnedStimInstruction out;
    out.gate_type = gate.id;
    out.targets.reserve(raw.targets.size());
    for (uint32_t t : raw.targets) {
        out.targets.push_back(stim::GateTarget{t});
    }
    out.args.assign(raw.args.begin(), raw.args.end());
    out.tag.assign(raw.tag.data(), raw.tag.size());
    return out;
}

rust::Vec<uint8_t> copy_bits_vec(
    const stim::simd_bits<stimrs::W> &bits, size_t count, bool bit_packed) {
    rust::Vec<uint8_t> out;
    if (bit_packed) {
        size_t byte_len = (count + 7) / 8;
        out.reserve(byte_len);
        for (size_t byte_index = 0; byte_index < byte_len; ++byte_index) {
            uint8_t byte = 0;
            for (size_t bit = 0; bit < 8; ++bit) {
                size_t idx = (byte_index * 8) + bit;
                if (idx >= count) {
                    break;
                }
                if (bits[idx]) {
                    byte |= static_cast<uint8_t>(1u << bit);
                }
            }
            out.push_back(byte);
        }
    } else {
        out.reserve(count);
        for (size_t k = 0; k < count; ++k) {
            out.push_back(bits[k] ? 1 : 0);
        }
    }
    return out;
}

}  // namespace

namespace stimrs {

RawInstruction circuit_ops_instruction_new(
    rust::Str name,
    rust::Slice<const uint32_t> targets,
    rust::Slice<const double> args,
    rust::Str tag) {
    const stim::Gate &gate = stim::GATE_DATA.at(to_sv(name));
    if (gate.id == stim::GateType::REPEAT) {
        throw std::invalid_argument(
            "REPEAT blocks cannot be constructed as a CircuitInstruction; use CircuitRepeatBlock.");
    }
    std::vector<stim::GateTarget> stim_targets;
    stim_targets.reserve(targets.size());
    for (uint32_t t : targets) {
        stim_targets.push_back(stim::GateTarget{t});
    }
    std::vector<double> stim_args(args.begin(), args.end());
    std::string_view tag_sv = to_sv(tag);
    stim::CircuitInstruction inst(gate.id, stim_args, stim_targets, tag_sv);
    validate_unsigned_int_args_finite(gate, inst.args);
    inst.validate();
    return to_raw_instruction(inst);
}

RawInstruction circuit_ops_instruction_from_str(rust::Str text) {
    guard::check_text_nesting(text.data(), text.size(), "Instruction text");
    stim::Circuit host;
    host.append_from_text(to_sv(text));
    guard::check_circuit_args(host, "Instruction text");
    if (host.operations.size() != 1 || host.operations[0].gate_type == stim::GateType::REPEAT) {
        throw std::invalid_argument("Given text didn't parse to a single CircuitInstruction.");
    }
    return to_raw_instruction(host.operations[0]);
}

rust::String circuit_ops_instruction_str(const RawInstruction &instruction) {
    OwnedStimInstruction owned = from_raw_instruction(instruction);
    return rust::String(owned.as_ref().str());
}

uint64_t circuit_ops_instruction_num_measurements(const RawInstruction &instruction) {
    OwnedStimInstruction owned = from_raw_instruction(instruction);
    return owned.as_ref().count_measurement_results();
}

rust::Vec<CircuitOpsTargetGroup> circuit_ops_instruction_target_groups(
    const RawInstruction &instruction) {
    OwnedStimInstruction owned = from_raw_instruction(instruction);
    rust::Vec<CircuitOpsTargetGroup> results;
    owned.as_ref().for_combined_target_groups([&](std::span<const stim::GateTarget> group) {
        CircuitOpsTargetGroup out_group;
        for (const auto &g : group) {
            if (!g.is_combiner()) {
                out_group.targets.push_back(g.data);
            }
        }
        results.push_back(std::move(out_group));
    });
    return results;
}

rust::Vec<uint32_t> circuit_ops_pauli_string_to_targets(const PauliStringHandle &ps) {
    rust::Vec<uint32_t> out;
    bool first = true;
    ps.value.value.ref().for_each_active_pauli([&](size_t q) {
        if (q > stim::TARGET_VALUE_MASK) {
            throw std::invalid_argument("PauliString qubit index exceeds GateTarget maximum.");
        }
        if (!first) {
            out.push_back(stim::GateTarget::combiner().data);
        }
        first = false;
        out.push_back(
            stim::GateTarget::pauli_xz(
                static_cast<uint32_t>(q), ps.value.value.xs[q], ps.value.value.zs[q])
                .data);
    });
    if (first) {
        throw std::invalid_argument("Don't know how to target an empty stim.PauliString");
    }
    return out;
}

size_t circuit_ops_len(const CircuitHandle &circuit) {
    return circuit.circuit.operations.size();
}

size_t circuit_ops_num_qubits(const CircuitHandle &circuit) {
    return circuit.circuit.count_qubits();
}

size_t circuit_ops_num_sweep_bits(const CircuitHandle &circuit) {
    return circuit.circuit.count_sweep_bits();
}

uint64_t circuit_ops_num_ticks(const CircuitHandle &circuit) {
    return circuit.circuit.count_ticks();
}

bool circuit_ops_item_is_repeat(const CircuitHandle &circuit, size_t index) {
    if (index >= circuit.circuit.operations.size()) {
        throw std::out_of_range("Circuit index out of range.");
    }
    return circuit.circuit.operations[index].gate_type == stim::GateType::REPEAT;
}

RawInstruction circuit_ops_get_instruction(const CircuitHandle &circuit, size_t index) {
    if (index >= circuit.circuit.operations.size()) {
        throw std::out_of_range("Circuit index out of range.");
    }
    const auto &op = circuit.circuit.operations[index];
    if (op.gate_type == stim::GateType::REPEAT) {
        throw std::invalid_argument("Item at index is a REPEAT block, not an instruction.");
    }
    return to_raw_instruction(op);
}

CircuitOpsRepeatMeta circuit_ops_get_repeat_meta(const CircuitHandle &circuit, size_t index) {
    if (index >= circuit.circuit.operations.size()) {
        throw std::out_of_range("Circuit index out of range.");
    }
    const auto &op = circuit.circuit.operations[index];
    if (op.gate_type != stim::GateType::REPEAT) {
        throw std::invalid_argument("Item at index is not a REPEAT block.");
    }
    return CircuitOpsRepeatMeta{
        op.repeat_block_rep_count(),
        rust::String(op.tag.data(), op.tag.size()),
    };
}

std::unique_ptr<CircuitHandle> circuit_ops_get_repeat_body(
    const CircuitHandle &circuit, size_t index) {
    if (index >= circuit.circuit.operations.size()) {
        throw std::out_of_range("Circuit index out of range.");
    }
    const auto &op = circuit.circuit.operations[index];
    if (op.gate_type != stim::GateType::REPEAT) {
        throw std::invalid_argument("Item at index is not a REPEAT block.");
    }
    return std::make_unique<CircuitHandle>(op.repeat_block_body(circuit.circuit));
}

std::unique_ptr<CircuitHandle> circuit_ops_slice(
    const CircuitHandle &circuit, int64_t start, int64_t step, int64_t slice_length) {
    if (slice_length < 0) {
        throw std::invalid_argument("slice_length must be non-negative.");
    }
    if (slice_length == 0) {
        return std::make_unique<CircuitHandle>(stim::Circuit());
    }
    const __int128 n = static_cast<__int128>(circuit.circuit.operations.size());
    const __int128 first = static_cast<__int128>(start);
    const __int128 last =
        first + static_cast<__int128>(step) * static_cast<__int128>(slice_length - 1);
    if (first < 0 || first >= n || last < 0 || last >= n) {
        throw std::out_of_range("Circuit slice bounds out of range.");
    }
    return std::make_unique<CircuitHandle>(circuit.circuit.py_get_slice(start, step, slice_length));
}

bool circuit_ops_approx_equals(const CircuitHandle &lhs, const CircuitHandle &rhs, double atol) {
    return lhs.circuit.approx_equals(rhs.circuit, atol);
}

uint64_t circuit_ops_count_determined_measurements(
    const CircuitHandle &circuit, bool unknown_input) {
    // Upstream simulates every qubit with a tableau, twice as many for an unknown input.
    uint64_t n = circuit.circuit.count_qubits();
    guard::check_tableau(unknown_input ? guard::sat_mul(n, 2) : n, "Simulating this many qubits");
    return stim::count_determined_measurements<W>(circuit.circuit, unknown_input);
}

rust::Vec<CircuitOpsCoordEntry> circuit_ops_get_detector_coordinates(
    const CircuitHandle &circuit, rust::Slice<const uint64_t> only, bool use_only) {
    std::set<uint64_t> filter;
    if (!use_only) {
        uint64_t n = circuit.circuit.count_detectors();
        guard::check_index_set(n, "Listing the coordinates of every detector");
        for (uint64_t k = 0; k < n; ++k) {
            filter.insert(k);
        }
    } else {
        for (uint64_t id : only) {
            filter.insert(id);
        }
    }
    auto coords = circuit.circuit.get_detector_coordinates(filter);
    rust::Vec<CircuitOpsCoordEntry> out;
    out.reserve(coords.size());
    for (const auto &entry : coords) {
        CircuitOpsCoordEntry row;
        row.index = entry.first;
        row.coords.reserve(entry.second.size());
        for (double v : entry.second) {
            row.coords.push_back(v);
        }
        out.push_back(std::move(row));
    }
    return out;
}

namespace {
// Same semantics as upstream `get_final_qubit_coords_helper` (stim/circuit/circuit.cc), except that
// upstream indexes `gain_per_iteration[k]` for every k < qc.size(), which reads out of bounds when a
// QUBIT_COORDS inside a REPEAT block gives a qubit more coordinates than the accumulated shift vector
// has entries (undefined behavior; python stim usually reads 0 there). Missing gains are treated as 0.
void final_qubit_coords_helper(
    const stim::Circuit &circuit,
    uint64_t repetitions,
    std::vector<double> &out_coord_shift,
    std::map<uint64_t, std::vector<double>> &out_qubit_coords) {
    auto initial_shift = out_coord_shift;
    std::map<uint64_t, std::vector<double>> new_qubit_coords;
    for (const auto &op : circuit.operations) {
        if (op.gate_type == stim::GateType::REPEAT) {
            const auto &block = circuit.blocks[op.targets[0].data];
            final_qubit_coords_helper(block, op.repeat_block_rep_count(), out_coord_shift, new_qubit_coords);
        } else if (op.gate_type == stim::GateType::SHIFT_COORDS) {
            stim::vec_pad_add_mul(out_coord_shift, op.args);
        } else if (op.gate_type == stim::GateType::QUBIT_COORDS) {
            while (out_coord_shift.size() < op.args.size()) {
                out_coord_shift.push_back(0);
            }
            for (const auto &t : op.targets) {
                if (t.is_qubit_target()) {
                    auto &vec = new_qubit_coords[t.qubit_value()];
                    for (size_t k = 0; k < op.args.size(); k++) {
                        vec.push_back(op.args[k] + out_coord_shift[k]);
                    }
                }
            }
        }
    }
    if (repetitions > 1 && out_coord_shift != initial_shift) {
        auto gain_per_iteration = out_coord_shift;
        for (size_t k = 0; k < initial_shift.size(); k++) {
            gain_per_iteration[k] -= initial_shift[k];
        }
        for (auto &kv : new_qubit_coords) {
            auto &qc = kv.second;
            for (size_t k = 0; k < qc.size() && k < gain_per_iteration.size(); k++) {
                qc[k] += gain_per_iteration[k] * (repetitions - 1);
            }
        }
        stim::vec_pad_add_mul(out_coord_shift, gain_per_iteration, repetitions - 1);
    }
    for (const auto &kv : new_qubit_coords) {
        out_qubit_coords[kv.first] = kv.second;
    }
}
}  // namespace

rust::Vec<CircuitOpsCoordEntry> circuit_ops_get_final_qubit_coordinates(
    const CircuitHandle &circuit) {
    std::vector<double> coord_shift;
    std::map<uint64_t, std::vector<double>> coords;
    final_qubit_coords_helper(circuit.circuit, 1, coord_shift, coords);
    rust::Vec<CircuitOpsCoordEntry> out;
    out.reserve(coords.size());
    for (const auto &entry : coords) {
        CircuitOpsCoordEntry row;
        row.index = entry.first;
        row.coords.reserve(entry.second.size());
        for (double v : entry.second) {
            row.coords.push_back(v);
        }
        out.push_back(std::move(row));
    }
    return out;
}

CircuitOpsSignsRaw circuit_ops_reference_signs(const CircuitHandle &circuit, bool bit_packed) {
    guard::check_reference_sample(circuit.circuit);
    stim::simd_bits<W> ref =
        stim::TableauSimulator<W>::reference_sample_circuit(circuit.circuit);
    uint64_t num_det_u64 = circuit.circuit.count_detectors();
    uint64_t num_obs_u64 = circuit.circuit.count_observables();
    if (num_det_u64 > std::numeric_limits<size_t>::max() ||
        num_obs_u64 > std::numeric_limits<size_t>::max()) {
        throw std::overflow_error("Detector or observable count exceeds platform limits.");
    }
    guard::check_bits(num_det_u64, "The signs of this many detectors");
    guard::check_bits(num_obs_u64, "The signs of this many observables");
    size_t num_det = static_cast<size_t>(num_det_u64);
    size_t num_obs = static_cast<size_t>(num_obs_u64);
    stim::simd_bits<W> dets(num_det);
    stim::simd_bits<W> obs(num_obs);
    size_t offset = 0;
    size_t k_det = 0;
    circuit.circuit.for_each_operation([&](const stim::CircuitInstruction &inst) {
        if (inst.gate_type == stim::GateType::DETECTOR ||
            inst.gate_type == stim::GateType::OBSERVABLE_INCLUDE) {
            stim::bit_ref dest = [&]() -> stim::bit_ref {
                if (inst.gate_type == stim::GateType::DETECTOR) {
                    if (k_det >= num_det) {
                        throw std::out_of_range("Detector index out of range.");
                    }
                    return dets[k_det++];
                } else {
                    if (inst.args.empty() || !std::isfinite(inst.args[0]) || inst.args[0] < 0) {
                        throw std::invalid_argument("Invalid OBSERVABLE_INCLUDE index.");
                    }
                    size_t obs_idx = static_cast<size_t>(inst.args[0]);
                    if (obs_idx >= num_obs) {
                        throw std::out_of_range("Observable index out of range.");
                    }
                    return obs[obs_idx];
                }
            }();
            for (const auto &t : inst.targets) {
                if (t.is_measurement_record_target()) {
                    size_t lookback = t.qubit_value();
                    if (lookback == 0 || lookback > offset) {
                        throw std::out_of_range(
                            "Referred to a measurement record before the beginning of time.");
                    }
                    dest ^= ref[offset - lookback];
                }
            }
        } else {
            offset += inst.count_measurement_results();
        }
    });
    CircuitOpsSignsRaw out;
    out.detectors = copy_bits_vec(dets, num_det, bit_packed);
    out.observables = copy_bits_vec(obs, num_obs, bit_packed);
    return out;
}

void circuit_ops_clear(CircuitHandle &circuit) {
    circuit.circuit.clear();
}

std::unique_ptr<CircuitHandle> circuit_ops_add(
    const CircuitHandle &lhs, const CircuitHandle &rhs) {
    return std::make_unique<CircuitHandle>(lhs.circuit + rhs.circuit);
}

void circuit_ops_iadd(CircuitHandle &lhs, const CircuitHandle &rhs) {
    lhs.circuit += rhs.circuit;
}

std::unique_ptr<CircuitHandle> circuit_ops_mul(
    const CircuitHandle &circuit, uint64_t repetitions) {
    if (repetitions > 1) {
        guard::check_circuit_depth(guard::circuit_depth(circuit.circuit) + 1, "Repeating this circuit");
    }
    return std::make_unique<CircuitHandle>(circuit.circuit * repetitions);
}

void circuit_ops_imul(CircuitHandle &circuit, uint64_t repetitions) {
    if (repetitions > 1) {
        guard::check_circuit_depth(guard::circuit_depth(circuit.circuit) + 1, "Repeating this circuit");
    }
    circuit.circuit *= repetitions;
}

void circuit_ops_append(
    CircuitHandle &circuit,
    rust::Str name,
    rust::Slice<const uint32_t> targets,
    rust::Slice<const double> args,
    rust::Str tag) {
    const stim::Gate &gate = stim::GATE_DATA.at(to_sv(name));
    if (gate.id == stim::GateType::REPEAT) {
        throw std::invalid_argument("Can't append a block like a normal operation.");
    }
    std::vector<stim::GateTarget> stim_targets;
    stim_targets.reserve(targets.size());
    for (uint32_t t : targets) {
        stim_targets.push_back(stim::GateTarget{t});
    }
    std::vector<double> stim_args(args.begin(), args.end());
    validate_unsigned_int_args_finite(gate, stim_args);
    circuit.circuit.safe_append(
        stim::CircuitInstruction(gate.id, stim_args, stim_targets, to_sv(tag)));
}

void circuit_ops_append_repeat_block(
    CircuitHandle &circuit, uint64_t repeat_count, const CircuitHandle &body, rust::Str tag) {
    guard::check_circuit_depth(guard::circuit_depth(body.circuit) + 1, "Appending this REPEAT block");
    circuit.circuit.append_repeat_block(repeat_count, body.circuit, to_sv(tag));
}

void circuit_ops_append_from_text(CircuitHandle &circuit, rust::Str text) {
    guard::check_text_nesting(text.data(), text.size(), "Circuit text");
    // Validate the text on its own first, so a rejected argument doesn't leave `circuit` half-appended.
    guard::check_circuit_args(stim::Circuit(to_sv(text)), "Circuit text");
    circuit.circuit.append_from_text(to_sv(text));
}

void circuit_ops_insert_instruction(
    CircuitHandle &circuit, size_t index, const RawInstruction &instruction) {
    OwnedStimInstruction owned = from_raw_instruction(instruction);
    const stim::Gate &gate = stim::GATE_DATA[owned.gate_type];
    validate_unsigned_int_args_finite(gate, owned.args);
    circuit.circuit.safe_insert(index, owned.as_ref());
}

void circuit_ops_insert_repeat_block(
    CircuitHandle &circuit,
    size_t index,
    uint64_t repeat_count,
    const CircuitHandle &body,
    rust::Str tag) {
    if (repeat_count == 0) {
        throw std::invalid_argument("Can't repeat 0 times.");
    }
    guard::check_circuit_depth(guard::circuit_depth(body.circuit) + 1, "Inserting this REPEAT block");
    if (index > circuit.circuit.operations.size()) {
        throw std::invalid_argument("index > operations.size()");
    }
    // Note: upstream Circuit::safe_insert_repeat_block does not copy `tag` into `tag_buf`,
    // so we copy it into `tag_buf` here before inserting to prevent a dangling string_view.
    std::string_view copied_tag = circuit.circuit.tag_buf.take_copy(to_sv(tag));
    circuit.circuit.safe_insert_repeat_block(index, repeat_count, body.circuit, copied_tag);
}

void circuit_ops_insert_circuit(
    CircuitHandle &circuit, size_t index, const CircuitHandle &other) {
    circuit.circuit.safe_insert(index, other.circuit);
}

void circuit_ops_erase(CircuitHandle &circuit, size_t index) {
    if (index >= circuit.circuit.operations.size()) {
        throw std::out_of_range("Circuit index out of range.");
    }
    circuit.circuit.operations.erase(circuit.circuit.operations.begin() + index);
}

std::unique_ptr<CircuitHandle> circuit_ops_decomposed(const CircuitHandle &circuit) {
    return std::make_unique<CircuitHandle>(stim::simplified_circuit(circuit.circuit));
}

std::unique_ptr<CircuitHandle> circuit_ops_flattened(const CircuitHandle &circuit) {
    return std::make_unique<CircuitHandle>(circuit.circuit.flattened());
}

std::unique_ptr<CircuitHandle> circuit_ops_with_inlined_feedback(const CircuitHandle &circuit) {
    return std::make_unique<CircuitHandle>(stim::circuit_with_inlined_feedback(circuit.circuit));
}

std::unique_ptr<CircuitHandle> circuit_ops_without_noise(const CircuitHandle &circuit) {
    return std::make_unique<CircuitHandle>(circuit.circuit.without_noise());
}

std::unique_ptr<CircuitHandle> circuit_ops_without_tags(const CircuitHandle &circuit) {
    return std::make_unique<CircuitHandle>(circuit.circuit.without_tags());
}

std::unique_ptr<CircuitHandle> circuit_ops_generated(
    rust::Str code_task,
    uint32_t distance,
    uint64_t rounds,
    double after_clifford_depolarization,
    double before_round_data_depolarization,
    double before_measure_flip_probability,
    double after_reset_flip_probability) {
    auto check_prob = [](double p, const char *name) {
        if (!(p >= 0.0 && p <= 1.0)) {
            throw std::invalid_argument(std::string("not 0 <= ") + name + " <= 1");
        }
    };
    check_prob(before_measure_flip_probability, "before_measure_flip_probability");
    check_prob(before_round_data_depolarization, "before_round_data_depolarization");
    check_prob(after_clifford_depolarization, "after_clifford_depolarization");
    check_prob(after_reset_flip_probability, "after_reset_flip_probability");

    std::string_view type = to_sv(code_task);
    auto sep = type.find(':');
    std::string_view code;
    std::string_view task;
    if (sep == std::string_view::npos) {
        code = "";
        task = type;
    } else {
        code = type.substr(0, sep);
        task = type.substr(sep + 1);
    }

    stim::CircuitGenParameters params(rounds, distance, std::string(task));
    params.after_clifford_depolarization = after_clifford_depolarization;
    params.before_round_data_depolarization = before_round_data_depolarization;
    params.before_measure_flip_probability = before_measure_flip_probability;
    params.after_reset_flip_probability = after_reset_flip_probability;
    params.validate_params();

    if (code == "surface_code") {
        return std::make_unique<CircuitHandle>(
            std::move(stim::generate_surface_code_circuit(params).circuit));
    } else if (code == "repetition_code") {
        return std::make_unique<CircuitHandle>(
            std::move(stim::generate_rep_code_circuit(params).circuit));
    } else if (code == "color_code") {
        return std::make_unique<CircuitHandle>(
            std::move(stim::generate_color_code_circuit(params).circuit));
    } else {
        throw std::invalid_argument(
            "Unrecognized circuit type. Expected type to start with "
            "'surface_code:', 'repetition_code:', or 'color_code:'.");
    }
}

}  // namespace stimrs
