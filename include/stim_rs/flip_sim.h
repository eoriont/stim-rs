#pragma once

#include "stim_rs/shim.h"

#ifdef __clang__
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-copy-with-user-provided-copy"
#pragma clang diagnostic ignored "-Wunused-parameter"
#endif

#include "stim/simulators/frame_simulator.h"

#ifdef __clang__
#pragma clang diagnostic pop
#endif

namespace stimrs {

struct FlipSimulatorHandle {
    stim::FrameSimulator<W> sim;
};

std::unique_ptr<FlipSimulatorHandle> flip_sim_new(
    size_t batch_size, bool disable_stabilizer_randomization, uint32_t num_qubits, uint64_t seed, bool use_seed);

size_t flip_sim_batch_size(const FlipSimulatorHandle &sim);
size_t flip_sim_num_qubits(const FlipSimulatorHandle &sim);
uint64_t flip_sim_num_observables(const FlipSimulatorHandle &sim);
size_t flip_sim_num_measurements(const FlipSimulatorHandle &sim);
size_t flip_sim_num_detectors(const FlipSimulatorHandle &sim);

void flip_sim_clear(FlipSimulatorHandle &sim);

std::unique_ptr<FlipSimulatorHandle> flip_sim_copy(
    const FlipSimulatorHandle &sim, bool copy_rng, uint64_t seed, bool use_seed);

void flip_sim_do_circuit(FlipSimulatorHandle &sim, const CircuitHandle &circuit);
void flip_sim_do_circuit_repeated(FlipSimulatorHandle &sim, const CircuitHandle &circuit, uint64_t repetitions);
void flip_sim_do_instruction(FlipSimulatorHandle &sim, const RawInstruction &instruction);

void flip_sim_set_pauli_flip(FlipSimulatorHandle &sim, uint8_t pauli, uint32_t qubit_index, size_t instance_index);
std::unique_ptr<PauliStringHandle> flip_sim_peek_pauli_flip(const FlipSimulatorHandle &sim, size_t instance_index);

void flip_sim_broadcast_pauli_errors(
    FlipSimulatorHandle &sim,
    uint8_t pauli,
    size_t mask_rows,
    size_t mask_cols,
    rust::Slice<const uint8_t> mask_packed,
    float p);

void flip_sim_append_measurement_flips(
    FlipSimulatorHandle &sim, size_t num_measurements, rust::Slice<const uint8_t> packed);

rust::Vec<uint8_t> flip_sim_get_flips(
    const FlipSimulatorHandle &sim,
    uint8_t table_kind,
    bool has_major,
    size_t major_index,
    bool has_minor,
    size_t minor_index);

void flip_sim_export_table_into(
    const FlipSimulatorHandle &sim, uint8_t table_kind, bool transpose, rust::Slice<uint8_t> out);

rust::Vec<uint8_t> flip_sim_generate_bernoulli_unpacked(FlipSimulatorHandle &sim, size_t num_samples, float p);
rust::Vec<uint8_t> flip_sim_generate_bernoulli_bit_packed(FlipSimulatorHandle &sim, size_t num_samples, float p);
void flip_sim_generate_bernoulli_bit_packed_into(
    FlipSimulatorHandle &sim, size_t num_samples, float p, rust::Slice<uint8_t> out);

}  // namespace stimrs
