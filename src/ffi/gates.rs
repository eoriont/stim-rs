#[cxx::bridge(namespace = "stimrs")]
mod bridge {
    #[derive(Debug, Clone, Copy)]
    struct GatesComplex32 {
        re: f32,
        im: f32,
    }

    #[derive(Debug)]
    struct GatesUnitaryMatrix {
        has_matrix: bool,
        dim: usize,
        entries: Vec<GatesComplex32>,
    }

    #[derive(Debug, Clone, Copy)]
    struct GatesParensArgRange {
        start: usize,
        end: usize,
    }

    #[derive(Debug, Clone, Copy)]
    struct GatesGateFlags {
        is_noisy_gate: bool,
        is_reset: bool,
        is_single_qubit_gate: bool,
        is_symmetric_gate: bool,
        is_two_qubit_gate: bool,
        is_unitary: bool,
        produces_measurements: bool,
        takes_measurement_record_targets: bool,
        takes_pauli_targets: bool,
    }

    #[derive(Debug)]
    struct GatesGateEntry {
        name: String,
        gate_type: u8,
    }

    #[allow(dead_code)]
    unsafe extern "C++" {
        include!("stim_rs/gates.h");

        type CircuitHandle = crate::ffi::CircuitHandle;
        type DetectorErrorModelHandle = crate::ffi::DetectorErrorModelHandle;
        type PauliStringHandle = crate::ffi::PauliStringHandle;
        type TableauHandle = crate::ffi::TableauHandle;
        type CliffordStringHandle = crate::ffi::CliffordStringHandle;
        type FlowHandle = crate::ffi::FlowHandle;
        type RawInstruction = crate::ffi::RawInstruction;

        type GatesFlowVecHandle;

        // GateData FFI
        fn gates_gate_from_name(name: &str) -> Result<u8>;
        fn gates_all_gates() -> Vec<GatesGateEntry>;
        fn gates_gate_name(gate_type: u8) -> Result<String>;
        fn gates_gate_aliases(gate_type: u8) -> Result<Vec<String>>;
        fn gates_gate_flags(gate_type: u8) -> Result<GatesGateFlags>;
        fn gates_gate_num_parens_arguments_range(gate_type: u8) -> Result<GatesParensArgRange>;
        fn gates_gate_inverse(gate_type: u8) -> Result<u8>;
        fn gates_gate_generalized_inverse(gate_type: u8) -> Result<u8>;
        fn gates_gate_hadamard_conjugated(gate_type: u8, ignoring_sign: bool) -> Result<u8>;
        fn gates_gate_tableau(gate_type: u8) -> Result<UniquePtr<TableauHandle>>;
        fn gates_gate_unitary_matrix(gate_type: u8) -> Result<GatesUnitaryMatrix>;
        fn gates_gate_flows_create(gate_type: u8) -> Result<UniquePtr<GatesFlowVecHandle>>;
        fn gates_flow_vec_len(vec: &GatesFlowVecHandle) -> usize;
        fn gates_flow_vec_take(
            vec: Pin<&mut GatesFlowVecHandle>,
            index: usize,
        ) -> Result<UniquePtr<FlowHandle>>;

        // GateTarget FFI
        fn gates_gate_target_from_str(text: &str) -> Result<u32>;
        fn gates_gate_target_str(raw: u32) -> Result<String>;
        fn gates_gate_target_repr(raw: u32) -> Result<String>;
        fn gates_target_combined_paulis_from_pauli_string(
            ps: &PauliStringHandle,
            invert: bool,
        ) -> Result<Vec<u32>>;

        // CliffordString FFI
        fn gates_clifford_string_from_text(text: &str) -> Result<UniquePtr<CliffordStringHandle>>;
        fn gates_clifford_string_from_pauli_string(
            ps: &PauliStringHandle,
        ) -> Result<UniquePtr<CliffordStringHandle>>;
        fn gates_clifford_string_from_circuit(
            circuit: &CircuitHandle,
        ) -> Result<UniquePtr<CliffordStringHandle>>;
        fn gates_clifford_string_from_gates(
            gate_types: &[u8],
        ) -> Result<UniquePtr<CliffordStringHandle>>;
        fn gates_clifford_string_random(
            num_qubits: usize,
            seed: u64,
            use_seed: bool,
        ) -> Result<UniquePtr<CliffordStringHandle>>;
        fn gates_clifford_string_all_cliffords() -> UniquePtr<CliffordStringHandle>;
        fn gates_clifford_string_gate_at(c: &CliffordStringHandle, index: usize) -> Result<u8>;
        fn gates_clifford_string_set_gate_at(
            c: Pin<&mut CliffordStringHandle>,
            index: usize,
            gate_type: u8,
        ) -> Result<()>;
        fn gates_clifford_string_slice(
            c: &CliffordStringHandle,
            start: i64,
            step: i64,
            slice_length: usize,
        ) -> Result<UniquePtr<CliffordStringHandle>>;
        fn gates_clifford_string_set_slice_gate(
            c: Pin<&mut CliffordStringHandle>,
            start: i64,
            step: i64,
            slice_length: usize,
            gate_type: u8,
        ) -> Result<()>;
        fn gates_clifford_string_set_slice_clifford(
            c: Pin<&mut CliffordStringHandle>,
            start: i64,
            step: i64,
            slice_length: usize,
            other: &CliffordStringHandle,
        ) -> Result<()>;
        fn gates_clifford_string_set_slice_pauli(
            c: Pin<&mut CliffordStringHandle>,
            start: i64,
            step: i64,
            slice_length: usize,
            ps: &PauliStringHandle,
        ) -> Result<()>;
        fn gates_single_qubit_tableau_to_gate_type(t: &TableauHandle) -> Result<u8>;
        fn gates_clifford_string_pow(
            c: &CliffordStringHandle,
            power: i64,
        ) -> UniquePtr<CliffordStringHandle>;
        fn gates_clifford_string_ipow(c: Pin<&mut CliffordStringHandle>, power: i64);
        fn gates_clifford_string_add(
            lhs: &CliffordStringHandle,
            rhs: &CliffordStringHandle,
        ) -> Result<UniquePtr<CliffordStringHandle>>;
        fn gates_clifford_string_iadd(
            lhs: Pin<&mut CliffordStringHandle>,
            rhs: &CliffordStringHandle,
        ) -> Result<()>;
        fn gates_clifford_string_mul(
            lhs: &CliffordStringHandle,
            rhs: &CliffordStringHandle,
        ) -> Result<UniquePtr<CliffordStringHandle>>;
        fn gates_clifford_string_imul(
            lhs: Pin<&mut CliffordStringHandle>,
            rhs: &CliffordStringHandle,
        ) -> Result<()>;
        fn gates_clifford_string_repeat(
            c: &CliffordStringHandle,
            repetitions: usize,
        ) -> Result<UniquePtr<CliffordStringHandle>>;
        fn gates_clifford_string_irepeat(
            c: Pin<&mut CliffordStringHandle>,
            repetitions: usize,
        ) -> Result<()>;
        fn gates_clifford_string_x_outputs(
            c: &CliffordStringHandle,
            bit_packed_signs: bool,
            signs_out: &mut Vec<u8>,
        ) -> UniquePtr<PauliStringHandle>;
        fn gates_clifford_string_y_outputs(
            c: &CliffordStringHandle,
            bit_packed_signs: bool,
            signs_out: &mut Vec<u8>,
        ) -> UniquePtr<PauliStringHandle>;
        fn gates_clifford_string_z_outputs(
            c: &CliffordStringHandle,
            bit_packed_signs: bool,
            signs_out: &mut Vec<u8>,
        ) -> UniquePtr<PauliStringHandle>;
    }
}

#[allow(unused_imports)]
pub(crate) use bridge::*;
