#pragma once

#include <cstddef>
#include <cstdint>
#include <memory>
#include <vector>

#include "stim_rs/shim.h"

namespace stimrs {

struct CircuitConvertFlowVec {
    std::vector<stim::Flow<W>> items;
};

struct CircuitConvertSolvedFlow;
struct CircuitConvertCoordFilter;
struct CircuitConvertCrumbleStackFrame;
struct CircuitConvertCrumbleMark;

std::unique_ptr<CircuitConvertFlowVec> circuit_convert_flow_vec_new();
void circuit_convert_flow_vec_push(CircuitConvertFlowVec &vec, const FlowHandle &flow);
size_t circuit_convert_flow_vec_len(const CircuitConvertFlowVec &vec);
std::unique_ptr<FlowHandle> circuit_convert_flow_vec_get(const CircuitConvertFlowVec &vec, size_t index);

std::unique_ptr<CircuitHandle> circuit_convert_inverse(const CircuitHandle &circuit);
std::unique_ptr<TableauHandle> circuit_convert_to_tableau(
    const CircuitHandle &circuit, bool ignore_noise, bool ignore_measurement, bool ignore_reset);
rust::String circuit_convert_to_qasm(
    const CircuitHandle &circuit, int32_t open_qasm_version, bool skip_dets_and_obs);
rust::String circuit_convert_to_quirk_url(const CircuitHandle &circuit);
rust::String circuit_convert_to_crumble_url(
    const CircuitHandle &circuit,
    bool skip_detectors,
    rust::Slice<const CircuitConvertCrumbleMark> marks);

bool circuit_convert_has_flow(const CircuitHandle &circuit, const FlowHandle &flow, bool unsigned_only);
bool circuit_convert_has_all_flows(
    const CircuitHandle &circuit, const CircuitConvertFlowVec &flows, bool unsigned_only);
std::unique_ptr<CircuitConvertFlowVec> circuit_convert_flow_generators(const CircuitHandle &circuit);
rust::Vec<CircuitConvertSolvedFlow> circuit_convert_solve_flow_measurements(
    const CircuitHandle &circuit, const CircuitConvertFlowVec &flows);
std::unique_ptr<CircuitHandle> circuit_convert_time_reversed_for_flows(
    const CircuitHandle &circuit,
    const CircuitConvertFlowVec &flows,
    bool dont_turn_measurements_into_resets,
    CircuitConvertFlowVec &out_flows);

rust::String circuit_convert_circuit_diagram(
    const CircuitHandle &circuit,
    rust::Str diagram_type,
    bool has_tick,
    uint64_t tick_min,
    uint64_t num_ticks,
    size_t num_rows,
    rust::Slice<const CircuitConvertCoordFilter> filter_coords);

rust::String circuit_convert_dem_diagram(const DetectorErrorModelHandle &dem, rust::Str diagram_type);

}  // namespace stimrs
