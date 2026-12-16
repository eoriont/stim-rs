#[cxx::bridge(namespace = "stimrs")]
mod bridge {
    struct DemOpsTarget {
        kind: u8,
        value: u64,
    }

    struct DemOpsInstruction {
        kind: u8,
        args: Vec<f64>,
        targets: Vec<DemOpsTarget>,
        shift_targets: Vec<u64>,
        tag: Vec<u8>,
        repeat_count: u64,
        body: Vec<DemOpsInstruction>,
    }

    struct DemOpsRepeatMeta {
        repeat_count: u64,
        tag: Vec<u8>,
    }

    struct DemOpsDetectorCoordinates {
        detector: u64,
        coords: Vec<f64>,
    }

    struct DemOpsFinalShift {
        detector_shift: u64,
        coord_shift: Vec<f64>,
    }

    struct DemOpsSampleBatch {
        det_data: Vec<u8>,
        obs_data: Vec<u8>,
        err_data: Vec<u8>,
        has_err: bool,
    }

    #[allow(dead_code)]
    unsafe extern "C++" {
        include!("stim_rs/dem_ops.h");

        type CircuitHandle = crate::ffi::CircuitHandle;
        type DetectorErrorModelHandle = crate::ffi::DetectorErrorModelHandle;
        type PauliStringHandle = crate::ffi::PauliStringHandle;
        type TableauHandle = crate::ffi::TableauHandle;
        type CliffordStringHandle = crate::ffi::CliffordStringHandle;
        type FlowHandle = crate::ffi::FlowHandle;
        type RawInstruction = crate::ffi::RawInstruction;

        type DemSamplerHandle;

        fn dem_ops_target_from_text(text: &str) -> Result<DemOpsTarget>;
        fn dem_ops_target_relative_detector_id(id: u64) -> Result<DemOpsTarget>;
        fn dem_ops_target_logical_observable_id(id: u64) -> Result<DemOpsTarget>;

        fn dem_ops_instruction_from_text(text: &str) -> Result<DemOpsInstruction>;
        fn dem_ops_instruction_validate(
            name: &str,
            args: &[f64],
            targets: &[DemOpsTarget],
            shift_targets: &[u64],
            has_non_shift_targets: bool,
            has_shift_targets: bool,
            tag: &str,
        ) -> Result<DemOpsInstruction>;
        fn dem_ops_instruction_str(
            kind: u8,
            args: &[f64],
            targets: &[DemOpsTarget],
            shift_targets: &[u64],
            tag: &str,
        ) -> Result<String>;

        fn dem_ops_len(model: &DetectorErrorModelHandle) -> usize;
        fn dem_ops_num_detectors(model: &DetectorErrorModelHandle) -> Result<u64>;
        fn dem_ops_num_observables(model: &DetectorErrorModelHandle) -> Result<u64>;
        fn dem_ops_num_errors(model: &DetectorErrorModelHandle) -> Result<u64>;
        fn dem_ops_total_detector_shift(model: &DetectorErrorModelHandle) -> Result<u64>;
        fn dem_ops_clear(model: Pin<&mut DetectorErrorModelHandle>);
        fn dem_ops_item_is_repeat(model: &DetectorErrorModelHandle, index: usize) -> Result<bool>;
        fn dem_ops_get_instruction(
            model: &DetectorErrorModelHandle,
            index: usize,
        ) -> Result<DemOpsInstruction>;
        fn dem_ops_get_repeat_meta(
            model: &DetectorErrorModelHandle,
            index: usize,
        ) -> Result<DemOpsRepeatMeta>;
        fn dem_ops_get_repeat_body(
            model: &DetectorErrorModelHandle,
            index: usize,
        ) -> Result<UniquePtr<DetectorErrorModelHandle>>;
        fn dem_ops_slice(
            model: &DetectorErrorModelHandle,
            start: i64,
            step: i64,
            slice_length: i64,
        ) -> Result<UniquePtr<DetectorErrorModelHandle>>;
        fn dem_ops_add(
            lhs: &DetectorErrorModelHandle,
            rhs: &DetectorErrorModelHandle,
        ) -> Result<UniquePtr<DetectorErrorModelHandle>>;
        fn dem_ops_iadd(
            lhs: Pin<&mut DetectorErrorModelHandle>,
            rhs: &DetectorErrorModelHandle,
        ) -> Result<()>;
        fn dem_ops_mul(
            model: &DetectorErrorModelHandle,
            reps: u64,
        ) -> Result<UniquePtr<DetectorErrorModelHandle>>;
        fn dem_ops_imul(model: Pin<&mut DetectorErrorModelHandle>, reps: u64) -> Result<()>;
        fn dem_ops_without_tags(
            model: &DetectorErrorModelHandle,
        ) -> Result<UniquePtr<DetectorErrorModelHandle>>;
        fn dem_ops_flattened(
            model: &DetectorErrorModelHandle,
        ) -> Result<UniquePtr<DetectorErrorModelHandle>>;
        fn dem_ops_rounded(
            model: &DetectorErrorModelHandle,
            digits: u8,
        ) -> Result<UniquePtr<DetectorErrorModelHandle>>;
        fn dem_ops_instructions(model: &DetectorErrorModelHandle)
            -> Result<Vec<DemOpsInstruction>>;
        fn dem_ops_flattened_instructions(
            model: &DetectorErrorModelHandle,
        ) -> Result<Vec<DemOpsInstruction>>;
        fn dem_ops_get_detector_coordinates(
            model: &DetectorErrorModelHandle,
            only: &[u64],
            has_only: bool,
        ) -> Result<Vec<DemOpsDetectorCoordinates>>;
        fn dem_ops_final_detector_and_coord_shift(
            model: &DetectorErrorModelHandle,
        ) -> Result<DemOpsFinalShift>;
        fn dem_ops_layout_str(model: &DetectorErrorModelHandle) -> Result<String>;
        fn dem_ops_hint_str(model: &DetectorErrorModelHandle) -> Result<String>;
        fn dem_ops_shortest_graphlike_error(
            model: &DetectorErrorModelHandle,
            ignore_ungraphlike_errors: bool,
        ) -> Result<UniquePtr<DetectorErrorModelHandle>>;
        fn dem_ops_from_file(path: &str) -> Result<UniquePtr<DetectorErrorModelHandle>>;
        fn dem_ops_append_from_file(
            model: Pin<&mut DetectorErrorModelHandle>,
            path: &str,
        ) -> Result<()>;
        fn dem_ops_append_instruction(
            model: Pin<&mut DetectorErrorModelHandle>,
            kind: u8,
            args: &[f64],
            targets: &[DemOpsTarget],
            shift_targets: &[u64],
            tag: &str,
        ) -> Result<()>;

        fn dem_ops_sampler_create(
            model: &DetectorErrorModelHandle,
            seed: u64,
            use_seed: bool,
        ) -> Result<UniquePtr<DemSamplerHandle>>;
        fn dem_ops_sampler_num_detectors(sampler: &DemSamplerHandle) -> u64;
        fn dem_ops_sampler_num_observables(sampler: &DemSamplerHandle) -> u64;
        fn dem_ops_sampler_num_errors(sampler: &DemSamplerHandle) -> u64;
        fn dem_ops_sampler_sample(
            sampler: Pin<&mut DemSamplerHandle>,
            shots: usize,
            return_errors: bool,
            has_replay: bool,
            replay_bytes: &[u8],
            replay_rows: usize,
            replay_cols: usize,
        ) -> Result<DemOpsSampleBatch>;
        #[allow(clippy::too_many_arguments)]
        fn dem_ops_sampler_sample_write(
            sampler: Pin<&mut DemSamplerHandle>,
            shots: usize,
            det_out_file: &str,
            has_det_out: bool,
            det_out_format: &str,
            obs_out_file: &str,
            has_obs_out: bool,
            obs_out_format: &str,
            err_out_file: &str,
            has_err_out: bool,
            err_out_format: &str,
            replay_err_in_file: &str,
            has_replay_err_in: bool,
            replay_err_in_format: &str,
        ) -> Result<()>;
    }
}

#[allow(unused_imports)]
pub(crate) use bridge::*;

// SAFETY: DemSamplerHandle owns plain C++ value types (DetectorErrorModel, mt19937_64,
// simd_bit_table) with no thread affinity or shared mutable state behind const methods.
unsafe impl Send for DemSamplerHandle {}
unsafe impl Sync for DemSamplerHandle {}
