#include "stim_rs/shim.h"
#include "stim-rs/src/ffi/base.rs.h"

#include <limits>
#include <random>
#include <stdexcept>
#include <utility>

#ifdef __clang__
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-copy-with-user-provided-copy"
#pragma clang diagnostic ignored "-Wunused-parameter"
#endif

#include "stim/circuit/circuit.h"
#include "stim/dem/detector_error_model.h"
#include "stim/mem/simd_bit_table.h"
#include "stim/mem/simd_bits.h"
#include "stim/mem/simd_bits_range_ref.h"
#include "stim/simulators/frame_simulator_util.h"
#include "stim/simulators/tableau_simulator.h"
#include "stim/util_top/circuit_to_dem.h"

#ifdef __clang__
#pragma clang diagnostic pop
#endif

using stim::Circuit;
using stim::TableauSimulator;
using stimrs::DemTargetKind;
using stimrs::DemTargetOwned;

namespace {

template <typename Fn>
auto handle_errors(Fn &&fn) {
    try {
        return fn();
    } catch (...) {
        throw;
    }
}

template <size_t W>
rust::Vec<uint8_t> copy_bits_to_vec(const stim::simd_bits<W> &bits, size_t count, bool bit_packed) {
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

template <size_t W>
rust::Vec<uint8_t> copy_table_to_vec(
    const stim::simd_bit_table<W> &table, size_t shots, size_t measurements, bool bit_packed) {
    rust::Vec<uint8_t> out;
    if (bit_packed) {
        size_t row_bytes = (measurements + 7) / 8;
        out.reserve(shots * row_bytes);
        for (size_t shot = 0; shot < shots; ++shot) {
            const auto row = table[shot];
            for (size_t byte_index = 0; byte_index < row_bytes; ++byte_index) {
                uint8_t byte = 0;
                for (size_t bit = 0; bit < 8; ++bit) {
                    size_t idx = byte_index * 8 + bit;
                    if (idx >= measurements) {
                        break;
                    }
                    if (row[idx]) {
                        byte |= static_cast<uint8_t>(1u << bit);
                    }
                }
                out.push_back(byte);
            }
        }
    } else {
        out.reserve(shots * measurements);
        for (size_t shot = 0; shot < shots; ++shot) {
            const auto row = table[shot];
            for (size_t m = 0; m < measurements; ++m) {
                out.push_back(row[m] ? 1 : 0);
            }
        }
    }
    return out;
}

template <size_t W>
rust::Vec<uint8_t> copy_table_shot_major(
    const stim::simd_bit_table<W> &table, size_t num_detectors, size_t shots) {
    rust::Vec<uint8_t> out;
    if (num_detectors == 0 || shots == 0) {
        return out;
    }
    size_t row_bytes = (num_detectors + 7) / 8;
    out.reserve(row_bytes * shots);
    for (size_t shot = 0; shot < shots; ++shot) {
        size_t det_index = 0;
        for (size_t byte_index = 0; byte_index < row_bytes; ++byte_index) {
            uint8_t byte = 0;
            for (size_t bit = 0; bit < 8; ++bit, ++det_index) {
                if (det_index >= num_detectors) {
                    break;
                }
                if (table[det_index][shot]) {
                    byte |= static_cast<uint8_t>(1u << bit);
                }
            }
            out.push_back(byte);
        }
    }
    return out;
}

uint64_t expect_u64_fits_size(size_t value) {
    if (value > std::numeric_limits<uint64_t>::max()) {
        throw std::overflow_error("Value does not fit into u64.");
    }
    return static_cast<uint64_t>(value);
}

size_t expect_size_fits_u64(uint64_t value) {
    if (value > std::numeric_limits<size_t>::max()) {
        throw std::overflow_error("Value exceeds platform limits.");
    }
    return static_cast<size_t>(value);
}

}  // namespace

namespace stimrs {

CircuitHandle::CircuitHandle(Circuit circuit) : circuit(std::move(circuit)) {
}

SamplerHandle::SamplerHandle(
    Circuit circuit, stim::simd_bits<stim::MAX_BITWORD_WIDTH> ref_sample, bool skip_ref, std::mt19937_64 rng)
    : circuit(std::move(circuit)),
      reference_sample(std::move(ref_sample)),
      skip_reference_sample(skip_ref),
      rng(std::move(rng)) {
}

DetectorErrorModelHandle::DetectorErrorModelHandle(stim::DetectorErrorModel dem) : dem(std::move(dem)) {
}

std::unique_ptr<CircuitHandle> circuit_from_text(rust::Str text) {
    return handle_errors([&]() {
        Circuit parsed{std::string(text.data(), text.size())};
        return std::make_unique<CircuitHandle>(std::move(parsed));
    });
}

std::unique_ptr<CircuitHandle> circuit_clone(const CircuitHandle &circuit) {
    return std::make_unique<CircuitHandle>(circuit.circuit);
}

uint64_t circuit_count_qubits(const CircuitHandle &circuit) {
    return expect_u64_fits_size(circuit.circuit.count_qubits());
}

uint64_t circuit_count_measurements(const CircuitHandle &circuit) {
    return circuit.circuit.count_measurements();
}

uint64_t circuit_count_detectors(const CircuitHandle &circuit) {
    return circuit.circuit.count_detectors();
}

uint64_t circuit_count_observables(const CircuitHandle &circuit) {
    return circuit.circuit.count_observables();
}

rust::String circuit_to_string(const CircuitHandle &circuit) {
    return circuit.circuit.str();
}

rust::Vec<uint8_t> circuit_reference_sample(const CircuitHandle &circuit, bool bit_packed) {
    return handle_errors([&]() {
        auto ref = TableauSimulator<stim::MAX_BITWORD_WIDTH>::reference_sample_circuit(circuit.circuit);
        return copy_bits_to_vec(ref, circuit.circuit.count_measurements(), bit_packed);
    });
}

DetectorErrorModelFlat circuit_detector_error_model(const CircuitHandle &circuit, bool decompose_errors) {
    return handle_errors([&]() {
        stim::DemOptions options;
        options.decompose_errors = decompose_errors;
        options.flatten_loops = true;
        auto dem = stim::circuit_to_dem(circuit.circuit, options);
        DetectorErrorModelFlat out;
        out.num_detectors = dem.count_detectors();
        out.num_observables = dem.count_observables();
        dem.iter_flatten_error_instructions([&](const stim::DemInstruction &inst) {
            if (inst.type != stim::DemInstructionType::DEM_ERROR || inst.arg_data.empty()) {
                return;
            }
            DemError error;
            error.probability = inst.arg_data[0];
            for (auto target : inst.target_data) {
                if (target.is_separator()) {
                    continue;
                }
                if (target.is_relative_detector_id()) {
                    error.detectors.push_back(target.val());
                } else if (target.is_observable_id()) {
                    error.observables.push_back(target.val());
                }
            }
            out.errors.push_back(std::move(error));
        });
        return out;
    });
}

SampledDetectionEvents circuit_sample_detection_events(
    const CircuitHandle &circuit, uint64_t shots, uint64_t seed, bool use_seed) {
    return handle_errors([&]() {
        size_t shot_count = expect_size_fits_u64(shots);
        std::mt19937_64 rng = make_rng(seed, use_seed);
        auto tables = stim::sample_batch_detection_events<stim::MAX_BITWORD_WIDTH>(circuit.circuit, shot_count, rng);
        SampledDetectionEvents out;
        out.num_detectors = circuit.circuit.count_detectors();
        out.num_observables = circuit.circuit.count_observables();
        out.shots = shots;
        out.detector_data = copy_table_shot_major(tables.first, out.num_detectors, shot_count);
        out.observable_data = copy_table_shot_major(tables.second, out.num_observables, shot_count);
        return out;
    });
}

std::unique_ptr<DetectorErrorModelHandle> detector_error_model_from_text(rust::Str text) {
    return handle_errors([&]() {
        stim::DetectorErrorModel dem(std::string(text.data(), text.size()));
        return std::make_unique<DetectorErrorModelHandle>(std::move(dem));
    });
}

std::unique_ptr<DetectorErrorModelHandle> detector_error_model_empty() {
    return std::make_unique<DetectorErrorModelHandle>(stim::DetectorErrorModel());
}

std::unique_ptr<DetectorErrorModelHandle> detector_error_model_from_circuit(
    const CircuitHandle &circuit, bool decompose_errors) {
    return handle_errors([&]() {
        stim::DemOptions options;
        options.decompose_errors = decompose_errors;
        auto dem = stim::circuit_to_dem(circuit.circuit, options);
        return std::make_unique<DetectorErrorModelHandle>(std::move(dem));
    });
}

std::unique_ptr<DetectorErrorModelHandle> detector_error_model_clone(const DetectorErrorModelHandle &model) {
    return std::make_unique<DetectorErrorModelHandle>(model.dem);
}

rust::String detector_error_model_str(const DetectorErrorModelHandle &model) {
    return model.dem.str();
}

bool detector_error_model_eq(const DetectorErrorModelHandle &lhs, const DetectorErrorModelHandle &rhs) {
    return lhs.dem == rhs.dem;
}

bool detector_error_model_approx_eq(
    const DetectorErrorModelHandle &lhs, const DetectorErrorModelHandle &rhs, double atol) {
    return lhs.dem.approx_equals(rhs.dem, atol);
}

void detector_error_model_append_error(
    DetectorErrorModelHandle &model, double probability, rust::Slice<const DemTargetOwned> targets, rust::Str tag) {
    return handle_errors([&]() {
        std::vector<stim::DemTarget> converted;
        converted.reserve(targets.size());
        for (const auto &t : targets) {
            switch (t.kind) {
                case DemTargetKind::RELATIVE_DETECTOR_ID:
                    converted.push_back(stim::DemTarget::relative_detector_id(t.value));
                    break;
                case DemTargetKind::OBSERVABLE_ID:
                    converted.push_back(stim::DemTarget::observable_id(t.value));
                    break;
                case DemTargetKind::SEPARATOR:
                    converted.push_back(stim::DemTarget::separator());
                    break;
            }
        }
        model.dem.append_error_instruction(probability, converted, std::string(tag.data(), tag.size()));
    });
}

void detector_error_model_append_shift_detectors(
    DetectorErrorModelHandle &model, rust::Slice<const double> coord_shift, uint64_t detector_shift, rust::Str tag) {
    return handle_errors([&]() {
        model.dem.append_shift_detectors_instruction(
            stim::SpanRef<const double>(coord_shift.data(), coord_shift.data() + coord_shift.size()),
            detector_shift,
            std::string(tag.data(), tag.size()));
    });
}

void detector_error_model_append_detector(
    DetectorErrorModelHandle &model, rust::Slice<const double> coords, const DemTargetOwned &target, rust::Str tag) {
    return handle_errors([&]() {
        stim::DemTarget converted;
        switch (target.kind) {
            case DemTargetKind::RELATIVE_DETECTOR_ID:
                converted = stim::DemTarget::relative_detector_id(target.value);
                break;
            case DemTargetKind::OBSERVABLE_ID:
                converted = stim::DemTarget::observable_id(target.value);
                break;
            case DemTargetKind::SEPARATOR:
                converted = stim::DemTarget::separator();
                break;
        }
        model.dem.append_detector_instruction(
            stim::SpanRef<const double>(coords.data(), coords.data() + coords.size()),
            converted,
            std::string(tag.data(), tag.size()));
    });
}

void detector_error_model_append_logical_observable(
    DetectorErrorModelHandle &model, const DemTargetOwned &target, rust::Str tag) {
    return handle_errors([&]() {
        stim::DemTarget converted;
        switch (target.kind) {
            case DemTargetKind::RELATIVE_DETECTOR_ID:
                converted = stim::DemTarget::relative_detector_id(target.value);
                break;
            case DemTargetKind::OBSERVABLE_ID:
                converted = stim::DemTarget::observable_id(target.value);
                break;
            case DemTargetKind::SEPARATOR:
                converted = stim::DemTarget::separator();
                break;
        }
        model.dem.append_logical_observable_instruction(converted, std::string(tag.data(), tag.size()));
    });
}

void detector_error_model_append_repeat_block(
    DetectorErrorModelHandle &model, uint64_t repeat_count, const DetectorErrorModelHandle &body, rust::Str tag) {
    return handle_errors([&]() {
        model.dem.append_repeat_block(repeat_count, body.dem, std::string(tag.data(), tag.size()));
    });
}

void detector_error_model_append_from_text(DetectorErrorModelHandle &model, rust::Str text) {
    return handle_errors([&]() { model.dem.append_from_text(std::string_view(text.data(), text.size())); });
}

std::unique_ptr<CircuitHandle> circuit_surface_code(
    uint64_t rounds,
    uint32_t distance,
    rust::Str task,
    double after_clifford_depolarization,
    double before_round_data_depolarization,
    double before_measure_flip_probability,
    double after_reset_flip_probability) {
    return handle_errors([&]() {
        stim::CircuitGenParameters params(rounds, distance, std::string(task.data(), task.size()));
        params.after_clifford_depolarization = after_clifford_depolarization;
        params.before_round_data_depolarization = before_round_data_depolarization;
        params.before_measure_flip_probability = before_measure_flip_probability;
        params.after_reset_flip_probability = after_reset_flip_probability;
        auto generated = stim::generate_surface_code_circuit(params);
        return std::make_unique<CircuitHandle>(std::move(generated.circuit));
    });
}

std::unique_ptr<SamplerHandle> sampler_create(
    const CircuitHandle &circuit, bool skip_reference_sample, uint64_t seed, bool use_seed) {
    return handle_errors([&]() {
        stim::simd_bits<stim::MAX_BITWORD_WIDTH> reference =
            skip_reference_sample ? stim::simd_bits<stim::MAX_BITWORD_WIDTH>(circuit.circuit.count_measurements())
                                  : TableauSimulator<stim::MAX_BITWORD_WIDTH>::reference_sample_circuit(circuit.circuit);
        return std::make_unique<SamplerHandle>(
            circuit.circuit, std::move(reference), skip_reference_sample, make_rng(seed, use_seed));
    });
}

rust::Vec<uint8_t> sampler_sample(SamplerHandle &sampler, uint64_t shots) {
    return handle_errors([&]() {
        size_t shot_count = expect_size_fits_u64(shots);
        auto table = stim::sample_batch_measurements<stim::MAX_BITWORD_WIDTH>(
            sampler.circuit, sampler.reference_sample, shot_count, sampler.rng, true);
        return copy_table_to_vec(table, shot_count, sampler.circuit.count_measurements(), false);
    });
}

rust::Vec<uint8_t> sampler_sample_bit_packed(SamplerHandle &sampler, uint64_t shots) {
    return handle_errors([&]() {
        size_t shot_count = expect_size_fits_u64(shots);
        auto table = stim::sample_batch_measurements<stim::MAX_BITWORD_WIDTH>(
            sampler.circuit, sampler.reference_sample, shot_count, sampler.rng, true);
        return copy_table_to_vec(table, shot_count, sampler.circuit.count_measurements(), true);
    });
}

void sampler_reseed(SamplerHandle &sampler, uint64_t seed) {
    sampler.rng = make_rng(seed, true);
}

std::mt19937_64 make_rng(uint64_t seed, bool use_seed) {
    if (use_seed) {
        return std::mt19937_64(seed ^ stim::INTENTIONAL_VERSION_SEED_INCOMPATIBILITY);
    }
    return stim::externally_seeded_rng();
}

void append_raw_instruction(stim::Circuit &circuit, const RawInstruction &instruction) {
    std::string_view name(instruction.name.data(), instruction.name.size());
    const stim::Gate &gate = stim::GATE_DATA.at(name);
    if (gate.id == stim::GateType::REPEAT) {
        throw std::invalid_argument("REPEAT blocks can't be appended as a plain instruction.");
    }
    std::vector<stim::GateTarget> targets;
    targets.reserve(instruction.targets.size());
    for (uint32_t t : instruction.targets) {
        targets.push_back(stim::GateTarget{t});
    }
    std::vector<double> args(instruction.args.begin(), instruction.args.end());
    circuit.safe_append(
        stim::CircuitInstruction(
            gate.id, args, targets, std::string_view(instruction.tag.data(), instruction.tag.size())));
}

std::unique_ptr<CircuitHandle> circuit_empty() {
    return std::make_unique<CircuitHandle>(stim::Circuit());
}
bool circuit_eq(const CircuitHandle &lhs, const CircuitHandle &rhs) {
    return lhs.circuit == rhs.circuit;
}
void circuit_append_raw(CircuitHandle &circuit, const RawInstruction &instruction) {
    append_raw_instruction(circuit.circuit, instruction);
}

std::unique_ptr<PauliStringHandle> pauli_string_identity(size_t num_qubits) {
    return std::make_unique<PauliStringHandle>(PauliStringHandle{stim::FlexPauliString(num_qubits)});
}
std::unique_ptr<PauliStringHandle> pauli_string_from_text(rust::Str text) {
    return std::make_unique<PauliStringHandle>(
        PauliStringHandle{stim::FlexPauliString::from_text(std::string_view(text.data(), text.size()))});
}
std::unique_ptr<PauliStringHandle> pauli_string_clone(const PauliStringHandle &p) {
    return std::make_unique<PauliStringHandle>(p);
}
bool pauli_string_eq(const PauliStringHandle &a, const PauliStringHandle &b) {
    return a.value == b.value;
}
rust::String pauli_string_str(const PauliStringHandle &p) {
    return rust::String(p.value.str());
}
size_t pauli_string_len(const PauliStringHandle &p) {
    return p.value.value.num_qubits;
}

std::unique_ptr<TableauHandle> tableau_identity(size_t num_qubits) {
    return std::make_unique<TableauHandle>(TableauHandle{stim::Tableau<W>(num_qubits)});
}
std::unique_ptr<TableauHandle> tableau_clone(const TableauHandle &t) {
    return std::make_unique<TableauHandle>(t);
}
bool tableau_eq(const TableauHandle &a, const TableauHandle &b) {
    return a.value == b.value;
}
rust::String tableau_str(const TableauHandle &t) {
    return rust::String(t.value.str());
}
size_t tableau_len(const TableauHandle &t) {
    return t.value.num_qubits;
}

std::unique_ptr<CliffordStringHandle> clifford_string_identity(size_t num_qubits) {
    return std::make_unique<CliffordStringHandle>(CliffordStringHandle{stim::CliffordString<W>(num_qubits)});
}
std::unique_ptr<CliffordStringHandle> clifford_string_clone(const CliffordStringHandle &c) {
    return std::make_unique<CliffordStringHandle>(c);
}
bool clifford_string_eq(const CliffordStringHandle &a, const CliffordStringHandle &b) {
    return a.value == b.value;
}
rust::String clifford_string_str(const CliffordStringHandle &c) {
    return rust::String(c.value.py_str());
}
size_t clifford_string_len(const CliffordStringHandle &c) {
    return c.value.num_qubits;
}

std::unique_ptr<FlowHandle> flow_from_text(rust::Str text) {
    return std::make_unique<FlowHandle>(
        FlowHandle{stim::Flow<W>::from_str(std::string_view(text.data(), text.size()))});
}
std::unique_ptr<FlowHandle> flow_clone(const FlowHandle &f) {
    return std::make_unique<FlowHandle>(f);
}
bool flow_eq(const FlowHandle &a, const FlowHandle &b) {
    return a.value == b.value;
}
rust::String flow_str(const FlowHandle &f) {
    return rust::String(f.value.str());
}

}  // namespace stimrs
