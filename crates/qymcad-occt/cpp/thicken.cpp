// THE THICKENING OF A FACE: a face of a body, or a sheet, made a plate of the thickness asked, its faces labelled by
// their recipe, and joined into the part it was taken from when asked. The one job owned here: `qym_build_thicken`.

#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepAlgoAPI_Defeaturing.hxx>
#include <BRepLib.hxx>
#include <BRepAlgoAPI_Fuse.hxx>
#include <BRepBndLib.hxx>
#include <BRepBuilderAPI_MakeVertex.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepExtrema_DistShapeShape.hxx>
#include <BRepGProp.hxx>
#include <BRepOffsetAPI_MakeOffsetShape.hxx>
#include <BRepOffsetAPI_MakeThickSolid.hxx>
#include <BRepOffset_MakeOffset.hxx>
#include <BRepPrimAPI_MakePrism.hxx>
#include <BRepTools.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <GProp_GProps.hxx>
#include <Precision.hxx>
#include <ShapeBuild_ReShape.hxx>
#include <ShapeExtend.hxx>
#include <ShapeFix_ShapeTolerance.hxx>
#include <ShapeFix_Solid.hxx>
#include <ShapeUpgrade_ShapeDivideClosed.hxx>
#include <ShapeUpgrade_UnifySameDomain.hxx>
#include <TopExp.hxx>
#include <TopoDS_Shape.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedDataMap.hxx>
#include <NCollection_IndexedMap.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Shell.hxx>
#include <gp_Cylinder.hxx>
#include <gp_Lin.hxx>

#include <algorithm>
#include <cmath>
#include <vector>

#include "common.hpp"
#include "shell.hpp"


#include <NCollection_List.hxx>
#include <NCollection_Map.hxx>
#include "collections.hpp"

/// The tolerance the offset of a thickened face is built within.
constexpr double THICKEN_TOLERANCE = 1.0e-4;

/// THE LABELS OF A THICKENED PLATE, by its recipe: `from` (the faces it was raised from, in `source`) keeps each its
/// label, the face each generates is `Thickened` after it, and the wall an edge sweeps is `ThickenWall` after the
/// edge. On the thickening of a SHEET the offset reports no wall at all (measured: `Generated` and `Modified` empty
/// for 4 boundary edges of 4); a wall touches its face exactly along its own edge, which stays in the result, so it is
/// found by that adjacency - topology, not a coordinate.
static void label_plate(QymShape& q, const QymShape& source, const TopoDS_Shape& from, QymHistory& made) {
    for (TopExp_Explorer ex(from, TopAbs_FACE); ex.More(); ex.Next()) {
        const QymLabel own = qym_label_of(source.faces, ex.Current());
        if (own.kind != QymLabelKind::Named) continue;
        if (!q.faces.IsBound(ex.Current())) q.faces.Bind(ex.Current(), own);
        for (QymShapeList::Iterator it(made.Generated(ex.Current())); it.More(); it.Next())
            if (it.Value().ShapeType() == TopAbs_FACE && !q.faces.IsBound(it.Value()))
                q.faces.Bind(it.Value(), qym_role_after(QymFaceRole::Thickened, 0, 0, own.name));
    }
    QymShapeAncestors e2f;
    TopExp::MapShapesAndAncestors(q.shape, TopAbs_EDGE, TopAbs_FACE, e2f);
    for (TopExp_Explorer ex(from, TopAbs_EDGE); ex.More(); ex.Next()) {
        const QymLabel edge = qym_label_of(source.edges, ex.Current());
        if (edge.kind != QymLabelKind::Named) continue;
        const QymLabel wall = qym_role_after(QymFaceRole::ThickenWall, 0, 0, edge.name);
        for (QymShapeList::Iterator it(made.Generated(ex.Current())); it.More(); it.Next())
            if (it.Value().ShapeType() == TopAbs_FACE && !q.faces.IsBound(it.Value())) q.faces.Bind(it.Value(), wall);
        const int at = e2f.FindIndex(ex.Current());
        if (at < 1) continue;
        for (QymShapeList::Iterator it(e2f.FindFromIndex(at)); it.More(); it.Next())
            if (!q.faces.IsBound(it.Value())) q.faces.Bind(it.Value(), wall);
    }
}

/// The history of a thickening by offset, asked of the offset itself.
struct OffsetMade : QymHistory {
    explicit OffsetMade(BRepOffset_MakeOffset& m) : mk(m) {}
    const QymShapeList& Modified(const TopoDS_Shape& s) override { return mk.Modified(s); }
    const QymShapeList& Generated(const TopoDS_Shape& s) override { return mk.Generated(s); }
    bool Removed(const TopoDS_Shape& s) override { return mk.IsDeleted(s); }
    BRepOffset_MakeOffset& mk;
};

/// THE PLATE of `from` (a face of `source`, or the whole of a sheet) offset by `thickness` into a closed solid: the
/// face, its offset copy and the sides, not a lone second surface.
static std::unique_ptr<QymShape> offset_plate(const QymShape& source, const TopoDS_Shape& from, double thickness) {
    BRepOffset_MakeOffset mk;
    mk.Initialize(from, thickness, THICKEN_TOLERANCE, BRepOffset_Skin, false, false, GeomAbs_Arc,
                  true);
    mk.MakeOffsetShape();
    if (!mk.IsDone() || mk.Shape().IsNull()) return nullptr;
    OffsetMade history(mk);
    return qym_born(mk.Shape(), [&](QymShape& q, QymCounters&) { label_plate(q, source, from, history); });
}

/// A FLAT FACE IS THICKENED BY A PRISM along its normal: the walls are the surfaces the prism sweeps (a plane from a
/// line, a cylinder from a circle), the same the part's own walls stand on, so they merge with them. The offset of the
/// face made its walls anew, and the top of a cylinder thickened 3 kept a seam where the top had been.
static std::unique_ptr<QymShape> prism_plate(const QymShape& source, const TopoDS_Face& face, double thickness) {
    BRepAdaptor_Surface surface(face);
    if (surface.GetType() != GeomAbs_Plane) return nullptr;
    const gp_Ax3 frame = surface.Plane().Position();
    gp_Dir n = frame.XDirection().Crossed(frame.YDirection());
    if (face.Orientation() == TopAbs_REVERSED) n.Reverse();
    BRepPrimAPI_MakePrism prism(face, gp_Vec(n) * thickness);
    prism.Build();
    if (!prism.IsDone() || prism.Shape().IsNull()) return nullptr;
    QymBuilderHistory history(prism);
    return qym_born(prism.Shape(), [&](QymShape& q, QymCounters&) {
        const QymLabel own = qym_label_of(source.faces, face);
        if (own.kind == QymLabelKind::Named) {
            q.faces.Bind(prism.FirstShape(), own);
            q.faces.Bind(prism.LastShape(), qym_role_after(QymFaceRole::Thickened, 0, 0, own.name));
        }
        label_plate(q, source, face, history);
    });
}

extern "C" QymStatus qym_build_thicken(const QymContext* cx, const QymThickenAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("thicken", [&]() -> QymStatus {
        const QymStatus need = qym_need("thicken", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "thicken");
        if (ask->join.tag == QymPlateJoinTag::Into && !qym_alive(ask->join.into.body))
            return qym_not_held(QymInput::Join, "thicken");
        // the sign sets the side the plate grows to; a plate of no thickness is no solid
        if (!(std::abs(ask->thickness) > 0.0)) return qym_not_above_zero(QymSizeName::Thickness, "thicken");
        const QymShape source = qym_own_copy(*cx, *ask->source);
        std::unique_ptr<QymShape> plate;
        if (qym_kind_of(source.shape) == QymBodyKind::Sheet) {
            // A SHEET IS THICKENED WHOLE: on a surface sewn out of pieces, thickening face by face gives a stack of
            // plates instead of a cover
            plate = offset_plate(source, source.shape, ask->thickness);
        } else {
            const QymByName by = qym_find_by_name(source, TopAbs_FACE, ask->face);
            const QymLostFacts lost = by.lost;
            const std::vector<TopoDS_Shape> found = qym_elements_of(by);
            if (found.empty()) return qym_names_lost(QymReason::FacesNotFound, lost, "thicken/face");
            const TopoDS_Face face = TopoDS::Face(found.front());
            plate = prism_plate(source, face, ask->thickness);
            if (!plate) plate = offset_plate(source, face, ask->thickness);
        }
        if (!plate) return qym_refuse(QymReason::ThickenNotBuilt, "thicken/offset", "the face could not be thickened");
        if (ask->join.tag != QymPlateJoinTag::Into) return qym_hand_out(std::move(plate), out, "thicken/result");
        // THE PLATE RETURNS INTO THE PART IT JOINS: as a second body it was painted another colour, a second part on
        // screen where there should be one. It enters the union already labelled.
        // the plate joined to the body it was raised from stands on that very body's face: the shared face is what the
        // union glues along, so a body joined to itself is not copied a second time
        const bool itself = ask->join.into.body == ask->source;
        const QymShape other = itself ? QymShape() : qym_own_copy(*cx, *ask->join.into.body);
        const QymShape& into = itself ? source : other;
        BRepAlgoAPI_Fuse join;
        if (!qym_boolean(join, *cx, into.shape, plate->shape, QymGaps::Kept))
            return qym_refuse(QymReason::PlateNotJoined, "thicken/join", "the plate did not join the part");
        QymBuilderHistory history(join);
        QymResultSpec spec;
        spec.operands.push_back(QymOperand{&into, QymCarry::Everything, "thicken"});
        spec.operands.push_back(QymOperand{plate.get(), QymCarry::RecipeOnly, "thicken/plate"});
        spec.unify = QymUnify::Merge;
        return qym_hand_out(qym_result(history, join.Shape(), spec), out, "thicken/result");
    });
}
