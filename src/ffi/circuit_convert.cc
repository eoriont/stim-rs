#include "stim_rs/circuit_convert.h"

#include "stim-rs/src/ffi/base.rs.h"
#include "stim-rs/src/ffi/circuit_convert.rs.h"

#include <algorithm>
#include <cstring>
#include <limits>
#include <map>
#include <span>
#include <sstream>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#ifdef __clang__
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-copy-with-user-provided-copy"
#pragma clang diagnostic ignored "-Wunused-parameter"
#endif

#include "stim/diagram/base64.h"
#include "stim/diagram/crumble.h"
#include "stim/diagram/detector_slice/detector_slice_set.h"
#include "stim/diagram/graph/match_graph_3d_drawer.h"
#include "stim/diagram/graph/match_graph_svg_drawer.h"
#include "stim/diagram/timeline/timeline_3d_drawer.h"
#include "stim/diagram/timeline/timeline_ascii_drawer.h"
#include "stim/diagram/timeline/timeline_svg_drawer.h"
#include "stim/simulators/error_analyzer.h"
#include "stim/simulators/matched_error.h"
#include "stim/util_top/circuit_flow_generators.h"
#include "stim/util_top/circuit_inverse_qec.h"
#include "stim/util_top/circuit_vs_tableau.h"
#include "stim/util_top/export_crumble_url.h"
#include "stim/util_top/export_qasm.h"
#include "stim/util_top/export_quirk_url.h"
#include "stim/util_top/has_flow.h"

#ifdef __clang__
#pragma clang diagnostic pop
#endif

namespace stimrs {

namespace {

constexpr size_t MAX_DIAGRAM_ROWS = 1u << 24;

std::string escape_html_for_srcdoc(std::string_view src) {
    std::stringstream dst;
    for (char ch : src) {
        switch (ch) {
            case '&':
                dst << "&amp;";
                break;
            case '\'':
                dst << "&apos;";
                break;
            case '"':
                dst << "&quot;";
                break;
            case '<':
                dst << "&lt;";
                break;
            case '>':
                dst << "&gt;";
                break;
            default:
                dst << ch;
                break;
        }
    }
    return dst.str();
}

std::string wrap_svg_as_html_iframe(std::string_view svg) {
    std::stringstream img;
    img << R"HTML(<img style="max-width: 100%; max-height: 100%" src="data:image/svg+xml;base64,)HTML";
    stim_draw_internal::write_data_as_base64_to(svg, img);
    img << R"HTML("/>)HTML";
    return R"HTML(<iframe style="width: 100%; height: 300px; overflow: hidden; resize: both; border: 1px dashed gray;" frameBorder="0" srcdoc=")HTML" +
           escape_html_for_srcdoc(img.str()) + R"HTML("></iframe>)HTML";
}

std::vector<stim_draw_internal::CoordFilter> convert_coord_filters(
    rust::Slice<const CircuitConvertCoordFilter> filters) {
    std::vector<stim_draw_internal::CoordFilter> out;
    if (filters.empty()) {
        out.push_back(stim_draw_internal::CoordFilter{});
        return out;
    }
    out.reserve(filters.size());
    for (const auto &item : filters) {
        stim_draw_internal::CoordFilter filter;
        if (item.use_target) {
            filter.use_target = true;
            if (item.target_kind == 0) {
                filter.exact_target = stim::DemTarget::relative_detector_id(item.target_value);
            } else if (item.target_kind == 1) {
                filter.exact_target = stim::DemTarget::observable_id(item.target_value);
            } else if (item.target_kind == 2) {
                filter.exact_target = stim::DemTarget::separator();
            } else {
                throw std::invalid_argument("Invalid DemTargetKind in CoordFilter.");
            }
        } else {
            filter.coordinates.assign(item.coordinates.begin(), item.coordinates.end());
        }
        out.push_back(std::move(filter));
    }
    return out;
}

std::string render_dem_diagram(const stim::DetectorErrorModel &dem, std::string_view type) {
    if (type == "matchgraph-svg" || type == "match-graph-svg") {
        std::stringstream out;
        stim_draw_internal::dem_match_graph_to_svg_diagram_write_to(dem, out);
        return out.str();
    } else if (type == "matchgraph-svg-html" || type == "match-graph-svg-html") {
        std::stringstream out;
        stim_draw_internal::dem_match_graph_to_svg_diagram_write_to(dem, out);
        return wrap_svg_as_html_iframe(out.str());
    } else if (type == "matchgraph-3d" || type == "match-graph-3d") {
        std::stringstream out;
        stim_draw_internal::dem_match_graph_to_basic_3d_diagram(dem).to_gltf_scene().to_json().write(out);
        return out.str();
    } else if (type == "matchgraph-3d-html" || type == "match-graph-3d-html") {
        std::stringstream out;
        stim_draw_internal::dem_match_graph_to_basic_3d_diagram(dem).to_gltf_scene().to_json().write(out);
        std::stringstream out_html;
        stim_draw_internal::write_html_viewer_for_gltf_data(out.str(), out_html);
        return out_html.str();
    } else {
        std::stringstream ss;
        ss << "Unrecognized diagram type: " << type;
        throw std::invalid_argument(ss.str());
    }
}

}  // namespace

std::unique_ptr<CircuitConvertFlowVec> circuit_convert_flow_vec_new() {
    return std::make_unique<CircuitConvertFlowVec>();
}

void circuit_convert_flow_vec_push(CircuitConvertFlowVec &vec, const FlowHandle &flow) {
    vec.items.push_back(flow.value);
}

size_t circuit_convert_flow_vec_len(const CircuitConvertFlowVec &vec) {
    return vec.items.size();
}

std::unique_ptr<FlowHandle> circuit_convert_flow_vec_get(const CircuitConvertFlowVec &vec, size_t index) {
    if (index >= vec.items.size()) {
        throw std::out_of_range("flow index out of bounds");
    }
    return std::make_unique<FlowHandle>(FlowHandle{vec.items[index]});
}

std::unique_ptr<CircuitHandle> circuit_convert_inverse(const CircuitHandle &circuit) {
    return std::make_unique<CircuitHandle>(circuit.circuit.inverse());
}

std::unique_ptr<TableauHandle> circuit_convert_to_tableau(
    const CircuitHandle &circuit, bool ignore_noise, bool ignore_measurement, bool ignore_reset) {
    guard::check_tableau(circuit.circuit.count_qubits(), "A Tableau of this many qubits");
    return std::make_unique<TableauHandle>(
        TableauHandle{stim::circuit_to_tableau<W>(circuit.circuit, ignore_noise, ignore_measurement, ignore_reset)});
}

rust::String circuit_convert_to_qasm(
    const CircuitHandle &circuit, int32_t open_qasm_version, bool skip_dets_and_obs) {
    if (!skip_dets_and_obs) {
        guard::check_annotation_lookbacks(circuit.circuit);
        guard::check_observable_indices(circuit.circuit);
        guard::check_reference_sample(circuit.circuit);
    }
    std::stringstream out;
    stim::export_open_qasm(circuit.circuit, out, open_qasm_version, skip_dets_and_obs);
    return rust::String(out.str());
}

rust::String circuit_convert_to_quirk_url(const CircuitHandle &circuit) {
    return rust::String(stim::export_quirk_url(circuit.circuit));
}

rust::String circuit_convert_to_crumble_url(
    const CircuitHandle &circuit, bool skip_detectors, rust::Slice<const CircuitConvertCrumbleMark> marks) {
    std::map<int, std::vector<stim::ExplainedError>> mark_map;
    for (const auto &m : marks) {
        stim::CircuitErrorLocation loc;
        loc.flipped_measurement.measurement_record_index = UINT64_MAX;
        for (uint32_t raw : m.flipped_pauli_product) {
            stim::GateTarget t{raw};
            if (!t.is_pauli_target() || !t.has_qubit_value()) {
                throw std::invalid_argument("CrumbleMark flipped_pauli_product target must be a Pauli qubit target.");
            }
            loc.flipped_pauli_product.push_back(stim::GateTargetWithCoords{t, {}});
        }
        for (uint32_t raw : m.measured_observable) {
            stim::GateTarget t{raw};
            if (!t.is_pauli_target() || !t.has_qubit_value()) {
                throw std::invalid_argument("CrumbleMark measured_observable target must be a Pauli qubit target.");
            }
            loc.flipped_measurement.measured_observable.push_back(stim::GateTargetWithCoords{t, {}});
        }
        for (const auto &sf : m.stack_frames) {
            loc.stack_frames.push_back(stim::CircuitErrorLocationStackFrame{
                sf.instruction_offset,
                sf.iteration_index,
                0,
            });
        }
        stim::ExplainedError err;
        err.circuit_error_locations.push_back(std::move(loc));
        mark_map[m.mark_index].push_back(std::move(err));
    }
    return rust::String(stim::export_crumble_url(circuit.circuit, skip_detectors, mark_map));
}

bool circuit_convert_has_flow(const CircuitHandle &circuit, const FlowHandle &flow, bool unsigned_only) {
    guard::check_observable_indices(circuit.circuit);
    std::span<const stim::Flow<W>> flows = {&flow.value, 1};
    guard::check_flow_test(circuit.circuit, flows, unsigned_only);
    if (unsigned_only) {
        return stim::check_if_circuit_has_unsigned_stabilizer_flows<W>(circuit.circuit, flows)[0];
    }
    auto rng = make_rng(0, false);
    return stim::sample_if_circuit_has_stabilizer_flows<W>(256, rng, circuit.circuit, flows)[0];
}

bool circuit_convert_has_all_flows(
    const CircuitHandle &circuit, const CircuitConvertFlowVec &flows, bool unsigned_only) {
    guard::check_observable_indices(circuit.circuit);
    std::span<const stim::Flow<W>> span = flows.items;
    guard::check_flow_test(circuit.circuit, span, unsigned_only);
    std::vector<bool> results;
    if (unsigned_only) {
        results = stim::check_if_circuit_has_unsigned_stabilizer_flows<W>(circuit.circuit, span);
    } else {
        auto rng = make_rng(0, false);
        results = stim::sample_if_circuit_has_stabilizer_flows<W>(256, rng, circuit.circuit, span);
    }
    for (bool ok : results) {
        if (!ok) {
            return false;
        }
    }
    return true;
}

std::unique_ptr<CircuitConvertFlowVec> circuit_convert_flow_generators(const CircuitHandle &circuit) {
    guard::check_observable_indices(circuit.circuit);
    guard::check_flow_table(circuit.circuit.count_qubits(), "The flow generators of this many qubits");
    auto out = std::make_unique<CircuitConvertFlowVec>();
    out->items = stim::circuit_flow_generators<W>(circuit.circuit);
    return out;
}

// Same algorithm as upstream `stim::solve_for_flow_measurements`, with two fixes:
// - Upstream sizes `imag_bits` by qubit count but indexes it by table row, so many flows (or a circuit
//   with many qubits) read and write out of bounds. Here it has one bit per row.
// - Upstream checks `imag_bits[k]` for flow k, but that flow is row `num_circuit_flows + k`. An unsolvable
//   flow could therefore make a later, solvable flow come back without a solution.
static std::vector<std::optional<std::vector<int32_t>>> solve_flow_measurements_fixed(
    const stim::Circuit &circuit, std::span<const stim::Flow<W>> flows) {
    size_t num_flow_qubits = 0;
    for (const auto &flow : flows) {
        num_flow_qubits = std::max({num_flow_qubits, flow.input.num_qubits, flow.output.num_qubits});
        if (flow.input.ref().has_no_pauli_terms() && flow.output.ref().has_no_pauli_terms()) {
            throw std::invalid_argument(
                "Given a 1 -> 1 flow (empty input, empty output). "
                "Only solving non-empty flows is supported by this method.");
        }
    }

    uint64_t num_solver_qubits = std::max<uint64_t>(num_flow_qubits, circuit.count_qubits());
    guard::check_flow_table(num_solver_qubits, "Solving flows over this many qubits");
    guard::check_rows(flows.size(), guard::sat_mul(num_solver_qubits, 4), "Solving this many flows");
    auto solver = stim::CircuitFlowGeneratorSolver<W>::solver_with_circuit_generators(circuit, num_flow_qubits);
    size_t num_circuit_flows = solver.table.size();
    solver.imag_bits = stim::simd_bits<W>(num_circuit_flows + flows.size());
    for (const auto &flow : flows) {
        auto &dst = solver.add_row();
        dst.input.xs.word_range_ref(0, flow.input.xs.num_simd_words) = flow.input.xs;
        dst.input.zs.word_range_ref(0, flow.input.zs.num_simd_words) = flow.input.zs;
        dst.output.xs.word_range_ref(0, flow.output.xs.num_simd_words) = flow.output.xs;
        dst.output.zs.word_range_ref(0, flow.output.zs.num_simd_words) = flow.output.zs;
    }

    size_t num_eliminated = 0;
    solver.eliminate_input_xz_terms(num_eliminated, num_circuit_flows);
    solver.eliminate_output_xz_terms(num_eliminated, num_circuit_flows);

    // Greedily shrink the measurement sets using the circuit's purely-measurement identities.
    for (size_t k = num_eliminated; k < num_circuit_flows; k++) {
        if (!solver.table[k].input.ref().has_no_pauli_terms() || !solver.table[k].output.ref().has_no_pauli_terms()) {
            continue;
        }
        const auto &src = solver.table[k].measurements;
        for (size_t k2 = num_circuit_flows; k2 < solver.table.size(); k2++) {
            auto &dst = solver.table[k2].measurements;
            if (dst.size() >= src.size() * 2) {
                continue;
            }
            auto &buf = solver.buf_for_xor_merge;
            buf.resize(std::max(buf.size(), src.size() + dst.size() + 1));
            const int32_t *end =
                stim::xor_merge_sort(stim::SpanRef<const int32_t>(dst), stim::SpanRef<const int32_t>(src), buf.data());
            size_t n = end - buf.data();
            if (n < dst.size()) {
                dst.assign(buf.data(), buf.data() + n);
            }
        }
    }

    std::vector<std::optional<std::vector<int32_t>>> result;
    result.reserve(flows.size());
    for (size_t row = num_circuit_flows; row < solver.table.size(); row++) {
        auto &solved = solver.table[row];
        if (solver.imag_bits[row] || !solved.input.ref().has_no_pauli_terms() ||
            !solved.output.ref().has_no_pauli_terms()) {
            result.push_back(std::nullopt);
        } else {
            result.emplace_back(std::move(solved.measurements));
        }
    }
    return result;
}

rust::Vec<CircuitConvertSolvedFlow> circuit_convert_solve_flow_measurements(
    const CircuitHandle &circuit, const CircuitConvertFlowVec &flows) {
    guard::check_observable_indices(circuit.circuit);
    std::span<const stim::Flow<W>> span = flows.items;
    auto solution = solve_flow_measurements_fixed(circuit.circuit, span);
    rust::Vec<CircuitConvertSolvedFlow> out;
    out.reserve(solution.size());
    for (const auto &entry : solution) {
        CircuitConvertSolvedFlow item;
        item.has_solution = entry.has_value();
        if (entry.has_value()) {
            item.measurements.reserve(entry->size());
            for (int32_t m : *entry) {
                item.measurements.push_back(m);
            }
        }
        out.push_back(std::move(item));
    }
    return out;
}

// Copies a Pauli string into storage for `storage_qubits` qubits without changing its length.
static stim::PauliString<W> with_storage_for(const stim::PauliString<W> &src, size_t storage_qubits) {
    stim::PauliString<W> out(storage_qubits);
    size_t bytes = std::min(src.xs.num_u8_padded(), out.xs.num_u8_padded());
    if (bytes > 0) {
        memcpy(out.xs.u8, src.xs.u8, bytes);
        memcpy(out.zs.u8, src.zs.u8, bytes);
    }
    out.num_qubits = src.num_qubits;
    out.sign = src.sign;
    return out;
}

std::unique_ptr<CircuitHandle> circuit_convert_time_reversed_for_flows(
    const CircuitHandle &circuit,
    const CircuitConvertFlowVec &flows,
    bool dont_turn_measurements_into_resets,
    CircuitConvertFlowVec &out_flows) {
    guard::check_observable_indices(circuit.circuit);
    // When a flow isn't satisfied, upstream's error message XORs the flow's input into a Pauli string
    // covering every qubit, reading out of bounds if the input is shorter. Widening the storage (but
    // not the length, which is printed) of the inputs avoids that.
    size_t num_qubits = circuit.circuit.count_qubits();
    for (const auto &flow : flows.items) {
        num_qubits = std::max({num_qubits, flow.input.num_qubits, flow.output.num_qubits});
    }
    std::vector<stim::Flow<W>> wide = flows.items;
    for (auto &flow : wide) {
        flow.input = with_storage_for(flow.input, num_qubits);
    }
    std::span<const stim::Flow<W>> span = wide;
    auto [inv_circuit, inv_flows] =
        stim::circuit_inverse_qec<W>(circuit.circuit, span, dont_turn_measurements_into_resets);
    for (auto &flow : inv_flows) {
        // The inputs became outputs. Equality compares storage sizes, so undo the widening.
        flow.output = with_storage_for(flow.output, flow.output.num_qubits);
    }
    out_flows.items = std::move(inv_flows);
    return std::make_unique<CircuitHandle>(std::move(inv_circuit));
}

// Upstream `DiagramTimelineSvgDrawer::make_diagram_write_to` computes the number of tick slices to
// draw and, when that number is 0 and no explicit row count was given, divides by zero (SIGFPE; the
// python package crashes the interpreter on the same inputs, e.g. "H 0\nTICK\nH 0" with tick=2).
// This mirrors its slice-count arithmetic (including the unsigned wraparound) and raises instead.
static void check_slice_diagram_ticks(const stim::Circuit &circuit, uint64_t tick_min, uint64_t num_ticks, size_t num_rows) {
    if (num_rows != 0) {
        return;
    }
    uint64_t circuit_num_ticks = circuit.count_ticks();
    uint64_t n = std::min(num_ticks, circuit_num_ticks - tick_min + 1);
    if (!circuit.operations.empty() && circuit.operations.back().gate_type == stim::GateType::TICK) {
        n = std::min(n, circuit_num_ticks - tick_min);
    }
    if (n == 0) {
        throw std::invalid_argument(
            "The requested tick range contains no tick slices to draw (tick_start=" + std::to_string(tick_min) +
            ", circuit has " + std::to_string(circuit_num_ticks) + " ticks).");
    }
}

constexpr uint64_t MAX_DIAGRAM_BLANK_TICKS = 10000;

static bool has_annotation_drawn_on_a_qubit(const stim::Circuit &circuit) {
    for (const auto &op : circuit.operations) {
        if (op.gate_type == stim::GateType::DETECTOR || op.gate_type == stim::GateType::OBSERVABLE_INCLUDE) {
            return true;
        }
        if (op.gate_type == stim::GateType::REPEAT &&
            has_annotation_drawn_on_a_qubit(op.repeat_block_body(circuit))) {
            return true;
        }
    }
    return false;
}

// Upstream's timeline drawers place detectors and observables on a qubit's line, defaulting to qubit
// 0 without checking that it exists. With no qubits that is an out of bounds write (python crashes).
static void check_timeline_has_a_qubit(const stim::Circuit &circuit) {
    if (circuit.count_qubits() == 0 && has_annotation_drawn_on_a_qubit(circuit)) {
        throw std::invalid_argument("Can't draw a timeline of detectors or observables in a circuit with no qubits.");
    }
}

rust::String circuit_convert_circuit_diagram(
    const CircuitHandle &circuit,
    rust::Str diagram_type,
    bool has_tick,
    uint64_t tick_min,
    uint64_t num_ticks,
    size_t num_rows,
    rust::Slice<const CircuitConvertCoordFilter> filter_coords_slice) {
    if (num_rows > MAX_DIAGRAM_ROWS) {
        throw std::invalid_argument("rows is too large");
    }
    if (has_tick && num_ticks == 0) {
        throw std::invalid_argument("tick.stop <= tick.start");
    }
    if (!has_tick) {
        tick_min = 0;
        num_ticks = UINT64_MAX;
    } else {
        // Upstream clamps the tick count with `count_ticks() - start + 1`, which wraps when `start`
        // is past the end of the circuit. The requested count is then used as is, drawing blank
        // slices. Keep that behavior, but refuse counts that would amount to an endless diagram.
        if (tick_min > circuit.circuit.count_ticks() && num_ticks > MAX_DIAGRAM_BLANK_TICKS) {
            throw std::invalid_argument("The requested tick range extends too far past the end of the circuit.");
        }
    }

    std::string_view type(diagram_type.data(), diagram_type.size());
    auto filter_coords = convert_coord_filters(filter_coords_slice);

    if (type == "timeline-text") {
        if (has_tick) {
            throw std::invalid_argument("`tick` isn't used with type='timeline-text'");
        }
        check_timeline_has_a_qubit(circuit.circuit);
        std::stringstream out;
        out << stim_draw_internal::DiagramTimelineAsciiDrawer::make_diagram(circuit.circuit);
        return rust::String(out.str());
    } else if (type == "timeline-svg" || type == "timeline" || type == "timeline-svg-html" || type == "timeline-html") {
        // Nothing at all is drawn when the range starts past the last tick.
        if (tick_min <= circuit.circuit.count_ticks()) {
            check_timeline_has_a_qubit(circuit.circuit);
        }
        std::stringstream out;
        stim_draw_internal::DiagramTimelineSvgDrawer::make_diagram_write_to(
            circuit.circuit,
            out,
            tick_min,
            num_ticks,
            stim_draw_internal::DiagramTimelineSvgDrawerMode::SVG_MODE_TIMELINE,
            filter_coords);
        if (type.find("html") != std::string_view::npos) {
            return rust::String(wrap_svg_as_html_iframe(out.str()));
        }
        return rust::String(out.str());
    } else if (
        type == "time-slice-svg" || type == "timeslice-svg" || type == "timeslice-html" ||
        type == "timeslice-svg-html" || type == "time-slice-html" || type == "time-slice-svg-html" ||
        type == "timeslice" || type == "time-slice") {
        check_slice_diagram_ticks(circuit.circuit, tick_min, num_ticks, num_rows);
        guard::check_qubit_coords(circuit.circuit);
        std::stringstream out;
        stim_draw_internal::DiagramTimelineSvgDrawer::make_diagram_write_to(
            circuit.circuit,
            out,
            tick_min,
            num_ticks,
            stim_draw_internal::DiagramTimelineSvgDrawerMode::SVG_MODE_TIME_SLICE,
            filter_coords,
            num_rows);
        if (type.find("html") != std::string_view::npos) {
            return rust::String(wrap_svg_as_html_iframe(out.str()));
        }
        return rust::String(out.str());
    } else if (
        type == "detslice-svg" || type == "detslice" || type == "detslice-html" || type == "detslice-svg-html" ||
        type == "detector-slice-svg" || type == "detector-slice") {
        guard::check_qubit_coords(circuit.circuit);
        std::stringstream out;
        stim_draw_internal::DetectorSliceSet::from_circuit_ticks(circuit.circuit, tick_min, num_ticks, filter_coords)
            .write_svg_diagram_to(out, num_rows);
        if (type.find("html") != std::string_view::npos) {
            return rust::String(wrap_svg_as_html_iframe(out.str()));
        }
        return rust::String(out.str());
    } else if (
        type == "detslice-with-ops" || type == "detslice-with-ops-svg" || type == "detslice-with-ops-html" ||
        type == "detslice-with-ops-svg-html" || type == "time+detector-slice-svg") {
        check_slice_diagram_ticks(circuit.circuit, tick_min, num_ticks, num_rows);
        guard::check_qubit_coords(circuit.circuit);
        std::stringstream out;
        stim_draw_internal::DiagramTimelineSvgDrawer::make_diagram_write_to(
            circuit.circuit,
            out,
            tick_min,
            num_ticks,
            stim_draw_internal::DiagramTimelineSvgDrawerMode::SVG_MODE_TIME_DETECTOR_SLICE,
            filter_coords,
            num_rows);
        if (type.find("html") != std::string_view::npos) {
            return rust::String(wrap_svg_as_html_iframe(out.str()));
        }
        return rust::String(out.str());
    } else if (type == "timeline-3d") {
        guard::check_qubit_coords(circuit.circuit);
        std::stringstream out;
        stim_draw_internal::DiagramTimeline3DDrawer::circuit_to_basic_3d_diagram(circuit.circuit)
            .to_gltf_scene()
            .to_json()
            .write(out);
        return rust::String(out.str());
    } else if (type == "timeline-3d-html") {
        guard::check_qubit_coords(circuit.circuit);
        std::stringstream out;
        stim_draw_internal::DiagramTimeline3DDrawer::circuit_to_basic_3d_diagram(circuit.circuit)
            .to_gltf_scene()
            .to_json()
            .write(out);
        std::stringstream out_html;
        stim_draw_internal::write_html_viewer_for_gltf_data(out.str(), out_html);
        return rust::String(out_html.str());
    } else if (type == "detslice-text" || type == "detector-slice-text") {
        guard::check_qubit_coords(circuit.circuit);
        std::stringstream out;
        stim_draw_internal::DetectorSliceSet::from_circuit_ticks(circuit.circuit, tick_min, num_ticks, filter_coords)
            .write_text_diagram_to(out);
        return rust::String(out.str());
    } else if (type == "interactive" || type == "interactive-html") {
        std::stringstream out;
        stim_draw_internal::write_crumble_html_with_preloaded_circuit(circuit.circuit, out);
        return rust::String(out.str());
    } else if (
        type == "match-graph-svg" || type == "matchgraph-svg" || type == "matchgraph-svg-html" ||
        type == "match-graph-svg-html" || type == "match-graph-3d" || type == "matchgraph-3d" ||
        type == "match-graph-3d-html" || type == "matchgraph-3d-html") {
        stim::Circuit storage;
        const stim::Circuit &safe = guard::with_safe_qubit_coords(circuit.circuit, storage);
        stim::DetectorErrorModel dem;
        try {
            dem = stim::ErrorAnalyzer::circuit_to_detector_error_model(safe, true, true, false, 1, false, false);
        } catch (const std::invalid_argument &) {
            dem = stim::ErrorAnalyzer::circuit_to_detector_error_model(safe, false, true, false, 1, false, false);
        }
        return rust::String(render_dem_diagram(dem, type));
    } else {
        std::stringstream ss;
        ss << "Unrecognized diagram type: '" << type << "'";
        throw std::invalid_argument(ss.str());
    }
}

rust::String circuit_convert_dem_diagram(const DetectorErrorModelHandle &dem, rust::Str diagram_type) {
    std::string_view type(diagram_type.data(), diagram_type.size());
    return rust::String(render_dem_diagram(dem.dem, type));
}

}  // namespace stimrs
