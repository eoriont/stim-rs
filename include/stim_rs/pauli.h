#pragma once

#include "stim_rs/shim.h"

#ifdef __clang__
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-copy-with-user-provided-copy"
#pragma clang diagnostic ignored "-Wunused-parameter"
#endif

#include "stim/stabilizers/pauli_string_iter.h"

#ifdef __clang__
#pragma clang diagnostic pop
#endif

namespace stimrs {

struct PauliComplexF32;
struct PauliNumpyBits;
struct PauliSignBits;

struct PauliStringIteratorHandle {
    stim::PauliStringIterator<W> value;
};

// PauliString construction, inspection, indexing, slicing
std::unique_ptr<PauliStringHandle> pauli_from_paulis(rust::Slice<const uint8_t> paulis);
std::unique_ptr<PauliStringHandle> pauli_random(
    size_t num_qubits, bool allow_imaginary, uint64_t seed, bool use_seed);
PauliSignBits pauli_sign(const PauliStringHandle &p);
void pauli_set_sign(PauliStringHandle &p, bool negative, bool imag);
size_t pauli_weight(const PauliStringHandle &p);
uint8_t pauli_get_item(const PauliStringHandle &p, int64_t index);
void pauli_set_item(PauliStringHandle &p, int64_t index, uint8_t pauli);
std::unique_ptr<PauliStringHandle> pauli_get_slice(
    const PauliStringHandle &p, int64_t start, int64_t step, size_t slice_length);
rust::Vec<uint64_t> pauli_indices(const PauliStringHandle &p, rust::Str included_paulis);
bool pauli_commutes(const PauliStringHandle &a, const PauliStringHandle &b);

// PauliString arithmetic and in-place operators
std::unique_ptr<PauliStringHandle> pauli_add(const PauliStringHandle &lhs, const PauliStringHandle &rhs);
void pauli_iadd(PauliStringHandle &lhs, const PauliStringHandle &rhs);
std::unique_ptr<PauliStringHandle> pauli_mul(const PauliStringHandle &lhs, const PauliStringHandle &rhs);
void pauli_imul(PauliStringHandle &lhs, const PauliStringHandle &rhs);
std::unique_ptr<PauliStringHandle> pauli_mul_phase(const PauliStringHandle &lhs, float re, float im);
void pauli_imul_phase(PauliStringHandle &lhs, float re, float im);
std::unique_ptr<PauliStringHandle> pauli_div_phase(const PauliStringHandle &lhs, float re, float im);
void pauli_idiv_phase(PauliStringHandle &lhs, float re, float im);
std::unique_ptr<PauliStringHandle> pauli_mul_repeat(const PauliStringHandle &lhs, size_t power);
void pauli_imul_repeat(PauliStringHandle &lhs, size_t power);
std::unique_ptr<PauliStringHandle> pauli_neg(const PauliStringHandle &p);

// PauliString conversions
std::unique_ptr<TableauHandle> pauli_to_tableau(const PauliStringHandle &p);
PauliNumpyBits pauli_to_numpy(const PauliStringHandle &p, bool bit_packed);
std::unique_ptr<PauliStringHandle> pauli_from_numpy_bool(
    rust::Slice<const uint8_t> xs, rust::Slice<const uint8_t> zs, bool negative, bool imag);
std::unique_ptr<PauliStringHandle> pauli_from_numpy_packed(
    rust::Slice<const uint8_t> xs, rust::Slice<const uint8_t> zs, size_t num_qubits, bool negative, bool imag);
rust::Vec<PauliComplexF32> pauli_to_unitary_matrix(const PauliStringHandle &p, rust::Str endian);
std::unique_ptr<PauliStringHandle> pauli_from_unitary_matrix(
    rust::Slice<const PauliComplexF32> data,
    rust::Slice<const size_t> row_lengths,
    rust::Str endian,
    bool ignore_sign);

// PauliString conjugation
std::unique_ptr<PauliStringHandle> pauli_after_circuit(const PauliStringHandle &p, const CircuitHandle &circuit);
std::unique_ptr<PauliStringHandle> pauli_before_circuit(const PauliStringHandle &p, const CircuitHandle &circuit);
std::unique_ptr<PauliStringHandle> pauli_after_instruction(const PauliStringHandle &p, const RawInstruction &inst);
std::unique_ptr<PauliStringHandle> pauli_before_instruction(const PauliStringHandle &p, const RawInstruction &inst);
std::unique_ptr<PauliStringHandle> pauli_after_tableau(
    const PauliStringHandle &p, const TableauHandle &tableau, rust::Slice<const size_t> targets);
std::unique_ptr<PauliStringHandle> pauli_before_tableau(
    const PauliStringHandle &p, const TableauHandle &tableau, rust::Slice<const size_t> targets);

// PauliStringIterator
std::unique_ptr<PauliStringIteratorHandle> pauli_iter_all(
    size_t num_qubits, size_t min_weight, bool has_max_weight, int64_t max_weight, rust::Str allowed_paulis);
std::unique_ptr<PauliStringHandle> pauli_iter_next(PauliStringIteratorHandle &iter);
std::unique_ptr<PauliStringIteratorHandle> pauli_iter_clone(const PauliStringIteratorHandle &iter);
void pauli_iter_restart(PauliStringIteratorHandle &iter);

// Flow
std::unique_ptr<FlowHandle> pauli_flow_empty();
std::unique_ptr<FlowHandle> pauli_flow_from_parts(
    const PauliStringHandle &input,
    const PauliStringHandle &output,
    rust::Slice<const int32_t> measurements,
    rust::Slice<const uint32_t> observables);
std::unique_ptr<PauliStringHandle> pauli_flow_input_copy(const FlowHandle &flow);
std::unique_ptr<PauliStringHandle> pauli_flow_output_copy(const FlowHandle &flow);
rust::Vec<int32_t> pauli_flow_measurements_copy(const FlowHandle &flow);
rust::Vec<uint32_t> pauli_flow_included_observables_copy(const FlowHandle &flow);
std::unique_ptr<FlowHandle> pauli_flow_mul(const FlowHandle &lhs, const FlowHandle &rhs);

// Internal helpers for cross-area verification in unit tests
std::unique_ptr<TableauHandle> pauli_test_tableau_from_named_gate(rust::Str name);
std::unique_ptr<PauliStringHandle> pauli_test_tableau_to_pauli_string(const TableauHandle &tableau);
std::unique_ptr<PauliStringHandle> pauli_test_tableau_x_output(const TableauHandle &tableau, size_t index);
std::unique_ptr<PauliStringHandle> pauli_test_tableau_z_output(const TableauHandle &tableau, size_t index);
bool pauli_test_circuit_has_flow(const CircuitHandle &circuit, const FlowHandle &flow, bool unsigned_flow);

}  // namespace stimrs
