#[cxx::bridge(namespace = "stimrs")]
mod bridge {
    struct CircuitConvertSolvedFlow {
        has_solution: bool,
        measurements: Vec<i32>,
    }

    struct CircuitConvertCoordFilter {
        use_target: bool,
        target_kind: u8,
        target_value: u64,
        coordinates: Vec<f64>,
    }

    struct CircuitConvertCrumbleStackFrame {
        instruction_offset: u64,
        iteration_index: u64,
    }

    struct CircuitConvertCrumbleMark {
        mark_index: i32,
        flipped_pauli_product: Vec<u32>,
        measured_observable: Vec<u32>,
        stack_frames: Vec<CircuitConvertCrumbleStackFrame>,
    }

    #[allow(dead_code)]
    unsafe extern "C++" {
        include!("stim_rs/circuit_convert.h");

        type CircuitHandle = crate::ffi::CircuitHandle;
        type DetectorErrorModelHandle = crate::ffi::DetectorErrorModelHandle;
        type PauliStringHandle = crate::ffi::PauliStringHandle;
        type TableauHandle = crate::ffi::TableauHandle;
        type CliffordStringHandle = crate::ffi::CliffordStringHandle;
        type FlowHandle = crate::ffi::FlowHandle;
        type RawInstruction = crate::ffi::RawInstruction;

        type CircuitConvertFlowVec;

        fn circuit_convert_flow_vec_new() -> UniquePtr<CircuitConvertFlowVec>;
        fn circuit_convert_flow_vec_push(
            vec: Pin<&mut CircuitConvertFlowVec>,
            flow: &FlowHandle,
        ) -> Result<()>;
        fn circuit_convert_flow_vec_len(vec: &CircuitConvertFlowVec) -> usize;
        fn circuit_convert_flow_vec_get(
            vec: &CircuitConvertFlowVec,
            index: usize,
        ) -> Result<UniquePtr<FlowHandle>>;

        fn circuit_convert_inverse(circuit: &CircuitHandle) -> Result<UniquePtr<CircuitHandle>>;
        fn circuit_convert_to_tableau(
            circuit: &CircuitHandle,
            ignore_noise: bool,
            ignore_measurement: bool,
            ignore_reset: bool,
        ) -> Result<UniquePtr<TableauHandle>>;
        fn circuit_convert_to_qasm(
            circuit: &CircuitHandle,
            open_qasm_version: i32,
            skip_dets_and_obs: bool,
        ) -> Result<String>;
        fn circuit_convert_to_quirk_url(circuit: &CircuitHandle) -> Result<String>;
        fn circuit_convert_to_crumble_url(
            circuit: &CircuitHandle,
            skip_detectors: bool,
            marks: &[CircuitConvertCrumbleMark],
        ) -> Result<String>;

        fn circuit_convert_has_flow(
            circuit: &CircuitHandle,
            flow: &FlowHandle,
            unsigned_only: bool,
        ) -> Result<bool>;
        fn circuit_convert_has_all_flows(
            circuit: &CircuitHandle,
            flows: &CircuitConvertFlowVec,
            unsigned_only: bool,
        ) -> Result<bool>;
        fn circuit_convert_flow_generators(
            circuit: &CircuitHandle,
        ) -> Result<UniquePtr<CircuitConvertFlowVec>>;
        fn circuit_convert_solve_flow_measurements(
            circuit: &CircuitHandle,
            flows: &CircuitConvertFlowVec,
        ) -> Result<Vec<CircuitConvertSolvedFlow>>;
        fn circuit_convert_time_reversed_for_flows(
            circuit: &CircuitHandle,
            flows: &CircuitConvertFlowVec,
            dont_turn_measurements_into_resets: bool,
            out_flows: Pin<&mut CircuitConvertFlowVec>,
        ) -> Result<UniquePtr<CircuitHandle>>;

        fn circuit_convert_circuit_diagram(
            circuit: &CircuitHandle,
            diagram_type: &str,
            has_tick: bool,
            tick_min: u64,
            num_ticks: u64,
            num_rows: usize,
            filter_coords: &[CircuitConvertCoordFilter],
        ) -> Result<String>;

        fn circuit_convert_dem_diagram(
            dem: &DetectorErrorModelHandle,
            diagram_type: &str,
        ) -> Result<String>;
    }
}

#[allow(unused_imports)]
pub(crate) use bridge::*;
