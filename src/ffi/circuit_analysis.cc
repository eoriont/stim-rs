#include "stim_rs/circuit_analysis.h"

#include "stim-rs/src/ffi/base.rs.h"
#include "stim-rs/src/ffi/circuit_analysis.rs.h"

#include "stim/gates/gates.h"
#include "stim/search/search.h"
#include "stim/simulators/error_analyzer.h"
#include "stim/simulators/error_matcher.h"
#include "stim/simulators/matched_error.h"
#include "stim/util_top/circuit_to_detecting_regions.h"
#include "stim/util_top/missing_detectors.h"

#include <map>
#include <set>
#include <sstream>
#include <stdexcept>
#include <string>
#include <string_view>

namespace stimrs {
namespace {

constexpr uint8_t DEM_KIND_DETECTOR = 0;
constexpr uint8_t DEM_KIND_OBSERVABLE = 1;
constexpr uint8_t DEM_KIND_SEPARATOR = 2;

constexpr uint8_t FILTER_KIND_TARGET = 0;
constexpr uint8_t FILTER_KIND_ALL_DETECTORS = 1;
constexpr uint8_t FILTER_KIND_ALL_OBSERVABLES = 2;
constexpr uint8_t FILTER_KIND_COORDS_PREFIX = 3;
constexpr uint8_t FILTER_KIND_TEXT = 4;

stim::DemTarget dem_target_from_parts(uint8_t kind, uint64_t value) {
    switch (kind) {
        case DEM_KIND_DETECTOR:
            return stim::DemTarget::relative_detector_id(value);
        case DEM_KIND_OBSERVABLE:
            return stim::DemTarget::observable_id(value);
        case DEM_KIND_SEPARATOR:
            return stim::DemTarget::separator();
        default:
            throw std::invalid_argument("unknown DemTargetKind value");
    }
}

void dem_target_to_parts(const stim::DemTarget &t, uint8_t &kind, uint64_t &value) {
    if (t.is_separator()) {
        kind = DEM_KIND_SEPARATOR;
        value = 0;
    } else if (t.is_observable_id()) {
        kind = DEM_KIND_OBSERVABLE;
        value = t.val();
    } else {
        kind = DEM_KIND_DETECTOR;
        value = t.val();
    }
}

rust::Vec<double> to_rust_doubles(const std::vector<double> &src) {
    rust::Vec<double> out;
    out.reserve(src.size());
    for (double v : src) {
        out.push_back(v);
    }
    return out;
}

std::vector<double> from_rust_doubles(const rust::Vec<double> &src) {
    return std::vector<double>(src.begin(), src.end());
}

RawGateTargetWithCoords to_raw_gate_target_with_coords(const stim::GateTargetWithCoords &src) {
    return RawGateTargetWithCoords{
        src.gate_target.data,
        to_rust_doubles(src.coords),
    };
}

stim::GateTargetWithCoords from_raw_gate_target_with_coords(const RawGateTargetWithCoords &src) {
    return stim::GateTargetWithCoords{
        stim::GateTarget{src.gate_target},
        from_rust_doubles(src.coords),
    };
}

RawDemTargetWithCoords to_raw_dem_target_with_coords(const stim::DemTargetWithCoords &src) {
    uint8_t kind = DEM_KIND_DETECTOR;
    uint64_t value = 0;
    dem_target_to_parts(src.dem_target, kind, value);
    return RawDemTargetWithCoords{
        kind,
        value,
        to_rust_doubles(src.coords),
    };
}

stim::DemTargetWithCoords from_raw_dem_target_with_coords(const RawDemTargetWithCoords &src) {
    return stim::DemTargetWithCoords{
        dem_target_from_parts(src.dem_target_kind, src.dem_target_value),
        from_rust_doubles(src.coords),
    };
}

RawStackFrame to_raw_stack_frame(const stim::CircuitErrorLocationStackFrame &src) {
    return RawStackFrame{
        src.instruction_offset,
        src.iteration_index,
        src.instruction_repetitions_arg,
    };
}

stim::CircuitErrorLocationStackFrame from_raw_stack_frame(const RawStackFrame &src) {
    return stim::CircuitErrorLocationStackFrame{
        src.instruction_offset,
        src.iteration_index,
        src.instruction_repetitions_arg,
    };
}

RawFlippedMeasurement to_raw_flipped_measurement(const stim::FlippedMeasurement &src) {
    rust::Vec<RawGateTargetWithCoords> obs;
    obs.reserve(src.measured_observable.size());
    for (const auto &g : src.measured_observable) {
        obs.push_back(to_raw_gate_target_with_coords(g));
    }
    return RawFlippedMeasurement{
        src.measurement_record_index,
        std::move(obs),
    };
}

stim::FlippedMeasurement from_raw_flipped_measurement(const RawFlippedMeasurement &src) {
    std::vector<stim::GateTargetWithCoords> obs;
    obs.reserve(src.observable.size());
    for (const auto &g : src.observable) {
        obs.push_back(from_raw_gate_target_with_coords(g));
    }
    return stim::FlippedMeasurement{
        src.record_index,
        std::move(obs),
    };
}

rust::String lossy_sv(std::string_view sv) {
    return rust::String::lossy(sv.data(), sv.size());
}

RawCircuitTargetsInsideInstruction to_raw_targets_inside_instruction(
    const stim::CircuitTargetsInsideInstruction &src) {
    rust::String gate_name = src.gate_type == stim::GateType::NOT_A_GATE
                                 ? rust::String()
                                 : lossy_sv(stim::GATE_DATA[src.gate_type].name);
    rust::Vec<RawGateTargetWithCoords> targets;
    targets.reserve(src.targets_in_range.size());
    for (const auto &t : src.targets_in_range) {
        targets.push_back(to_raw_gate_target_with_coords(t));
    }
    return RawCircuitTargetsInsideInstruction{
        std::move(gate_name),
        rust::String::lossy(src.gate_tag),
        to_rust_doubles(src.args),
        src.target_range_start,
        src.target_range_end,
        std::move(targets),
    };
}

stim::CircuitTargetsInsideInstruction from_raw_targets_inside_instruction(
    const RawCircuitTargetsInsideInstruction &src) {
    std::string_view gate_sv(src.gate.data(), src.gate.size());
    stim::GateType gate_type = gate_sv.empty() ? stim::GateType::NOT_A_GATE : stim::GATE_DATA.at(gate_sv).id;
    std::vector<stim::GateTargetWithCoords> targets;
    targets.reserve(src.targets_in_range.size());
    for (const auto &t : src.targets_in_range) {
        targets.push_back(from_raw_gate_target_with_coords(t));
    }
    return stim::CircuitTargetsInsideInstruction{
        gate_type,
        std::string(src.tag.data(), src.tag.size()),
        from_rust_doubles(src.args),
        src.target_range_start,
        src.target_range_end,
        std::move(targets),
    };
}

RawCircuitErrorLocation to_raw_error_location(const stim::CircuitErrorLocation &src) {
    rust::Vec<RawGateTargetWithCoords> pauli;
    pauli.reserve(src.flipped_pauli_product.size());
    for (const auto &p : src.flipped_pauli_product) {
        pauli.push_back(to_raw_gate_target_with_coords(p));
    }
    rust::Vec<RawStackFrame> frames;
    frames.reserve(src.stack_frames.size());
    for (const auto &f : src.stack_frames) {
        frames.push_back(to_raw_stack_frame(f));
    }
    return RawCircuitErrorLocation{
        rust::String::lossy(src.noise_tag),
        src.tick_offset,
        std::move(pauli),
        to_raw_flipped_measurement(src.flipped_measurement),
        to_raw_targets_inside_instruction(src.instruction_targets),
        std::move(frames),
    };
}

stim::CircuitErrorLocation from_raw_error_location(const RawCircuitErrorLocation &src) {
    std::vector<stim::GateTargetWithCoords> pauli;
    pauli.reserve(src.flipped_pauli_product.size());
    for (const auto &p : src.flipped_pauli_product) {
        pauli.push_back(from_raw_gate_target_with_coords(p));
    }
    std::vector<stim::CircuitErrorLocationStackFrame> frames;
    frames.reserve(src.stack_frames.size());
    for (const auto &f : src.stack_frames) {
        frames.push_back(from_raw_stack_frame(f));
    }
    return stim::CircuitErrorLocation{
        std::string(src.noise_tag.data(), src.noise_tag.size()),
        src.tick_offset,
        std::move(pauli),
        from_raw_flipped_measurement(src.flipped_measurement),
        from_raw_targets_inside_instruction(src.instruction_targets),
        std::move(frames),
    };
}

RawExplainedError to_raw_explained_error(const stim::ExplainedError &src) {
    rust::Vec<RawDemTargetWithCoords> terms;
    terms.reserve(src.dem_error_terms.size());
    for (const auto &t : src.dem_error_terms) {
        terms.push_back(to_raw_dem_target_with_coords(t));
    }
    rust::Vec<RawCircuitErrorLocation> locs;
    locs.reserve(src.circuit_error_locations.size());
    for (const auto &l : src.circuit_error_locations) {
        locs.push_back(to_raw_error_location(l));
    }
    return RawExplainedError{
        std::move(terms),
        std::move(locs),
    };
}

stim::ExplainedError from_raw_explained_error(const RawExplainedError &src) {
    std::vector<stim::DemTargetWithCoords> terms;
    terms.reserve(src.dem_error_terms.size());
    for (const auto &t : src.dem_error_terms) {
        terms.push_back(from_raw_dem_target_with_coords(t));
    }
    std::vector<stim::CircuitErrorLocation> locs;
    locs.reserve(src.circuit_error_locations.size());
    for (const auto &l : src.circuit_error_locations) {
        locs.push_back(from_raw_error_location(l));
    }
    return stim::ExplainedError{
        std::move(terms),
        std::move(locs),
    };
}

rust::Vec<RawExplainedError> to_raw_explained_errors(const std::vector<stim::ExplainedError> &src) {
    rust::Vec<RawExplainedError> out;
    out.reserve(src.size());
    for (const auto &e : src) {
        out.push_back(to_raw_explained_error(e));
    }
    return out;
}

}  // namespace

std::unique_ptr<DetectorErrorModelHandle> circuit_analysis_detector_error_model(
    const CircuitHandle &circuit,
    bool decompose_errors,
    bool flatten_loops,
    bool allow_gauge_detectors,
    double approximate_disjoint_errors,
    bool ignore_decomposition_failures,
    bool block_decomposition_from_introducing_remnant_edges) {
    guard::check_observable_indices(circuit.circuit);
    stim::Circuit storage;
    auto dem = stim::ErrorAnalyzer::circuit_to_detector_error_model(
        guard::with_safe_qubit_coords(circuit.circuit, storage),
        decompose_errors,
        !flatten_loops,
        allow_gauge_detectors,
        approximate_disjoint_errors,
        ignore_decomposition_failures,
        block_decomposition_from_introducing_remnant_edges);
    return std::make_unique<DetectorErrorModelHandle>(std::move(dem));
}

rust::Vec<RawExplainedError> circuit_analysis_explain_errors(
    const CircuitHandle &circuit,
    bool reduce_to_one_representative_error) {
    guard::check_observable_indices(circuit.circuit);
    guard::check_qubit_coords(circuit.circuit);
    auto explained = stim::ErrorMatcher::explain_errors_from_circuit(
        circuit.circuit, nullptr, reduce_to_one_representative_error);
    return to_raw_explained_errors(explained);
}

rust::Vec<RawExplainedError> circuit_analysis_explain_errors_filtered(
    const CircuitHandle &circuit,
    const DetectorErrorModelHandle &dem_filter,
    bool reduce_to_one_representative_error) {
    guard::check_observable_indices(circuit.circuit);
    guard::check_qubit_coords(circuit.circuit);
    auto explained = stim::ErrorMatcher::explain_errors_from_circuit(
        circuit.circuit, &dem_filter.dem, reduce_to_one_representative_error);
    return to_raw_explained_errors(explained);
}

rust::Vec<RawExplainedError> circuit_analysis_shortest_graphlike_error(
    const CircuitHandle &circuit,
    bool ignore_ungraphlike_errors,
    bool canonicalize_circuit_errors) {
    guard::check_observable_indices(circuit.circuit);
    stim::Circuit storage;
    stim::DetectorErrorModel dem = stim::ErrorAnalyzer::circuit_to_detector_error_model(
        guard::with_safe_qubit_coords(circuit.circuit, storage), !ignore_ungraphlike_errors, true, false, 1, false, false);
    stim::DetectorErrorModel filter =
        stim::shortest_graphlike_undetectable_logical_error(dem, ignore_ungraphlike_errors);
    guard::check_qubit_coords(circuit.circuit);
    auto explained = stim::ErrorMatcher::explain_errors_from_circuit(
        circuit.circuit, &filter, canonicalize_circuit_errors);
    return to_raw_explained_errors(explained);
}

rust::Vec<RawExplainedError> circuit_analysis_search_undetectable_logical_errors(
    const CircuitHandle &circuit,
    size_t dont_explore_detection_event_sets_with_size_above,
    size_t dont_explore_edges_with_degree_above,
    bool dont_explore_edges_increasing_symptom_degree,
    bool canonicalize_circuit_errors) {
    guard::check_observable_indices(circuit.circuit);
    stim::Circuit storage;
    stim::DetectorErrorModel dem = stim::ErrorAnalyzer::circuit_to_detector_error_model(
        guard::with_safe_qubit_coords(circuit.circuit, storage), false, true, false, 1, false, false);
    stim::DetectorErrorModel filter = stim::find_undetectable_logical_error(
        dem,
        dont_explore_detection_event_sets_with_size_above,
        dont_explore_edges_with_degree_above,
        dont_explore_edges_increasing_symptom_degree);
    guard::check_qubit_coords(circuit.circuit);
    auto explained = stim::ErrorMatcher::explain_errors_from_circuit(
        circuit.circuit, &filter, canonicalize_circuit_errors);
    return to_raw_explained_errors(explained);
}

rust::String circuit_analysis_shortest_error_sat_problem(
    const CircuitHandle &circuit,
    rust::Str format) {
    guard::check_observable_indices(circuit.circuit);
    stim::Circuit storage;
    stim::DetectorErrorModel dem = stim::ErrorAnalyzer::circuit_to_detector_error_model(
        guard::with_safe_qubit_coords(circuit.circuit, storage), false, true, false, 1, false, false);
    std::string_view fmt(format.data(), format.size());
    return rust::String::lossy(stim::shortest_error_sat_problem(dem, fmt));
}

rust::String circuit_analysis_likeliest_error_sat_problem(
    const CircuitHandle &circuit,
    int32_t quantization,
    rust::Str format) {
    guard::check_observable_indices(circuit.circuit);
    stim::Circuit storage;
    stim::DetectorErrorModel dem = stim::ErrorAnalyzer::circuit_to_detector_error_model(
        guard::with_safe_qubit_coords(circuit.circuit, storage), false, true, false, 1, false, false);
    std::string_view fmt(format.data(), format.size());
    return rust::String::lossy(stim::likeliest_error_sat_problem(dem, static_cast<int>(quantization), fmt));
}

std::unique_ptr<CircuitHandle> circuit_analysis_missing_detectors(
    const CircuitHandle &circuit,
    bool unknown_input) {
    guard::check_observable_indices(circuit.circuit);
    // Upstream indexes rows by rec_offset() + measurement_offset without bounds checks, and a zero
    // lookback ("rec[-0]") lands one bit past the row.
    guard::check_annotation_lookbacks(circuit.circuit);
    // One row of measurement bits per detector, per observable index up to the largest, and per flow
    // generator (two per qubit), on top of the flow generators themselves.
    uint64_t num_qubits = circuit.circuit.count_qubits();
    guard::check_flow_table(num_qubits, "The flow generators of this many qubits");
    uint64_t rows = guard::sat_add(
        guard::sat_add(circuit.circuit.count_detectors(), circuit.circuit.count_observables()),
        guard::sat_mul(num_qubits, 2));
    guard::check_rows(rows, circuit.circuit.count_measurements(), "Finding the missing detectors of this circuit");
    return std::make_unique<CircuitHandle>(stim::missing_detectors(circuit.circuit, unknown_input));
}

std::unique_ptr<DetectingRegionsHandle> circuit_analysis_detecting_regions(
    const CircuitHandle &circuit,
    bool use_target_filters,
    rust::Slice<const RawDetectingRegionFilter> target_filters,
    bool use_ticks,
    rust::Slice<const uint64_t> ticks,
    bool ignore_anticommutation_errors) {
    guard::check_observable_indices(circuit.circuit);
    auto stats = circuit.circuit.compute_stats();
    std::set<stim::DemTarget> included_target_set;
    auto check_set = [](uint64_t entries) {
        guard::check_index_set(entries, "Listing every detector, observable or tick of this circuit");
    };
    auto add_all_dets = [&]() {
        check_set(stats.num_detectors);
        for (uint64_t k = 0; k < stats.num_detectors; k++) {
            included_target_set.insert(stim::DemTarget::relative_detector_id(k));
        }
    };
    auto add_all_obs = [&]() {
        check_set(stats.num_observables);
        for (uint64_t k = 0; k < stats.num_observables; k++) {
            included_target_set.insert(stim::DemTarget::observable_id(k));
        }
    };

    bool has_coords = false;
    std::map<uint64_t, std::vector<double>> cached_coords;
    auto get_coords_cached = [&]() -> const std::map<uint64_t, std::vector<double>> & {
        if (!has_coords) {
            std::set<uint64_t> all_dets;
            check_set(stats.num_detectors);
            for (uint64_t k = 0; k < stats.num_detectors; k++) {
                all_dets.insert(k);
            }
            cached_coords = circuit.circuit.get_detector_coordinates(all_dets);
            has_coords = true;
        }
        return cached_coords;
    };

    if (!use_target_filters) {
        add_all_dets();
        add_all_obs();
    } else {
        for (const auto &filter : target_filters) {
            switch (filter.kind) {
                case FILTER_KIND_TARGET:
                    included_target_set.insert(
                        dem_target_from_parts(filter.target_kind, filter.target_value));
                    break;
                case FILTER_KIND_ALL_DETECTORS:
                    add_all_dets();
                    break;
                case FILTER_KIND_ALL_OBSERVABLES:
                    add_all_obs();
                    break;
                case FILTER_KIND_COORDS_PREFIX: {
                    const auto &prefix = filter.coords;
                    for (const auto &[target, coord] : get_coords_cached()) {
                        if (coord.size() >= prefix.size()) {
                            bool match = true;
                            for (size_t k = 0; k < prefix.size(); k++) {
                                match &= prefix[k] == coord[k];
                            }
                            if (match) {
                                included_target_set.insert(
                                    stim::DemTarget::relative_detector_id(target));
                            }
                        }
                    }
                    break;
                }
                case FILTER_KIND_TEXT: {
                    std::string_view s(filter.text.data(), filter.text.size());
                    if (s == "D") {
                        add_all_dets();
                    } else if (s == "L") {
                        add_all_obs();
                    } else if (s.starts_with("D") || s.starts_with("L")) {
                        included_target_set.insert(stim::DemTarget::from_text(s));
                    } else {
                        std::stringstream ss;
                        ss << "Don't know how to interpret '" << s << "' as a dem target filter.";
                        throw std::invalid_argument(ss.str());
                    }
                    break;
                }
                default:
                    throw std::invalid_argument("unknown detecting region filter kind");
            }
        }
    }

    std::set<uint64_t> included_tick_set;
    if (!use_ticks) {
        check_set(stats.num_ticks);
        for (uint64_t k = 0; k < stats.num_ticks; k++) {
            included_tick_set.insert(k);
        }
    } else {
        for (uint64_t t : ticks) {
            included_tick_set.insert(t);
        }
    }

    auto regions = stim::circuit_to_detecting_regions(
        circuit.circuit, included_target_set, included_tick_set, ignore_anticommutation_errors);

    auto handle = std::make_unique<DetectingRegionsHandle>();
    for (auto &[target, tick_map] : regions) {
        uint8_t kind = DEM_KIND_DETECTOR;
        uint64_t value = 0;
        dem_target_to_parts(target, kind, value);
        for (auto &[tick, pauli] : tick_map) {
            handle->entries.push_back(DetectingRegionsHandle::Entry{
                kind,
                value,
                tick,
                std::move(pauli),
            });
        }
    }
    return handle;
}

size_t circuit_analysis_detecting_regions_len(const DetectingRegionsHandle &handle) {
    return handle.entries.size();
}

RawDemTargetKey circuit_analysis_detecting_regions_target(
    const DetectingRegionsHandle &handle,
    size_t index) {
    if (index >= handle.entries.size()) {
        throw std::out_of_range("detecting region index out of range");
    }
    const auto &e = handle.entries[index];
    return RawDemTargetKey{e.target_kind, e.target_value};
}

uint64_t circuit_analysis_detecting_regions_tick(
    const DetectingRegionsHandle &handle,
    size_t index) {
    if (index >= handle.entries.size()) {
        throw std::out_of_range("detecting region index out of range");
    }
    return handle.entries[index].tick;
}

std::unique_ptr<PauliStringHandle> circuit_analysis_detecting_regions_take_pauli(
    DetectingRegionsHandle &handle,
    size_t index) {
    if (index >= handle.entries.size()) {
        throw std::out_of_range("detecting region index out of range");
    }
    return std::make_unique<PauliStringHandle>(
        PauliStringHandle{std::move(handle.entries[index].pauli_string)});
}

rust::String circuit_analysis_canonical_gate_name(rust::Str gate) {
    std::string_view sv(gate.data(), gate.size());
    const auto &data = stim::GATE_DATA.at(sv);
    if (data.id == stim::GateType::NOT_A_GATE) {
        return rust::String();
    }
    return lossy_sv(stim::GATE_DATA[data.id].name);
}

rust::String circuit_analysis_stack_frame_str(const RawStackFrame &val) {
    return rust::String::lossy(from_raw_stack_frame(val).str());
}

rust::String circuit_analysis_gate_target_with_coords_str(const RawGateTargetWithCoords &val) {
    return rust::String::lossy(from_raw_gate_target_with_coords(val).str());
}

rust::String circuit_analysis_dem_target_with_coords_str(const RawDemTargetWithCoords &val) {
    return rust::String::lossy(from_raw_dem_target_with_coords(val).str());
}

rust::String circuit_analysis_flipped_measurement_str(const RawFlippedMeasurement &val) {
    return rust::String::lossy(from_raw_flipped_measurement(val).str());
}

rust::String circuit_analysis_targets_inside_instruction_str(
    const RawCircuitTargetsInsideInstruction &val) {
    return rust::String::lossy(from_raw_targets_inside_instruction(val).str());
}

rust::String circuit_analysis_error_location_str(const RawCircuitErrorLocation &val) {
    return rust::String::lossy(from_raw_error_location(val).str());
}

rust::String circuit_analysis_explained_error_str(const RawExplainedError &val) {
    return rust::String::lossy(from_raw_explained_error(val).str());
}

}  // namespace stimrs
