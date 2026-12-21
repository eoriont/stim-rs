#include "stim_rs/pauli.h"

#include "stim-rs/src/ffi/base.rs.h"
#include "stim-rs/src/ffi/pauli.rs.h"

#include <bit>
#include <cmath>
#include <complex>
#include <cstring>
#include <limits>
#include <sstream>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

#ifdef __clang__
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-copy-with-user-provided-copy"
#pragma clang diagnostic ignored "-Wunused-parameter"
#endif

#include "stim/util_top/has_flow.h"

#ifdef __clang__
#pragma clang diagnostic pop
#endif

namespace stimrs {

namespace {

bool parse_endian(rust::Str endian) {
    std::string_view sv(endian.data(), endian.size());
    if (sv == "little") {
        return true;
    }
    if (sv == "big") {
        return false;
    }
    throw std::invalid_argument("endian not in ['little', 'big']");
}

void check_add_overflow(size_t a, size_t b) {
    if (a > std::numeric_limits<size_t>::max() - b) {
        throw std::overflow_error("PauliString length overflow");
    }
}

void check_mul_overflow(size_t a, size_t b) {
    if (a != 0 && b > std::numeric_limits<size_t>::max() / a) {
        throw std::overflow_error("PauliString length overflow");
    }
}

}  // namespace

std::unique_ptr<PauliStringHandle> pauli_from_paulis(rust::Slice<const uint8_t> paulis) {
    stim::FlexPauliString result(paulis.size());
    for (size_t k = 0; k < paulis.size(); k++) {
        uint8_t p = paulis[k];
        if (p > 3) {
            throw std::invalid_argument(
                "Invalid pauli value " + std::to_string(p) + ". Expected 0 (I), 1 (X), 2 (Y), or 3 (Z).");
        }
        p ^= p >> 1;
        result.value.xs[k] = (p & 1) != 0;
        result.value.zs[k] = (p & 2) != 0;
    }
    return std::make_unique<PauliStringHandle>(PauliStringHandle{std::move(result)});
}

std::unique_ptr<PauliStringHandle> pauli_random(
    size_t num_qubits, bool allow_imaginary, uint64_t seed, bool use_seed) {
    guard::check_pauli(num_qubits, "A PauliString of this many qubits");
    auto rng = make_rng(seed, use_seed);
    auto ps = stim::PauliString<W>::random(num_qubits, rng);
    bool imag = allow_imaginary ? ((rng() & 1) != 0) : false;
    return std::make_unique<PauliStringHandle>(PauliStringHandle{stim::FlexPauliString(std::move(ps), imag)});
}

PauliSignBits pauli_sign(const PauliStringHandle &p) {
    return PauliSignBits{p.value.value.sign, p.value.imag};
}

void pauli_set_sign(PauliStringHandle &p, bool negative, bool imag) {
    p.value.value.sign = negative;
    p.value.imag = imag;
}

size_t pauli_weight(const PauliStringHandle &p) {
    return p.value.value.ref().weight();
}

uint8_t pauli_get_item(const PauliStringHandle &p, int64_t index) {
    return p.value.value.py_get_item(index);
}

void pauli_set_item(PauliStringHandle &p, int64_t index, uint8_t pauli) {
    if (pauli > 3) {
        throw std::out_of_range("Expected new_pauli in [0, 1, 2, 3, '_', 'I', 'X', 'Y', 'Z']");
    }
    int64_t n = static_cast<int64_t>(p.value.value.num_qubits);
    if (index < 0) {
        if (index < -n) {
            throw std::out_of_range("index");
        }
        index += n;
    }
    if (index < 0 || static_cast<size_t>(index) >= p.value.value.num_qubits) {
        throw std::out_of_range("index");
    }
    size_t u = static_cast<size_t>(index);
    uint8_t z = (pauli >> 1) & 1;
    uint8_t x = (pauli & 1) ^ z;
    p.value.value.xs[u] = x != 0;
    p.value.value.zs[u] = z != 0;
}

std::unique_ptr<PauliStringHandle> pauli_get_slice(
    const PauliStringHandle &p, int64_t start, int64_t step, size_t slice_length) {
    if (slice_length == 0) {
        return std::make_unique<PauliStringHandle>(PauliStringHandle{stim::FlexPauliString(0)});
    }
    size_t n = p.value.value.num_qubits;
    if (start < 0 || static_cast<size_t>(start) >= n) {
        throw std::out_of_range("slice start out of range");
    }
    if (slice_length > 1) {
        __int128 last = static_cast<__int128>(start) + static_cast<__int128>(slice_length - 1) * static_cast<__int128>(step);
        if (last < 0 || last >= static_cast<__int128>(n)) {
            throw std::out_of_range("slice end out of range");
        }
    }
    if (n <= static_cast<size_t>(std::numeric_limits<int>::max())) {
        return std::make_unique<PauliStringHandle>(PauliStringHandle{
            stim::FlexPauliString(p.value.value.py_get_slice(start, step, static_cast<int64_t>(slice_length)))});
    }
    stim::FlexPauliString result(slice_length);
    for (size_t i = 0; i < slice_length; i++) {
        size_t j = static_cast<size_t>(start + static_cast<int64_t>(i) * step);
        result.value.xs[i] = p.value.value.xs[j];
        result.value.zs[i] = p.value.value.zs[j];
    }
    return std::make_unique<PauliStringHandle>(PauliStringHandle{std::move(result)});
}

rust::Vec<uint64_t> pauli_indices(const PauliStringHandle &p, rust::Str included_paulis) {
    std::string_view include(included_paulis.data(), included_paulis.size());
    bool keep_i = false;
    bool keep_x = false;
    bool keep_y = false;
    bool keep_z = false;
    for (char c : include) {
        switch (c) {
            case '_':
            case 'I':
                keep_i = true;
                break;
            case 'x':
            case 'X':
                keep_x = true;
                break;
            case 'y':
            case 'Y':
                keep_y = true;
                break;
            case 'z':
            case 'Z':
                keep_z = true;
                break;
            default:
                throw std::invalid_argument("Invalid character in include string: " + std::string(1, c));
        }
    }
    rust::Vec<uint64_t> result;
    size_t n64 = p.value.value.xs.num_u64_padded();
    for (size_t k = 0; k < n64; k++) {
        uint64_t x = p.value.value.xs.u64[k];
        uint64_t z = p.value.value.zs.u64[k];
        uint64_t u = 0;
        if (keep_i) {
            u |= ~x & ~z;
        }
        if (keep_x) {
            u |= x & ~z;
        }
        if (keep_y) {
            u |= x & z;
        }
        if (keep_z) {
            u |= ~x & z;
        }
        while (u) {
            uint8_t v = std::countr_zero(u);
            uint64_t q = static_cast<uint64_t>(k) * 64 + v;
            if (q >= p.value.value.num_qubits) {
                return result;
            }
            result.push_back(q);
            u &= u - 1;
        }
    }
    return result;
}

bool pauli_commutes(const PauliStringHandle &a, const PauliStringHandle &b) {
    return a.value.value.ref().commutes(b.value.value.ref());
}

std::unique_ptr<PauliStringHandle> pauli_add(const PauliStringHandle &lhs, const PauliStringHandle &rhs) {
    check_add_overflow(lhs.value.value.num_qubits, rhs.value.value.num_qubits);
    guard::check_pauli(lhs.value.value.num_qubits + rhs.value.value.num_qubits, "The concatenated PauliString");
    return std::make_unique<PauliStringHandle>(PauliStringHandle{lhs.value + rhs.value});
}

void pauli_iadd(PauliStringHandle &lhs, const PauliStringHandle &rhs) {
    check_add_overflow(lhs.value.value.num_qubits, rhs.value.value.num_qubits);
    guard::check_pauli(lhs.value.value.num_qubits + rhs.value.value.num_qubits, "The concatenated PauliString");
    lhs.value += rhs.value;
}

std::unique_ptr<PauliStringHandle> pauli_mul(const PauliStringHandle &lhs, const PauliStringHandle &rhs) {
    return std::make_unique<PauliStringHandle>(PauliStringHandle{lhs.value * rhs.value});
}

void pauli_imul(PauliStringHandle &lhs, const PauliStringHandle &rhs) {
    lhs.value *= rhs.value;
}

std::unique_ptr<PauliStringHandle> pauli_mul_phase(const PauliStringHandle &lhs, float re, float im) {
    return std::make_unique<PauliStringHandle>(PauliStringHandle{lhs.value * std::complex<float>{re, im}});
}

void pauli_imul_phase(PauliStringHandle &lhs, float re, float im) {
    lhs.value *= std::complex<float>{re, im};
}

std::unique_ptr<PauliStringHandle> pauli_div_phase(const PauliStringHandle &lhs, float re, float im) {
    return std::make_unique<PauliStringHandle>(PauliStringHandle{lhs.value / std::complex<float>{re, im}});
}

void pauli_idiv_phase(PauliStringHandle &lhs, float re, float im) {
    lhs.value /= std::complex<float>{re, im};
}

std::unique_ptr<PauliStringHandle> pauli_mul_repeat(const PauliStringHandle &lhs, size_t power) {
    check_mul_overflow(lhs.value.value.num_qubits, power);
    guard::check_pauli(lhs.value.value.num_qubits * power, "The repeated PauliString");
    return std::make_unique<PauliStringHandle>(PauliStringHandle{lhs.value * power});
}

void pauli_imul_repeat(PauliStringHandle &lhs, size_t power) {
    check_mul_overflow(lhs.value.value.num_qubits, power);
    guard::check_pauli(lhs.value.value.num_qubits * power, "The repeated PauliString");
    lhs.value *= power;
}

std::unique_ptr<PauliStringHandle> pauli_neg(const PauliStringHandle &p) {
    stim::FlexPauliString result = p.value;
    result.value.sign ^= true;
    return std::make_unique<PauliStringHandle>(PauliStringHandle{std::move(result)});
}

std::unique_ptr<TableauHandle> pauli_to_tableau(const PauliStringHandle &p) {
    guard::check_tableau(p.value.value.num_qubits, "A Tableau of this many qubits");
    return std::make_unique<TableauHandle>(
        TableauHandle{stim::Tableau<W>::from_pauli_string(p.value.value)});
}

PauliNumpyBits pauli_to_numpy(const PauliStringHandle &p, bool bit_packed) {
    PauliNumpyBits out;
    size_t n = p.value.value.num_qubits;
    if (bit_packed) {
        size_t num_bytes = (n + 7) / 8;
        out.xs.reserve(num_bytes);
        out.zs.reserve(num_bytes);
        for (size_t k = 0; k < num_bytes; k++) {
            out.xs.push_back(p.value.value.xs.u8[k]);
            out.zs.push_back(p.value.value.zs.u8[k]);
        }
        if ((n & 7) != 0 && num_bytes > 0) {
            uint8_t mask = static_cast<uint8_t>((1u << (n & 7)) - 1u);
            out.xs[num_bytes - 1] &= mask;
            out.zs[num_bytes - 1] &= mask;
        }
    } else {
        out.xs.reserve(n);
        out.zs.reserve(n);
        for (size_t k = 0; k < n; k++) {
            out.xs.push_back(p.value.value.xs[k] ? 1 : 0);
            out.zs.push_back(p.value.value.zs[k] ? 1 : 0);
        }
    }
    return out;
}

std::unique_ptr<PauliStringHandle> pauli_from_numpy_bool(
    rust::Slice<const uint8_t> xs, rust::Slice<const uint8_t> zs, bool negative, bool imag) {
    if (xs.size() != zs.size()) {
        throw std::invalid_argument("Inconsistent array shapes.");
    }
    size_t n = xs.size();
    stim::FlexPauliString result(n);
    for (size_t k = 0; k < n; k++) {
        result.value.xs[k] = xs[k] != 0;
        result.value.zs[k] = zs[k] != 0;
    }
    result.value.sign = negative;
    result.imag = imag;
    return std::make_unique<PauliStringHandle>(PauliStringHandle{std::move(result)});
}

std::unique_ptr<PauliStringHandle> pauli_from_numpy_packed(
    rust::Slice<const uint8_t> xs, rust::Slice<const uint8_t> zs, size_t num_qubits, bool negative, bool imag) {
    auto check_packed = [num_qubits](size_t byte_len) {
        size_t max_n = byte_len * 8;
        size_t min_n = max_n == 0 ? 0 : max_n - 7;
        if (byte_len > std::numeric_limits<size_t>::max() / 8 || num_qubits < min_n || num_qubits > max_n) {
            std::stringstream ss;
            ss << "Packed array has shape=" << byte_len << " (meaning it has between " << min_n << " and " << max_n
               << " bits) but num_qubits=" << num_qubits << " is outside that range.";
            throw std::invalid_argument(ss.str());
        }
    };
    check_packed(xs.size());
    check_packed(zs.size());
    if (xs.size() != zs.size()) {
        throw std::invalid_argument("Inconsistent array shapes.");
    }

    stim::FlexPauliString result(num_qubits);
    size_t num_bytes = (num_qubits + 7) / 8;
    for (size_t k = 0; k < num_bytes; k++) {
        result.value.xs.u8[k] = xs[k];
        result.value.zs.u8[k] = zs[k];
    }
    // Clear any unused trailing bits in the last byte.
    for (size_t k = num_qubits; k < num_bytes * 8; k++) {
        result.value.xs[k] = false;
        result.value.zs[k] = false;
    }
    result.value.sign = negative;
    result.imag = imag;
    return std::make_unique<PauliStringHandle>(PauliStringHandle{std::move(result)});
}

rust::Vec<PauliComplexF32> pauli_to_unitary_matrix(const PauliStringHandle &p, rust::Str endian) {
    bool little_endian = parse_endian(endian);
    size_t q = p.value.value.num_qubits;
    if (q >= 32) {
        throw std::invalid_argument("Too many qubits.");
    }
    size_t n = size_t{1} << q;
    check_mul_overflow(n, n);
    size_t total = n * n;
    guard::check_bytes(guard::sat_mul(total, sizeof(PauliComplexF32)), "A unitary matrix of this many qubits");

    rust::Vec<PauliComplexF32> buffer;
    buffer.reserve(total);
    for (size_t i = 0; i < total; i++) {
        buffer.push_back(PauliComplexF32{0.0f, 0.0f});
    }

    uint64_t x = 0;
    uint64_t z = 0;
    for (size_t k = 0; k < q; k++) {
        x <<= 1;
        z <<= 1;
        if (little_endian) {
            x |= p.value.value.xs[q - k - 1];
            z |= p.value.value.zs[q - k - 1];
        } else {
            x |= p.value.value.xs[k];
            z |= p.value.value.zs[k];
        }
    }
    uint8_t start_phase = 0;
    start_phase += static_cast<uint8_t>(std::popcount(x & z));
    if (p.value.imag) {
        start_phase += 1;
    }
    if (p.value.value.sign) {
        start_phase += 2;
    }
    for (size_t col = 0; col < n; col++) {
        size_t row = col ^ x;
        uint8_t phase = start_phase;
        if (std::popcount(static_cast<uint64_t>(col) & z) & 1) {
            phase += 2;
        }
        std::complex<float> v{1.0f, 0.0f};
        if (phase & 2) {
            v *= -1.0f;
        }
        if (phase & 1) {
            v *= std::complex<float>{0.0f, 1.0f};
        }
        buffer[row * n + col] = PauliComplexF32{v.real(), v.imag()};
    }
    return buffer;
}

std::unique_ptr<PauliStringHandle> pauli_from_unitary_matrix(
    rust::Slice<const PauliComplexF32> data,
    rust::Slice<const size_t> row_lengths,
    rust::Str endian,
    bool ignore_sign) {
    bool little_endian = parse_endian(endian);

    size_t expected_data_len = 0;
    for (size_t row_len : row_lengths) {
        check_add_overflow(expected_data_len, row_len);
        expected_data_len += row_len;
    }
    if (expected_data_len != data.size()) {
        throw std::invalid_argument("Matrix row lengths do not match flattened data length.");
    }

    std::complex<float> unphase{0.0f, 0.0f};
    size_t offset = 0;
    uint64_t x = 0;
    uint64_t n = 0;
    std::vector<uint8_t> phases;
    phases.reserve(row_lengths.size());

    for (size_t row_len : row_lengths) {
        size_t non_zero_index = SIZE_MAX;
        uint8_t phase = 0;
        for (size_t col = 0; col < row_len; col++) {
            std::complex<float> c{data[offset + col].re, data[offset + col].im};
            if (std::abs(c) < 1e-2f) {
                continue;
            }
            if (unphase == std::complex<float>{0.0f, 0.0f}) {
                if (ignore_sign) {
                    unphase = std::conj(c);
                } else {
                    unphase = std::complex<float>{1.0f, 0.0f};
                }
            }
            c *= unphase;

            if (std::abs(c - std::complex<float>{1.0f, 0.0f}) < 1e-2f) {
                phase = 0;
            } else if (std::abs(c - std::complex<float>{0.0f, 1.0f}) < 1e-2f) {
                phase = 1;
            } else if (std::abs(c - std::complex<float>{-1.0f, 0.0f}) < 1e-2f) {
                phase = 2;
            } else if (std::abs(c - std::complex<float>{0.0f, -1.0f}) < 1e-2f) {
                phase = 3;
            } else {
                std::stringstream ss;
                ss << "The given unitary matrix isn't a Pauli string matrix. ";
                ss << "It has values besides 0, 1, -1, 1j, and -1j";
                if (ignore_sign) {
                    ss << " (up to global phase)";
                }
                ss << '.';
                throw std::invalid_argument(ss.str());
            }
            if (non_zero_index != SIZE_MAX) {
                throw std::invalid_argument(
                    "The given unitary matrix isn't a Pauli string matrix. It has two non-zero entries in the same "
                    "row.");
            }
            non_zero_index = col;
        }
        offset += row_len;
        if (non_zero_index == SIZE_MAX) {
            throw std::invalid_argument(
                "The given unitary matrix isn't a Pauli string matrix. It has a row with no non-zero entries.");
        }

        uint64_t index = static_cast<uint64_t>(non_zero_index) ^ static_cast<uint64_t>(phases.size());
        phases.push_back(phase);
        if (phases.size() == 1) {
            x = index;
            n = row_len;
        } else {
            if (x != index) {
                throw std::invalid_argument(
                    "The given unitary matrix isn't a Pauli string matrix. Rows disagree about which qubits are "
                    "flipped.");
            }
            if (n != row_len) {
                throw std::invalid_argument(
                    "The given unitary matrix isn't a Pauli string matrix. Rows have different lengths.");
            }
        }
    }

    if (phases.size() != n) {
        throw std::invalid_argument("The given unitary matrix isn't a Pauli string matrix. It isn't square.");
    }
    if (n == 0 || (n & (n - 1))) {
        throw std::invalid_argument(
            "The given unitary matrix isn't a Pauli string matrix. Its height isn't a power of 2.");
    }

    uint64_t z = 0;
    size_t q = 0;
    for (size_t p = static_cast<size_t>(n) >> 1; p > 0; p >>= 1) {
        z <<= 1;
        z |= ((phases[p] - phases[0]) & 2) != 0;
        q++;
    }
    for (size_t k = 0; k < n; k++) {
        uint8_t expected_phase = phases[0];
        if (std::popcount(static_cast<uint64_t>(k) & z) & 1) {
            expected_phase += 2;
        }
        if ((expected_phase & 3) != phases[k]) {
            throw std::invalid_argument(
                "The given unitary matrix isn't a Pauli string matrix. It doesn't have consistent phase flips.");
        }
    }

    uint8_t leftover_phase = static_cast<uint8_t>(phases[0] + std::popcount(x & z));
    stim::FlexPauliString result(q);
    result.imag = (leftover_phase & 1) != 0;
    result.value.sign = (leftover_phase & 2) != 0;
    if (q > 0) {
        auto &rx = result.value.xs.u64[0];
        auto &rz = result.value.zs.u64[0];
        if (little_endian) {
            rx = x;
            rz = z;
        } else {
            for (size_t k = 0; k < q; k++) {
                rx <<= 1;
                rz <<= 1;
                rx |= x & 1;
                rz |= z & 1;
                x >>= 1;
                z >>= 1;
            }
        }
    }
    if (ignore_sign) {
        result.imag = false;
        result.value.sign = false;
    }
    return std::make_unique<PauliStringHandle>(PauliStringHandle{std::move(result)});
}

std::unique_ptr<PauliStringHandle> pauli_after_circuit(const PauliStringHandle &p, const CircuitHandle &circuit) {
    auto res = p.value.value.ref().after(circuit.circuit);
    return std::make_unique<PauliStringHandle>(PauliStringHandle{stim::FlexPauliString(std::move(res), p.value.imag)});
}

std::unique_ptr<PauliStringHandle> pauli_before_circuit(const PauliStringHandle &p, const CircuitHandle &circuit) {
    auto res = p.value.value.ref().before(circuit.circuit);
    return std::make_unique<PauliStringHandle>(PauliStringHandle{stim::FlexPauliString(std::move(res), p.value.imag)});
}

std::unique_ptr<PauliStringHandle> pauli_after_instruction(const PauliStringHandle &p, const RawInstruction &inst) {
    stim::Circuit tmp;
    append_raw_instruction(tmp, inst);
    auto res = p.value.value.ref().after(tmp);
    return std::make_unique<PauliStringHandle>(PauliStringHandle{stim::FlexPauliString(std::move(res), p.value.imag)});
}

std::unique_ptr<PauliStringHandle> pauli_before_instruction(const PauliStringHandle &p, const RawInstruction &inst) {
    stim::Circuit tmp;
    append_raw_instruction(tmp, inst);
    auto res = p.value.value.ref().before(tmp);
    return std::make_unique<PauliStringHandle>(PauliStringHandle{stim::FlexPauliString(std::move(res), p.value.imag)});
}

std::unique_ptr<PauliStringHandle> pauli_after_tableau(
    const PauliStringHandle &p, const TableauHandle &tableau, rust::Slice<const size_t> targets) {
    stim::SpanRef<const size_t> span(targets.data(), targets.data() + targets.size());
    auto res = p.value.value.ref().after(tableau.value, span);
    return std::make_unique<PauliStringHandle>(PauliStringHandle{stim::FlexPauliString(std::move(res), p.value.imag)});
}

std::unique_ptr<PauliStringHandle> pauli_before_tableau(
    const PauliStringHandle &p, const TableauHandle &tableau, rust::Slice<const size_t> targets) {
    stim::SpanRef<const size_t> span(targets.data(), targets.data() + targets.size());
    auto res = p.value.value.ref().before(tableau.value, span);
    return std::make_unique<PauliStringHandle>(PauliStringHandle{stim::FlexPauliString(std::move(res), p.value.imag)});
}

std::unique_ptr<PauliStringIteratorHandle> pauli_iter_all(
    size_t num_qubits, size_t min_weight, bool has_max_weight, int64_t max_weight, rust::Str allowed_paulis) {
    std::string_view allowed(allowed_paulis.data(), allowed_paulis.size());
    guard::check_pauli(num_qubits, "A PauliString of this many qubits");
    bool allow_x = false;
    bool allow_y = false;
    bool allow_z = false;
    for (char c : allowed) {
        switch (c) {
            case 'X':
                allow_x = true;
                break;
            case 'Y':
                allow_y = true;
                break;
            case 'Z':
                allow_z = true;
                break;
            default:
                throw std::invalid_argument(
                    "allowed_paulis='" + std::string(allowed) +
                    "' had characters other than 'X', 'Y', and 'Z'.");
        }
    }
    size_t eff_min = min_weight;
    size_t eff_max = num_qubits;
    if (has_max_weight) {
        if (max_weight < 0) {
            eff_min = 1;
            eff_max = 0;
        } else {
            eff_max = static_cast<size_t>(max_weight);
        }
    }
    return std::make_unique<PauliStringIteratorHandle>(PauliStringIteratorHandle{
        stim::PauliStringIterator<W>(num_qubits, eff_min, eff_max, allow_x, allow_y, allow_z)});
}

std::unique_ptr<PauliStringHandle> pauli_iter_next(PauliStringIteratorHandle &iter) {
    if (!iter.value.iter_next()) {
        return nullptr;
    }
    return std::make_unique<PauliStringHandle>(
        PauliStringHandle{stim::FlexPauliString(iter.value.result)});
}

std::unique_ptr<PauliStringIteratorHandle> pauli_iter_clone(const PauliStringIteratorHandle &iter) {
    return std::make_unique<PauliStringIteratorHandle>(iter);
}

void pauli_iter_restart(PauliStringIteratorHandle &iter) {
    iter.value.restart();
}

std::unique_ptr<FlowHandle> pauli_flow_empty() {
    return std::make_unique<FlowHandle>(
        FlowHandle{stim::Flow<W>{stim::PauliString<W>(0), stim::PauliString<W>(0), {}, {}}});
}

std::unique_ptr<FlowHandle> pauli_flow_from_parts(
    const PauliStringHandle &input,
    const PauliStringHandle &output,
    rust::Slice<const int32_t> measurements,
    rust::Slice<const uint32_t> observables) {
    bool imag = input.value.imag ^ output.value.imag;
    if (imag) {
        throw std::invalid_argument("Anti-Hermitian flows aren't allowed.");
    }
    stim::Flow<W> result{
        input.value.value,
        output.value.value,
        std::vector<int32_t>(measurements.begin(), measurements.end()),
        std::vector<uint32_t>(observables.begin(), observables.end()),
    };
    result.canonicalize();
    return std::make_unique<FlowHandle>(FlowHandle{std::move(result)});
}

std::unique_ptr<PauliStringHandle> pauli_flow_input_copy(const FlowHandle &flow) {
    return std::make_unique<PauliStringHandle>(
        PauliStringHandle{stim::FlexPauliString(flow.value.input, false)});
}

std::unique_ptr<PauliStringHandle> pauli_flow_output_copy(const FlowHandle &flow) {
    return std::make_unique<PauliStringHandle>(
        PauliStringHandle{stim::FlexPauliString(flow.value.output, false)});
}

rust::Vec<int32_t> pauli_flow_measurements_copy(const FlowHandle &flow) {
    rust::Vec<int32_t> out;
    out.reserve(flow.value.measurements.size());
    for (int32_t m : flow.value.measurements) {
        out.push_back(m);
    }
    return out;
}

rust::Vec<uint32_t> pauli_flow_included_observables_copy(const FlowHandle &flow) {
    rust::Vec<uint32_t> out;
    out.reserve(flow.value.observables.size());
    for (uint32_t obs : flow.value.observables) {
        out.push_back(obs);
    }
    return out;
}

std::unique_ptr<FlowHandle> pauli_flow_mul(const FlowHandle &lhs, const FlowHandle &rhs) {
    return std::make_unique<FlowHandle>(FlowHandle{lhs.value * rhs.value});
}

std::unique_ptr<TableauHandle> pauli_test_tableau_from_named_gate(rust::Str name) {
    std::string_view sv(name.data(), name.size());
    const stim::Gate &gate = stim::GATE_DATA.at(sv);
    if (!(gate.flags & stim::GATE_IS_UNITARY)) {
        throw std::out_of_range("Recognized name, but not unitary: " + std::string(sv));
    }
    return std::make_unique<TableauHandle>(TableauHandle{gate.tableau<W>()});
}

std::unique_ptr<PauliStringHandle> pauli_test_tableau_to_pauli_string(const TableauHandle &tableau) {
    return std::make_unique<PauliStringHandle>(
        PauliStringHandle{stim::FlexPauliString(tableau.value.to_pauli_string(), false)});
}

std::unique_ptr<PauliStringHandle> pauli_test_tableau_x_output(const TableauHandle &tableau, size_t index) {
    if (index >= tableau.value.num_qubits) {
        throw std::invalid_argument("index >= len(tableau)");
    }
    return std::make_unique<PauliStringHandle>(
        PauliStringHandle{stim::FlexPauliString(tableau.value.xs[index], false)});
}

std::unique_ptr<PauliStringHandle> pauli_test_tableau_z_output(const TableauHandle &tableau, size_t index) {
    if (index >= tableau.value.num_qubits) {
        throw std::invalid_argument("index >= len(tableau)");
    }
    return std::make_unique<PauliStringHandle>(
        PauliStringHandle{stim::FlexPauliString(tableau.value.zs[index], false)});
}

bool pauli_test_circuit_has_flow(const CircuitHandle &circuit, const FlowHandle &flow, bool unsigned_flow) {
    std::vector<stim::Flow<W>> flows{flow.value};
    guard::check_flow_test(circuit.circuit, flows, unsigned_flow);
    if (unsigned_flow) {
        return stim::check_if_circuit_has_unsigned_stabilizer_flows<W>(circuit.circuit, flows)[0];
    }
    auto rng = make_rng(0, true);
    return stim::sample_if_circuit_has_stabilizer_flows<W>(256, rng, circuit.circuit, flows)[0];
}

}  // namespace stimrs
