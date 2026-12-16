#pragma once

#include "stim_rs/shim.h"

#include <cstdint>
#include <memory>
#include <vector>

namespace stimrs {

struct GatesComplex32;
struct GatesUnitaryMatrix;
struct GatesParensArgRange;
struct GatesGateFlags;
struct GatesGateEntry;

struct GatesFlowVecHandle {
    std::vector<stim::Flow<W>> flows;
};

// GateData FFI
uint8_t gates_gate_from_name(rust::Str name);
rust::Vec<GatesGateEntry> gates_all_gates();
rust::String gates_gate_name(uint8_t gate_type);
rust::Vec<rust::String> gates_gate_aliases(uint8_t gate_type);
GatesGateFlags gates_gate_flags(uint8_t gate_type);
GatesParensArgRange gates_gate_num_parens_arguments_range(uint8_t gate_type);
uint8_t gates_gate_inverse(uint8_t gate_type);
uint8_t gates_gate_generalized_inverse(uint8_t gate_type);
uint8_t gates_gate_hadamard_conjugated(uint8_t gate_type, bool ignoring_sign);
std::unique_ptr<TableauHandle> gates_gate_tableau(uint8_t gate_type);
GatesUnitaryMatrix gates_gate_unitary_matrix(uint8_t gate_type);
std::unique_ptr<GatesFlowVecHandle> gates_gate_flows_create(uint8_t gate_type);
size_t gates_flow_vec_len(const GatesFlowVecHandle &vec);
std::unique_ptr<FlowHandle> gates_flow_vec_take(GatesFlowVecHandle &vec, size_t index);

// GateTarget FFI
uint32_t gates_gate_target_from_str(rust::Str text);
rust::String gates_gate_target_str(uint32_t raw);
rust::String gates_gate_target_repr(uint32_t raw);
rust::Vec<uint32_t> gates_target_combined_paulis_from_pauli_string(
    const PauliStringHandle &ps, bool invert);

// CliffordString FFI
std::unique_ptr<CliffordStringHandle> gates_clifford_string_from_text(rust::Str text);
std::unique_ptr<CliffordStringHandle> gates_clifford_string_from_pauli_string(
    const PauliStringHandle &ps);
std::unique_ptr<CliffordStringHandle> gates_clifford_string_from_circuit(
    const CircuitHandle &circuit);
std::unique_ptr<CliffordStringHandle> gates_clifford_string_from_gates(
    rust::Slice<const uint8_t> gate_types);
std::unique_ptr<CliffordStringHandle> gates_clifford_string_random(
    size_t num_qubits, uint64_t seed, bool use_seed);
std::unique_ptr<CliffordStringHandle> gates_clifford_string_all_cliffords();
uint8_t gates_clifford_string_gate_at(const CliffordStringHandle &c, size_t index);
void gates_clifford_string_set_gate_at(
    CliffordStringHandle &c, size_t index, uint8_t gate_type);
std::unique_ptr<CliffordStringHandle> gates_clifford_string_slice(
    const CliffordStringHandle &c, int64_t start, int64_t step, size_t slice_length);
void gates_clifford_string_set_slice_gate(
    CliffordStringHandle &c, int64_t start, int64_t step, size_t slice_length, uint8_t gate_type);
void gates_clifford_string_set_slice_clifford(
    CliffordStringHandle &c,
    int64_t start,
    int64_t step,
    size_t slice_length,
    const CliffordStringHandle &other);
void gates_clifford_string_set_slice_pauli(
    CliffordStringHandle &c,
    int64_t start,
    int64_t step,
    size_t slice_length,
    const PauliStringHandle &ps);
uint8_t gates_single_qubit_tableau_to_gate_type(const TableauHandle &t);
std::unique_ptr<CliffordStringHandle> gates_clifford_string_pow(
    const CliffordStringHandle &c, int64_t power);
void gates_clifford_string_ipow(CliffordStringHandle &c, int64_t power);
std::unique_ptr<CliffordStringHandle> gates_clifford_string_add(
    const CliffordStringHandle &lhs, const CliffordStringHandle &rhs);
void gates_clifford_string_iadd(CliffordStringHandle &lhs, const CliffordStringHandle &rhs);
std::unique_ptr<CliffordStringHandle> gates_clifford_string_mul(
    const CliffordStringHandle &lhs, const CliffordStringHandle &rhs);
void gates_clifford_string_imul(CliffordStringHandle &lhs, const CliffordStringHandle &rhs);
std::unique_ptr<CliffordStringHandle> gates_clifford_string_repeat(
    const CliffordStringHandle &c, size_t repetitions);
void gates_clifford_string_irepeat(CliffordStringHandle &c, size_t repetitions);
std::unique_ptr<PauliStringHandle> gates_clifford_string_x_outputs(
    const CliffordStringHandle &c, bool bit_packed_signs, rust::Vec<uint8_t> &signs_out);
std::unique_ptr<PauliStringHandle> gates_clifford_string_y_outputs(
    const CliffordStringHandle &c, bool bit_packed_signs, rust::Vec<uint8_t> &signs_out);
std::unique_ptr<PauliStringHandle> gates_clifford_string_z_outputs(
    const CliffordStringHandle &c, bool bit_packed_signs, rust::Vec<uint8_t> &signs_out);

}  // namespace stimrs
