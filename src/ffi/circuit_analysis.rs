#[cxx::bridge(namespace = "stimrs")]
mod bridge {
    struct RawStackFrame {
        instruction_offset: u64,
        iteration_index: u64,
        instruction_repetitions_arg: u64,
    }

    struct RawGateTargetWithCoords {
        gate_target: u32,
        coords: Vec<f64>,
    }

    struct RawDemTargetWithCoords {
        dem_target_kind: u8,
        dem_target_value: u64,
        coords: Vec<f64>,
    }

    struct RawFlippedMeasurement {
        record_index: u64,
        observable: Vec<RawGateTargetWithCoords>,
    }

    struct RawCircuitTargetsInsideInstruction {
        gate: String,
        tag: String,
        args: Vec<f64>,
        target_range_start: usize,
        target_range_end: usize,
        targets_in_range: Vec<RawGateTargetWithCoords>,
    }

    struct RawCircuitErrorLocation {
        noise_tag: String,
        tick_offset: u64,
        flipped_pauli_product: Vec<RawGateTargetWithCoords>,
        flipped_measurement: RawFlippedMeasurement,
        instruction_targets: RawCircuitTargetsInsideInstruction,
        stack_frames: Vec<RawStackFrame>,
    }

    struct RawExplainedError {
        dem_error_terms: Vec<RawDemTargetWithCoords>,
        circuit_error_locations: Vec<RawCircuitErrorLocation>,
    }

    struct RawDetectingRegionFilter {
        kind: u8,
        target_kind: u8,
        target_value: u64,
        coords: Vec<f64>,
        text: String,
    }

    struct RawDemTargetKey {
        kind: u8,
        value: u64,
    }

    #[allow(dead_code)]
    unsafe extern "C++" {
        include!("stim_rs/circuit_analysis.h");

        type CircuitHandle = crate::ffi::CircuitHandle;
        type DetectorErrorModelHandle = crate::ffi::DetectorErrorModelHandle;
        type PauliStringHandle = crate::ffi::PauliStringHandle;
        type TableauHandle = crate::ffi::TableauHandle;
        type CliffordStringHandle = crate::ffi::CliffordStringHandle;
        type FlowHandle = crate::ffi::FlowHandle;
        type RawInstruction = crate::ffi::RawInstruction;

        type DetectingRegionsHandle;

        fn circuit_analysis_detector_error_model(
            circuit: &CircuitHandle,
            decompose_errors: bool,
            flatten_loops: bool,
            allow_gauge_detectors: bool,
            approximate_disjoint_errors: f64,
            ignore_decomposition_failures: bool,
            block_decomposition_from_introducing_remnant_edges: bool,
        ) -> Result<UniquePtr<DetectorErrorModelHandle>>;

        fn circuit_analysis_explain_errors(
            circuit: &CircuitHandle,
            reduce_to_one_representative_error: bool,
        ) -> Result<Vec<RawExplainedError>>;

        fn circuit_analysis_explain_errors_filtered(
            circuit: &CircuitHandle,
            dem_filter: &DetectorErrorModelHandle,
            reduce_to_one_representative_error: bool,
        ) -> Result<Vec<RawExplainedError>>;

        fn circuit_analysis_shortest_graphlike_error(
            circuit: &CircuitHandle,
            ignore_ungraphlike_errors: bool,
            canonicalize_circuit_errors: bool,
        ) -> Result<Vec<RawExplainedError>>;

        fn circuit_analysis_search_undetectable_logical_errors(
            circuit: &CircuitHandle,
            dont_explore_detection_event_sets_with_size_above: usize,
            dont_explore_edges_with_degree_above: usize,
            dont_explore_edges_increasing_symptom_degree: bool,
            canonicalize_circuit_errors: bool,
        ) -> Result<Vec<RawExplainedError>>;

        fn circuit_analysis_shortest_error_sat_problem(
            circuit: &CircuitHandle,
            format: &str,
        ) -> Result<String>;

        fn circuit_analysis_likeliest_error_sat_problem(
            circuit: &CircuitHandle,
            quantization: i32,
            format: &str,
        ) -> Result<String>;

        fn circuit_analysis_missing_detectors(
            circuit: &CircuitHandle,
            unknown_input: bool,
        ) -> Result<UniquePtr<CircuitHandle>>;

        fn circuit_analysis_detecting_regions(
            circuit: &CircuitHandle,
            use_target_filters: bool,
            target_filters: &[RawDetectingRegionFilter],
            use_ticks: bool,
            ticks: &[u64],
            ignore_anticommutation_errors: bool,
        ) -> Result<UniquePtr<DetectingRegionsHandle>>;

        fn circuit_analysis_detecting_regions_len(handle: &DetectingRegionsHandle) -> usize;

        fn circuit_analysis_detecting_regions_target(
            handle: &DetectingRegionsHandle,
            index: usize,
        ) -> Result<RawDemTargetKey>;

        fn circuit_analysis_detecting_regions_tick(
            handle: &DetectingRegionsHandle,
            index: usize,
        ) -> Result<u64>;

        fn circuit_analysis_detecting_regions_take_pauli(
            handle: Pin<&mut DetectingRegionsHandle>,
            index: usize,
        ) -> Result<UniquePtr<PauliStringHandle>>;

        fn circuit_analysis_canonical_gate_name(gate: &str) -> Result<String>;

        fn circuit_analysis_stack_frame_str(val: &RawStackFrame) -> Result<String>;
        fn circuit_analysis_gate_target_with_coords_str(
            val: &RawGateTargetWithCoords,
        ) -> Result<String>;
        fn circuit_analysis_dem_target_with_coords_str(
            val: &RawDemTargetWithCoords,
        ) -> Result<String>;
        fn circuit_analysis_flipped_measurement_str(val: &RawFlippedMeasurement) -> Result<String>;
        fn circuit_analysis_targets_inside_instruction_str(
            val: &RawCircuitTargetsInsideInstruction,
        ) -> Result<String>;
        fn circuit_analysis_error_location_str(val: &RawCircuitErrorLocation) -> Result<String>;
        fn circuit_analysis_explained_error_str(val: &RawExplainedError) -> Result<String>;
    }
}

#[allow(unused_imports)]
pub(crate) use bridge::*;
