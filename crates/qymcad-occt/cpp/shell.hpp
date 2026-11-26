#pragma once
// THE WALLS ASKED OF A SHELL: what `shell.cpp` and `shell_capped.cpp` share, kept apart so `shell.cpp` stays under
// 800 lines.

#include <BRepOffset_MakeOffset.hxx>
#include <ShapeFix_Solid.hxx>
#include <Standard_ErrorHandler.hxx>
#include <Standard_Failure.hxx>
#include <TopoDS.hxx>

#include <memory>

#include "common.hpp"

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
/// ball touched - whatever its surface. Defined in `shell.cpp`.
bool qym_a_rounding(const QymShapeAncestors& faces_of, const TopoDS_Face& face);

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
