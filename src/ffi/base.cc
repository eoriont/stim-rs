#include "stim_rs/shim.h"
#include "stim-rs/src/ffi/base.rs.h"

#include <algorithm>
#include <cstdio>
#include <cstdlib>
#include <limits>
#include <map>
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
#include "stim/mem/stim_rs_alloc.h"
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
        guard::check_text_nesting(text.data(), text.size(), "Circuit text");
        Circuit parsed{std::string(text.data(), text.size())};
        guard::check_circuit_args(parsed, "Circuit text");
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
        guard::check_reference_sample(circuit.circuit);
        auto ref = TableauSimulator<stim::MAX_BITWORD_WIDTH>::reference_sample_circuit(circuit.circuit);
        return copy_bits_to_vec(ref, circuit.circuit.count_measurements(), bit_packed);
    });
}

DetectorErrorModelFlat circuit_detector_error_model(const CircuitHandle &circuit, bool decompose_errors) {
    return handle_errors([&]() {
        stim::DemOptions options;
        options.decompose_errors = decompose_errors;
        options.flatten_loops = true;
        guard::check_observable_indices(circuit.circuit);
        stim::Circuit storage;
        auto dem = stim::circuit_to_dem(guard::with_safe_qubit_coords(circuit.circuit, storage), options);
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
        guard::check_frame_simulation(circuit.circuit, shot_count, "Sampling this many shots");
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
        guard::check_text_nesting(text.data(), text.size(), "Detector error model text");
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
        guard::check_observable_indices(circuit.circuit);
        stim::Circuit storage;
        auto dem = stim::circuit_to_dem(guard::with_safe_qubit_coords(circuit.circuit, storage), options);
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
        guard::check_circuit_depth(guard::dem_depth(body.dem) + 1, "Appending this repeat block");
        model.dem.append_repeat_block(repeat_count, body.dem, std::string(tag.data(), tag.size()));
    });
}

void detector_error_model_append_from_text(DetectorErrorModelHandle &model, rust::Str text) {
    return handle_errors([&]() {
        guard::check_text_nesting(text.data(), text.size(), "Detector error model text");
        model.dem.append_from_text(std::string_view(text.data(), text.size()));
    });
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
        if (!skip_reference_sample) {
            guard::check_reference_sample(circuit.circuit);
        }
        guard::check_bits(circuit.circuit.count_measurements(), "A reference sample of this many measurements");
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
        guard::check_frame_simulation(sampler.circuit, shot_count, "Sampling this many shots");
        auto table = stim::sample_batch_measurements<stim::MAX_BITWORD_WIDTH>(
            sampler.circuit, sampler.reference_sample, shot_count, sampler.rng, true);
        return copy_table_to_vec(table, shot_count, sampler.circuit.count_measurements(), false);
    });
}

rust::Vec<uint8_t> sampler_sample_bit_packed(SamplerHandle &sampler, uint64_t shots) {
    return handle_errors([&]() {
        size_t shot_count = expect_size_fits_u64(shots);
        guard::check_frame_simulation(sampler.circuit, shot_count, "Sampling this many shots");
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

void check_output_bytes(uint64_t bytes) {
    guard::check_bytes(bytes, "The requested output");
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
    guard::check_pauli(num_qubits, "A PauliString of this many qubits");
    return std::make_unique<PauliStringHandle>(PauliStringHandle{stim::FlexPauliString(num_qubits)});
}
std::unique_ptr<PauliStringHandle> pauli_string_from_text(rust::Str text) {
    guard::check_sparse_pauli_text(text.data(), text.size());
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
    guard::check_tableau(num_qubits, "A Tableau of this many qubits");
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
    guard::check_clifford(num_qubits, "A CliffordString of this many qubits");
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
    std::string copy(text.data(), text.size());
    // Upstream indexes into the output term after stripping its sign without checking that anything
    // is left, so an output of just "-" reads past the end of the text (and aborts under a
    // libstdc++ built with assertions, the default from GCC 15 at -O0).
    size_t arrow = copy.find("->");
    if (arrow != std::string::npos) {
        size_t start = copy.find_first_not_of(' ', arrow + 2);
        if (start != std::string::npos && copy[start] == '-' &&
            (start + 1 == copy.size() || copy[start + 1] == ' ')) {
            throw std::invalid_argument("Invalid stabilizer flow text: '" + copy + "'. The output has a sign but no term.");
        }
    }
    // Check the Pauli terms only. The indices in rec[...] and obs[...] have a larger range.
    std::string paulis = copy;
    bool in_bracket = false;
    for (char &c : paulis) {
        in_bracket = c == '[' || (in_bracket && c != ']');
        if (in_bracket) {
            c = ' ';
        }
    }
    guard::check_sparse_pauli_text(paulis.data(), paulis.size());
    return std::make_unique<FlowHandle>(FlowHandle{stim::Flow<W>::from_str(copy)});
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

// ---------------------------------------------------------------------------------------------
// Size and nesting guards (declared in stim_rs/guard.h).

#include <filesystem>

#include "stim/io/raii_file.h"
#if defined(__unix__) || defined(__APPLE__)
#include <sys/resource.h>
#include <unistd.h>
#endif
#if defined(__APPLE__)
#include <sys/sysctl.h>
#endif

namespace stimrs {
namespace guard {

uint64_t windows_physical_memory_bytes();  // sysmem.cc

namespace {

#if defined(__linux__)
/// Reads a memory limit in bytes from a cgroup file; returns UINT64_MAX when absent or unlimited.
uint64_t read_cgroup_limit(const std::string &path) {
    FILE *f = std::fopen(path.c_str(), "r");
    if (f == nullptr) {
        return UINT64_MAX;
    }
    char buf[64] = {0};
    size_t n = std::fread(buf, 1, sizeof(buf) - 1, f);
    std::fclose(f);
    buf[n] = '\0';
    char *end = nullptr;
    unsigned long long v = std::strtoull(buf, &end, 10);
    if (end == buf) {
        return UINT64_MAX;  // e.g. "max"
    }
    return (uint64_t)v;
}

/// The smallest limit set by a cgroup or any of its ancestors.
uint64_t read_cgroup_limits(const std::string &mount, std::string path, const std::string &file) {
    uint64_t limit = UINT64_MAX;
    while (true) {
        limit = std::min(limit, read_cgroup_limit(mount + path + file));
        size_t slash = path.rfind('/');
        if (slash == std::string::npos) {
            return limit;
        }
        path.resize(slash);
    }
}

/// The memory limit of this process's cgroup (v1 or v2), e.g. a Slurm job's --mem.
uint64_t cgroup_memory_limit() {
    uint64_t limit = UINT64_MAX;
    FILE *f = std::fopen("/proc/self/cgroup", "r");
    if (f == nullptr) {
        return limit;
    }
    char line[4096];
    while (std::fgets(line, sizeof(line), f) != nullptr) {
        std::string_view entry(line);
        while (!entry.empty() && (entry.back() == '\n' || entry.back() == '\r')) {
            entry.remove_suffix(1);
        }
        size_t c1 = entry.find(':');
        size_t c2 = c1 == std::string_view::npos ? c1 : entry.find(':', c1 + 1);
        if (c2 == std::string_view::npos) {
            continue;
        }
        std::string_view controllers = entry.substr(c1 + 1, c2 - c1 - 1);
        std::string cgroup_path(entry.substr(c2 + 1));
        if (controllers == "memory") {
            limit = std::min(limit, read_cgroup_limits("/sys/fs/cgroup/memory", cgroup_path, "/memory.limit_in_bytes"));
        } else if (controllers.empty()) {
            limit = std::min(limit, read_cgroup_limits("/sys/fs/cgroup", cgroup_path, "/memory.max"));
        }
    }
    std::fclose(f);
    return limit;
}
#endif

uint64_t compute_max_buffer_bytes() {
    uint64_t limit = uint64_t{1} << 40;
#if defined(__unix__) || defined(__APPLE__)
#if defined(__APPLE__)
    uint64_t mem = 0;
    size_t mem_size = sizeof(mem);
    if (sysctlbyname("hw.memsize", &mem, &mem_size, nullptr, 0) == 0 && mem > 0) {
        limit = mem;
    }
#elif defined(_SC_PHYS_PAGES)
    long pages = sysconf(_SC_PHYS_PAGES);
    long page_size = sysconf(_SC_PAGESIZE);
    if (pages > 0 && page_size > 0) {
        limit = sat_mul((uint64_t)pages, (uint64_t)page_size);
    }
#endif
    for (int resource : {RLIMIT_AS, RLIMIT_DATA}) {
        struct rlimit rl;
        if (getrlimit(resource, &rl) == 0 && rl.rlim_cur != RLIM_INFINITY && (uint64_t)rl.rlim_cur < limit) {
            limit = (uint64_t)rl.rlim_cur;
        }
    }
#endif
#if defined(__linux__)
    limit = std::min(limit, cgroup_memory_limit());
#endif
#if defined(_WIN32)
    uint64_t physical = windows_physical_memory_bytes();
    if (physical > 0) {
        limit = physical;
    }
#endif
    return limit;
}

}  // namespace

uint64_t max_buffer_bytes() {
    static const uint64_t cached = compute_max_buffer_bytes();
    return cached;
}

// The limit on the total of Stim's live bit-vector allocations (see alloc.h): three quarters of the
// memory available, which leaves room for everything else the process holds. The environment
// variable STIM_RS_MAX_MEMORY_BYTES overrides it.
static uint64_t total_allocation_limit() {
    if (const char *text = std::getenv("STIM_RS_MAX_MEMORY_BYTES")) {
        char *end = nullptr;
        unsigned long long value = std::strtoull(text, &end, 10);
        if (end != text && *end == '\0' && value > 0) {
            return value;
        }
    }
    uint64_t available = max_buffer_bytes();
    return available - available / 4;
}

// Runs when the bindings are loaded, so the limit also covers calls with no size check of their own.
[[maybe_unused]] static const bool alloc_limit_installed =
    (stim_rs_alloc::limit_bytes.store(total_allocation_limit(), std::memory_order_relaxed), true);

void check_bytes(uint64_t bytes, const char *what) {
    uint64_t limit = max_buffer_bytes();
    if (bytes > limit) {
        std::string amount = bytes == UINT64_MAX ? std::string("more than 2^64") : std::to_string(bytes);
        throw std::invalid_argument(
            std::string(what) + " would need " + amount + " bytes in one buffer, more than the " +
            std::to_string(limit) + " bytes of memory available.");
    }
}

void check_sparse_pauli_text(const char *data, size_t size) {
    // Upstream sizes a sparse Pauli string ("X5*Z1000") from its largest index before validating
    // the indices, so an index near 2^64 wraps the allocation to nothing and the earlier terms are
    // written out of bounds. Every index above TARGET_VALUE_MASK is rejected later anyway.
    uint64_t cur = 0;
    bool in_digits = false;
    for (size_t k = 0; k <= size; k++) {
        char c = k < size ? data[k] : ' ';
        if (c >= '0' && c <= '9') {
            cur = sat_add(sat_mul(cur, 10), (uint64_t)(c - '0'));
            in_digits = true;
        } else {
            if (in_digits && cur > stim::TARGET_VALUE_MASK) {
                throw std::invalid_argument(
                    "Not a valid Pauli string shorthand: '" + std::string(data, size) + "' (qubit index larger than " +
                    std::to_string(stim::TARGET_VALUE_MASK) + ")");
            }
            cur = 0;
            in_digits = false;
        }
    }
}

void check_reference_sample(const stim::Circuit &circuit) {
    check_tableau(circuit.count_qubits(), "A reference sample of this many qubits");
    check_bits(circuit.count_measurements(), "A reference sample of this many measurements");
}

static void scan_annotation_lookbacks(const stim::Circuit &circuit, uint64_t measured) {
    for (const auto &op : circuit.operations) {
        if (op.gate_type == stim::GateType::REPEAT) {
            // Later iterations have strictly more measurements behind them, so the first is the worst case.
            const auto &body = op.repeat_block_body(circuit);
            scan_annotation_lookbacks(body, measured);
            measured = sat_add(measured, sat_mul(body.count_measurements(), op.repeat_block_rep_count()));
            continue;
        }
        if (op.gate_type == stim::GateType::DETECTOR || op.gate_type == stim::GateType::OBSERVABLE_INCLUDE) {
            for (const auto &t : op.targets) {
                if (t.is_measurement_record_target() && (t.qubit_value() == 0 || t.qubit_value() > measured)) {
                    throw std::invalid_argument("Referred to a measurement record before the beginning of time.");
                }
            }
        }
        measured = sat_add(measured, op.count_measurement_results());
    }
}

void check_annotation_lookbacks(const stim::Circuit &circuit) {
    scan_annotation_lookbacks(circuit, 0);
}

void check_hits_file(std::string_view path, stim::SampleFormat format, uint64_t bits_per_record, uint64_t max_records) {
    if (format != stim::SampleFormat::SAMPLE_FORMAT_HITS) {
        return;
    }
    std::error_code ec;
    std::filesystem::path p{std::string(path)};
    if (std::filesystem::exists(p, ec) && !std::filesystem::is_regular_file(p, ec)) {
        throw std::invalid_argument("Reading 'hits' data requires a regular file: '" + std::string(path) + "'");
    }
    stim::RaiiFile f(path, "rb");
    uint64_t value = 0;
    uint64_t line = 0;
    bool in_digits = false;
    while (line < max_records) {
        int c = getc(f.f);
        if (c >= '0' && c <= '9') {
            value = sat_add(sat_mul(value, 10), (uint64_t)(c - '0'));
            in_digits = true;
            continue;
        }
        if (in_digits && value >= bits_per_record) {
            throw std::invalid_argument(
                "hit index " + std::to_string(value) + " is too large. Expected less than " +
                std::to_string(bits_per_record) + ".");
        }
        value = 0;
        in_digits = false;
        if (c == EOF) {
            return;
        }
        line += c == '\n';
    }
}

void check_text_nesting(const char *data, size_t size, const char *what) {
    size_t depth = 0;
    bool in_comment = false;
    bool in_bracket = false;
    for (size_t k = 0; k < size; k++) {
        char c = data[k];
        if (in_comment) {
            in_comment = c != '\n';
        } else if (in_bracket) {
            in_bracket = c != ']';
        } else if (c == '#') {
            in_comment = true;
        } else if (c == '[') {
            in_bracket = true;
        } else if (c == '{') {
            depth++;
            if (depth > MAX_NESTING) {
                throw std::invalid_argument(
                    std::string(what) + " nests blocks more than " + std::to_string(MAX_NESTING) + " levels deep.");
            }
        } else if (c == '}' && depth > 0) {
            depth--;
        }
    }
}

size_t circuit_depth(const stim::Circuit &circuit) {
    size_t best = 0;
    for (const auto &block : circuit.blocks) {
        size_t d = 1 + circuit_depth(block);
        if (d > best) {
            best = d;
        }
    }
    return best;
}

size_t dem_depth(const stim::DetectorErrorModel &model) {
    size_t best = 0;
    for (const auto &block : model.blocks) {
        size_t d = 1 + dem_depth(block);
        if (d > best) {
            best = d;
        }
    }
    return best;
}

void check_frame_simulation(
    uint64_t num_qubits, uint64_t num_measurements, uint64_t num_detectors, uint64_t num_observables,
    uint64_t batch_size, const char *what) {
    check_bits(batch_size, what);
    check_table(num_qubits, batch_size, what);
    check_table(num_measurements, batch_size, what);
    check_table(num_detectors, batch_size, what);
    check_table(num_observables, batch_size, what);
}

void check_frame_simulation(const stim::Circuit &circuit, uint64_t batch_size, const char *what) {
    check_frame_simulation(
        circuit.count_qubits(), circuit.count_measurements(), circuit.count_detectors(), circuit.count_observables(),
        batch_size, what);
}

void check_circuit_args(const stim::Circuit &circuit, const char *what) {
    for (const auto &op : circuit.operations) {
        if (op.gate_type == stim::GateType::OBSERVABLE_INCLUDE) {
            for (double a : op.args) {
                // Stim casts this to size_t / uint32_t; anything at or past 2^64 makes that cast undefined.
                if (!(a >= 0 && a < 18446744073709551616.0)) {
                    throw std::invalid_argument(
                        std::string(what) + ": OBSERVABLE_INCLUDE index " + std::to_string(a) + " is out of range.");
                }
            }
        }
    }
    for (const auto &block : circuit.blocks) {
        check_circuit_args(block, what);
    }
}

void check_observable_indices(const stim::Circuit &circuit) {
    // Several analyses (error analysis, flows, detecting regions) cast observable indices to
    // int32_t / uint32_t, which is undefined for larger indices.
    if (circuit.count_observables() > (uint64_t{1} << 31)) {
        throw std::invalid_argument("Observable indices of 2^31 or more aren't supported by this operation.");
    }
}

// Follows the control flow of upstream's `get_final_qubit_coords_helper`, looking for the case where
// it indexes `gain_per_iteration` (as long as the shift vector) by a longer list of coordinates.
static bool scan_qubit_coords(
    const stim::Circuit &circuit,
    uint64_t repetitions,
    std::vector<double> &shift,
    std::map<uint64_t, size_t> &out_num_coords) {
    auto initial_shift = shift;
    std::map<uint64_t, size_t> num_coords;
    for (const auto &op : circuit.operations) {
        if (op.gate_type == stim::GateType::REPEAT) {
            if (scan_qubit_coords(op.repeat_block_body(circuit), op.repeat_block_rep_count(), shift, num_coords)) {
                return true;
            }
        } else if (op.gate_type == stim::GateType::SHIFT_COORDS) {
            stim::vec_pad_add_mul(shift, op.args);
        } else if (op.gate_type == stim::GateType::QUBIT_COORDS) {
            if (shift.size() < op.args.size()) {
                shift.resize(op.args.size());
            }
            for (const auto &t : op.targets) {
                if (t.is_qubit_target()) {
                    num_coords[t.qubit_value()] += op.args.size();
                }
            }
        }
    }
    if (repetitions > 1 && shift != initial_shift) {
        for (const auto &kv : num_coords) {
            if (kv.second > shift.size()) {
                return true;
            }
        }
        auto gain = shift;
        for (size_t k = 0; k < initial_shift.size(); k++) {
            gain[k] -= initial_shift[k];
        }
        stim::vec_pad_add_mul(shift, gain, repetitions - 1);
    }
    for (const auto &kv : num_coords) {
        out_num_coords[kv.first] = kv.second;
    }
    return false;
}

bool has_unsafe_qubit_coords(const stim::Circuit &circuit) {
    if (circuit.blocks.empty()) {
        return false;
    }
    std::vector<double> shift;
    std::map<uint64_t, size_t> num_coords;
    return scan_qubit_coords(circuit, 1, shift, num_coords);
}

void check_qubit_coords(const stim::Circuit &circuit) {
    if (has_unsafe_qubit_coords(circuit)) {
        throw std::invalid_argument(
            "A qubit is given coordinates more than once inside a REPEAT block, and has more coordinates in total "
            "than the block's coordinate shift. This operation doesn't support that.");
    }
}

static void blank_qubit_coords(stim::Circuit &circuit) {
    for (auto &op : circuit.operations) {
        if (op.gate_type == stim::GateType::QUBIT_COORDS) {
            op.args = {};
        }
    }
    for (auto &block : circuit.blocks) {
        blank_qubit_coords(block);
    }
}

const stim::Circuit &with_safe_qubit_coords(const stim::Circuit &circuit, stim::Circuit &storage) {
    if (!has_unsafe_qubit_coords(circuit)) {
        return circuit;
    }
    storage = circuit;
    blank_qubit_coords(storage);
    return storage;
}

void check_circuit_depth(size_t depth, const char *what) {
    if (depth > MAX_NESTING) {
        throw std::invalid_argument(
            std::string(what) + " would nest REPEAT blocks more than " + std::to_string(MAX_NESTING) +
            " levels deep.");
    }
}

}  // namespace guard
}  // namespace stimrs
