#[cxx::bridge(namespace = "stimrs")]
mod bridge {
    #[derive(Debug)]
    struct CircuitOpsTargetGroup {
        targets: Vec<u32>,
    }

    #[derive(Debug)]
    struct CircuitOpsRepeatMeta {
        repeat_count: u64,
        tag: String,
    }

    #[derive(Debug)]
    struct CircuitOpsCoordEntry {
        index: u64,
        coords: Vec<f64>,
    }

    #[derive(Debug)]
    struct CircuitOpsSignsRaw {
        detectors: Vec<u8>,
        observables: Vec<u8>,
    }

    #[allow(dead_code)]
    unsafe extern "C++" {
        include!("stim_rs/circuit_ops.h");

        type CircuitHandle = crate::ffi::CircuitHandle;
        type DetectorErrorModelHandle = crate::ffi::DetectorErrorModelHandle;
        type PauliStringHandle = crate::ffi::PauliStringHandle;
        type TableauHandle = crate::ffi::TableauHandle;
        type CliffordStringHandle = crate::ffi::CliffordStringHandle;
        type FlowHandle = crate::ffi::FlowHandle;
        type RawInstruction = crate::ffi::RawInstruction;

        // CircuitInstruction operations
        fn circuit_ops_instruction_new(
            name: &str,
            targets: &[u32],
            args: &[f64],
            tag: &str,
        ) -> Result<RawInstruction>;
        fn circuit_ops_instruction_from_str(text: &str) -> Result<RawInstruction>;
        fn circuit_ops_instruction_str(instruction: &RawInstruction) -> Result<String>;
        fn circuit_ops_instruction_num_measurements(instruction: &RawInstruction) -> Result<u64>;
        fn circuit_ops_instruction_target_groups(
            instruction: &RawInstruction,
        ) -> Result<Vec<CircuitOpsTargetGroup>>;
        fn circuit_ops_pauli_string_to_targets(ps: &PauliStringHandle) -> Result<Vec<u32>>;

        // Circuit inspection & queries
        fn circuit_ops_len(circuit: &CircuitHandle) -> usize;
        fn circuit_ops_num_qubits(circuit: &CircuitHandle) -> usize;
        fn circuit_ops_num_sweep_bits(circuit: &CircuitHandle) -> usize;
        fn circuit_ops_num_ticks(circuit: &CircuitHandle) -> u64;
        fn circuit_ops_item_is_repeat(circuit: &CircuitHandle, index: usize) -> Result<bool>;
        fn circuit_ops_get_instruction(
            circuit: &CircuitHandle,
            index: usize,
        ) -> Result<RawInstruction>;
        fn circuit_ops_get_repeat_meta(
            circuit: &CircuitHandle,
            index: usize,
        ) -> Result<CircuitOpsRepeatMeta>;
        fn circuit_ops_get_repeat_body(
            circuit: &CircuitHandle,
            index: usize,
        ) -> Result<UniquePtr<CircuitHandle>>;
        fn circuit_ops_slice(
            circuit: &CircuitHandle,
            start: i64,
            step: i64,
            slice_length: i64,
        ) -> Result<UniquePtr<CircuitHandle>>;
        fn circuit_ops_approx_equals(lhs: &CircuitHandle, rhs: &CircuitHandle, atol: f64) -> bool;
        fn circuit_ops_count_determined_measurements(
            circuit: &CircuitHandle,
            unknown_input: bool,
        ) -> Result<u64>;
        fn circuit_ops_get_detector_coordinates(
            circuit: &CircuitHandle,
            only: &[u64],
            use_only: bool,
        ) -> Result<Vec<CircuitOpsCoordEntry>>;
        fn circuit_ops_get_final_qubit_coordinates(
            circuit: &CircuitHandle,
        ) -> Vec<CircuitOpsCoordEntry>;
        fn circuit_ops_reference_signs(
            circuit: &CircuitHandle,
            bit_packed: bool,
        ) -> Result<CircuitOpsSignsRaw>;

        // Circuit mutation & arithmetic
        fn circuit_ops_clear(circuit: Pin<&mut CircuitHandle>);
        fn circuit_ops_add(lhs: &CircuitHandle, rhs: &CircuitHandle) -> UniquePtr<CircuitHandle>;
        fn circuit_ops_iadd(lhs: Pin<&mut CircuitHandle>, rhs: &CircuitHandle);
        fn circuit_ops_mul(
            circuit: &CircuitHandle,
            repetitions: u64,
        ) -> Result<UniquePtr<CircuitHandle>>;
        fn circuit_ops_imul(circuit: Pin<&mut CircuitHandle>, repetitions: u64) -> Result<()>;
        fn circuit_ops_append(
            circuit: Pin<&mut CircuitHandle>,
            name: &str,
            targets: &[u32],
            args: &[f64],
            tag: &str,
        ) -> Result<()>;
        fn circuit_ops_append_repeat_block(
            circuit: Pin<&mut CircuitHandle>,
            repeat_count: u64,
            body: &CircuitHandle,
            tag: &str,
        ) -> Result<()>;
        fn circuit_ops_append_from_text(circuit: Pin<&mut CircuitHandle>, text: &str)
            -> Result<()>;
        fn circuit_ops_insert_instruction(
            circuit: Pin<&mut CircuitHandle>,
            index: usize,
            instruction: &RawInstruction,
        ) -> Result<()>;
        fn circuit_ops_insert_repeat_block(
            circuit: Pin<&mut CircuitHandle>,
            index: usize,
            repeat_count: u64,
            body: &CircuitHandle,
            tag: &str,
        ) -> Result<()>;
        fn circuit_ops_insert_circuit(
            circuit: Pin<&mut CircuitHandle>,
            index: usize,
            other: &CircuitHandle,
        ) -> Result<()>;
        fn circuit_ops_erase(circuit: Pin<&mut CircuitHandle>, index: usize) -> Result<()>;

        // Circuit transformations & generation
        fn circuit_ops_decomposed(circuit: &CircuitHandle) -> Result<UniquePtr<CircuitHandle>>;
        fn circuit_ops_flattened(circuit: &CircuitHandle) -> Result<UniquePtr<CircuitHandle>>;
        fn circuit_ops_with_inlined_feedback(
            circuit: &CircuitHandle,
        ) -> Result<UniquePtr<CircuitHandle>>;
        fn circuit_ops_without_noise(circuit: &CircuitHandle) -> Result<UniquePtr<CircuitHandle>>;
        fn circuit_ops_without_tags(circuit: &CircuitHandle) -> Result<UniquePtr<CircuitHandle>>;
        fn circuit_ops_generated(
            code_task: &str,
            distance: u32,
            rounds: u64,
            after_clifford_depolarization: f64,
            before_round_data_depolarization: f64,
            before_measure_flip_probability: f64,
            after_reset_flip_probability: f64,
        ) -> Result<UniquePtr<CircuitHandle>>;
    }
}

#[allow(unused_imports)]
pub(crate) use bridge::*;
