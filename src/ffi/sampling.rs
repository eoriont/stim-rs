#[cxx::bridge(namespace = "stimrs")]
mod bridge {
    struct SamplingShotReadResult {
        num_shots: usize,
        data: Vec<u8>,
    }

    struct SamplingShotReadSeparateResult {
        num_shots: usize,
        dets: Vec<u8>,
        obs: Vec<u8>,
    }

    #[allow(dead_code)]
    unsafe extern "C++" {
        include!("stim_rs/sampling.h");

        type CircuitHandle = crate::ffi::CircuitHandle;
        type DetectorErrorModelHandle = crate::ffi::DetectorErrorModelHandle;
        type PauliStringHandle = crate::ffi::PauliStringHandle;
        type TableauHandle = crate::ffi::TableauHandle;
        type CliffordStringHandle = crate::ffi::CliffordStringHandle;
        type FlowHandle = crate::ffi::FlowHandle;
        type RawInstruction = crate::ffi::RawInstruction;

        type CompiledMeasurementSamplerHandle;
        type CompiledDetectorSamplerHandle;
        type CompiledM2dConverterHandle;

        // CompiledMeasurementSampler
        fn sampling_measurement_sampler_new(
            circuit: &CircuitHandle,
            skip_reference_sample: bool,
            seed: u64,
            use_seed: bool,
            use_custom_ref: bool,
            ref_is_packed: bool,
            ref_bytes: &[u8],
        ) -> Result<UniquePtr<CompiledMeasurementSamplerHandle>>;
        fn sampling_measurement_sampler_num_measurements(
            sampler: &CompiledMeasurementSamplerHandle,
        ) -> usize;
        fn sampling_measurement_sampler_skip_reference_sample(
            sampler: &CompiledMeasurementSamplerHandle,
        ) -> bool;
        fn sampling_measurement_sampler_circuit_str(
            sampler: &CompiledMeasurementSamplerHandle,
        ) -> String;
        fn sampling_measurement_sampler_sample_into_packed(
            sampler: Pin<&mut CompiledMeasurementSamplerHandle>,
            shots: usize,
            out: &mut [u8],
        ) -> Result<()>;
        fn sampling_measurement_sampler_sample_write(
            sampler: Pin<&mut CompiledMeasurementSamplerHandle>,
            shots: usize,
            filepath: &str,
            format: &str,
        ) -> Result<()>;

        // CompiledDetectorSampler
        fn sampling_detector_sampler_new(
            circuit: &CircuitHandle,
            seed: u64,
            use_seed: bool,
        ) -> Result<UniquePtr<CompiledDetectorSamplerHandle>>;
        fn sampling_detector_sampler_num_detectors(
            sampler: &CompiledDetectorSamplerHandle,
        ) -> usize;
        fn sampling_detector_sampler_num_observables(
            sampler: &CompiledDetectorSamplerHandle,
        ) -> usize;
        fn sampling_detector_sampler_circuit_str(sampler: &CompiledDetectorSamplerHandle)
            -> String;
        #[allow(clippy::too_many_arguments)]
        fn sampling_detector_sampler_sample_into_packed(
            sampler: Pin<&mut CompiledDetectorSamplerHandle>,
            shots: usize,
            prepend_observables: bool,
            append_observables: bool,
            transposed: bool,
            dets_out: &mut [u8],
            write_obs: bool,
            obs_out: &mut [u8],
        ) -> Result<()>;
        #[allow(clippy::too_many_arguments)]
        fn sampling_detector_sampler_sample_write(
            sampler: Pin<&mut CompiledDetectorSamplerHandle>,
            shots: usize,
            filepath: &str,
            format: &str,
            prepend_observables: bool,
            append_observables: bool,
            has_obs_out: bool,
            obs_out_filepath: &str,
            obs_out_format: &str,
        ) -> Result<()>;

        // CompiledMeasurementsToDetectionEventsConverter
        fn sampling_m2d_new(
            circuit: &CircuitHandle,
            skip_reference_sample: bool,
        ) -> Result<UniquePtr<CompiledM2dConverterHandle>>;
        fn sampling_m2d_num_measurements(converter: &CompiledM2dConverterHandle) -> usize;
        fn sampling_m2d_num_detectors(converter: &CompiledM2dConverterHandle) -> usize;
        fn sampling_m2d_num_observables(converter: &CompiledM2dConverterHandle) -> usize;
        fn sampling_m2d_num_sweep_bits(converter: &CompiledM2dConverterHandle) -> usize;
        fn sampling_m2d_skip_reference_sample(converter: &CompiledM2dConverterHandle) -> bool;
        fn sampling_m2d_circuit_str(converter: &CompiledM2dConverterHandle) -> String;
        #[allow(clippy::too_many_arguments)]
        fn sampling_m2d_convert_into_packed(
            converter: &CompiledM2dConverterHandle,
            num_shots: usize,
            measurements: &[u8],
            has_sweep_bits: bool,
            sweep_bits: &[u8],
            append_observables: bool,
            dets_out: &mut [u8],
            separate_observables: bool,
            obs_out: &mut [u8],
        ) -> Result<()>;
        #[allow(clippy::too_many_arguments)]
        fn sampling_m2d_convert_file(
            converter: &CompiledM2dConverterHandle,
            measurements_filepath: &str,
            measurements_format: &str,
            has_sweep_bits: bool,
            sweep_bits_filepath: &str,
            sweep_bits_format: &str,
            detection_events_filepath: &str,
            detection_events_format: &str,
            append_observables: bool,
            has_obs_out: bool,
            obs_out_filepath: &str,
            obs_out_format: &str,
        ) -> Result<()>;

        // Shot data file I/O
        fn sampling_read_shot_data_file(
            path: &str,
            format: &str,
            num_measurements: usize,
            num_detectors: usize,
            num_observables: usize,
        ) -> Result<SamplingShotReadResult>;
        fn sampling_read_shot_data_file_separate(
            path: &str,
            format: &str,
            num_measurements: usize,
            num_detectors: usize,
            num_observables: usize,
        ) -> Result<SamplingShotReadSeparateResult>;
        fn sampling_write_shot_data_file(
            num_shots: usize,
            data: &[u8],
            path: &str,
            format: &str,
            num_measurements: usize,
            num_detectors: usize,
            num_observables: usize,
        ) -> Result<()>;

        // CLI main
        fn sampling_main(args: &[String]) -> Result<i32>;
    }
}

// SAFETY: these handles own plain C++ value types (circuits, bit tables, rngs) with no thread
// affinity, shared ownership, or interior mutability behind `const` methods.
unsafe impl Send for bridge::CompiledMeasurementSamplerHandle {}
unsafe impl Sync for bridge::CompiledMeasurementSamplerHandle {}
unsafe impl Send for bridge::CompiledDetectorSamplerHandle {}
unsafe impl Sync for bridge::CompiledDetectorSamplerHandle {}
unsafe impl Send for bridge::CompiledM2dConverterHandle {}
unsafe impl Sync for bridge::CompiledM2dConverterHandle {}

#[allow(unused_imports)]
pub(crate) use bridge::*;
