#[cxx::bridge(namespace = "stimrs")]
mod bridge {
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct TableauSimComplexF32 {
        re: f32,
        im: f32,
    }

    #[allow(dead_code)]
    unsafe extern "C++" {
        include!("stim_rs/tableau_sim.h");

        type CircuitHandle = crate::ffi::CircuitHandle;
        type DetectorErrorModelHandle = crate::ffi::DetectorErrorModelHandle;
        type PauliStringHandle = crate::ffi::PauliStringHandle;
        type TableauHandle = crate::ffi::TableauHandle;
        type CliffordStringHandle = crate::ffi::CliffordStringHandle;
        type FlowHandle = crate::ffi::FlowHandle;
        type RawInstruction = crate::ffi::RawInstruction;

        type TableauSimulatorHandle;
        type TableauSimPauliList;

        fn tableau_sim_pauli_list_new() -> UniquePtr<TableauSimPauliList>;
        fn tableau_sim_pauli_list_push(list: Pin<&mut TableauSimPauliList>, p: &PauliStringHandle);
        fn tableau_sim_pauli_list_len(list: &TableauSimPauliList) -> usize;
        fn tableau_sim_pauli_list_take(
            list: Pin<&mut TableauSimPauliList>,
            index: usize,
        ) -> Result<UniquePtr<PauliStringHandle>>;

        fn tableau_sim_new(seed: u64, use_seed: bool) -> Result<UniquePtr<TableauSimulatorHandle>>;
        fn tableau_sim_copy(
            sim: &TableauSimulatorHandle,
            copy_rng: bool,
            seed: u64,
            use_seed: bool,
        ) -> Result<UniquePtr<TableauSimulatorHandle>>;

        fn tableau_sim_num_qubits(sim: &TableauSimulatorHandle) -> usize;
        fn tableau_sim_set_num_qubits(
            sim: Pin<&mut TableauSimulatorHandle>,
            new_num_qubits: u32,
        ) -> Result<()>;

        fn tableau_sim_current_inverse_tableau(
            sim: &TableauSimulatorHandle,
        ) -> UniquePtr<TableauHandle>;
        fn tableau_sim_set_inverse_tableau(
            sim: Pin<&mut TableauSimulatorHandle>,
            tableau: &TableauHandle,
        );
        fn tableau_sim_current_measurement_record(sim: &TableauSimulatorHandle) -> Vec<u8>;
        fn tableau_sim_canonical_stabilizers(
            sim: &TableauSimulatorHandle,
        ) -> Result<UniquePtr<TableauSimPauliList>>;

        fn tableau_sim_state_vector(
            sim: &TableauSimulatorHandle,
            little_endian: bool,
        ) -> Result<Vec<TableauSimComplexF32>>;
        fn tableau_sim_set_state_from_state_vector(
            sim: Pin<&mut TableauSimulatorHandle>,
            state_vector: &[TableauSimComplexF32],
            little_endian: bool,
        ) -> Result<()>;
        fn tableau_sim_set_state_from_stabilizers(
            sim: Pin<&mut TableauSimulatorHandle>,
            stabilizers: &TableauSimPauliList,
            allow_redundant: bool,
            allow_underconstrained: bool,
        ) -> Result<()>;

        fn tableau_sim_do_circuit(
            sim: Pin<&mut TableauSimulatorHandle>,
            circuit: &CircuitHandle,
        ) -> Result<()>;
        fn tableau_sim_do_circuit_repeated(
            sim: Pin<&mut TableauSimulatorHandle>,
            circuit: &CircuitHandle,
            repetitions: u64,
        ) -> Result<()>;
        fn tableau_sim_do_pauli_string(
            sim: Pin<&mut TableauSimulatorHandle>,
            pauli_string: &PauliStringHandle,
        ) -> Result<()>;
        fn tableau_sim_do_instruction(
            sim: Pin<&mut TableauSimulatorHandle>,
            instruction: &RawInstruction,
        ) -> Result<()>;
        fn tableau_sim_do_tableau(
            sim: Pin<&mut TableauSimulatorHandle>,
            tableau: &TableauHandle,
            targets: &[u32],
        ) -> Result<()>;
        fn tableau_sim_do_gate(
            sim: Pin<&mut TableauSimulatorHandle>,
            gate_name: &str,
            targets: &[u32],
            args: &[f64],
        ) -> Result<()>;

        fn tableau_sim_measure(sim: Pin<&mut TableauSimulatorHandle>, target: u32) -> Result<bool>;
        fn tableau_sim_measure_many(
            sim: Pin<&mut TableauSimulatorHandle>,
            targets: &[u32],
        ) -> Result<Vec<u8>>;
        fn tableau_sim_measure_kickback(
            sim: Pin<&mut TableauSimulatorHandle>,
            target: u32,
            out_result: &mut bool,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn tableau_sim_measure_observable(
            sim: Pin<&mut TableauSimulatorHandle>,
            observable: &PauliStringHandle,
            flip_probability: f64,
        ) -> Result<bool>;

        fn tableau_sim_peek_x(sim: &TableauSimulatorHandle, target: usize) -> i8;
        fn tableau_sim_peek_y(sim: &TableauSimulatorHandle, target: usize) -> i8;
        fn tableau_sim_peek_z(sim: &TableauSimulatorHandle, target: usize) -> i8;
        fn tableau_sim_peek_bloch(
            sim: &TableauSimulatorHandle,
            target: usize,
        ) -> UniquePtr<PauliStringHandle>;
        fn tableau_sim_peek_observable_expectation(
            sim: &TableauSimulatorHandle,
            observable: &PauliStringHandle,
        ) -> Result<i8>;

        fn tableau_sim_postselect_x(
            sim: Pin<&mut TableauSimulatorHandle>,
            targets: &[u32],
            desired_value: bool,
        ) -> Result<()>;
        fn tableau_sim_postselect_y(
            sim: Pin<&mut TableauSimulatorHandle>,
            targets: &[u32],
            desired_value: bool,
        ) -> Result<()>;
        fn tableau_sim_postselect_z(
            sim: Pin<&mut TableauSimulatorHandle>,
            targets: &[u32],
            desired_value: bool,
        ) -> Result<()>;
        fn tableau_sim_postselect_observable(
            sim: Pin<&mut TableauSimulatorHandle>,
            observable: &PauliStringHandle,
            desired_value: bool,
        ) -> Result<()>;
    }
}

#[allow(unused_imports)]
pub(crate) use bridge::*;

// SAFETY: TableauSimulatorHandle and TableauSimPauliList own plain C++ value types
// with no thread affinity, shared ownership, or interior mutability behind `const` methods.
unsafe impl Send for TableauSimulatorHandle {}
unsafe impl Sync for TableauSimulatorHandle {}
unsafe impl Send for TableauSimPauliList {}
unsafe impl Sync for TableauSimPauliList {}
