#pragma once
// WHAT THE SPLIT FILES OF THE EXCHANGE SHARE: the names of a file in UTF-8, defined in `exchange_names.cpp` and read by
// the reading of a tree in `exchange.cpp`. One declaration each, so the file that defines one and the file that calls
// it cannot drift apart.

#include "common.hpp"

#include <IGESData_IGESEntity.hxx>
#include <TCollection_HAsciiString.hxx>
#include <TDF_Label.hxx>

#include <string>

/// The name of a label of a STEP document in UTF-8; none for the stand-in the kernel's own writer gives a product with
/// no name.
std::string qym_step_name(const TDF_Label& l);

/// A name as an IGES file writes it, in UTF-8.
std::string qym_iges_name(const occ::handle<TCollection_HAsciiString> & h);

/// The name an IGES entity carries as a name property.
std::string qym_iges_own_name(const occ::handle<IGESData_IGESEntity> & e);
