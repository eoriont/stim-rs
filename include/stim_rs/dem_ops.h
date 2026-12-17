#pragma once

#include "stim_rs/shim.h"

#ifdef __clang__
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-copy-with-user-provided-copy"
#pragma clang diagnostic ignored "-Wunused-parameter"
#endif

#include "stim/simulators/dem_sampler.h"

#ifdef __clang__
#pragma clang diagnostic pop
#endif

namespace stimrs {

struct DemOpsTarget;
struct DemOpsInstruction;
struct DemOpsRepeatMeta;
struct DemOpsDetectorCoordinates;
struct DemOpsFinalShift;

struct DemSamplerHandle {
    explicit DemSamplerHandle(stim::DemSampler<W> sampler);
    stim::DemSampler<W> sampler;
};

DemOpsTarget dem_ops_target_from_text(rust::Str text);
DemOpsTarget dem_ops_target_relative_detector_id(uint64_t id);
DemOpsTarget dem_ops_target_logical_observable_id(uint64_t id);

DemOpsInstruction dem_ops_instruction_from_text(rust::Str text);
DemOpsInstruction dem_ops_instruction_validate(
    rust::Str name,
    rust::Slice<const double> args,
    rust::Slice<const DemOpsTarget> targets,
    rust::Slice<const uint64_t> shift_targets,
    bool has_non_shift_targets,
    bool has_shift_targets,
    rust::Str tag);
rust::String dem_ops_instruction_str(
    uint8_t kind,
    rust::Slice<const double> args,
    rust::Slice<const DemOpsTarget> targets,
    rust::Slice<const uint64_t> shift_targets,
    rust::Str tag);

size_t dem_ops_len(const DetectorErrorModelHandle &model);
uint64_t dem_ops_num_detectors(const DetectorErrorModelHandle &model);
uint64_t dem_ops_num_observables(const DetectorErrorModelHandle &model);
uint64_t dem_ops_num_errors(const DetectorErrorModelHandle &model);
uint64_t dem_ops_total_detector_shift(const DetectorErrorModelHandle &model);
void dem_ops_clear(DetectorErrorModelHandle &model);
bool dem_ops_item_is_repeat(const DetectorErrorModelHandle &model, size_t index);
DemOpsInstruction dem_ops_get_instruction(const DetectorErrorModelHandle &model, size_t index);
DemOpsRepeatMeta dem_ops_get_repeat_meta(const DetectorErrorModelHandle &model, size_t index);
std::unique_ptr<DetectorErrorModelHandle> dem_ops_get_repeat_body(
    const DetectorErrorModelHandle &model, size_t index);
std::unique_ptr<DetectorErrorModelHandle> dem_ops_slice(
    const DetectorErrorModelHandle &model, int64_t start, int64_t step, int64_t slice_length);
std::unique_ptr<DetectorErrorModelHandle> dem_ops_add(
    const DetectorErrorModelHandle &lhs, const DetectorErrorModelHandle &rhs);
void dem_ops_iadd(DetectorErrorModelHandle &lhs, const DetectorErrorModelHandle &rhs);
std::unique_ptr<DetectorErrorModelHandle> dem_ops_mul(const DetectorErrorModelHandle &model, uint64_t reps);
void dem_ops_imul(DetectorErrorModelHandle &model, uint64_t reps);
std::unique_ptr<DetectorErrorModelHandle> dem_ops_without_tags(const DetectorErrorModelHandle &model);
std::unique_ptr<DetectorErrorModelHandle> dem_ops_flattened(const DetectorErrorModelHandle &model);
std::unique_ptr<DetectorErrorModelHandle> dem_ops_rounded(const DetectorErrorModelHandle &model, uint8_t digits);
rust::Vec<DemOpsInstruction> dem_ops_instructions(const DetectorErrorModelHandle &model);
rust::Vec<DemOpsInstruction> dem_ops_flattened_instructions(const DetectorErrorModelHandle &model);
rust::Vec<DemOpsDetectorCoordinates> dem_ops_get_detector_coordinates(
    const DetectorErrorModelHandle &model, rust::Slice<const uint64_t> only, bool has_only);
DemOpsFinalShift dem_ops_final_detector_and_coord_shift(const DetectorErrorModelHandle &model);
rust::String dem_ops_layout_str(const DetectorErrorModelHandle &model);
rust::String dem_ops_hint_str(const DetectorErrorModelHandle &model);
std::unique_ptr<DetectorErrorModelHandle> dem_ops_shortest_graphlike_error(
    const DetectorErrorModelHandle &model, bool ignore_ungraphlike_errors);
std::unique_ptr<DetectorErrorModelHandle> dem_ops_from_file(rust::Str path);
void dem_ops_append_from_file(DetectorErrorModelHandle &model, rust::Str path);
void dem_ops_append_instruction(
    DetectorErrorModelHandle &model,
    uint8_t kind,
    rust::Slice<const double> args,
    rust::Slice<const DemOpsTarget> targets,
    rust::Slice<const uint64_t> shift_targets,
    rust::Str tag);

std::unique_ptr<DemSamplerHandle> dem_ops_sampler_create(
    const DetectorErrorModelHandle &model, uint64_t seed, bool use_seed);
uint64_t dem_ops_sampler_num_detectors(const DemSamplerHandle &sampler);
uint64_t dem_ops_sampler_num_observables(const DemSamplerHandle &sampler);
uint64_t dem_ops_sampler_num_errors(const DemSamplerHandle &sampler);
void dem_ops_sampler_sample_into_packed(
    DemSamplerHandle &sampler,
    size_t shots,
    bool return_errors,
    bool has_replay,
    rust::Slice<const uint8_t> replay_bytes,
    size_t replay_rows,
    size_t replay_cols,
    rust::Slice<uint8_t> det_out,
    rust::Slice<uint8_t> obs_out,
    rust::Slice<uint8_t> err_out);
void dem_ops_sampler_sample_write(
    DemSamplerHandle &sampler,
    size_t shots,
    rust::Str det_out_file,
    bool has_det_out,
    rust::Str det_out_format,
    rust::Str obs_out_file,
    bool has_obs_out,
    rust::Str obs_out_format,
    rust::Str err_out_file,
    bool has_err_out,
    rust::Str err_out_format,
    rust::Str replay_err_in_file,
    bool has_replay_err_in,
    rust::Str replay_err_in_format);

}  // namespace stimrs
