#pragma once

#include "stim_rs/shim.h"

#include <cstddef>
#include <cstdint>
#include <memory>
#include <vector>

namespace stimrs {

struct RawStackFrame;
struct RawGateTargetWithCoords;
struct RawDemTargetWithCoords;
struct RawFlippedMeasurement;
struct RawCircuitTargetsInsideInstruction;
struct RawCircuitErrorLocation;
struct RawExplainedError;
struct RawDetectingRegionFilter;
struct RawDemTargetKey;

struct DetectingRegionsHandle {
    struct Entry {
        uint8_t target_kind;
        uint64_t target_value;
        uint64_t tick;
        stim::FlexPauliString pauli_string;
    };
    std::vector<Entry> entries;
};

std::unique_ptr<DetectorErrorModelHandle> circuit_analysis_detector_error_model(
    const CircuitHandle &circuit,
    bool decompose_errors,
    bool flatten_loops,
    bool allow_gauge_detectors,
    double approximate_disjoint_errors,
    bool ignore_decomposition_failures,
    bool block_decomposition_from_introducing_remnant_edges);

rust::Vec<RawExplainedError> circuit_analysis_explain_errors(
    const CircuitHandle &circuit,
    bool reduce_to_one_representative_error);

rust::Vec<RawExplainedError> circuit_analysis_explain_errors_filtered(
    const CircuitHandle &circuit,
    const DetectorErrorModelHandle &dem_filter,
    bool reduce_to_one_representative_error);

rust::Vec<RawExplainedError> circuit_analysis_shortest_graphlike_error(
    const CircuitHandle &circuit,
    bool ignore_ungraphlike_errors,
    bool canonicalize_circuit_errors);

rust::Vec<RawExplainedError> circuit_analysis_search_undetectable_logical_errors(
    const CircuitHandle &circuit,
    size_t dont_explore_detection_event_sets_with_size_above,
    size_t dont_explore_edges_with_degree_above,
    bool dont_explore_edges_increasing_symptom_degree,
    bool canonicalize_circuit_errors);

rust::String circuit_analysis_shortest_error_sat_problem(
    const CircuitHandle &circuit,
    rust::Str format);

rust::String circuit_analysis_likeliest_error_sat_problem(
    const CircuitHandle &circuit,
    int32_t quantization,
    rust::Str format);

std::unique_ptr<CircuitHandle> circuit_analysis_missing_detectors(
    const CircuitHandle &circuit,
    bool unknown_input);

std::unique_ptr<DetectingRegionsHandle> circuit_analysis_detecting_regions(
    const CircuitHandle &circuit,
    bool use_target_filters,
    rust::Slice<const RawDetectingRegionFilter> target_filters,
    bool use_ticks,
    rust::Slice<const uint64_t> ticks,
    bool ignore_anticommutation_errors);

size_t circuit_analysis_detecting_regions_len(const DetectingRegionsHandle &handle);
RawDemTargetKey circuit_analysis_detecting_regions_target(
    const DetectingRegionsHandle &handle,
    size_t index);
uint64_t circuit_analysis_detecting_regions_tick(
    const DetectingRegionsHandle &handle,
    size_t index);
std::unique_ptr<PauliStringHandle> circuit_analysis_detecting_regions_take_pauli(
    DetectingRegionsHandle &handle,
    size_t index);

rust::String circuit_analysis_canonical_gate_name(rust::Str gate);
rust::String circuit_analysis_stack_frame_str(const RawStackFrame &val);
rust::String circuit_analysis_gate_target_with_coords_str(const RawGateTargetWithCoords &val);
rust::String circuit_analysis_dem_target_with_coords_str(const RawDemTargetWithCoords &val);
rust::String circuit_analysis_flipped_measurement_str(const RawFlippedMeasurement &val);
rust::String circuit_analysis_targets_inside_instruction_str(
    const RawCircuitTargetsInsideInstruction &val);
rust::String circuit_analysis_error_location_str(const RawCircuitErrorLocation &val);
rust::String circuit_analysis_explained_error_str(const RawExplainedError &val);

}  // namespace stimrs
