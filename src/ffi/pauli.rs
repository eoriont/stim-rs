#[cxx::bridge(namespace = "stimrs")]
mod bridge {
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct PauliComplexF32 {
        re: f32,
        im: f32,
    }

    #[derive(Debug)]
    struct PauliNumpyBits {
        xs: Vec<u8>,
        zs: Vec<u8>,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct PauliSignBits {
        negative: bool,
        imag: bool,
    }

    #[allow(dead_code)]
    unsafe extern "C++" {
        include!("stim_rs/pauli.h");

        type CircuitHandle = crate::ffi::CircuitHandle;
        type DetectorErrorModelHandle = crate::ffi::DetectorErrorModelHandle;
        type PauliStringHandle = crate::ffi::PauliStringHandle;
        type TableauHandle = crate::ffi::TableauHandle;
        type CliffordStringHandle = crate::ffi::CliffordStringHandle;
        type FlowHandle = crate::ffi::FlowHandle;
        type RawInstruction = crate::ffi::RawInstruction;

        type PauliStringIteratorHandle;

        fn pauli_from_paulis(paulis: &[u8]) -> Result<UniquePtr<PauliStringHandle>>;
        fn pauli_random(
            num_qubits: usize,
            allow_imaginary: bool,
            seed: u64,
            use_seed: bool,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn pauli_sign(p: &PauliStringHandle) -> PauliSignBits;
        fn pauli_set_sign(p: Pin<&mut PauliStringHandle>, negative: bool, imag: bool);
        fn pauli_weight(p: &PauliStringHandle) -> usize;
        fn pauli_get_item(p: &PauliStringHandle, index: i64) -> Result<u8>;
        fn pauli_set_item(p: Pin<&mut PauliStringHandle>, index: i64, pauli: u8) -> Result<()>;
        fn pauli_get_slice(
            p: &PauliStringHandle,
            start: i64,
            step: i64,
            slice_length: usize,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn pauli_indices(p: &PauliStringHandle, included_paulis: &str) -> Result<Vec<u64>>;
        fn pauli_commutes(a: &PauliStringHandle, b: &PauliStringHandle) -> bool;

        fn pauli_add(
            lhs: &PauliStringHandle,
            rhs: &PauliStringHandle,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn pauli_iadd(lhs: Pin<&mut PauliStringHandle>, rhs: &PauliStringHandle) -> Result<()>;
        fn pauli_mul(
            lhs: &PauliStringHandle,
            rhs: &PauliStringHandle,
        ) -> UniquePtr<PauliStringHandle>;
        fn pauli_imul(lhs: Pin<&mut PauliStringHandle>, rhs: &PauliStringHandle);
        fn pauli_mul_phase(
            lhs: &PauliStringHandle,
            re: f32,
            im: f32,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn pauli_imul_phase(lhs: Pin<&mut PauliStringHandle>, re: f32, im: f32) -> Result<()>;
        fn pauli_div_phase(
            lhs: &PauliStringHandle,
            re: f32,
            im: f32,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn pauli_idiv_phase(lhs: Pin<&mut PauliStringHandle>, re: f32, im: f32) -> Result<()>;
        fn pauli_mul_repeat(
            lhs: &PauliStringHandle,
            power: usize,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn pauli_imul_repeat(lhs: Pin<&mut PauliStringHandle>, power: usize) -> Result<()>;
        fn pauli_neg(p: &PauliStringHandle) -> UniquePtr<PauliStringHandle>;

        fn pauli_to_tableau(p: &PauliStringHandle) -> Result<UniquePtr<TableauHandle>>;
        fn pauli_to_numpy(p: &PauliStringHandle, bit_packed: bool) -> PauliNumpyBits;
        fn pauli_from_numpy_bool(
            xs: &[u8],
            zs: &[u8],
            negative: bool,
            imag: bool,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn pauli_from_numpy_packed(
            xs: &[u8],
            zs: &[u8],
            num_qubits: usize,
            negative: bool,
            imag: bool,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn pauli_to_unitary_matrix(
            p: &PauliStringHandle,
            endian: &str,
        ) -> Result<Vec<PauliComplexF32>>;
        fn pauli_from_unitary_matrix(
            data: &[PauliComplexF32],
            row_lengths: &[usize],
            endian: &str,
            ignore_sign: bool,
        ) -> Result<UniquePtr<PauliStringHandle>>;

        fn pauli_after_circuit(
            p: &PauliStringHandle,
            circuit: &CircuitHandle,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn pauli_before_circuit(
            p: &PauliStringHandle,
            circuit: &CircuitHandle,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn pauli_after_instruction(
            p: &PauliStringHandle,
            inst: &RawInstruction,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn pauli_before_instruction(
            p: &PauliStringHandle,
            inst: &RawInstruction,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn pauli_after_tableau(
            p: &PauliStringHandle,
            tableau: &TableauHandle,
            targets: &[usize],
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn pauli_before_tableau(
            p: &PauliStringHandle,
            tableau: &TableauHandle,
            targets: &[usize],
        ) -> Result<UniquePtr<PauliStringHandle>>;

        fn pauli_iter_all(
            num_qubits: usize,
            min_weight: usize,
            has_max_weight: bool,
            max_weight: i64,
            allowed_paulis: &str,
        ) -> Result<UniquePtr<PauliStringIteratorHandle>>;
        fn pauli_iter_next(
            iter: Pin<&mut PauliStringIteratorHandle>,
        ) -> UniquePtr<PauliStringHandle>;
        fn pauli_iter_clone(
            iter: &PauliStringIteratorHandle,
        ) -> UniquePtr<PauliStringIteratorHandle>;
        fn pauli_iter_restart(iter: Pin<&mut PauliStringIteratorHandle>);

        fn pauli_flow_empty() -> UniquePtr<FlowHandle>;
        fn pauli_flow_from_parts(
            input: &PauliStringHandle,
            output: &PauliStringHandle,
            measurements: &[i32],
            observables: &[u32],
        ) -> Result<UniquePtr<FlowHandle>>;
        fn pauli_flow_input_copy(flow: &FlowHandle) -> UniquePtr<PauliStringHandle>;
        fn pauli_flow_output_copy(flow: &FlowHandle) -> UniquePtr<PauliStringHandle>;
        fn pauli_flow_measurements_copy(flow: &FlowHandle) -> Vec<i32>;
        fn pauli_flow_included_observables_copy(flow: &FlowHandle) -> Vec<u32>;
        fn pauli_flow_mul(lhs: &FlowHandle, rhs: &FlowHandle) -> Result<UniquePtr<FlowHandle>>;

        fn pauli_test_tableau_from_named_gate(name: &str) -> Result<UniquePtr<TableauHandle>>;
        fn pauli_test_tableau_to_pauli_string(
            tableau: &TableauHandle,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn pauli_test_tableau_x_output(
            tableau: &TableauHandle,
            index: usize,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn pauli_test_tableau_z_output(
            tableau: &TableauHandle,
            index: usize,
        ) -> Result<UniquePtr<PauliStringHandle>>;
        fn pauli_test_circuit_has_flow(
            circuit: &CircuitHandle,
            flow: &FlowHandle,
            unsigned_flow: bool,
        ) -> Result<bool>;
    }
}

#[allow(unused_imports)]
pub(crate) use bridge::*;

// SAFETY: PauliStringIteratorHandle owns a plain value stim::PauliStringIterator<W> with no
// thread affinity, shared ownership, or interior mutability behind const methods.
unsafe impl Send for PauliStringIteratorHandle {}
unsafe impl Sync for PauliStringIteratorHandle {}
