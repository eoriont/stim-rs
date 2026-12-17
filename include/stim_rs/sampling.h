#pragma once

#include "stim_rs/shim.h"

#ifdef __clang__
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-copy-with-user-provided-copy"
#pragma clang diagnostic ignored "-Wunused-parameter"
#endif

#include "stim/simulators/frame_simulator.h"

#ifdef __clang__
#pragma clang diagnostic pop
#endif

namespace stimrs {

struct SamplingShotReadResult;
struct SamplingShotReadSeparateResult;

struct CompiledMeasurementSamplerHandle {
    stim::simd_bits<W> ref_sample;
    stim::CircuitStats circuit_stats;
    stim::Circuit circuit;
    bool skip_reference_sample;
    stim::FrameSimulator<W> frame_sim;

    CompiledMeasurementSamplerHandle(
        stim::simd_bits<W> ref_sample,
        stim::Circuit circuit,
        bool skip_reference_sample,
        std::mt19937_64 &&rng);
};

struct CompiledDetectorSamplerHandle {
    stim::CircuitStats circuit_stats;
    stim::Circuit circuit;
    stim::FrameSimulator<W> frame_sim;

    CompiledDetectorSamplerHandle(stim::Circuit init_circuit, std::mt19937_64 &&rng);
};

struct CompiledM2dConverterHandle {
    bool skip_reference_sample;
    stim::simd_bits<W> ref_sample;
    stim::CircuitStats circuit_stats;
    stim::Circuit circuit;

    CompiledM2dConverterHandle(
        stim::simd_bits<W> ref_sample,
        stim::Circuit circuit,
        bool skip_reference_sample);
};

// CompiledMeasurementSampler
std::unique_ptr<CompiledMeasurementSamplerHandle> sampling_measurement_sampler_new(
    const CircuitHandle &circuit,
    bool skip_reference_sample,
    uint64_t seed,
    bool use_seed,
    bool use_custom_ref,
    bool ref_is_packed,
    rust::Slice<const uint8_t> ref_bytes);
size_t sampling_measurement_sampler_num_measurements(const CompiledMeasurementSamplerHandle &sampler);
bool sampling_measurement_sampler_skip_reference_sample(const CompiledMeasurementSamplerHandle &sampler);
rust::String sampling_measurement_sampler_circuit_str(const CompiledMeasurementSamplerHandle &sampler);
void sampling_measurement_sampler_sample_into_packed(
    CompiledMeasurementSamplerHandle &sampler, size_t shots, rust::Slice<uint8_t> out);
void sampling_measurement_sampler_sample_write(
    CompiledMeasurementSamplerHandle &sampler,
    size_t shots,
    rust::Str filepath,
    rust::Str format);

// CompiledDetectorSampler
std::unique_ptr<CompiledDetectorSamplerHandle> sampling_detector_sampler_new(
    const CircuitHandle &circuit, uint64_t seed, bool use_seed);
size_t sampling_detector_sampler_num_detectors(const CompiledDetectorSamplerHandle &sampler);
size_t sampling_detector_sampler_num_observables(const CompiledDetectorSamplerHandle &sampler);
rust::String sampling_detector_sampler_circuit_str(const CompiledDetectorSamplerHandle &sampler);
void sampling_detector_sampler_sample_into_packed(
    CompiledDetectorSamplerHandle &sampler,
    size_t shots,
    bool prepend_observables,
    bool append_observables,
    bool transposed,
    rust::Slice<uint8_t> dets_out,
    bool write_obs,
    rust::Slice<uint8_t> obs_out);
void sampling_detector_sampler_sample_write(
    CompiledDetectorSamplerHandle &sampler,
    size_t shots,
    rust::Str filepath,
    rust::Str format,
    bool prepend_observables,
    bool append_observables,
    bool has_obs_out,
    rust::Str obs_out_filepath,
    rust::Str obs_out_format);

// CompiledMeasurementsToDetectionEventsConverter
std::unique_ptr<CompiledM2dConverterHandle> sampling_m2d_new(
    const CircuitHandle &circuit, bool skip_reference_sample);
size_t sampling_m2d_num_measurements(const CompiledM2dConverterHandle &converter);
size_t sampling_m2d_num_detectors(const CompiledM2dConverterHandle &converter);
size_t sampling_m2d_num_observables(const CompiledM2dConverterHandle &converter);
size_t sampling_m2d_num_sweep_bits(const CompiledM2dConverterHandle &converter);
bool sampling_m2d_skip_reference_sample(const CompiledM2dConverterHandle &converter);
rust::String sampling_m2d_circuit_str(const CompiledM2dConverterHandle &converter);
void sampling_m2d_convert_into_packed(
    const CompiledM2dConverterHandle &converter,
    size_t num_shots,
    rust::Slice<const uint8_t> measurements,
    bool has_sweep_bits,
    rust::Slice<const uint8_t> sweep_bits,
    bool append_observables,
    rust::Slice<uint8_t> dets_out,
    bool separate_observables,
    rust::Slice<uint8_t> obs_out);
void sampling_m2d_convert_file(
    const CompiledM2dConverterHandle &converter,
    rust::Str measurements_filepath,
    rust::Str measurements_format,
    bool has_sweep_bits,
    rust::Str sweep_bits_filepath,
    rust::Str sweep_bits_format,
    rust::Str detection_events_filepath,
    rust::Str detection_events_format,
    bool append_observables,
    bool has_obs_out,
    rust::Str obs_out_filepath,
    rust::Str obs_out_format);

// Shot data file I/O
SamplingShotReadResult sampling_read_shot_data_file(
    rust::Str path,
    rust::Str format,
    size_t num_measurements,
    size_t num_detectors,
    size_t num_observables);
SamplingShotReadSeparateResult sampling_read_shot_data_file_separate(
    rust::Str path,
    rust::Str format,
    size_t num_measurements,
    size_t num_detectors,
    size_t num_observables);
void sampling_write_shot_data_file(
    size_t num_shots,
    rust::Slice<const uint8_t> data,
    rust::Str path,
    rust::Str format,
    size_t num_measurements,
    size_t num_detectors,
    size_t num_observables);

// CLI main
int32_t sampling_main(rust::Slice<const rust::String> args);

}  // namespace stimrs
