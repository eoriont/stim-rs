#include "stim_rs/tableau_sim.h"

#include "stim-rs/src/ffi/base.rs.h"
#include "stim-rs/src/ffi/tableau_sim.rs.h"

#include <algorithm>
#include <complex>
#include <sstream>
#include <stdexcept>
#include <unordered_set>
#include <utility>
#include <vector>

#ifdef __clang__
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-copy-with-user-provided-copy"
#pragma clang diagnostic ignored "-Wunused-parameter"
#endif

#include "stim/gates/gates.h"
#include "stim/util_bot/str_util.h"
#include "stim/util_top/circuit_vs_amplitudes.h"
#include "stim/util_top/circuit_vs_tableau.h"
#include "stim/util_top/stabilizers_to_tableau.h"

#ifdef __clang__
#pragma clang diagnostic pop
#endif

namespace stimrs {

namespace {

constexpr size_t MAX_STATE_VECTOR_QUBITS = 29;

/// Grows the simulator to `n` qubits, first checking that the grown tableau can be allocated.
void ensure_sim_qubits(stim::TableauSimulator<W> &sim, size_t n) {
    if (n > sim.inv_state.num_qubits) {
        guard::check_tableau(n, "A simulator of this many qubits");
    }
    sim.ensure_large_enough_for_qubits(n);
}

/// Checks that a Pauli observable can be applied to the simulator without growing it absurdly.
void check_observable_size(const stim::TableauSimulator<W> &sim, size_t n) {
    if (n > sim.inv_state.num_qubits) {
        // +1 for the ancilla qubit that peek_observable_expectation adds.
        guard::check_tableau(n + 1, "A simulator of this many qubits");
    }
}

std::vector<stim::GateTarget> make_qubit_targets_and_ensure_size(
    stim::TableauSimulator<W> &sim, rust::Slice<const uint32_t> targets) {
    std::vector<stim::GateTarget> gate_targets;
    gate_targets.reserve(targets.size());
    uint32_t max_q = 0;
    for (uint32_t q : targets) {
        if (q > stim::TARGET_VALUE_MASK) {
            throw std::invalid_argument("Target qubit index exceeds maximum allowed value.");
        }
        if (q > max_q) {
            max_q = q;
        }
        gate_targets.push_back(stim::GateTarget::qubit(q));
    }
    if (!targets.empty()) {
        ensure_sim_qubits(sim, static_cast<size_t>(max_q) + 1);
    }
    return gate_targets;
}

}  // namespace

TableauSimulatorHandle::TableauSimulatorHandle(stim::TableauSimulator<W> sim)
    : sim(std::move(sim)) {
}

std::unique_ptr<TableauSimPauliList> tableau_sim_pauli_list_new() {
    return std::make_unique<TableauSimPauliList>();
}

void tableau_sim_pauli_list_push(TableauSimPauliList &list, const PauliStringHandle &p) {
    list.items.push_back(p.value);
}

size_t tableau_sim_pauli_list_len(const TableauSimPauliList &list) {
    return list.items.size();
}

std::unique_ptr<PauliStringHandle> tableau_sim_pauli_list_take(TableauSimPauliList &list, size_t index) {
    if (index >= list.items.size()) {
        throw std::out_of_range("PauliString list index out of range.");
    }
    return std::make_unique<PauliStringHandle>(PauliStringHandle{std::move(list.items[index])});
}

std::unique_ptr<TableauSimulatorHandle> tableau_sim_new(uint64_t seed, bool use_seed) {
    return std::make_unique<TableauSimulatorHandle>(
        stim::TableauSimulator<W>(make_rng(seed, use_seed)));
}

std::unique_ptr<TableauSimulatorHandle> tableau_sim_copy(
    const TableauSimulatorHandle &sim, bool copy_rng, uint64_t seed, bool use_seed) {
    if (copy_rng && use_seed) {
        throw std::invalid_argument("seed and copy_rng are incompatible");
    }
    if (!copy_rng || use_seed) {
        return std::make_unique<TableauSimulatorHandle>(
            stim::TableauSimulator<W>(sim.sim, make_rng(seed, use_seed)));
    }
    return std::make_unique<TableauSimulatorHandle>(sim.sim);
}

size_t tableau_sim_num_qubits(const TableauSimulatorHandle &sim) {
    return sim.sim.inv_state.num_qubits;
}

void tableau_sim_set_num_qubits(TableauSimulatorHandle &sim, uint32_t new_num_qubits) {
    if (new_num_qubits > stim::TARGET_VALUE_MASK) {
        throw std::invalid_argument("new_num_qubits exceeds maximum allowed value.");
    }
    guard::check_tableau(new_num_qubits, "A simulator of this many qubits");
    sim.sim.set_num_qubits(static_cast<size_t>(new_num_qubits));
}

std::unique_ptr<TableauHandle> tableau_sim_current_inverse_tableau(const TableauSimulatorHandle &sim) {
    return std::make_unique<TableauHandle>(TableauHandle{sim.sim.inv_state});
}

void tableau_sim_set_inverse_tableau(TableauSimulatorHandle &sim, const TableauHandle &tableau) {
    sim.sim.inv_state = tableau.value;
}

rust::Vec<uint8_t> tableau_sim_current_measurement_record(const TableauSimulatorHandle &sim) {
    const auto &storage = sim.sim.measurement_record.storage;
    rust::Vec<uint8_t> out;
    out.reserve(storage.size());
    for (bool b : storage) {
        out.push_back(b ? 1 : 0);
    }
    return out;
}

std::unique_ptr<TableauSimPauliList> tableau_sim_canonical_stabilizers(const TableauSimulatorHandle &sim) {
    auto stabilizers = sim.sim.canonical_stabilizers();
    auto list = std::make_unique<TableauSimPauliList>();
    list->items.reserve(stabilizers.size());
    for (auto &s : stabilizers) {
        list->items.emplace_back(std::move(s), false);
    }
    return list;
}

rust::Vec<TableauSimComplexF32> tableau_sim_state_vector(const TableauSimulatorHandle &sim, bool little_endian) {
    if (sim.sim.inv_state.num_qubits > MAX_STATE_VECTOR_QUBITS) {
        std::stringstream ss;
        ss << "State vector for " << sim.sim.inv_state.num_qubits
           << " qubits is too large (maximum supported is " << MAX_STATE_VECTOR_QUBITS << ").";
        throw std::invalid_argument(ss.str());
    }
    auto complex_vec = sim.sim.to_state_vector(little_endian);
    rust::Vec<TableauSimComplexF32> out;
    out.reserve(complex_vec.size());
    for (const auto &c : complex_vec) {
        out.push_back(TableauSimComplexF32{c.real(), c.imag()});
    }
    return out;
}

void tableau_sim_set_state_from_state_vector(
    TableauSimulatorHandle &sim, rust::Slice<const TableauSimComplexF32> state_vector, bool little_endian) {
    std::vector<std::complex<float>> v;
    v.reserve(state_vector.size());
    for (const auto &c : state_vector) {
        v.emplace_back(c.re, c.im);
    }
    sim.sim.inv_state =
        stim::circuit_to_tableau<W>(
            stim::stabilizer_state_vector_to_circuit(v, little_endian), false, false, false)
            .inverse();
}

void tableau_sim_set_state_from_stabilizers(
    TableauSimulatorHandle &sim,
    const TableauSimPauliList &stabilizers,
    bool allow_redundant,
    bool allow_underconstrained) {
    size_t max_len = 0;
    for (const auto &p : stabilizers.items) {
        max_len = std::max(max_len, p.value.num_qubits);
    }
    guard::check_tableau(max_len, "A simulator of this many qubits");
    guard::check_table(stabilizers.items.size(), max_len, "The stabilizer table");
    std::vector<stim::PauliString<W>> converted;
    converted.reserve(stabilizers.items.size());
    for (const auto &p : stabilizers.items) {
        if (p.imag) {
            throw std::invalid_argument("Stabilizers can't have imaginary sign.");
        }
        converted.push_back(p.value);
    }
    sim.sim.inv_state = stim::stabilizers_to_tableau<W>(
        converted, allow_redundant, allow_underconstrained, true);
}

void tableau_sim_do_circuit(TableauSimulatorHandle &sim, const CircuitHandle &circuit) {
    check_observable_size(sim.sim, circuit.circuit.count_qubits());
    sim.sim.safe_do_circuit(circuit.circuit);
}

void tableau_sim_do_circuit_repeated(
    TableauSimulatorHandle &sim, const CircuitHandle &circuit, uint64_t repetitions) {
    check_observable_size(sim.sim, circuit.circuit.count_qubits());
    sim.sim.safe_do_circuit(circuit.circuit, repetitions);
}

void tableau_sim_do_pauli_string(TableauSimulatorHandle &sim, const PauliStringHandle &pauli_string) {
    ensure_sim_qubits(sim.sim, pauli_string.value.value.num_qubits);
    sim.sim.paulis(pauli_string.value.value);
}

void tableau_sim_do_instruction(TableauSimulatorHandle &sim, const RawInstruction &instruction) {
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
    stim::CircuitInstruction ci(
        gate.id,
        args,
        targets,
        std::string_view(instruction.tag.data(), instruction.tag.size()));
    ci.validate();
    size_t needed = 0;
    for (const auto &t : ci.targets) {
        if (t.has_qubit_value()) {
            needed = std::max(needed, static_cast<size_t>(t.qubit_value()) + 1);
        }
    }
    check_observable_size(sim.sim, needed);
    sim.sim.do_operation_ensure_size(ci);
}

void tableau_sim_do_tableau(
    TableauSimulatorHandle &sim, const TableauHandle &tableau, rust::Slice<const uint32_t> targets) {
    if (targets.size() != tableau.value.num_qubits) {
        throw std::invalid_argument("len(tableau) != len(targets)");
    }
    std::vector<size_t> target_vec;
    target_vec.reserve(targets.size());
    std::unordered_set<uint32_t> seen;
    seen.reserve(targets.size());
    size_t max_target = 0;
    for (uint32_t q : targets) {
        if (q > stim::TARGET_VALUE_MASK) {
            throw std::invalid_argument("Target qubit index exceeds maximum allowed value.");
        }
        if (!seen.insert(q).second) {
            std::stringstream ss;
            ss << "targets contains duplicates: ";
            for (size_t i = 0; i < targets.size(); i++) {
                if (i > 0) {
                    ss << ", ";
                }
                ss << targets[i];
            }
            throw std::invalid_argument(ss.str());
        }
        max_target = std::max(max_target, static_cast<size_t>(q));
        target_vec.push_back(static_cast<size_t>(q));
    }
    if (!target_vec.empty()) {
        ensure_sim_qubits(sim.sim, max_target + 1);
    }
    sim.sim.apply_tableau(tableau.value, target_vec);
}

void tableau_sim_do_gate(
    TableauSimulatorHandle &sim,
    rust::Str gate_name,
    rust::Slice<const uint32_t> targets,
    rust::Slice<const double> args) {
    std::string_view name(gate_name.data(), gate_name.size());
    const stim::Gate &gate = stim::GATE_DATA.at(name);
    std::vector<stim::GateTarget> gate_targets;
    gate_targets.reserve(targets.size());
    uint32_t max_q = 0;
    for (uint32_t q : targets) {
        if (q > stim::TARGET_VALUE_MASK) {
            throw std::invalid_argument("Target qubit index exceeds maximum allowed value.");
        }
        if (q > max_q) {
            max_q = q;
        }
        gate_targets.push_back(stim::GateTarget::qubit(q));
    }
    std::vector<double> gate_args(args.begin(), args.end());
    stim::CircuitInstruction ci(gate.id, gate_args, gate_targets, "");
    ci.validate();
    if (!gate_targets.empty()) {
        ensure_sim_qubits(sim.sim, static_cast<size_t>(max_q) + 1);
    }
    sim.sim.do_gate(ci);
}

bool tableau_sim_measure(TableauSimulatorHandle &sim, uint32_t target) {
    if (target > stim::TARGET_VALUE_MASK) {
        throw std::invalid_argument("Target qubit index exceeds maximum allowed value.");
    }
    ensure_sim_qubits(sim.sim, static_cast<size_t>(target) + 1);
    stim::GateTarget g = stim::GateTarget::qubit(target);
    sim.sim.do_MZ(stim::CircuitInstruction{stim::GateType::M, {}, &g, ""});
    return static_cast<bool>(sim.sim.measurement_record.storage.back());
}

rust::Vec<uint8_t> tableau_sim_measure_many(
    TableauSimulatorHandle &sim, rust::Slice<const uint32_t> targets) {
    auto gate_targets = make_qubit_targets_and_ensure_size(sim.sim, targets);
    sim.sim.do_MZ(stim::CircuitInstruction{stim::GateType::M, {}, gate_targets, ""});
    const auto &storage = sim.sim.measurement_record.storage;
    size_t count = gate_targets.size();
    size_t start = storage.size() - count;
    rust::Vec<uint8_t> out;
    out.reserve(count);
    for (size_t i = start; i < storage.size(); i++) {
        out.push_back(storage[i] ? 1 : 0);
    }
    return out;
}

std::unique_ptr<PauliStringHandle> tableau_sim_measure_kickback(
    TableauSimulatorHandle &sim, uint32_t target, bool &out_result) {
    if (target > stim::TARGET_VALUE_MASK) {
        throw std::invalid_argument("Target qubit index exceeds maximum allowed value.");
    }
    ensure_sim_qubits(sim.sim, static_cast<size_t>(target) + 1);
    auto result = sim.sim.measure_kickback_z(stim::GateTarget::qubit(target));
    out_result = result.first;
    if (result.second.num_qubits == 0) {
        return nullptr;
    }
    return std::make_unique<PauliStringHandle>(
        PauliStringHandle{stim::FlexPauliString(std::move(result.second), false)});
}

bool tableau_sim_measure_observable(
    TableauSimulatorHandle &sim, const PauliStringHandle &observable, double flip_probability) {
    if (observable.value.imag) {
        throw std::invalid_argument(
            "Observable isn't Hermitian; it has imaginary sign. Need observable.sign in [1, -1].");
    }
    check_observable_size(sim.sim, observable.value.value.num_qubits);
    return sim.sim.measure_pauli_string(observable.value.value, flip_probability);
}

int8_t tableau_sim_peek_x(const TableauSimulatorHandle &sim, size_t target) {
    if (target >= sim.sim.inv_state.num_qubits) {
        return 0;
    }
    return sim.sim.peek_x(static_cast<uint32_t>(target));
}

int8_t tableau_sim_peek_y(const TableauSimulatorHandle &sim, size_t target) {
    if (target >= sim.sim.inv_state.num_qubits) {
        return 0;
    }
    return sim.sim.peek_y(static_cast<uint32_t>(target));
}

int8_t tableau_sim_peek_z(const TableauSimulatorHandle &sim, size_t target) {
    if (target >= sim.sim.inv_state.num_qubits) {
        return +1;
    }
    return sim.sim.peek_z(static_cast<uint32_t>(target));
}

std::unique_ptr<PauliStringHandle> tableau_sim_peek_bloch(const TableauSimulatorHandle &sim, size_t target) {
    if (target >= sim.sim.inv_state.num_qubits) {
        stim::PauliString<W> result(1);
        result.zs[0] = true;
        return std::make_unique<PauliStringHandle>(
            PauliStringHandle{stim::FlexPauliString(std::move(result), false)});
    }
    return std::make_unique<PauliStringHandle>(
        PauliStringHandle{stim::FlexPauliString(sim.sim.peek_bloch(static_cast<uint32_t>(target)), false)});
}

int8_t tableau_sim_peek_observable_expectation(
    const TableauSimulatorHandle &sim, const PauliStringHandle &observable) {
    if (observable.value.imag) {
        throw std::invalid_argument(
            "Observable isn't Hermitian; it has imaginary sign. Need observable.sign in [1, -1].");
    }
    check_observable_size(sim.sim, observable.value.value.num_qubits);
    return sim.sim.peek_observable_expectation(observable.value.value);
}

void tableau_sim_postselect_x(
    TableauSimulatorHandle &sim, rust::Slice<const uint32_t> targets, bool desired_value) {
    auto gate_targets = make_qubit_targets_and_ensure_size(sim.sim, targets);
    sim.sim.postselect_x(gate_targets, desired_value);
}

void tableau_sim_postselect_y(
    TableauSimulatorHandle &sim, rust::Slice<const uint32_t> targets, bool desired_value) {
    auto gate_targets = make_qubit_targets_and_ensure_size(sim.sim, targets);
    sim.sim.postselect_y(gate_targets, desired_value);
}

void tableau_sim_postselect_z(
    TableauSimulatorHandle &sim, rust::Slice<const uint32_t> targets, bool desired_value) {
    auto gate_targets = make_qubit_targets_and_ensure_size(sim.sim, targets);
    sim.sim.postselect_z(gate_targets, desired_value);
}

void tableau_sim_postselect_observable(
    TableauSimulatorHandle &sim, const PauliStringHandle &observable, bool desired_value) {
    if (observable.value.imag) {
        throw std::invalid_argument(
            "Observable isn't Hermitian; it has imaginary sign. Need observable.sign in [1, -1].");
    }
    check_observable_size(sim.sim, observable.value.value.num_qubits);
    sim.sim.postselect_observable(observable.value.value, desired_value);
}

}  // namespace stimrs
