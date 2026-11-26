#pragma once
// THE TREE OF A FILE AS IT IS READ, shared by the reading of STEP (`exchange.cpp`) and of IGES (`exchange_iges.cpp`):
// its nodes, colours and solids, and the helpers both readers lay it with. One declaration each, so the file that
// defines one and the file that calls it cannot drift apart.

#include "common.hpp"

#include <IFSelect_ReturnStatus.hxx>
#include <TopoDS_Shape.hxx>

#include <optional>
#include <string>
#include <vector>

namespace qym_exchange {

/// A colour in sRGB, each channel 0..1, as the files give it.
struct QymSrgb {
    double r;
    double g;
    double b;
};

/// The colour of one face of a read solid, by its place in the unique-face order of the solid.
struct QymFaceColour {
    uint32_t face;
    QymSrgb colour;
};

/// One node of a tree as the file builds it: an occurrence or a part, its name, where it stands in its parent, the
/// solid it holds or repeats, its colour and the colours of single faces of its solid.
struct QymTreeNode {
    std::string name;
    QymOptIndex parent{QymHas::Absent, 0};
    QymPlacement place{QymVec3{1, 0, 0}, QymVec3{0, 1, 0}, QymVec3{0, 0, 1}, QymVec3{0, 0, 0}};
    QymOptIndex solid{QymHas::Absent, 0};
    QymOptIndex repeat_of{QymHas::Absent, 0};
    std::optional<QymSrgb> colour;
    std::vector<QymFaceColour> faces;
};

/// A tree read and its solids, in the order the tree meets them.
struct QymTree {
    std::vector<QymTreeNode> nodes;
    std::vector<TopoDS_Shape> solids;
};

/// Whether two colours are one, within `QYM_SAME_COLOUR`. Defined in `exchange.cpp`.
bool qym_same_colour(const QymSrgb& a, const QymSrgb& b);

/// The colour most of `seen` have; none when `seen` is empty. Defined in `exchange.cpp`.
std::optional<QymSrgb> qym_most(const std::vector<QymSrgb>& seen);

/// The place `i`, present. Defined in `exchange.cpp`.
QymOptIndex qym_index(size_t i);

/// The occurrence `at` a repeat of the node `was` met before, its colour taken where it has none. Defined in
/// `exchange.cpp`.
void qym_repeat_solid(QymTree& tree, size_t was, size_t at);

/// A part of several bodies met before: every body of its first occurrence `was`, in order, a repeat of its own under
/// `at`. Defined in `exchange.cpp`.
void qym_repeat_pieces(QymTree& tree, size_t was, size_t at);

/// The tree of an IGES file that holds one (subfigures and their instances), else the file read flat into `tree`.
/// Defined in `exchange_iges.cpp`.
IFSelect_ReturnStatus qym_iges_tree(const std::string& path, QymTree& tree);

/// An IGES file read as solids where it can be, with no tree; null where it cannot be read. Defined in
/// `exchange_iges.cpp`.
TopoDS_Shape qym_iges_shape(const std::string& path);

}  // namespace qym_exchange
