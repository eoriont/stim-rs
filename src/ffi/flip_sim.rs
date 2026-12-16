#[cxx::bridge(namespace = "stimrs")]
mod bridge {
    #[allow(dead_code)]
    unsafe extern "C++" {
        include!("stim_rs/flip_sim.h");

        type CircuitHandle = crate::ffi::CircuitHandle;
        type DetectorErrorModelHandle = crate::ffi::DetectorErrorModelHandle;
        type PauliStringHandle = crate::ffi::PauliStringHandle;
        type TableauHandle = crate::ffi::TableauHandle;
        type CliffordStringHandle = crate::ffi::CliffordStringHandle;
        type FlowHandle = crate::ffi::FlowHandle;
        type RawInstruction = crate::ffi::RawInstruction;

        type FlipSimulatorHandle;

        fn flip_sim_new(
            batch_size: usize,
            disable_stabilizer_randomization: bool,
            num_qubits: u32,
            seed: u64,
            use_seed: bool,
        ) -> Result<UniquePtr<FlipSimulatorHandle>>;

        fn flip_sim_batch_size(sim: &FlipSimulatorHandle) -> usize;
        fn flip_sim_num_qubits(sim: &FlipSimulatorHandle) -> usize;
        fn flip_sim_num_observables(sim: &FlipSimulatorHandle) -> u64;
        fn flip_sim_num_measurements(sim: &FlipSimulatorHandle) -> usize;
        fn flip_sim_num_detectors(sim: &FlipSimulatorHandle) -> usize;

        fn flip_sim_clear(sim: Pin<&mut FlipSimulatorHandle>);

        fn flip_sim_copy(
            sim: &FlipSimulatorHandle,
            copy_rng: bool,
            seed: u64,
            use_seed: bool,
        ) -> Result<UniquePtr<FlipSimulatorHandle>>;

        fn flip_sim_do_circuit(
            sim: Pin<&mut FlipSimulatorHandle>,
            circuit: &CircuitHandle,
        ) -> Result<()>;

        fn flip_sim_do_circuit_repeated(
            sim: Pin<&mut FlipSimulatorHandle>,
            circuit: &CircuitHandle,
            repetitions: u64,
        ) -> Result<()>;

        fn flip_sim_do_instruction(
            sim: Pin<&mut FlipSimulatorHandle>,
            instruction: &RawInstruction,
        ) -> Result<()>;

        fn flip_sim_set_pauli_flip(
            sim: Pin<&mut FlipSimulatorHandle>,
            pauli: u8,
            qubit_index: u32,
            instance_index: usize,
        ) -> Result<()>;

        fn flip_sim_peek_pauli_flip(
            sim: &FlipSimulatorHandle,
            instance_index: usize,
        ) -> Result<UniquePtr<PauliStringHandle>>;

        fn flip_sim_broadcast_pauli_errors(
            sim: Pin<&mut FlipSimulatorHandle>,
            pauli: u8,
            mask_rows: usize,
            mask_cols: usize,
            mask_packed: &[u8],
            p: f32,
        ) -> Result<()>;

        fn flip_sim_append_measurement_flips(
            sim: Pin<&mut FlipSimulatorHandle>,
            num_measurements: usize,
            packed: &[u8],
        ) -> Result<()>;

        fn flip_sim_get_flips(
            sim: &FlipSimulatorHandle,
            table_kind: u8,
            has_major: bool,
            major_index: usize,
            has_minor: bool,
            minor_index: usize,
        ) -> Result<Vec<u8>>;

        fn flip_sim_export_table_into(
            sim: &FlipSimulatorHandle,
            table_kind: u8,
            transpose: bool,
            out: &mut [u8],
        ) -> Result<()>;

        fn flip_sim_generate_bernoulli_unpacked(
            sim: Pin<&mut FlipSimulatorHandle>,
            num_samples: usize,
            p: f32,
        ) -> Result<Vec<u8>>;

        fn flip_sim_generate_bernoulli_bit_packed(
            sim: Pin<&mut FlipSimulatorHandle>,
            num_samples: usize,
            p: f32,
        ) -> Result<Vec<u8>>;

        fn flip_sim_generate_bernoulli_bit_packed_into(
            sim: Pin<&mut FlipSimulatorHandle>,
            num_samples: usize,
            p: f32,
            out: &mut [u8],
        ) -> Result<()>;
    }
}

#[allow(unused_imports)]
pub(crate) use bridge::*;

// SAFETY: FlipSimulatorHandle owns a plain stim::FrameSimulator<W> value (vectors, bit tables,
// std::mt19937_64) with no thread affinity, shared ownership, or interior mutability behind const
// methods.
unsafe impl Send for FlipSimulatorHandle {}
unsafe impl Sync for FlipSimulatorHandle {}
