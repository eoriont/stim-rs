#pragma once

#include "stim_rs/shim.h"

#ifdef __clang__
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-copy-with-user-provided-copy"
#pragma clang diagnostic ignored "-Wunused-parameter"
#endif

#include "stim/simulators/tableau_simulator.h"

#ifdef __clang__
#pragma clang diagnostic pop
#endif

#include <cstdint>
#include <memory>
#include <vector>

namespace stimrs {

struct TableauSimComplexF32;

struct TableauSimulatorHandle {
    explicit TableauSimulatorHandle(stim::TableauSimulator<W> sim);
    stim::TableauSimulator<W> sim;
};

struct TableauSimPauliList {
    std::vector<stim::FlexPauliString> items;
};

std::unique_ptr<TableauSimPauliList> tableau_sim_pauli_list_new();
void tableau_sim_pauli_list_push(TableauSimPauliList &list, const PauliStringHandle &p);
size_t tableau_sim_pauli_list_len(const TableauSimPauliList &list);
std::unique_ptr<PauliStringHandle> tableau_sim_pauli_list_take(TableauSimPauliList &list, size_t index);

std::unique_ptr<TableauSimulatorHandle> tableau_sim_new(uint64_t seed, bool use_seed);
std::unique_ptr<TableauSimulatorHandle> tableau_sim_copy(
    const TableauSimulatorHandle &sim, bool copy_rng, uint64_t seed, bool use_seed);

size_t tableau_sim_num_qubits(const TableauSimulatorHandle &sim);
void tableau_sim_set_num_qubits(TableauSimulatorHandle &sim, uint32_t new_num_qubits);

std::unique_ptr<TableauHandle> tableau_sim_current_inverse_tableau(const TableauSimulatorHandle &sim);
void tableau_sim_set_inverse_tableau(TableauSimulatorHandle &sim, const TableauHandle &tableau);
rust::Vec<uint8_t> tableau_sim_current_measurement_record(const TableauSimulatorHandle &sim);
std::unique_ptr<TableauSimPauliList> tableau_sim_canonical_stabilizers(const TableauSimulatorHandle &sim);

rust::Vec<TableauSimComplexF32> tableau_sim_state_vector(const TableauSimulatorHandle &sim, bool little_endian);
void tableau_sim_set_state_from_state_vector(
    TableauSimulatorHandle &sim, rust::Slice<const TableauSimComplexF32> state_vector, bool little_endian);
void tableau_sim_set_state_from_stabilizers(
    TableauSimulatorHandle &sim,
    const TableauSimPauliList &stabilizers,
    bool allow_redundant,
    bool allow_underconstrained);

void tableau_sim_do_circuit(TableauSimulatorHandle &sim, const CircuitHandle &circuit);
void tableau_sim_do_circuit_repeated(
    TableauSimulatorHandle &sim, const CircuitHandle &circuit, uint64_t repetitions);
void tableau_sim_do_pauli_string(TableauSimulatorHandle &sim, const PauliStringHandle &pauli_string);
void tableau_sim_do_instruction(TableauSimulatorHandle &sim, const RawInstruction &instruction);
void tableau_sim_do_tableau(
    TableauSimulatorHandle &sim, const TableauHandle &tableau, rust::Slice<const uint32_t> targets);
void tableau_sim_do_gate(
    TableauSimulatorHandle &sim,
    rust::Str gate_name,
    rust::Slice<const uint32_t> targets,
    rust::Slice<const double> args);

bool tableau_sim_measure(TableauSimulatorHandle &sim, uint32_t target);
rust::Vec<uint8_t> tableau_sim_measure_many(
    TableauSimulatorHandle &sim, rust::Slice<const uint32_t> targets);
std::unique_ptr<PauliStringHandle> tableau_sim_measure_kickback(
    TableauSimulatorHandle &sim, uint32_t target, bool &out_result);
bool tableau_sim_measure_observable(
    TableauSimulatorHandle &sim, const PauliStringHandle &observable, double flip_probability);

int8_t tableau_sim_peek_x(const TableauSimulatorHandle &sim, size_t target);
int8_t tableau_sim_peek_y(const TableauSimulatorHandle &sim, size_t target);
int8_t tableau_sim_peek_z(const TableauSimulatorHandle &sim, size_t target);
std::unique_ptr<PauliStringHandle> tableau_sim_peek_bloch(const TableauSimulatorHandle &sim, size_t target);
int8_t tableau_sim_peek_observable_expectation(
    const TableauSimulatorHandle &sim, const PauliStringHandle &observable);

void tableau_sim_postselect_x(
    TableauSimulatorHandle &sim, rust::Slice<const uint32_t> targets, bool desired_value);
void tableau_sim_postselect_y(
    TableauSimulatorHandle &sim, rust::Slice<const uint32_t> targets, bool desired_value);
void tableau_sim_postselect_z(
    TableauSimulatorHandle &sim, rust::Slice<const uint32_t> targets, bool desired_value);
void tableau_sim_postselect_observable(
    TableauSimulatorHandle &sim, const PauliStringHandle &observable, bool desired_value);

}  // namespace stimrs
