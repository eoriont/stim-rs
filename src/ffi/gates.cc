#include "stim_rs/gates.h"

#include "stim-rs/src/ffi/base.rs.h"
#include "stim-rs/src/ffi/gates.rs.h"

#include <algorithm>
#include <cctype>
#include <limits>
#include <sstream>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

namespace stimrs {

namespace {

const stim::Gate &checked_gate(uint8_t gate_type) {
    if (gate_type == 0 || gate_type >= stim::NUM_DEFINED_GATES) {
        throw std::out_of_range("Gate index out of range: " + std::to_string(gate_type));
    }
    return stim::GATE_DATA.at(static_cast<stim::GateType>(gate_type));
}

std::string_view trim_sv(std::string_view text) {
    size_t s = 0;
    size_t e = text.size();
    while (s < e && std::isspace(static_cast<unsigned char>(text[s]))) {
        s++;
    }
    while (s < e && std::isspace(static_cast<unsigned char>(text[e - 1]))) {
        e--;
    }
    return text.substr(s, e - s);
}

void validate_slice_bounds(size_t num_qubits, int64_t start, int64_t step, size_t slice_length) {
    if (slice_length == 0) {
        return;
    }
    if (slice_length > static_cast<size_t>(std::numeric_limits<int64_t>::max())) {
        throw std::out_of_range("Slice length out of range.");
    }
    if (slice_length > 1 && step == 0) {
        throw std::invalid_argument("Slice step cannot be zero.");
    }
    if (start < 0 || static_cast<uint64_t>(start) >= num_qubits) {
        throw std::out_of_range("Slice start out of range.");
    }
    __int128 end_idx = static_cast<__int128>(start) +
                       static_cast<__int128>(step) * static_cast<__int128>(slice_length - 1);
    if (end_idx < 0 || end_idx >= static_cast<__int128>(num_qubits)) {
        throw std::out_of_range("Slice end out of range.");
    }
}

void copy_simd_bits_to_vec(
    const stim::simd_bits<W> &bits, size_t count, bool bit_packed, rust::Vec<uint8_t> &out) {
    out.clear();
    if (bit_packed) {
        size_t byte_len = (count + 7) / 8;
        out.reserve(byte_len);
        for (size_t byte_index = 0; byte_index < byte_len; ++byte_index) {
            uint8_t byte = 0;
            for (size_t bit = 0; bit < 8; ++bit) {
                size_t idx = (byte_index * 8) + bit;
                if (idx >= count) {
                    break;
                }
                if (bits[idx]) {
                    byte |= static_cast<uint8_t>(1u << bit);
                }
            }
            out.push_back(byte);
        }
    } else {
        out.reserve(count);
        for (size_t k = 0; k < count; ++k) {
            out.push_back(bits[k] ? 1 : 0);
        }
    }
}

}  // namespace

// ======================== GateData FFI ========================

uint8_t gates_gate_from_name(rust::Str name) {
    std::string_view sv(name.data(), name.size());
    const stim::Gate &g = stim::GATE_DATA.at(sv);
    if (g.id == stim::GateType::NOT_A_GATE) {
        throw std::out_of_range("Gate not found: '" + std::string(sv) + "'");
    }
    return static_cast<uint8_t>(g.id);
}

rust::Vec<GatesGateEntry> gates_all_gates() {
    rust::Vec<GatesGateEntry> out;
    for (const auto &g : stim::GATE_DATA.items) {
        if (g.id != stim::GateType::NOT_A_GATE) {
            out.push_back(GatesGateEntry{
                rust::String(g.name.data(), g.name.size()),
                static_cast<uint8_t>(g.id),
            });
        }
    }
    return out;
}

rust::String gates_gate_name(uint8_t gate_type) {
    const stim::Gate &self = checked_gate(gate_type);
    return rust::String(self.name.data(), self.name.size());
}

rust::Vec<rust::String> gates_gate_aliases(uint8_t gate_type) {
    const stim::Gate &self = checked_gate(gate_type);
    std::vector<std::string_view> aliases;
    for (const auto &h : stim::GATE_DATA.hashed_name_to_gate_type_table) {
        if (h.id == self.id) {
            aliases.push_back(h.expected_name);
        }
    }
    std::sort(aliases.begin(), aliases.end());
    rust::Vec<rust::String> out;
    out.reserve(aliases.size());
    for (auto a : aliases) {
        out.push_back(rust::String(a.data(), a.size()));
    }
    return out;
}

GatesGateFlags gates_gate_flags(uint8_t gate_type) {
    const stim::Gate &self = checked_gate(gate_type);
    return GatesGateFlags{
        static_cast<bool>(self.flags & stim::GATE_IS_NOISY),
        static_cast<bool>(self.flags & stim::GATE_IS_RESET),
        static_cast<bool>(self.flags & stim::GATE_IS_SINGLE_QUBIT_GATE),
        self.is_symmetric(),
        static_cast<bool>(self.flags & stim::GATE_TARGETS_PAIRS),
        static_cast<bool>(self.flags & stim::GATE_IS_UNITARY),
        static_cast<bool>(self.flags & stim::GATE_PRODUCES_RESULTS),
        static_cast<bool>(
            self.flags & (stim::GATE_CAN_TARGET_BITS | stim::GATE_ONLY_TARGETS_MEASUREMENT_RECORD)),
        static_cast<bool>(self.flags & stim::GATE_TARGETS_PAULI_STRING),
    };
}

GatesParensArgRange gates_gate_num_parens_arguments_range(uint8_t gate_type) {
    const stim::Gate &self = checked_gate(gate_type);
    if (self.arg_count == stim::ARG_COUNT_SYGIL_ZERO_OR_ONE) {
        return GatesParensArgRange{0, 2};
    }
    if (self.arg_count == stim::ARG_COUNT_SYGIL_ANY) {
        return GatesParensArgRange{0, 256};
    }
    return GatesParensArgRange{
        static_cast<size_t>(self.arg_count),
        static_cast<size_t>(self.arg_count) + 1,
    };
}

uint8_t gates_gate_inverse(uint8_t gate_type) {
    const stim::Gate &self = checked_gate(gate_type);
    if (self.flags & stim::GATE_IS_UNITARY) {
        return static_cast<uint8_t>(self.best_candidate_inverse_id);
    }
    return 0;
}

uint8_t gates_gate_generalized_inverse(uint8_t gate_type) {
    const stim::Gate &self = checked_gate(gate_type);
    return static_cast<uint8_t>(self.best_candidate_inverse_id);
}

uint8_t gates_gate_hadamard_conjugated(uint8_t gate_type, bool ignoring_sign) {
    const stim::Gate &self = checked_gate(gate_type);
    return static_cast<uint8_t>(self.hadamard_conjugated(ignoring_sign));
}

std::unique_ptr<TableauHandle> gates_gate_tableau(uint8_t gate_type) {
    const stim::Gate &self = checked_gate(gate_type);
    if (self.has_known_unitary_matrix()) {
        return std::make_unique<TableauHandle>(TableauHandle{self.tableau<W>()});
    }
    return nullptr;
}

GatesUnitaryMatrix gates_gate_unitary_matrix(uint8_t gate_type) {
    const stim::Gate &self = checked_gate(gate_type);
    GatesUnitaryMatrix out;
    if (!self.has_known_unitary_matrix()) {
        out.has_matrix = false;
        out.dim = 0;
        return out;
    }
    auto r = self.unitary();
    size_t n = r.size();
    out.has_matrix = true;
    out.dim = n;
    out.entries.reserve(n * n);
    for (size_t a = 0; a < n; a++) {
        for (size_t b = 0; b < n; b++) {
            out.entries.push_back(GatesComplex32{r[a][b].real(), r[a][b].imag()});
        }
    }
    return out;
}

#if defined(__GNUC__) && !defined(__clang__)
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wmissing-field-initializers"
#endif
std::unique_ptr<GatesFlowVecHandle> gates_gate_flows_create(uint8_t gate_type) {
    const stim::Gate &self = checked_gate(gate_type);
    return std::make_unique<GatesFlowVecHandle>(GatesFlowVecHandle{self.flows<W>()});
}
#if defined(__GNUC__) && !defined(__clang__)
#pragma GCC diagnostic pop
#endif

size_t gates_flow_vec_len(const GatesFlowVecHandle &vec) {
    return vec.flows.size();
}

std::unique_ptr<FlowHandle> gates_flow_vec_take(GatesFlowVecHandle &vec, size_t index) {
    if (index >= vec.flows.size()) {
        throw std::out_of_range("Flow index out of range.");
    }
    return std::make_unique<FlowHandle>(FlowHandle{std::move(vec.flows[index])});
}

// ======================== GateTarget FFI ========================

uint32_t gates_gate_target_from_str(rust::Str text) {
    if (text.empty()) {
        throw std::invalid_argument("Unrecognized empty gate target.");
    }
    std::string_view sv(text.data(), text.size());
    return stim::GateTarget::from_target_str(sv).data;
}

rust::String gates_gate_target_str(uint32_t raw) {
    return rust::String(stim::GateTarget{raw}.target_str());
}

rust::String gates_gate_target_repr(uint32_t raw) {
    return rust::String(stim::GateTarget{raw}.repr());
}

rust::Vec<uint32_t> gates_target_combined_paulis_from_pauli_string(
    const PauliStringHandle &ps, bool invert) {
    const stim::FlexPauliString &fps = ps.value;
    if (fps.imag) {
        std::stringstream ss;
        ss << "Imaginary sign: paulis=" << fps.str();
        throw std::invalid_argument(ss.str());
    }
    invert ^= fps.value.sign;
    std::vector<stim::GateTarget> result;
    for (size_t q = 0; q < fps.value.num_qubits; q++) {
        bool x = fps.value.xs[q];
        bool z = fps.value.zs[q];
        if (x | z) {
            if (q > stim::TARGET_VALUE_MASK) {
                throw std::invalid_argument(
                    "qubit target larger than " + std::to_string(stim::TARGET_VALUE_MASK));
            }
            result.push_back(stim::GateTarget::pauli_xz(static_cast<uint32_t>(q), x, z));
            result.push_back(stim::GateTarget::combiner());
        }
    }
    if (result.empty()) {
        std::stringstream ss;
        ss << "Identity pauli product: paulis=" << fps.str();
        throw std::invalid_argument(ss.str());
    }
    result.pop_back();
    if (invert) {
        result[0].data ^= stim::TARGET_INVERTED_BIT;
    }
    rust::Vec<uint32_t> out;
    out.reserve(result.size());
    for (const auto &t : result) {
        out.push_back(t.data);
    }
    return out;
}

// ======================== CliffordString FFI ========================

std::unique_ptr<CliffordStringHandle> gates_clifford_string_from_text(rust::Str text) {
    std::string_view sv(text.data(), text.size());
    sv = trim_sv(sv);
    if (sv.empty()) {
        return std::make_unique<CliffordStringHandle>(
            CliffordStringHandle{stim::CliffordString<W>(0)});
    }
    if (sv.back() == ',') {
        sv = sv.substr(0, sv.size() - 1);
    }
    size_t n = 1;
    for (char e : sv) {
        n += (e == ',');
    }
    stim::CliffordString<W> result(n);
    size_t start = 0;
    size_t out_index = 0;
    for (size_t end = 0; end <= sv.size(); end++) {
        if (end == sv.size() || sv[end] == ',') {
            std::string_view segment = trim_sv(sv.substr(start, end - start));
            auto [z_sign, x_sign, inv_x2x, x2z, z2x, inv_z2z] =
                stim::gate_to_bits(stim::GATE_DATA.at(segment).id);
            result.z_signs[out_index] = z_sign;
            result.x_signs[out_index] = x_sign;
            result.inv_x2x[out_index] = inv_x2x;
            result.x2z[out_index] = x2z;
            result.z2x[out_index] = z2x;
            result.inv_z2z[out_index] = inv_z2z;
            start = end + 1;
            out_index += 1;
        }
    }
    return std::make_unique<CliffordStringHandle>(CliffordStringHandle{std::move(result)});
}

std::unique_ptr<CliffordStringHandle> gates_clifford_string_from_pauli_string(
    const PauliStringHandle &ps) {
    const stim::FlexPauliString &other = ps.value;
    stim::CliffordString<W> result(other.value.num_qubits);
    result.z_signs = other.value.xs;
    result.x_signs = other.value.zs;
    return std::make_unique<CliffordStringHandle>(CliffordStringHandle{std::move(result)});
}

std::unique_ptr<CliffordStringHandle> gates_clifford_string_from_circuit(
    const CircuitHandle &circuit) {
    return std::make_unique<CliffordStringHandle>(
        CliffordStringHandle{stim::CliffordString<W>::from_circuit(circuit.circuit)});
}

std::unique_ptr<CliffordStringHandle> gates_clifford_string_from_gates(
    rust::Slice<const uint8_t> gate_types) {
    stim::CliffordString<W> result(gate_types.size());
    for (size_t k = 0; k < gate_types.size(); k++) {
        const stim::Gate &g = checked_gate(gate_types[k]);
        result.set_gate_at(k, g.id);
    }
    return std::make_unique<CliffordStringHandle>(CliffordStringHandle{std::move(result)});
}

std::unique_ptr<CliffordStringHandle> gates_clifford_string_random(
    size_t num_qubits, uint64_t seed, bool use_seed) {
    guard::check_clifford(num_qubits, "A CliffordString of this many qubits");
    auto rng = make_rng(seed, use_seed);
    return std::make_unique<CliffordStringHandle>(
        CliffordStringHandle{stim::CliffordString<W>::random(num_qubits, rng)});
}

std::unique_ptr<CliffordStringHandle> gates_clifford_string_all_cliffords() {
    stim::CliffordString<W> result(24);
    result.set_gate_at(0, stim::GateType::I);
    result.set_gate_at(4, stim::GateType::H_XY);
    result.set_gate_at(8, stim::GateType::H);
    result.set_gate_at(12, stim::GateType::H_YZ);
    result.set_gate_at(16, stim::GateType::C_XYZ);
    result.set_gate_at(20, stim::GateType::C_ZYX);
    for (size_t q = 0; q < 24; q++) {
        if (q % 4) {
            result.set_gate_at(q, result.gate_at(q - 1));
        }
    }
    stim::CliffordString<W> ixyz(24);
    for (size_t q = 0; q < 24; q += 4) {
        ixyz.set_gate_at(q + 0, stim::GateType::I);
        ixyz.set_gate_at(q + 1, stim::GateType::X);
        ixyz.set_gate_at(q + 2, stim::GateType::Y);
        ixyz.set_gate_at(q + 3, stim::GateType::Z);
    }
    result *= ixyz;
    return std::make_unique<CliffordStringHandle>(CliffordStringHandle{std::move(result)});
}

uint8_t gates_clifford_string_gate_at(const CliffordStringHandle &c, size_t index) {
    if (index >= c.value.num_qubits) {
        throw std::out_of_range("Index out of range for CliffordString.");
    }
    return static_cast<uint8_t>(c.value.gate_at(index));
}

void gates_clifford_string_set_gate_at(
    CliffordStringHandle &c, size_t index, uint8_t gate_type) {
    if (index >= c.value.num_qubits) {
        throw std::out_of_range("Index out of range for CliffordString.");
    }
    const stim::Gate &g = checked_gate(gate_type);
    c.value.set_gate_at(index, g.id);
}

std::unique_ptr<CliffordStringHandle> gates_clifford_string_slice(
    const CliffordStringHandle &c, int64_t start, int64_t step, size_t slice_length) {
    validate_slice_bounds(c.value.num_qubits, start, step, slice_length);
    return std::make_unique<CliffordStringHandle>(CliffordStringHandle{
        c.value.py_get_slice(start, step, static_cast<int64_t>(slice_length)),
    });
}

void gates_clifford_string_set_slice_gate(
    CliffordStringHandle &c, int64_t start, int64_t step, size_t slice_length, uint8_t gate_type) {
    validate_slice_bounds(c.value.num_qubits, start, step, slice_length);
    const stim::Gate &g = checked_gate(gate_type);
    if (slice_length == 0) {
        return;
    }
    auto bits = stim::gate_to_bits(g.id);
    for (size_t k = 0; k < slice_length; k++) {
        size_t target_k = static_cast<size_t>(
            static_cast<__int128>(start) + static_cast<__int128>(step) * static_cast<__int128>(k));
        c.value.z_signs[target_k] = bits[0];
        c.value.x_signs[target_k] = bits[1];
        c.value.inv_x2x[target_k] = bits[2];
        c.value.x2z[target_k] = bits[3];
        c.value.z2x[target_k] = bits[4];
        c.value.inv_z2z[target_k] = bits[5];
    }
}

void gates_clifford_string_set_slice_clifford(
    CliffordStringHandle &c,
    int64_t start,
    int64_t step,
    size_t slice_length,
    const CliffordStringHandle &other) {
    validate_slice_bounds(c.value.num_qubits, start, step, slice_length);
    if (other.value.num_qubits != slice_length) {
        std::stringstream ss;
        ss << "Length mismatch. The targeted slice covers " << slice_length
           << " values but the given CliffordString has " << other.value.num_qubits << " values.";
        throw std::invalid_argument(ss.str());
    }
    for (size_t k = 0; k < slice_length; k++) {
        size_t target_k = static_cast<size_t>(
            static_cast<__int128>(start) + static_cast<__int128>(step) * static_cast<__int128>(k));
        c.value.set_gate_at(target_k, other.value.gate_at(k));
    }
}

void gates_clifford_string_set_slice_pauli(
    CliffordStringHandle &c,
    int64_t start,
    int64_t step,
    size_t slice_length,
    const PauliStringHandle &ps) {
    validate_slice_bounds(c.value.num_qubits, start, step, slice_length);
    const stim::FlexPauliString &v = ps.value;
    if (v.value.num_qubits != slice_length) {
        std::stringstream ss;
        ss << "Length mismatch. The targeted slice covers " << slice_length
           << " values but the given PauliString has " << v.value.num_qubits << " values.";
        throw std::invalid_argument(ss.str());
    }
    for (size_t k = 0; k < slice_length; k++) {
        size_t target_k = static_cast<size_t>(
            static_cast<__int128>(start) + static_cast<__int128>(step) * static_cast<__int128>(k));
        c.value.inv_x2x[target_k] = false;
        c.value.x2z[target_k] = false;
        c.value.z2x[target_k] = false;
        c.value.inv_z2z[target_k] = false;
        c.value.x_signs[target_k] = v.value.zs[k];
        c.value.z_signs[target_k] = v.value.xs[k];
    }
}

uint8_t gates_single_qubit_tableau_to_gate_type(const TableauHandle &t) {
    if (t.value.num_qubits != 1) {
        throw std::invalid_argument(
            "Expected a single-qubit Tableau, got " + std::to_string(t.value.num_qubits) +
            " qubits.");
    }
    stim::GateType g = stim::single_qubit_tableau_to_gate_type(t.value);
    if (g == stim::GateType::NOT_A_GATE) {
        throw std::invalid_argument("Tableau does not represent a valid single-qubit Clifford.");
    }
    return static_cast<uint8_t>(g);
}

std::unique_ptr<CliffordStringHandle> gates_clifford_string_pow(
    const CliffordStringHandle &c, int64_t power) {
    auto copy = c.value;
    copy.ipow(power);
    return std::make_unique<CliffordStringHandle>(CliffordStringHandle{std::move(copy)});
}

void gates_clifford_string_ipow(CliffordStringHandle &c, int64_t power) {
    c.value.ipow(power);
}

std::unique_ptr<CliffordStringHandle> gates_clifford_string_add(
    const CliffordStringHandle &lhs, const CliffordStringHandle &rhs) {
    guard::check_clifford(
        guard::sat_add(lhs.value.num_qubits, rhs.value.num_qubits), "The concatenated CliffordString");
    return std::make_unique<CliffordStringHandle>(CliffordStringHandle{lhs.value + rhs.value});
}

void gates_clifford_string_iadd(CliffordStringHandle &lhs, const CliffordStringHandle &rhs) {
    guard::check_clifford(
        guard::sat_add(lhs.value.num_qubits, rhs.value.num_qubits), "The concatenated CliffordString");
    lhs.value += rhs.value;
}

std::unique_ptr<CliffordStringHandle> gates_clifford_string_mul(
    const CliffordStringHandle &lhs, const CliffordStringHandle &rhs) {
    return std::make_unique<CliffordStringHandle>(CliffordStringHandle{lhs.value * rhs.value});
}

void gates_clifford_string_imul(CliffordStringHandle &lhs, const CliffordStringHandle &rhs) {
    lhs.value *= rhs.value;
}

std::unique_ptr<CliffordStringHandle> gates_clifford_string_repeat(
    const CliffordStringHandle &c, size_t repetitions) {
    guard::check_clifford(guard::sat_mul(c.value.num_qubits, repetitions), "The repeated CliffordString");
    return std::make_unique<CliffordStringHandle>(CliffordStringHandle{c.value * repetitions});
}

void gates_clifford_string_irepeat(CliffordStringHandle &c, size_t repetitions) {
    guard::check_clifford(guard::sat_mul(c.value.num_qubits, repetitions), "The repeated CliffordString");
    c.value *= repetitions;
}

std::unique_ptr<PauliStringHandle> gates_clifford_string_x_outputs(
    const CliffordStringHandle &c, bool bit_packed_signs, rust::Vec<uint8_t> &signs_out) {
    auto ps = c.value.x_outputs();
    copy_simd_bits_to_vec(c.value.x_signs, c.value.num_qubits, bit_packed_signs, signs_out);
    return std::make_unique<PauliStringHandle>(
        PauliStringHandle{stim::FlexPauliString(std::move(ps))});
}

std::unique_ptr<PauliStringHandle> gates_clifford_string_y_outputs(
    const CliffordStringHandle &c, bool bit_packed_signs, rust::Vec<uint8_t> &signs_out) {
    stim::simd_bits<W> signs(c.value.num_qubits);
    auto ys = c.value.y_outputs_and_signs(signs);
    copy_simd_bits_to_vec(signs, c.value.num_qubits, bit_packed_signs, signs_out);
    return std::make_unique<PauliStringHandle>(
        PauliStringHandle{stim::FlexPauliString(std::move(ys))});
}

std::unique_ptr<PauliStringHandle> gates_clifford_string_z_outputs(
    const CliffordStringHandle &c, bool bit_packed_signs, rust::Vec<uint8_t> &signs_out) {
    auto ps = c.value.z_outputs();
    copy_simd_bits_to_vec(c.value.z_signs, c.value.num_qubits, bit_packed_signs, signs_out);
    return std::make_unique<PauliStringHandle>(
        PauliStringHandle{stim::FlexPauliString(std::move(ps))});
}

}  // namespace stimrs
