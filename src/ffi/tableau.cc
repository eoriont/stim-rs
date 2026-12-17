#include "stim_rs/tableau.h"

#include "stim-rs/src/ffi/base.rs.h"
#include "stim-rs/src/ffi/tableau.rs.h"

#include <complex>
#include <cstring>
#include <limits>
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

#include "stim/gates/gates.h"
#include "stim/simulators/tableau_simulator.h"
#include "stim/util_top/circuit_vs_amplitudes.h"
#include "stim/util_top/circuit_vs_tableau.h"
#include "stim/util_top/stabilizers_to_tableau.h"
#include "stim/util_top/stabilizers_vs_amplitudes.h"

#ifdef __clang__
#pragma clang diagnostic pop
#endif

namespace stimrs {

namespace {

void validate_scatter_targets(
    size_t tableau_qubits, size_t gate_qubits, rust::Slice<const size_t> targets, std::vector<size_t> &out) {
    if (targets.size() != gate_qubits) {
        throw std::invalid_argument("len(targets) != len(gate)");
    }
    std::vector<bool> used(tableau_qubits, false);
    out.clear();
    out.reserve(targets.size());
    for (size_t k : targets) {
        if (k >= tableau_qubits) {
            throw std::invalid_argument("target >= len(tableau)");
        }
        if (used[k]) {
            throw std::invalid_argument("target collision on qubit " + std::to_string(k));
        }
        used[k] = true;
        out.push_back(k);
    }
}

rust::Vec<uint8_t> pack_simd_table(const stim::simd_bit_table<W> &table, size_t n) {
    rust::Vec<uint8_t> out;
    size_t row_bytes = (n + 7) / 8;
    if (n == 0) {
        return out;
    }
    out.reserve(n * row_bytes);
    uint8_t last_mask = (n & 7) ? static_cast<uint8_t>((1u << (n & 7)) - 1u) : 0xFFu;
    for (size_t row = 0; row < n; ++row) {
        const auto r = table[row];
        for (size_t b = 0; b + 1 < row_bytes; ++b) {
            out.push_back(r.u8[b]);
        }
        out.push_back(static_cast<uint8_t>(r.u8[row_bytes - 1] & last_mask));
    }
    return out;
}

rust::Vec<uint8_t> pack_simd_bits(const stim::simd_bits<W> &bits, size_t n) {
    rust::Vec<uint8_t> out;
    size_t num_bytes = (n + 7) / 8;
    if (n == 0) {
        return out;
    }
    out.reserve(num_bytes);
    uint8_t last_mask = (n & 7) ? static_cast<uint8_t>((1u << (n & 7)) - 1u) : 0xFFu;
    for (size_t b = 0; b + 1 < num_bytes; ++b) {
        out.push_back(bits.u8[b]);
    }
    out.push_back(static_cast<uint8_t>(bits.u8[num_bytes - 1] & last_mask));
    return out;
}

void unpack_into_simd_table(
    rust::Slice<const uint8_t> src, size_t n, stim::simd_bit_table<W> &dst, const char *name) {
    size_t row_bytes = (n + 7) / 8;
    if (n > 0 && row_bytes > std::numeric_limits<size_t>::max() / n) {
        throw std::invalid_argument(std::string(name) + " dimensions overflow size_t");
    }
    if (src.size() != n * row_bytes) {
        std::stringstream ss;
        ss << name << " byte length was " << src.size() << " instead of " << (n * row_bytes) << ".";
        throw std::invalid_argument(ss.str());
    }
    if (n == 0) {
        return;
    }
    uint8_t last_mask = (n & 7) ? static_cast<uint8_t>((1u << (n & 7)) - 1u) : 0xFFu;
    for (size_t row = 0; row < n; ++row) {
        auto r = dst[row];
        const uint8_t *src_row = src.data() + row * row_bytes;
        std::memcpy(r.u8, src_row, row_bytes);
        r.u8[row_bytes - 1] &= last_mask;
    }
}

void unpack_into_simd_bits(
    rust::Slice<const uint8_t> src, size_t n, stim::simd_bits<W> &dst, const char *name) {
    size_t num_bytes = (n + 7) / 8;
    if (src.size() != num_bytes) {
        std::stringstream ss;
        ss << name << " byte length was " << src.size() << " instead of " << num_bytes << ".";
        throw std::invalid_argument(ss.str());
    }
    if (n == 0) {
        return;
    }
    uint8_t last_mask = (n & 7) ? static_cast<uint8_t>((1u << (n & 7)) - 1u) : 0xFFu;
    std::memcpy(dst.u8, src.data(), num_bytes);
    dst.u8[num_bytes - 1] &= last_mask;
}

}  // namespace

std::unique_ptr<TableauHandle> tableau_then(const TableauHandle &first, const TableauHandle &second) {
    if (first.value.num_qubits != second.value.num_qubits) {
        throw std::invalid_argument("len(self) != len(second)");
    }
    return std::make_unique<TableauHandle>(TableauHandle{first.value.then(second.value)});
}

std::unique_ptr<TableauHandle> tableau_mul(const TableauHandle &lhs, const TableauHandle &rhs) {
    if (lhs.value.num_qubits != rhs.value.num_qubits) {
        throw std::invalid_argument("len(lhs) != len(rhs)");
    }
    return std::make_unique<TableauHandle>(TableauHandle{rhs.value.then(lhs.value)});
}

std::unique_ptr<TableauHandle> tableau_add(const TableauHandle &lhs, const TableauHandle &rhs) {
    if (lhs.value.num_qubits > std::numeric_limits<size_t>::max() - rhs.value.num_qubits) {
        throw std::overflow_error("combined tableau qubit count exceeds size_t");
    }
    guard::check_tableau(lhs.value.num_qubits + rhs.value.num_qubits, "The combined Tableau");
    return std::make_unique<TableauHandle>(TableauHandle{lhs.value + rhs.value});
}

void tableau_add_assign(TableauHandle &lhs, const TableauHandle &rhs) {
    if (lhs.value.num_qubits > std::numeric_limits<size_t>::max() - rhs.value.num_qubits) {
        throw std::overflow_error("combined tableau qubit count exceeds size_t");
    }
    guard::check_tableau(lhs.value.num_qubits + rhs.value.num_qubits, "The combined Tableau");
    if (&lhs == &rhs) {
        stim::Tableau<W> copy = rhs.value;
        lhs.value += copy;
        return;
    }
    lhs.value += rhs.value;
}

std::unique_ptr<TableauHandle> tableau_pow(const TableauHandle &t, int64_t exponent) {
    if (exponent == std::numeric_limits<int64_t>::min()) {
        // Avoid signed overflow UB inside stim::Tableau::raised_to when negating INT64_MIN.
        stim::Tableau<W> inv = t.value.inverse(false);
        stim::Tableau<W> res = inv.raised_to(std::numeric_limits<int64_t>::max()).then(inv);
        return std::make_unique<TableauHandle>(TableauHandle{std::move(res)});
    }
    return std::make_unique<TableauHandle>(TableauHandle{t.value.raised_to(exponent)});
}

std::unique_ptr<TableauHandle> tableau_inverse(const TableauHandle &t, bool unsigned_only) {
    return std::make_unique<TableauHandle>(TableauHandle{t.value.inverse(unsigned_only)});
}

std::unique_ptr<PauliStringHandle> tableau_call(const TableauHandle &t, const PauliStringHandle &pauli_string) {
    stim::FlexPauliString result{t.value(pauli_string.value.value)};
    if (pauli_string.value.imag) {
        result *= std::complex<float>(0.0f, 1.0f);
    }
    return std::make_unique<PauliStringHandle>(PauliStringHandle{std::move(result)});
}

void tableau_append(TableauHandle &t, const TableauHandle &gate, rust::Slice<const size_t> targets) {
    std::vector<size_t> vec_targets;
    validate_scatter_targets(t.value.num_qubits, gate.value.num_qubits, targets, vec_targets);
    t.value.inplace_scatter_append(gate.value, vec_targets);
}

void tableau_prepend(TableauHandle &t, const TableauHandle &gate, rust::Slice<const size_t> targets) {
    std::vector<size_t> vec_targets;
    validate_scatter_targets(t.value.num_qubits, gate.value.num_qubits, targets, vec_targets);
    t.value.inplace_scatter_prepend(gate.value, vec_targets);
}

std::unique_ptr<TableauHandle> tableau_random(size_t num_qubits, uint64_t seed, bool use_seed) {
    guard::check_tableau(num_qubits, "A Tableau of this many qubits");
    auto rng = make_rng(seed, use_seed);
    return std::make_unique<TableauHandle>(TableauHandle{stim::Tableau<W>::random(num_qubits, rng)});
}

std::unique_ptr<TableauHandle> tableau_from_named_gate(rust::Str name) {
    std::string_view sv(name.data(), name.size());
    const stim::Gate &gate = stim::GATE_DATA.at(sv);
    if (!(gate.flags & stim::GATE_IS_UNITARY)) {
        throw std::out_of_range("Recognized name, but not unitary: " + std::string(sv));
    }
    return std::make_unique<TableauHandle>(TableauHandle{gate.tableau<W>()});
}

std::unique_ptr<TableauHandle> tableau_from_circuit(
    const CircuitHandle &circuit, bool ignore_noise, bool ignore_measurement, bool ignore_reset) {
    guard::check_tableau(circuit.circuit.count_qubits(), "A Tableau of this many qubits");
    return std::make_unique<TableauHandle>(
        TableauHandle{stim::circuit_to_tableau<W>(circuit.circuit, ignore_noise, ignore_measurement, ignore_reset)});
}

std::unique_ptr<CircuitHandle> tableau_to_circuit(const TableauHandle &t, rust::Str method) {
    std::string_view sv(method.data(), method.size());
    return std::make_unique<CircuitHandle>(stim::tableau_to_circuit(t.value, sv));
}

std::unique_ptr<PauliStringHandle> tableau_to_pauli_string(const TableauHandle &t) {
    return std::make_unique<PauliStringHandle>(PauliStringHandle{stim::FlexPauliString(t.value.to_pauli_string())});
}

std::unique_ptr<PauliStringHandle> tableau_x_output(const TableauHandle &t, size_t target) {
    if (target >= t.value.num_qubits) {
        throw std::invalid_argument("target >= len(tableau)");
    }
    return std::make_unique<PauliStringHandle>(PauliStringHandle{stim::FlexPauliString(t.value.xs[target])});
}

std::unique_ptr<PauliStringHandle> tableau_y_output(const TableauHandle &t, size_t target) {
    if (target >= t.value.num_qubits) {
        throw std::invalid_argument("target >= len(tableau)");
    }
    return std::make_unique<PauliStringHandle>(PauliStringHandle{stim::FlexPauliString(t.value.y_output(target))});
}

std::unique_ptr<PauliStringHandle> tableau_z_output(const TableauHandle &t, size_t target) {
    if (target >= t.value.num_qubits) {
        throw std::invalid_argument("target >= len(tableau)");
    }
    return std::make_unique<PauliStringHandle>(PauliStringHandle{stim::FlexPauliString(t.value.zs[target])});
}

int8_t tableau_x_sign(const TableauHandle &t, size_t target) {
    if (target >= t.value.num_qubits) {
        throw std::invalid_argument("not 0 <= target < len(tableau)");
    }
    return t.value.xs.signs[target] ? -1 : +1;
}

int8_t tableau_y_sign(const TableauHandle &t, size_t target) {
    if (target >= t.value.num_qubits) {
        throw std::invalid_argument("not 0 <= target < len(tableau)");
    }
    return t.value.y_output(target).sign ? -1 : +1;
}

int8_t tableau_z_sign(const TableauHandle &t, size_t target) {
    if (target >= t.value.num_qubits) {
        throw std::invalid_argument("not 0 <= target < len(tableau)");
    }
    return t.value.zs.signs[target] ? -1 : +1;
}

uint8_t tableau_x_output_pauli(const TableauHandle &t, size_t input_index, size_t output_index) {
    return t.value.x_output_pauli_xyz(input_index, output_index);
}

uint8_t tableau_y_output_pauli(const TableauHandle &t, size_t input_index, size_t output_index) {
    return t.value.y_output_pauli_xyz(input_index, output_index);
}

uint8_t tableau_z_output_pauli(const TableauHandle &t, size_t input_index, size_t output_index) {
    return t.value.z_output_pauli_xyz(input_index, output_index);
}

uint8_t tableau_inverse_x_output_pauli(const TableauHandle &t, size_t input_index, size_t output_index) {
    return t.value.inverse_x_output_pauli_xyz(input_index, output_index);
}

uint8_t tableau_inverse_y_output_pauli(const TableauHandle &t, size_t input_index, size_t output_index) {
    return t.value.inverse_y_output_pauli_xyz(input_index, output_index);
}

uint8_t tableau_inverse_z_output_pauli(const TableauHandle &t, size_t input_index, size_t output_index) {
    return t.value.inverse_z_output_pauli_xyz(input_index, output_index);
}

std::unique_ptr<PauliStringHandle> tableau_inverse_x_output(
    const TableauHandle &t, size_t input_index, bool unsigned_only) {
    return std::make_unique<PauliStringHandle>(
        PauliStringHandle{stim::FlexPauliString(t.value.inverse_x_output(input_index, unsigned_only))});
}

std::unique_ptr<PauliStringHandle> tableau_inverse_y_output(
    const TableauHandle &t, size_t input_index, bool unsigned_only) {
    return std::make_unique<PauliStringHandle>(
        PauliStringHandle{stim::FlexPauliString(t.value.inverse_y_output(input_index, unsigned_only))});
}

std::unique_ptr<PauliStringHandle> tableau_inverse_z_output(
    const TableauHandle &t, size_t input_index, bool unsigned_only) {
    return std::make_unique<PauliStringHandle>(
        PauliStringHandle{stim::FlexPauliString(t.value.inverse_z_output(input_index, unsigned_only))});
}

std::unique_ptr<TableauPauliListHandle> tableau_pauli_list_new() {
    return std::make_unique<TableauPauliListHandle>();
}

void tableau_pauli_list_push(TableauPauliListHandle &list, const PauliStringHandle &p) {
    list.items.push_back(p.value);
}

size_t tableau_pauli_list_len(const TableauPauliListHandle &list) {
    return list.items.size();
}

std::unique_ptr<PauliStringHandle> tableau_pauli_list_get(const TableauPauliListHandle &list, size_t index) {
    if (index >= list.items.size()) {
        throw std::out_of_range("index out of range");
    }
    return std::make_unique<PauliStringHandle>(PauliStringHandle{list.items[index]});
}

std::unique_ptr<TableauHandle> tableau_from_conjugated_generators(
    const TableauPauliListHandle &xs, const TableauPauliListHandle &zs) {
    size_t n = xs.items.size();
    if (n != zs.items.size()) {
        throw std::invalid_argument("len(xs) != len(zs)");
    }
    for (const auto &p : xs.items) {
        if (p.imag) {
            throw std::invalid_argument("Conjugated generator can't have imaginary sign.");
        }
        if (p.value.num_qubits != n) {
            throw std::invalid_argument("not all(len(p) == len(xs) for p in xs)");
        }
    }
    for (const auto &p : zs.items) {
        if (p.imag) {
            throw std::invalid_argument("Conjugated generator can't have imaginary sign.");
        }
        if (p.value.num_qubits != n) {
            throw std::invalid_argument("not all(len(p) == len(zs) for p in zs)");
        }
    }
    stim::Tableau<W> result(n);
    for (size_t q = 0; q < n; q++) {
        result.xs[q] = xs.items[q].value;
        result.zs[q] = zs.items[q].value;
    }
    if (!result.satisfies_invariants()) {
        throw std::invalid_argument(
            "The given generator outputs don't describe a valid Clifford operation.\n"
            "They don't preserve commutativity.\n"
            "Everything must commute, except for X_k anticommuting with Z_k for each k.");
    }
    return std::make_unique<TableauHandle>(TableauHandle{std::move(result)});
}

std::unique_ptr<TableauHandle> tableau_from_stabilizers(
    const TableauPauliListHandle &stabilizers, bool allow_redundant, bool allow_underconstrained) {
    size_t max_len = 0;
    for (const auto &p : stabilizers.items) {
        max_len = std::max(max_len, p.value.num_qubits);
    }
    guard::check_tableau(max_len, "A Tableau of this many qubits");
    guard::check_table(stabilizers.items.size(), max_len, "The stabilizer table");
    std::vector<stim::PauliString<W>> converted;
    converted.reserve(stabilizers.items.size());
    for (const auto &p : stabilizers.items) {
        if (p.imag) {
            throw std::invalid_argument("Stabilizers can't have imaginary sign.");
        }
        converted.push_back(p.value);
    }
    return std::make_unique<TableauHandle>(TableauHandle{
        stim::stabilizers_to_tableau<W>(converted, allow_redundant, allow_underconstrained, false)});
}

std::unique_ptr<TableauPauliListHandle> tableau_to_stabilizers(const TableauHandle &t, bool canonicalize) {
    auto stabilizers = t.value.stabilizers(canonicalize);
    auto out = std::make_unique<TableauPauliListHandle>();
    out->items.reserve(stabilizers.size());
    for (auto &s : stabilizers) {
        out->items.emplace_back(std::move(s), false);
    }
    return out;
}

rust::Vec<TableauComplexF32> tableau_to_unitary_matrix(const TableauHandle &t, bool little_endian) {
    if (t.value.num_qubits == 0) {
        rust::Vec<TableauComplexF32> out;
        out.push_back(TableauComplexF32{1.0f, 0.0f});
        return out;
    }
    if (t.value.num_qubits >= 31) {
        throw std::invalid_argument("Tableau has too many qubits to convert to a unitary matrix.");
    }
    // Two copies (Stim's std::vector, then the rust::Vec) of 4^n complex floats.
    guard::check_bytes(
        guard::sat_mul(uint64_t{1} << (2 * t.value.num_qubits), 2 * sizeof(TableauComplexF32)),
        "A unitary matrix of this many qubits");
    auto data = t.value.to_flat_unitary_matrix(little_endian);
    rust::Vec<TableauComplexF32> out;
    out.reserve(data.size());
    for (const auto &c : data) {
        out.push_back(TableauComplexF32{c.real(), c.imag()});
    }
    return out;
}

std::unique_ptr<TableauHandle> tableau_from_unitary_matrix(
    rust::Slice<const size_t> row_lengths, rust::Slice<const TableauComplexF32> entries, bool little_endian) {
    std::vector<std::vector<std::complex<float>>> matrix;
    matrix.reserve(row_lengths.size());
    size_t offset = 0;
    for (size_t row_len : row_lengths) {
        if (row_len > entries.size() - offset) {
            throw std::invalid_argument("row_lengths sum exceeds entries length");
        }
        std::vector<std::complex<float>> row;
        row.reserve(row_len);
        for (size_t c = 0; c < row_len; ++c) {
            const auto &e = entries[offset + c];
            row.emplace_back(e.re, e.im);
        }
        offset += row_len;
        matrix.push_back(std::move(row));
    }
    if (offset != entries.size()) {
        throw std::invalid_argument("row_lengths sum does not match entries length");
    }
    return std::make_unique<TableauHandle>(TableauHandle{stim::unitary_to_tableau<W>(matrix, little_endian)});
}

rust::Vec<TableauComplexF32> tableau_to_state_vector(const TableauHandle &t, bool little_endian) {
    if (t.value.num_qubits >= sizeof(size_t) * 8 - 1) {
        throw std::invalid_argument("Tableau has too many qubits to convert to a state vector.");
    }
    guard::check_bytes(
        guard::sat_mul(uint64_t{1} << t.value.num_qubits, 2 * sizeof(TableauComplexF32)),
        "A state vector of this many qubits");
    stim::TableauSimulator<W> sim(std::mt19937_64{0}, t.value.num_qubits);
    sim.inv_state = t.value.inverse(false);
    auto complex_vec = sim.to_state_vector(little_endian);
    rust::Vec<TableauComplexF32> out;
    out.reserve(complex_vec.size());
    for (const auto &c : complex_vec) {
        out.push_back(TableauComplexF32{c.real(), c.imag()});
    }
    return out;
}

std::unique_ptr<TableauHandle> tableau_from_state_vector(
    rust::Slice<const TableauComplexF32> entries, bool little_endian) {
    std::vector<std::complex<float>> v;
    v.reserve(entries.size());
    for (const auto &e : entries) {
        v.emplace_back(e.re, e.im);
    }
    return std::make_unique<TableauHandle>(TableauHandle{stim::circuit_to_tableau<W>(
        stim::stabilizer_state_vector_to_circuit(v, little_endian), false, false, false)});
}

TableauNumpyRaw tableau_to_numpy(const TableauHandle &t) {
    size_t n = t.value.num_qubits;
    TableauNumpyRaw raw;
    raw.num_qubits = n;
    raw.x2x = pack_simd_table(t.value.xs.xt, n);
    raw.x2z = pack_simd_table(t.value.xs.zt, n);
    raw.z2x = pack_simd_table(t.value.zs.xt, n);
    raw.z2z = pack_simd_table(t.value.zs.zt, n);
    raw.x_signs = pack_simd_bits(t.value.xs.signs, n);
    raw.z_signs = pack_simd_bits(t.value.zs.signs, n);
    return raw;
}

std::unique_ptr<TableauHandle> tableau_from_numpy(
    size_t num_qubits,
    rust::Slice<const uint8_t> x2x,
    rust::Slice<const uint8_t> x2z,
    rust::Slice<const uint8_t> z2x,
    rust::Slice<const uint8_t> z2z,
    rust::Slice<const uint8_t> x_signs,
    bool has_x_signs,
    rust::Slice<const uint8_t> z_signs,
    bool has_z_signs) {
    guard::check_tableau(num_qubits, "A Tableau of this many qubits");
    stim::Tableau<W> result(num_qubits);
    unpack_into_simd_table(x2x, num_qubits, result.xs.xt, "x2x");
    unpack_into_simd_table(x2z, num_qubits, result.xs.zt, "x2z");
    unpack_into_simd_table(z2x, num_qubits, result.zs.xt, "z2x");
    unpack_into_simd_table(z2z, num_qubits, result.zs.zt, "z2z");
    if (has_x_signs) {
        unpack_into_simd_bits(x_signs, num_qubits, result.xs.signs, "x_signs");
    }
    if (has_z_signs) {
        unpack_into_simd_bits(z_signs, num_qubits, result.zs.signs, "z_signs");
    }
    if (!result.satisfies_invariants()) {
        throw std::invalid_argument(
            "The given tableau data don't describe a valid Clifford operation.\n"
            "It doesn't preserve commutativity.\n"
            "All generator outputs must commute, except for the output of X_k anticommuting with the output of "
            "Z_k for each k.");
    }
    return std::make_unique<TableauHandle>(TableauHandle{std::move(result)});
}

std::unique_ptr<TableauIteratorHandle> tableau_iter_all(size_t num_qubits, bool unsigned_only) {
    // Upstream's CommutingPauliStringIterator computes `1 << num_qubits` on an int (undefined
    // behaviour from 31 qubits up) and only ever looks at the first 64 qubits.
    if (num_qubits > 30) {
        throw std::invalid_argument("Tableau.iter_all only supports up to 30 qubits.");
    }
    return std::make_unique<TableauIteratorHandle>(
        TableauIteratorHandle{stim::TableauIterator<W>(num_qubits, !unsigned_only)});
}

std::unique_ptr<TableauIteratorHandle> tableau_iter_clone(const TableauIteratorHandle &iter) {
    return std::make_unique<TableauIteratorHandle>(TableauIteratorHandle{iter.value});
}

std::unique_ptr<TableauHandle> tableau_iter_next(TableauIteratorHandle &iter) {
    if (!iter.value.iter_next()) {
        return nullptr;
    }
    return std::make_unique<TableauHandle>(TableauHandle{iter.value.result});
}

}  // namespace stimrs
