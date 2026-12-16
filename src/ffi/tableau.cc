#include "stim_rs/tableau.h"

#include "stim-rs/src/ffi/base.rs.h"
#include "stim-rs/src/ffi/tableau.rs.h"

namespace stimrs {

std::unique_ptr<TableauHandle> tableau_then(const TableauHandle &first, const TableauHandle &second) {
    if (first.value.num_qubits != second.value.num_qubits) {
        throw std::invalid_argument("len(self) != len(second)");
    }
    return std::make_unique<TableauHandle>(TableauHandle{first.value.then(second.value)});
}

}  // namespace stimrs
