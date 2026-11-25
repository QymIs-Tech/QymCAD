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

/// THE FACE BESIDE EACH FREE EDGE OF A SHEET `source`, carried by `history` to the edges of `res` into `out`: a piece
/// of an edge keeps the face its whole stood against, an edge left as it was keeps its own.
void qym_carry_beside(QymHistory& history, const QymShape& source, const TopoDS_Shape& res, QymLabels& out);

/// The labels of type `type` of `in` carried through the merging `history` into `res`, the elements it made numbered
/// after the last of `labels`; the Named labels of faces that gave way written to `absorbed` (null for none). Defined in
/// `naming.cpp`; read by the monolith (`naming_merge.cpp`).
QymLabels qym_through_merge(QymHistory& history, const TopoDS_Shape& in, const TopoDS_Shape& res, TopAbs_ShapeEnum type,
                            const QymLabels& labels, std::vector<QymAbsorbedRow>* absorbed);

/// Everything of type `type` in `res` left unlabelled (the operation's new geometry) given a Positional number from
/// `next`, in the order of the shape. Defined in `naming.cpp`.
void qym_fill_unlabelled(const TopoDS_Shape& res, TopAbs_ShapeEnum type, QymLabels& out, uint32_t& next);

/// Only the elements of type `type` that stand in `res` kept: the carrying binds a source element too, gone or not.
template <class Value>
void qym_keep_standing(const TopoDS_Shape& res, TopAbs_ShapeEnum type,
                       QymShapeMap<Value>& records) {
    QymShapeMap<Value> kept;
    for (TopExp_Explorer ex(res, type); ex.More(); ex.Next()) {
        const Value* value = records.Seek(ex.Current());
        if (value != nullptr && !kept.IsBound(ex.Current())) kept.Bind(ex.Current(), *value);
    }
    records = kept;
}
