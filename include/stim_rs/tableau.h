#pragma once

#include "stim_rs/shim.h"

namespace stimrs {

std::unique_ptr<TableauHandle> tableau_then(const TableauHandle &first, const TableauHandle &second);

}  // namespace stimrs
