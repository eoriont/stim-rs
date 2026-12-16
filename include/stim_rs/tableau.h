#pragma once

#include <cstddef>
#include <cstdint>
#include <memory>
#include <vector>

namespace stim {
// Forward-declare before shim.h triggers the circular include pauli_string.h -> pauli_string_ref.inl -> tableau.inl,
// so GCC two-phase lookup finds stim::pauli_xz_to_xyz(bool, bool) in Tableau::y_output_pauli_xyz.
inline uint8_t pauli_xz_to_xyz(bool x, bool z);
}  // namespace stim

#include "stim_rs/shim.h"

#ifdef __clang__
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-copy-with-user-provided-copy"
#pragma clang diagnostic ignored "-Wunused-parameter"
#endif

#include "stim/stabilizers/tableau_iter.h"

#ifdef __clang__
#pragma clang diagnostic pop
#endif

namespace stimrs {

struct TableauComplexF32;
struct TableauNumpyRaw;

struct TableauIteratorHandle {
    stim::TableauIterator<W> value;
};

struct TableauPauliListHandle {
    std::vector<stim::FlexPauliString> items;
};

std::unique_ptr<TableauHandle> tableau_then(const TableauHandle &first, const TableauHandle &second);
std::unique_ptr<TableauHandle> tableau_mul(const TableauHandle &lhs, const TableauHandle &rhs);
std::unique_ptr<TableauHandle> tableau_add(const TableauHandle &lhs, const TableauHandle &rhs);
void tableau_add_assign(TableauHandle &lhs, const TableauHandle &rhs);
std::unique_ptr<TableauHandle> tableau_pow(const TableauHandle &t, int64_t exponent);
std::unique_ptr<TableauHandle> tableau_inverse(const TableauHandle &t, bool unsigned_only);
std::unique_ptr<PauliStringHandle> tableau_call(const TableauHandle &t, const PauliStringHandle &pauli_string);
void tableau_append(TableauHandle &t, const TableauHandle &gate, rust::Slice<const size_t> targets);
void tableau_prepend(TableauHandle &t, const TableauHandle &gate, rust::Slice<const size_t> targets);

std::unique_ptr<TableauHandle> tableau_random(size_t num_qubits, uint64_t seed, bool use_seed);
std::unique_ptr<TableauHandle> tableau_from_named_gate(rust::Str name);
std::unique_ptr<TableauHandle> tableau_from_circuit(
    const CircuitHandle &circuit, bool ignore_noise, bool ignore_measurement, bool ignore_reset);
std::unique_ptr<CircuitHandle> tableau_to_circuit(const TableauHandle &t, rust::Str method);
std::unique_ptr<PauliStringHandle> tableau_to_pauli_string(const TableauHandle &t);

std::unique_ptr<PauliStringHandle> tableau_x_output(const TableauHandle &t, size_t target);
std::unique_ptr<PauliStringHandle> tableau_y_output(const TableauHandle &t, size_t target);
std::unique_ptr<PauliStringHandle> tableau_z_output(const TableauHandle &t, size_t target);

int8_t tableau_x_sign(const TableauHandle &t, size_t target);
int8_t tableau_y_sign(const TableauHandle &t, size_t target);
int8_t tableau_z_sign(const TableauHandle &t, size_t target);

uint8_t tableau_x_output_pauli(const TableauHandle &t, size_t input_index, size_t output_index);
uint8_t tableau_y_output_pauli(const TableauHandle &t, size_t input_index, size_t output_index);
uint8_t tableau_z_output_pauli(const TableauHandle &t, size_t input_index, size_t output_index);

uint8_t tableau_inverse_x_output_pauli(const TableauHandle &t, size_t input_index, size_t output_index);
uint8_t tableau_inverse_y_output_pauli(const TableauHandle &t, size_t input_index, size_t output_index);
uint8_t tableau_inverse_z_output_pauli(const TableauHandle &t, size_t input_index, size_t output_index);

std::unique_ptr<PauliStringHandle> tableau_inverse_x_output(
    const TableauHandle &t, size_t input_index, bool unsigned_only);
std::unique_ptr<PauliStringHandle> tableau_inverse_y_output(
    const TableauHandle &t, size_t input_index, bool unsigned_only);
std::unique_ptr<PauliStringHandle> tableau_inverse_z_output(
    const TableauHandle &t, size_t input_index, bool unsigned_only);

std::unique_ptr<TableauPauliListHandle> tableau_pauli_list_new();
void tableau_pauli_list_push(TableauPauliListHandle &list, const PauliStringHandle &p);
size_t tableau_pauli_list_len(const TableauPauliListHandle &list);
std::unique_ptr<PauliStringHandle> tableau_pauli_list_get(const TableauPauliListHandle &list, size_t index);

std::unique_ptr<TableauHandle> tableau_from_conjugated_generators(
    const TableauPauliListHandle &xs, const TableauPauliListHandle &zs);
std::unique_ptr<TableauHandle> tableau_from_stabilizers(
    const TableauPauliListHandle &stabilizers, bool allow_redundant, bool allow_underconstrained);
std::unique_ptr<TableauPauliListHandle> tableau_to_stabilizers(const TableauHandle &t, bool canonicalize);

rust::Vec<TableauComplexF32> tableau_to_unitary_matrix(const TableauHandle &t, bool little_endian);
std::unique_ptr<TableauHandle> tableau_from_unitary_matrix(
    rust::Slice<const size_t> row_lengths, rust::Slice<const TableauComplexF32> entries, bool little_endian);

rust::Vec<TableauComplexF32> tableau_to_state_vector(const TableauHandle &t, bool little_endian);
std::unique_ptr<TableauHandle> tableau_from_state_vector(
    rust::Slice<const TableauComplexF32> entries, bool little_endian);

TableauNumpyRaw tableau_to_numpy(const TableauHandle &t);
std::unique_ptr<TableauHandle> tableau_from_numpy(
    size_t num_qubits,
    rust::Slice<const uint8_t> x2x,
    rust::Slice<const uint8_t> x2z,
    rust::Slice<const uint8_t> z2x,
    rust::Slice<const uint8_t> z2z,
    rust::Slice<const uint8_t> x_signs,
    bool has_x_signs,
    rust::Slice<const uint8_t> z_signs,
    bool has_z_signs);

std::unique_ptr<TableauIteratorHandle> tableau_iter_all(size_t num_qubits, bool unsigned_only);
std::unique_ptr<TableauIteratorHandle> tableau_iter_clone(const TableauIteratorHandle &iter);
std::unique_ptr<TableauHandle> tableau_iter_next(TableauIteratorHandle &iter);

}  // namespace stimrs
