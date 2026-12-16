#pragma once

#include "stim_rs/shim.h"
#include "stim-rs/src/ffi/base.rs.h"

namespace stimrs {

struct CircuitOpsTargetGroup;
struct CircuitOpsRepeatMeta;
struct CircuitOpsCoordEntry;
struct CircuitOpsSignsRaw;

// CircuitInstruction operations
RawInstruction circuit_ops_instruction_new(
    rust::Str name,
    rust::Slice<const uint32_t> targets,
    rust::Slice<const double> args,
    rust::Str tag);
RawInstruction circuit_ops_instruction_from_str(rust::Str text);
rust::String circuit_ops_instruction_str(const RawInstruction &instruction);
uint64_t circuit_ops_instruction_num_measurements(const RawInstruction &instruction);
rust::Vec<CircuitOpsTargetGroup> circuit_ops_instruction_target_groups(
    const RawInstruction &instruction);
rust::Vec<uint32_t> circuit_ops_pauli_string_to_targets(const PauliStringHandle &ps);

// Circuit inspection & queries
size_t circuit_ops_len(const CircuitHandle &circuit);
size_t circuit_ops_num_qubits(const CircuitHandle &circuit);
size_t circuit_ops_num_sweep_bits(const CircuitHandle &circuit);
uint64_t circuit_ops_num_ticks(const CircuitHandle &circuit);
bool circuit_ops_item_is_repeat(const CircuitHandle &circuit, size_t index);
RawInstruction circuit_ops_get_instruction(const CircuitHandle &circuit, size_t index);
CircuitOpsRepeatMeta circuit_ops_get_repeat_meta(const CircuitHandle &circuit, size_t index);
std::unique_ptr<CircuitHandle> circuit_ops_get_repeat_body(
    const CircuitHandle &circuit, size_t index);
std::unique_ptr<CircuitHandle> circuit_ops_slice(
    const CircuitHandle &circuit, int64_t start, int64_t step, int64_t slice_length);
bool circuit_ops_approx_equals(const CircuitHandle &lhs, const CircuitHandle &rhs, double atol);
uint64_t circuit_ops_count_determined_measurements(
    const CircuitHandle &circuit, bool unknown_input);
rust::Vec<CircuitOpsCoordEntry> circuit_ops_get_detector_coordinates(
    const CircuitHandle &circuit, rust::Slice<const uint64_t> only, bool use_only);
rust::Vec<CircuitOpsCoordEntry> circuit_ops_get_final_qubit_coordinates(
    const CircuitHandle &circuit);
CircuitOpsSignsRaw circuit_ops_reference_signs(const CircuitHandle &circuit, bool bit_packed);

// Circuit mutation & arithmetic
void circuit_ops_clear(CircuitHandle &circuit);
std::unique_ptr<CircuitHandle> circuit_ops_add(
    const CircuitHandle &lhs, const CircuitHandle &rhs);
void circuit_ops_iadd(CircuitHandle &lhs, const CircuitHandle &rhs);
std::unique_ptr<CircuitHandle> circuit_ops_mul(const CircuitHandle &circuit, uint64_t repetitions);
void circuit_ops_imul(CircuitHandle &circuit, uint64_t repetitions);
void circuit_ops_append(
    CircuitHandle &circuit,
    rust::Str name,
    rust::Slice<const uint32_t> targets,
    rust::Slice<const double> args,
    rust::Str tag);
void circuit_ops_append_repeat_block(
    CircuitHandle &circuit, uint64_t repeat_count, const CircuitHandle &body, rust::Str tag);
void circuit_ops_append_from_text(CircuitHandle &circuit, rust::Str text);
void circuit_ops_insert_instruction(
    CircuitHandle &circuit, size_t index, const RawInstruction &instruction);
void circuit_ops_insert_repeat_block(
    CircuitHandle &circuit,
    size_t index,
    uint64_t repeat_count,
    const CircuitHandle &body,
    rust::Str tag);
void circuit_ops_insert_circuit(
    CircuitHandle &circuit, size_t index, const CircuitHandle &other);
void circuit_ops_erase(CircuitHandle &circuit, size_t index);

// Circuit transformations & generation
std::unique_ptr<CircuitHandle> circuit_ops_decomposed(const CircuitHandle &circuit);
std::unique_ptr<CircuitHandle> circuit_ops_flattened(const CircuitHandle &circuit);
std::unique_ptr<CircuitHandle> circuit_ops_with_inlined_feedback(const CircuitHandle &circuit);
std::unique_ptr<CircuitHandle> circuit_ops_without_noise(const CircuitHandle &circuit);
std::unique_ptr<CircuitHandle> circuit_ops_without_tags(const CircuitHandle &circuit);
std::unique_ptr<CircuitHandle> circuit_ops_generated(
    rust::Str code_task,
    uint32_t distance,
    uint64_t rounds,
    double after_clifford_depolarization,
    double before_round_data_depolarization,
    double before_measure_flip_probability,
    double after_reset_flip_probability);

}  // namespace stimrs
