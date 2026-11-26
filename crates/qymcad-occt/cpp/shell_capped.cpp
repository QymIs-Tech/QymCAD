// THE WALL OF A BODY BY ITS LID TAKEN OFF: the skin between a body and its closed offset copy, opened by taking off the
// lid over each opened flat face. Reads its body only and lands its result through the naming door (`qym_result`).

#include <BRepAdaptor_Surface.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepPrimAPI_MakePrism.hxx>
#include <BRep_Builder.hxx>
#include <Standard_ErrorHandler.hxx>
#include <Standard_Failure.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Face.hxx>
#include <gp_Pln.hxx>
#include <gp_Trsf.hxx>
#include <gp_Vec.hxx>

#include <cmath>

#include "collections.hpp"
#include "shell.hpp"

namespace {

/// How far the prism that takes a lid off runs past the face the lid rests on, away from the body: the lid's far face
/// is not left lying on the face of the prism, where a cut leaves slivers. Far below every wall a shell is asked for.
constexpr double LID_OVERRUN = 1.0e-2;

/// The closed copy of the body of `walls` offset by their signed offset, every face moved, as a solid; null where the
/// offset fails.
struct ClosedCopy {
    BRepOffset_MakeOffset mk;
    TopoDS_Shape solid;
};

bool closed_copy(const Walls& walls, ClosedCopy& copy) {
    // the older mode: the full one (healing a face that vanishes, `SetCompleteOnCurved`) loses the walls of 0.5 and 1
    // outward of a block of 20 rounded R2 that this one builds
    copy.mk.Initialize(walls.body.shape, walls.offset, SHELL_JOIN_TOLERANCE, BRepOffset_Skin, false, false,
                       GeomAbs_Intersection);
    if (!qym_offset_ran(copy.mk, walls.stop)) return false;
    copy.solid = qym_offset_solid(copy.mk.Shape());
    return !copy.solid.IsNull();
}

/// The prism over the copy `lid` of a flat opened face, run along the outward normal `out` of that face back to the
/// face and `LID_OVERRUN` past it away from the body: inward the copy lies under the face and runs up past it, outward
/// it lies over the face and runs down to it from `LID_OVERRUN` above.
TopoDS_Shape lid_prism(const TopoDS_Face& lid, const gp_Dir& out, double offset) {
    const double depth = std::abs(offset) + LID_OVERRUN;
    TopoDS_Shape start = lid;
    gp_Vec run = gp_Vec(out) * depth;
    if (offset > 0.0) {
        gp_Trsf lifted;
        lifted.SetTranslation(gp_Vec(out) * LID_OVERRUN);
        start = lid.Moved(TopLoc_Location(lifted));
        run = gp_Vec(out) * -depth;
    }
    // a fault of the kernel building the prism is this attempt's failure
    try {
        OCC_CATCH_SIGNALS
        BRepPrimAPI_MakePrism prism(start, run);
        return prism.IsDone() ? prism.Shape() : TopoDS_Shape();
    } catch (Standard_Failure const&) {
        return TopoDS_Shape();
    }
}

/// The prisms taking off the lids over the opened faces of `walls`, one compound; false where an opened face is not
/// flat or its copy is not one face.
bool lid_prisms(ClosedCopy& copy, const Walls& walls, TopoDS_Compound& into) {
    BRep_Builder bb;
    bb.MakeCompound(into);
    for (QymShapeList::Iterator it(walls.open); it.More(); it.Next()) {
        if (it.Value().ShapeType() != TopAbs_FACE) return false;
        const TopoDS_Face face = TopoDS::Face(it.Value());
        BRepAdaptor_Surface surface(face);
        if (surface.GetType() != GeomAbs_Plane) return false;
        gp_Dir out = surface.Plane().Axis().Direction();
        if (face.Orientation() == TopAbs_REVERSED) out.Reverse();
        const QymShapeList& images = copy.mk.Generated(face);
        if (images.Extent() != 1 || images.First().ShapeType() != TopAbs_FACE) return false;
        const TopoDS_Shape prism = lid_prism(TopoDS::Face(images.First()), out, walls.offset);
        if (prism.IsNull()) return false;
        bb.Add(into, prism);
    }
    return true;
}

}  // namespace

std::unique_ptr<QymShape> qym_capped_walls(const QymContext& cx, const Walls& walls, const QymResultSpec& spec) {
    const TopoDS_Shape& body = walls.body.shape;
    ClosedCopy copy;
    if (!closed_copy(walls, copy)) return nullptr;
    TopoDS_Compound lids;
    if (!lid_prisms(copy, walls, lids)) return nullptr;
    // inward the shrunk copy is cut out of the body; outward the body is cut out of the grown copy
    BRepAlgoAPI_Cut skin;
    const bool skinned = walls.offset > 0.0 ? qym_boolean(skin, cx, copy.solid, body, QymGaps::Kept)
                                            : qym_boolean(skin, cx, body, copy.solid, QymGaps::Kept);
    if (!skinned) return nullptr;
    BRepAlgoAPI_Cut opened;
    if (!qym_boolean(opened, cx, skin.Shape(), lids, QymGaps::Kept)) return nullptr;
    QymBuilderHistory skin_made(skin);
    QymBuilderHistory opened_made(opened);
    QymChainHistory history(skin_made, opened_made);
    QymResultSpec merged = spec;
    merged.unify = QymUnify::Merge;
    std::unique_ptr<QymShape> made = qym_result(history, opened.Shape(), merged);
    if (!made || !qym_sound(made->shape, walls.lanes)) return nullptr;
    return made;
}
