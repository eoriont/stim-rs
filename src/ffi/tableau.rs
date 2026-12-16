#[cxx::bridge(namespace = "stimrs")]
mod bridge {
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct TableauComplexF32 {
        re: f32,
        im: f32,
    }

    struct TableauNumpyRaw {
        num_qubits: usize,
        x2x: Vec<u8>,
        x2z: Vec<u8>,
        z2x: Vec<u8>,
        z2z: Vec<u8>,
        x_signs: Vec<u8>,
        z_signs: Vec<u8>,
    }

    #[allow(dead_code)]
    unsafe extern "C++" {
        include!("stim_rs/tableau.h");

        type CircuitHandle = crate::ffi::CircuitHandle;
        type DetectorErrorModelHandle = crate::ffi::DetectorErrorModelHandle;
        type PauliStringHandle = crate::ffi::PauliStringHandle;
        type TableauHandle = crate::ffi::TableauHandle;
        type CliffordStringHandle = crate::ffi::CliffordStringHandle;
        type FlowHandle = crate::ffi::FlowHandle;
        type RawInstruction = crate::ffi::RawInstruction;

        type TableauIteratorHandle;
        type TableauPauliListHandle;

        fn tableau_then(
            first: &TableauHandle,
            second: &TableauHandle,
        ) -> Result<UniquePtr<TableauHandle>>;
        fn tableau_mul(
            lhs: &TableauHandle,
            rhs: &TableauHandle,
        ) -> Result<UniquePtr<TableauHandle>>;
        fn tableau_add(
            lhs: &TableauHandle,
            rhs: &TableauHandle,
        ) -> Result<UniquePtr<TableauHandle>>;
        fn tableau_add_assign(lhs: Pin<&mut TableauHandle>, rhs: &TableauHandle) -> Result<()>;
        fn tableau_pow(t: &TableauHandle, exponent: i64) -> Result<UniquePtr<TableauHandle>>;
        fn tableau_inverse(
            t: &TableauHandle,
            unsigned_only: bool,
        ) -> Result<UniquePtr<TableauHandle>>;
        fn tableau_call(
            t: &TableauHandle,
            pauli_string: &PauliStringHandle,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn tableau_append(
            t: Pin<&mut TableauHandle>,
            gate: &TableauHandle,
            targets: &[usize],
        ) -> Result<()>;
        fn tableau_prepend(
            t: Pin<&mut TableauHandle>,
            gate: &TableauHandle,
            targets: &[usize],
        ) -> Result<()>;

        fn tableau_random(
            num_qubits: usize,
            seed: u64,
            use_seed: bool,
        ) -> Result<UniquePtr<TableauHandle>>;
        fn tableau_from_named_gate(name: &str) -> Result<UniquePtr<TableauHandle>>;
        fn tableau_from_circuit(
            circuit: &CircuitHandle,
            ignore_noise: bool,
            ignore_measurement: bool,
            ignore_reset: bool,
        ) -> Result<UniquePtr<TableauHandle>>;
        fn tableau_to_circuit(t: &TableauHandle, method: &str) -> Result<UniquePtr<CircuitHandle>>;
        fn tableau_to_pauli_string(t: &TableauHandle) -> Result<UniquePtr<PauliStringHandle>>;

        fn tableau_x_output(
            t: &TableauHandle,
            target: usize,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn tableau_y_output(
            t: &TableauHandle,
            target: usize,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn tableau_z_output(
            t: &TableauHandle,
            target: usize,
        ) -> Result<UniquePtr<PauliStringHandle>>;

        fn tableau_x_sign(t: &TableauHandle, target: usize) -> Result<i8>;
        fn tableau_y_sign(t: &TableauHandle, target: usize) -> Result<i8>;
        fn tableau_z_sign(t: &TableauHandle, target: usize) -> Result<i8>;

        fn tableau_x_output_pauli(
            t: &TableauHandle,
            input_index: usize,
            output_index: usize,
        ) -> Result<u8>;
        fn tableau_y_output_pauli(
            t: &TableauHandle,
            input_index: usize,
            output_index: usize,
        ) -> Result<u8>;
        fn tableau_z_output_pauli(
            t: &TableauHandle,
            input_index: usize,
            output_index: usize,
        ) -> Result<u8>;

        fn tableau_inverse_x_output_pauli(
            t: &TableauHandle,
            input_index: usize,
            output_index: usize,
        ) -> Result<u8>;
        fn tableau_inverse_y_output_pauli(
            t: &TableauHandle,
            input_index: usize,
            output_index: usize,
        ) -> Result<u8>;
        fn tableau_inverse_z_output_pauli(
            t: &TableauHandle,
            input_index: usize,
            output_index: usize,
        ) -> Result<u8>;

        fn tableau_inverse_x_output(
            t: &TableauHandle,
            input_index: usize,
            unsigned_only: bool,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn tableau_inverse_y_output(
            t: &TableauHandle,
            input_index: usize,
            unsigned_only: bool,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn tableau_inverse_z_output(
            t: &TableauHandle,
            input_index: usize,
            unsigned_only: bool,
        ) -> Result<UniquePtr<PauliStringHandle>>;

        fn tableau_pauli_list_new() -> UniquePtr<TableauPauliListHandle>;
        fn tableau_pauli_list_push(list: Pin<&mut TableauPauliListHandle>, p: &PauliStringHandle);
        fn tableau_pauli_list_len(list: &TableauPauliListHandle) -> usize;
        fn tableau_pauli_list_get(
            list: &TableauPauliListHandle,
            index: usize,
        ) -> Result<UniquePtr<PauliStringHandle>>;

        fn tableau_from_conjugated_generators(
            xs: &TableauPauliListHandle,
            zs: &TableauPauliListHandle,
        ) -> Result<UniquePtr<TableauHandle>>;
        fn tableau_from_stabilizers(
            stabilizers: &TableauPauliListHandle,
            allow_redundant: bool,
            allow_underconstrained: bool,
        ) -> Result<UniquePtr<TableauHandle>>;
        fn tableau_to_stabilizers(
            t: &TableauHandle,
            canonicalize: bool,
        ) -> Result<UniquePtr<TableauPauliListHandle>>;

        fn tableau_to_unitary_matrix(
            t: &TableauHandle,
            little_endian: bool,
        ) -> Result<Vec<TableauComplexF32>>;
        fn tableau_from_unitary_matrix(
            row_lengths: &[usize],
            entries: &[TableauComplexF32],
            little_endian: bool,
        ) -> Result<UniquePtr<TableauHandle>>;

        fn tableau_to_state_vector(
            t: &TableauHandle,
            little_endian: bool,
        ) -> Result<Vec<TableauComplexF32>>;
        fn tableau_from_state_vector(
            entries: &[TableauComplexF32],
            little_endian: bool,
        ) -> Result<UniquePtr<TableauHandle>>;

        fn tableau_to_numpy(t: &TableauHandle) -> Result<TableauNumpyRaw>;
        #[allow(clippy::too_many_arguments)]
        fn tableau_from_numpy(
            num_qubits: usize,
            x2x: &[u8],
            x2z: &[u8],
            z2x: &[u8],
            z2z: &[u8],
            x_signs: &[u8],
            has_x_signs: bool,
            z_signs: &[u8],
            has_z_signs: bool,
        ) -> Result<UniquePtr<TableauHandle>>;

        fn tableau_iter_all(
            num_qubits: usize,
            unsigned_only: bool,
        ) -> Result<UniquePtr<TableauIteratorHandle>>;
        fn tableau_iter_clone(iter: &TableauIteratorHandle) -> UniquePtr<TableauIteratorHandle>;
        fn tableau_iter_next(iter: Pin<&mut TableauIteratorHandle>) -> UniquePtr<TableauHandle>;
    }
}

#[allow(unused_imports)]
pub(crate) use bridge::*;
