#pragma once
// THE WALLS ASKED OF A SHELL: what the files of the shell share - `shell.cpp`, `shell_capped.cpp`, `shell_inner.cpp`,
// `shell_rounds.cpp`, `shell_slabs.cpp` - kept apart so `shell.cpp` stays under 800 lines.

#include <BRepOffset_MakeOffset.hxx>
#include <ShapeBuild_ReShape.hxx>
#include <ShapeExtend_Status.hxx>
#include <ShapeUpgrade_ShapeDivideClosed.hxx>
#include <ShapeFix_Solid.hxx>
#include <Standard_ErrorHandler.hxx>
#include <Standard_Failure.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Solid.hxx>

#include <memory>

#include "common.hpp"
#include "taken_off.hpp"

/// The tolerance the offset of a shell joins its faces within: the first two configurations of the thick solid, and
/// the closed copy of the body.
constexpr double SHELL_JOIN_TOLERANCE = 1.0e-3;


/// THE WALLS ASKED OF A THICK SOLID: the body, the faces opened, the signed offset (below zero inward), the lanes its
/// volumes are measured on, and the stop of the call every offset of it hears.
struct Walls {
    const QymShape& body;
    const QymShapeList& open;
    double offset;
    QymParallel lanes;
    QymStopHook stop;
};

/// A BODY WITH ITS CLOSED FACES CUT IN THREE, so no seam lies on an edge of it, and the record of the cut; the body
/// as it came and no record where nothing was cut.
struct QymDividedClosed {
    TopoDS_Shape shape;
    occ::handle<ShapeBuild_ReShape> cut;
};

/// THE BODY `shape` WITH ITS CLOSED FACES CUT IN THREE: a seam on an edge of the body leaves no closed copy - a plate
/// 60 x 40 x 10 with bosses R8 standing on its side faces, their seams on the lines where they meet those faces,
/// offset by -2 came back done with no shape. Cut first, the same plate walled 2 inward holds 12900.1 mm^3 of the
/// 12899.9 drawn. The cut leaves the geometry as it is.
inline QymDividedClosed qym_divided_closed(const TopoDS_Shape& shape) {
    ShapeUpgrade_ShapeDivideClosed divide(shape);
    divide.SetNbSplitPoints(2);
    if (!divide.Perform() || !divide.Status(ShapeExtend_DONE) || divide.Result().IsNull()) return {shape, {}};
    return {divide.Result(), divide.GetContext()};
}

/// The shape `part` of the body handed to [`qym_divided_closed`] as the cut rebuilt it: a face it split, or whose
/// edges it split, is looked up so; as it came where nothing was cut.
inline TopoDS_Shape qym_after_cut(const QymDividedClosed& divided, const TopoDS_Shape& part) {
    return divided.cut.IsNull() ? part : divided.cut->Apply(part);
}

/// THE OFFSET OF A COPY OF THE BODY RUN, guarded: a fault of the kernel inside it is this attempt's failure, and the
/// attempts after it are still tried; a stop asked of the call ends it and the shell with it. Whether it made a shape.
inline bool qym_offset_ran(BRepOffset_MakeOffset& mk, const QymStopHook& stop) {
    occ::handle<QymProgress> progress = new QymProgress(stop);
    try {
        OCC_CATCH_SIGNALS
        mk.MakeOffsetShape(progress->Start());
    } catch (Standard_Failure const&) {
        return false;
    }
    if (mk.Error() == BRepOffset_UserBreak) throw QymStopped();
    return mk.IsDone() && !mk.Shape().IsNull();
}

/// THE SOLID AN OFFSET OF A CLOSED BODY HANDS: a shell it hands closed into a solid, which a boolean takes; anything
/// else as it came. Null where the shell does not close.
inline TopoDS_Shape qym_offset_solid(const TopoDS_Shape& made) {
    if (made.ShapeType() != TopAbs_SHELL) return made;
    ShapeFix_Solid fix;
    return fix.SolidFromShell(TopoDS::Shell(made));
}

/// THE WALL OF A BODY OPENED AT FLAT FACES, BY ITS LID TAKEN OFF: the whole closed body offset by the signed offset,
/// the skin between it and the body cut out, and the lid of the skin over each opened face taken off by the prism of
/// that face's copy run back to the face. It asks no face to keep its place while a face it runs on into tangentially
/// moves, which the thick solid and the wall by hand both ask of an opened face whose rim is rounded: a block of 20
/// with every edge rounded R2, opened at its top and walled 0.5 outward, built by neither. Null where an opened face is
/// not flat, the offset or a cut fails, or the result is not sound. Defined in `shell_capped.cpp`.
std::unique_ptr<QymShape> qym_capped_walls(const QymContext& cx, const Walls& walls, const QymResultSpec& spec);

/// Whether `face` is a rounding: it runs on tangentially into two faces beside it at least - the two lines its rolling
/// ball touched - whatever its surface. Defined in `shell_rounds.cpp`.
bool qym_a_rounding(const QymContext& cx, const QymShapeAncestors& faces_of, const TopoDS_Face& face);

/// The faces `face` of a body runs on into tangentially all along an edge between them, each once: the sides of a
/// rounding, which a ball rolling between them touched; its ends square to it are not among them. Defined in
/// `shell_rounds.cpp`.
QymShapeList qym_rounding_sides(const QymContext& cx, const QymShapeAncestors& faces_of, const TopoDS_Face& face);

/// The inner rounding of a wall by hand asked: the walls, the roundings taken off the copy, the wall built and how its
/// result is labelled.
struct InnerAsk {
    const Walls& walls;
    const QymShapeList& rounds;
    const QymShape& walled;
    const QymResultSpec& spec;
};

/// The inner rounding of a wall: the wall rounded, null where it was not built or no edge asked it, and how many inner
/// edges asked it.
struct InnerRounded {
    std::unique_ptr<QymShape> made;
    uint32_t asked = 0;
};

/// THE INNER EDGES OF A WALL BUILT BY HAND ROUNDED r - t where a rounding taken off was thicker than the wall: the edge
/// inside the wall between the walls of the two faces the rounding joined rounded by the radius of the rounding less
/// the wall at each station, a varying rounding by a varying law. Nothing made where no inner edge takes a rounding or
/// the rounding fails. Defined in `shell_inner.cpp`.
InnerRounded qym_inner_rounded(const QymContext& cx, const InnerAsk& ask);

/// THE HISTORY OF A WALL BUILT FROM COPIES OF THE BODY'S FACES: what the boolean that made the wall made of each face
/// of the body, and the faces of the wall each face of the body generates - the faces its copy became, which the
/// boolean does not know: no copy is an operand of it. The wall by hand bears the faces of its offset copy, carried
/// through the roundings taken off the copy and the closed faces cut; the wall of thickened faces the far face of each.
/// A face opened generates no wall; its rim is what the boolean made of it.
struct QymWallHistory : QymHistory {
    explicit QymWallHistory(BRepBuilderAPI_MakeShape& wall) : made(wall) {}
    const QymShapeList& Modified(const TopoDS_Shape& s) override { return made.Modified(s); }
    const QymShapeList& Generated(const TopoDS_Shape& s) override {
        const QymShapeList* found = born.Seek(s);
        return found != nullptr ? *found : made.Generated(s);
    }
    bool Removed(const TopoDS_Shape& s) override { return made.Removed(s); }
    /// The wall `image` of the boolean generated by the face `face` of the body.
    void Born(const TopoDS_Shape& face, const TopoDS_Shape& image) {
        QymShapeList* list = born.ChangeSeek(face);
        if (list == nullptr) list = born.Bound(face, QymShapeList());
        for (QymShapeList::Iterator it(*list); it.More(); it.Next())
            if (it.Value().IsSame(image)) return;
        list->Append(image);
    }
    QymBuilderHistory made;
    QymShapeMap<QymShapeList> born;
};

/// THE WALL INWARD OF A BODY BY ITS FACES THICKENED: the body in common with every closed face thickened by the wall
/// into the body; at a straight concave edge between plane faces, and at a corner of three of them, the gap the slabs
/// leave filled sharp, as the offsets of the faces meet; at a curved concave edge a round rod of the wall; a plane face
/// run on past a straight rim on an open face up to that face. It asks no offset of the body as a whole, so a change
/// of which faces meet as they move - a rounding cut square where an upright rounding runs on into the back - does not
/// refuse it. Null for a wall outward, where a thickened face does not take, or a boolean fails or leaves a body that
/// is not sound. Defined in `shell_slabs.cpp`.
std::unique_ptr<QymShape> qym_slab_walls(const QymContext& cx, const Walls& walls, const QymResultSpec& spec);

/// A wall made and its volume, as the check of a wall reads it.
struct QymWallMade {
    const QymShape& shape;
    double volume;
};

/// WHETHER A WALL INWARD IS THE WALL OF ITS FACES: under points spread over every face left closed, half the wall into
/// the body, the wall holds material - no face of the body was cut through; just past the wall under some face it
/// leaves a cavity - walls met across the body are no shell; and it holds no more than the closed faces by the wall
/// and the square of the wall twice along every edge of every face. A wall outward is not judged; a fault of the
/// kernel inside the check refuses the wall. Defined in `shell_slabs.cpp`.
bool qym_holds_its_walls(const Walls& walls, const QymWallMade& made);
