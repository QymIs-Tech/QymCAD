#pragma once
// WHAT THE SPLIT FILES OF THE NAMING DOOR SHARE beyond `common.hpp`: the laying of round faces of one surface on one
// surface before faces are merged and the joining of such faces into one (defined in `naming_surfaces.cpp`, run by the
// merging in `naming.cpp` and by the moving of seams in `blend_seams.cpp`).

#include "common.hpp"

#include <ShapeBuild_ReShape.hxx>

/// What is done with a shape whose round faces were laid on one surface: the shape and what became of its elements.
using QymLaidWork = std::function<void(const TopoDS_Shape& laid, QymHistory& history)>;

/// THE ROUND FACES OF ONE SURFACE LAID ON ONE, a face spanning past its period laid back into it: `work` is run on `s`
/// with every group of neighbouring faces on one cylinder, cone, ball or torus laid on one surface of that kind, its
/// lines continuing across the edges between them, and every face on a trimmed piece of such a surface laid on the
/// whole surface; or on `s` as it was with a history that changed nothing, when nothing needs it or the laying would
/// spoil a face. Defined in `naming_surfaces.cpp`.
void qym_round_faces_laid(const TopoDS_Shape& s, const QymLaidWork& work);

/// THE PIECES OF A ROUND FACE LAID ON ONE SURFACE OBJECT JOINED INTO ONE FACE: an edge between two of them on one line
/// dropped, an edge the face goes round through run twice on its two lines, as a seam is. Null where the pieces are not
/// turned alike, their edges do not chain or the face is not sound. The face is healed so its lines run on across a
/// vertex of its seam, the edges the healing remakes recorded in `context`, to be applied to the shape the pieces stand
/// in. Defined in `naming_surfaces.cpp`.
TopoDS_Face qym_pieces_joined(const std::vector<TopoDS_Face>& pieces, const occ::handle<ShapeBuild_ReShape>& context);
