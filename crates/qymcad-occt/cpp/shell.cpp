// WALLS OF A THICKNESS: the shell of a body (faces opened, walls left), the plate a face is thickened into, and the
// sheet of faces moved along their normals. Each works on a copy of its own (`qym_own_copy`) or only reads its body,
// and lands its result through the naming door (`qym_result`, `qym_born`).

#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepAlgoAPI_Defeaturing.hxx>
#include <BRepLib.hxx>
#include <BRepAlgoAPI_Fuse.hxx>
#include <BRepBndLib.hxx>
#include <BRepBuilderAPI_Copy.hxx>
#include <BRepBuilderAPI_MakeVertex.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepExtrema_DistShapeShape.hxx>
#include <BRepGProp.hxx>
#include <BRepOffsetAPI_MakeOffsetShape.hxx>
#include <BRepOffsetAPI_MakeThickSolid.hxx>
#include <BRepOffset_MakeOffset.hxx>
#include <BRepOffset_SimpleOffset.hxx>
#include <BRepPrimAPI_MakePrism.hxx>
#include <BRepTools.hxx>
#include <BRepTools_Modifier.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <GProp_GProps.hxx>
#include <GeomAPI_ProjectPointOnSurf.hxx>
#include <Precision.hxx>
#include <ShapeFix_Solid.hxx>
#include <ShapeUpgrade_UnifySameDomain.hxx>
#include <TopExp.hxx>
#include <TopTools_IndexedDataMapOfShapeListOfShape.hxx>
#include <TopTools_IndexedMapOfShape.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Shell.hxx>
#include <gp_Cylinder.hxx>

#include <algorithm>

#include "common.hpp"

// --- what every entry of the file reads ------------------------------------------------------------------------------

/// The label `labels` holds for `s`, or a label with every field zero (no kind) when it holds none.
static QymLabel label_of(const QymLabels& labels, const TopoDS_Shape& s) {
    const QymLabel* label = labels.Seek(s);
    return label == nullptr ? qym_label_zero() : *label;
}

// --- the shell -------------------------------------------------------------------------------------------------------

/// The tolerance the offset of a shell joins its faces within: the first two configurations of the thick solid.
constexpr double SHELL_JOIN_TOLERANCE = 1.0e-3;
/// The looser tolerance of the third configuration, with the internal edges removed: what the first two do not close.
constexpr double SHELL_LOOSE_TOLERANCE = 1.0e-2;

/// One attempt at a wall: the walled body, or why there is none.
struct WallTry {
    std::unique_ptr<QymShape> made;
    QymStatus why = qym_ok();
};

static QymStatus shell_not_built(QymShellStage stage, const char* where, const char* what) {
    QymReasonFacts facts = qym_facts();
    facts.shell_not_built.stage = stage;
    return qym_refuse_with(QymReason::ShellNotBuilt, facts, where, what);
}

static WallTry wall_refused(const QymStatus& why) {
    WallTry out;
    out.why = why;
    return out;
}

static WallTry wall_made(std::unique_ptr<QymShape> made) {
    WallTry out;
    if (!made) {
        out.why = shell_not_built(QymShellStage::Wall, "shell/result", "the wall left no body to name");
        return out;
    }
    out.made = std::move(made);
    out.why = qym_ok();
    return out;
}

/// WHETHER AN INWARD WALL KEEPS THE OUTSIDE OF THE BODY: every face left closed bounds the wall, so the box of the wall
/// holds the box of those faces. A thick solid of a wall past half the body came back as a body of its own inside it:
/// a cube of 20 opened at the top, walls of 10.5 inward, landed as 10.5 mm^3 and six faces.
static bool keeps_the_outside(const QymShape& body, const QymShape& made, const TopTools_ListOfShape& open) {
    Bnd_Box kept;
    for (TopExp_Explorer ex(body.shape, TopAbs_FACE); ex.More(); ex.Next()) {
        bool opened = false;
        for (TopTools_ListIteratorOfListOfShape it(open); it.More() && !opened; it.Next())
            opened = it.Value().IsSame(ex.Current());
        if (!opened) BRepBndLib::AddOptimal(ex.Current(), kept, Standard_False, Standard_False);
    }
    if (kept.IsVoid()) return true;
    Bnd_Box wall;
    BRepBndLib::Add(made.shape, wall, Standard_False);
    wall.Enlarge(SHELL_LOOSE_TOLERANCE);
    return !wall.IsOut(kept.CornerMin()) && !wall.IsOut(kept.CornerMax());
}

/// WHETHER A SHRUNK COPY STANDS `t` INSIDE THE BODY by its box: every point of a true shrink is `t` from the boundary,
/// so its box stands at least `t` inside the box of the body on each side; an offset past what the body holds turns
/// inside out and stands across its middle. A check that must hold, not one that proves the shrink sound.
static bool shrunk_inside(const TopoDS_Shape& body, const TopoDS_Shape& shrunk, double t, double same_point) {
    Bnd_Box outer;
    Bnd_Box inner;
    BRepBndLib::AddOptimal(body, outer, Standard_False, Standard_False);
    BRepBndLib::AddOptimal(shrunk, inner, Standard_False, Standard_False);
    if (outer.IsVoid() || inner.IsVoid()) return false;
    const gp_Pnt lo = outer.CornerMin();
    const gp_Pnt hi = outer.CornerMax();
    const gp_Pnt in_lo = inner.CornerMin();
    const gp_Pnt in_hi = inner.CornerMax();
    for (int k = 1; k <= 3; ++k)
        if (in_lo.Coord(k) < lo.Coord(k) + t - same_point || in_hi.Coord(k) > hi.Coord(k) - t + same_point)
            return false;
    return true;
}

/// Whether a wall of signed `offset` is a wall and not the blank handed back: inward it holds less than the body,
/// outward it holds other than the body - the wall alone, the body its cavity, which on a block holds less than the
/// block (a block 40 x 30 x 10 opened on top, a wall of 1 outward: 2743.46 of 12000 mm^3). A configuration of the thick
/// solid can report success and hand back the blank: measured on a block of 10 with one top edge rounded R1, opened at
/// the top, the walls of 0.2 to 0.9 inward came back with the volume of the block, where the next configuration builds
/// them. Held to "more than the body" outward, every outward wall was refused, and a wall centred on the surface kept
/// its inner half alone (2424 of 5167.46 mm^3 on that block).
static bool walled_the_way(const QymShape& body, const QymShape& made, double offset,
                           const TopTools_ListOfShape& open) {
    const double before = qym_exact_volume(body);
    const double after = qym_exact_volume(made);
    return offset < 0.0 ? after < before - 1e-6 && keeps_the_outside(body, made, open)
                        : std::abs(after - before) > 1e-6;
}

/// The thick solid of `body`, the faces `open` opened, by its history, or null when this configuration fails or hands
/// back a body its wall did not change.
static std::unique_ptr<QymShape> thick_solid(BRepOffsetAPI_MakeThickSolid& mk, const QymResultSpec& spec,
                                             const QymShape& body, double offset, const TopTools_ListOfShape& open) {
    mk.Build();
    if (!mk.IsDone() || mk.Shape().IsNull()) return nullptr;
    QymBuilderHistory history(mk);
    std::unique_ptr<QymShape> made = qym_result(history, mk.Shape(), spec);
    if (made && !walled_the_way(body, *made, offset, open)) return nullptr;
    return made;
}

/// Whether the round face `face` on `cylinder` faces away from its axis - the outside of a shaft or of the round of an
/// outer edge - rather than towards it, as the wall of a hole does; told by its normal at its middle.
static bool faces_out(const TopoDS_Face& face, const gp_Cylinder& cylinder) {
    const QymFaceMiddle middle = qym_face_middle(face);
    const gp_Dir axis = cylinder.Axis().Direction();
    const gp_Vec v(cylinder.Location(), middle.point);
    const gp_Vec radial = v - gp_Vec(axis) * v.Dot(gp_Vec(axis));
    return middle.normal.Dot(radial) > 0.0;
}

/// The angle under which two faces meeting along an edge meet tangentially, radians: the faces a fillet leaves meet to
/// rounding (about 1e-12), and an arc drawn to meet its neighbours at an angle meets them degrees off.
static const double QYM_TANGENT_ANGLE = 1e-4;

/// Whether the round `face` of `body` meets every face beside it along its straight edges tangentially: the round of an
/// edge, whose neighbours run on where it ends. Taken off, the faces it joined meet at a corner standing r + sqrt(2)
/// (t - r) from it, inside a wall of t >= r; an arc meeting its neighbours at an angle leaves a corner beyond that.
static bool rounds_an_edge(const TopoDS_Shape& body, const TopoDS_Face& face) {
    TopTools_IndexedDataMapOfShapeListOfShape faces_of;
    TopExp::MapShapesAndAncestors(body, TopAbs_EDGE, TopAbs_FACE, faces_of);
    bool any = false;
    for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next()) {
        const TopoDS_Edge edge = TopoDS::Edge(ex.Current());
        if (BRepAdaptor_Curve(edge).GetType() != GeomAbs_Line || !faces_of.Contains(edge)) continue;
        for (TopTools_ListIteratorOfListOfShape it(faces_of.FindFromKey(edge)); it.More(); it.Next()) {
            if (it.Value().IsSame(face)) continue;
            if (BRepLib::ContinuityOfFaces(edge, face, TopoDS::Face(it.Value()), QYM_TANGENT_ANGLE) < GeomAbs_G1)
                return false;
            any = true;
        }
    }
    return any;
}

/// The rounds of edges of `body` a wall of `thickness` inward swallows: cylinders not opened whose radius is at most
/// the thickness, their outside facing away from their axis (the round of an outer edge, not the wall of a hole), each
/// meeting its neighbours tangentially ([`rounds_an_edge`]).
static TopTools_ListOfShape swallowed_rounds(const TopoDS_Shape& body, const TopTools_ListOfShape& open,
                                             double thickness) {
    TopTools_ListOfShape out;
    for (TopExp_Explorer ex(body, TopAbs_FACE); ex.More(); ex.Next()) {
        const TopoDS_Face face = TopoDS::Face(ex.Current());
        bool opened = false;
        for (TopTools_ListIteratorOfListOfShape it(open); it.More(); it.Next())
            opened = opened || it.Value().IsSame(face);
        BRepAdaptor_Surface surface(face);
        if (opened || surface.GetType() != GeomAbs_Cylinder) continue;
        const gp_Cylinder cylinder = surface.Cylinder();
        if (faces_out(face, cylinder) && cylinder.Radius() <= thickness + 1e-9 && rounds_an_edge(body, face))
            out.Append(face);
    }
    return out;
}

/// ONE SET OF ATTEMPTS AT A WALL, for any shape it is handed: the body as it is, one solid of a body of several, the
/// unified copy of the body. `offset` is signed: below zero the wall goes inward.
static WallTry walls_of(const QymContext& cx, const QymShape& body, const TopTools_ListOfShape& open, double offset,
                        const QymGenerated& generated) {
    if (open.IsEmpty()) return wall_refused(shell_not_built(QymShellStage::Opening, "shell/faces", "no face to open"));
    QymResultSpec spec;
    spec.operands.push_back(QymOperand{&body, QymCarry::Everything, "shell"});
    spec.generated = generated;
    // THE FACES EXTENDED TO THEIR INTERSECTION where the rounded join rounds what was sharp: a block of 10 opened on
    // top, a wall of 2 outward, came out rounded at its corners (1268.1 mm^3) where the walls of a pro-CAD shell meet
    // sharp (14 x 14 x 12 - 1000 = 1352 mm^3). The rounded join stays where it adds no face: walled inward, a convex
    // body has no join to round, and the frame opened top and bottom with its rim rounded R1 left a face with no
    // triangles when its walls met by intersection (a mesh of 14379 of 19178.5 mm^3).
    BRepOffsetAPI_MakeThickSolid met;
    met.MakeThickSolidByJoin(body.shape, open, offset, SHELL_JOIN_TOLERANCE, BRepOffset_Skin, Standard_True,
                             Standard_False, GeomAbs_Intersection);
    std::unique_ptr<QymShape> sharp = thick_solid(met, spec, body, offset, open);
    {
        BRepOffsetAPI_MakeThickSolid rounded;
        rounded.MakeThickSolidByJoin(body.shape, open, offset, SHELL_JOIN_TOLERANCE);
        if (std::unique_ptr<QymShape> made = thick_solid(rounded, spec, body, offset, open)) {
            // and only a sound one: walls met by intersection have left a face with no triangles
            const bool rounds = sharp && qym_count(sharp->shape, TopAbs_FACE) < qym_count(made->shape, TopAbs_FACE) &&
                                BRepCheck_Analyzer(sharp->shape).IsValid();
            return wall_made(rounds ? std::move(sharp) : std::move(made));
        }
    }
    if (sharp) return wall_made(std::move(sharp));
    {
        // a looser tolerance, and the internal edges removed
        BRepOffsetAPI_MakeThickSolid loose;
        loose.MakeThickSolidByJoin(body.shape, open, offset, SHELL_LOOSE_TOLERANCE, BRepOffset_Skin, Standard_True,
                                   Standard_False, GeomAbs_Intersection, Standard_True);
        if (std::unique_ptr<QymShape> made = thick_solid(loose, spec, body, offset, open))
            return wall_made(std::move(made));
    }
    // BY HAND: a shrunk copy of the solid is cut out of it, and the faces to open are opened with a prism each. This
    // takes the case the thick solid always gives up on - a shell after a BLIND hole, where the face being removed
    // carries the rim of the pocket.
    // An outward wall has no shrunk copy to cut out: the body grown cut out of the body leaves nothing, and a wall made
    // of that was handed on as the outer half of a centred one.
    if (offset > 0.0)
        return wall_refused(shell_not_built(QymShellStage::Offset, "shell/offset", "the wall outward was not built"));
    // THE ROUNDS THE WALL SWALLOWS are taken off the copy that is shrunk: a convex round of radius r under a wall of t
    // >= r has its inner wall at the sharp corner the faces beside it meet at (that corner stands r + sqrt(2) (t - r)
    // >= t from the round), and the offset of the round itself has no surface - a wall of 10 inward of a block with an
    // upright edge rounded R4 was refused while a pro-CAD shell builds it.
    const TopTools_ListOfShape rounds = swallowed_rounds(body.shape, open, -offset);
    BRepAlgoAPI_Defeaturing plain;
    TopoDS_Shape inner = body.shape;
    if (!rounds.IsEmpty()) {
        qym_configure(plain, cx);
        plain.SetShape(body.shape);
        plain.AddFacesToRemove(rounds);
        plain.Build();
        if (plain.IsDone() && !plain.HasErrors() && !plain.Shape().IsNull()) inner = plain.Shape();
    }
    const bool plained = !inner.IsSame(body.shape);
    BRepOffsetAPI_MakeOffsetShape shrink;
    shrink.PerformByJoin(inner, offset, SHELL_JOIN_TOLERANCE, BRepOffset_Skin, Standard_False, Standard_False,
                         GeomAbs_Intersection);
    if (!shrink.IsDone() || shrink.Shape().IsNull())
        return wall_refused(shell_not_built(QymShellStage::Offset, "shell/offset", "the faces could not be offset"));
    TopoDS_Shape shrunk = shrink.Shape();
    if (shrunk.ShapeType() == TopAbs_SHELL) {
        // the offset hands a shell, which a boolean does not take
        ShapeFix_Solid fix;
        shrunk = fix.SolidFromShell(TopoDS::Shell(shrunk));
        if (shrunk.IsNull())
            return wall_refused(
                shell_not_built(QymShellStage::Offset, "shell/offset", "the offset shell did not close into a solid"));
    } else if (shrunk.ShapeType() != TopAbs_SOLID && shrunk.ShapeType() != TopAbs_COMPSOLID &&
               shrunk.ShapeType() != TopAbs_COMPOUND) {
        return wall_refused(
            shell_not_built(QymShellStage::Offset, "shell/offset", "the offset is neither a solid nor a shell"));
    }
    if (!shrunk_inside(body.shape, shrunk, -offset, cx.tolerances.same_point))
        return wall_refused(
            shell_not_built(QymShellStage::Offset, "shell/offset", "the walls are thicker than the body holds"));
    BRepAlgoAPI_Cut wall;
    if (!qym_boolean(wall, cx, body.shape, shrunk))
        return wall_refused(shell_not_built(QymShellStage::Wall, "shell/wall", "the shrunk copy could not be cut out"));
    // THE LABELS GO THROUGH EVERY STEP: the wall, then each opening cut in it. Carried through the wall alone and laid
    // on the body after the openings, the faces an opening touched - the rim of the open face - lost what they carried.
    QymBuilderHistory walled_by(wall);
    std::unique_ptr<QymShape> walled = qym_result(walled_by, wall.Shape(), spec);
    if (!walled) return wall_refused(shell_not_built(QymShellStage::Wall, "shell/wall", "the wall left no body"));
    const double depth = std::abs(offset) * 2.0;  // certainly through the wall: beyond it is already empty
    for (TopTools_ListIteratorOfListOfShape it(open); it.More(); it.Next()) {
        const QymFaceMiddle middle = qym_face_middle(TopoDS::Face(it.Value()));
        const gp_Vec n = middle.normal;
        if (!middle.has_normal())
            return wall_refused(
                shell_not_built(QymShellStage::Opening, "shell/opening", "a face to open has no normal"));
        // THE OPENING IS THE WALL OVER THE CAVITY: the image of the open face on the shrunk copy pushed out through
        // the wall. The open face itself pushed in took the tops of the side walls under its rim too: measured on a
        // block of 10 with one top edge rounded R1, opened at the top, a wall of 0.9 came out 42.4 mm^3 short, every
        // side wall notched 1.8 deep along the rim.
        TopoDS_Shape from = it.Value();
        double along = -depth;
        // the offset tells the image of a face as generated by it (its `Modified` list stood empty); both hand out one
        // list of their own, so it is copied before it is asked again
        TopoDS_Shape on_inner = it.Value();
        if (plained) {
            const TopTools_ListOfShape& modified = plain.Modified(it.Value());
            if (modified.Extent() == 1) on_inner = modified.First();
        }
        const TopTools_ListOfShape images = shrink.Generated(on_inner);
        if (offset < 0.0 && images.Extent() == 1 && images.First().ShapeType() == TopAbs_FACE) {
            from = images.First();
            along = depth;
        }
        BRepPrimAPI_MakePrism through(from, n * along);
        if (!through.IsDone())
            return wall_refused(shell_not_built(QymShellStage::Opening, "shell/opening",
                                                "the face to open could not be extruded through the wall"));
        BRepAlgoAPI_Cut opening;
        if (!qym_boolean(opening, cx, walled->shape, through.Shape()))
            return wall_refused(shell_not_built(QymShellStage::Opening, "shell/opening",
                                                "the opening could not be cut out of the walled body"));
        QymBuilderHistory opened_by(opening);
        QymResultSpec next;
        next.operands.push_back(QymOperand{walled.get(), QymCarry::Everything, "shell/opening"});
        // the opening meets the inner walls along the plane of the image and leaves each in two pieces on one plane;
        // they are glued back, or the next operation that merges faces renames them (measured: a hole through the
        // floor of a block shelled 0.5 renamed three inner walls)
        next.unify = QymUnify::Merge;
        walled = qym_result(opened_by, opening.Shape(), next);
        if (!walled) return wall_refused(shell_not_built(QymShellStage::Opening, "shell/opening", "nothing is left"));
    }
    return wall_made(std::move(walled));
}

/// The smallest label among the faces of `solid`, by the merge rule: what orders the solids of a body of several, so
/// a wall does not depend on where its solid comes in the walk.
static bool smallest_label(const QymShape& s, const TopoDS_Shape& solid, QymLabel& out) {
    bool any = false;
    for (TopExp_Explorer ex(solid, TopAbs_FACE); ex.More(); ex.Next()) {
        const QymLabel* label = s.faces.Seek(ex.Current());
        if (label == nullptr) continue;
        if (!any || qym_label_wins(*label, out)) out = *label;
        any = true;
    }
    return any;
}

/// A SOLID MADE OF COPIES IS SEVERAL SOLIDS: a pattern or a mirror gives a compound of separate solids, which the
/// offset cannot take at once (it crashed inside itself). The shell goes onto every solid, the faces to open onto the
/// solid that owns them; a solid with none goes through as it is.
static WallTry walls_per_solid(const QymContext& cx, const QymShape& body, const TopTools_ListOfShape& open,
                               double offset, const QymGenerated& generated) {
    std::vector<TopoDS_Shape> solids;
    for (TopExp_Explorer ex(body.shape, TopAbs_SOLID); ex.More(); ex.Next()) solids.push_back(ex.Current());
    if (solids.size() < 2) return wall_refused(shell_not_built(QymShellStage::Offset, "shell/solids", "one solid"));
    std::vector<size_t> order(solids.size());
    std::vector<QymLabel> key(solids.size(), qym_label_zero());
    std::vector<bool> keyed(solids.size(), false);
    for (size_t i = 0; i < solids.size(); ++i) {
        order[i] = i;
        keyed[i] = smallest_label(body, solids[i], key[i]);
    }
    std::stable_sort(order.begin(), order.end(), [&](size_t a, size_t b) {
        if (keyed[a] != keyed[b]) return static_cast<bool>(keyed[a]);
        return keyed[a] && qym_label_wins(key[a], key[b]);
    });
    std::vector<std::unique_ptr<QymShape>> parts;
    BRep_Builder bb;
    TopoDS_Compound all;
    bb.MakeCompound(all);
    for (const size_t i : order) {
        TopTools_ListOfShape mine;
        for (TopExp_Explorer fx(solids[i], TopAbs_FACE); fx.More(); fx.Next())
            for (TopTools_ListIteratorOfListOfShape it(open); it.More(); it.Next())
                if (it.Value().IsSame(fx.Current())) mine.Append(fx.Current());
        if (mine.IsEmpty()) {
            bb.Add(all, solids[i]);
            continue;
        }
        QymShape one(body);
        one.shape = solids[i];
        WallTry walled = walls_of(cx, one, mine, offset, generated);
        if (!walled.made) return walled;
        bb.Add(all, walled.made->shape);
        parts.push_back(std::move(walled.made));
    }
    // a label the recipe or the body gave goes on; a number a piece handed out is numbered anew across the compound,
    // since every piece numbered from the same start
    std::unique_ptr<QymShape> made = qym_born(all, [&](QymShape& q, QymCounters&) {
        const auto take = [&](TopAbs_ShapeEnum type, QymLabels QymShape::* labels) {
            TopTools_IndexedMapOfShape elements;
            TopExp::MapShapes(q.shape, type, elements);
            for (int k = 1; k <= elements.Extent(); ++k) {
                const QymLabel* given = nullptr;
                for (const std::unique_ptr<QymShape>& part : parts) {
                    const QymLabel* label = ((*part).*labels).Seek(elements(k));
                    if (label != nullptr && qym_label_is_recipe(*label)) given = label;
                }
                if (given == nullptr) given = (body.*labels).Seek(elements(k));
                if (given != nullptr) (q.*labels).Bind(elements(k), *given);
            }
        };
        take(TopAbs_FACE, &QymShape::faces);
        take(TopAbs_EDGE, &QymShape::edges);
    });
    return wall_made(std::move(made));
}

/// The faces of `unified` standing where the faces `open` of the body stood: a merged face takes the label of one of
/// its pieces, so the name of a face to open may not survive the merge, its place does.
static TopTools_ListOfShape found_again(const QymContext& cx, const TopoDS_Shape& unified,
                                        const TopTools_ListOfShape& open) {
    TopTools_ListOfShape out;
    TopTools_MapOfShape taken;
    for (TopTools_ListIteratorOfListOfShape it(open); it.More(); it.Next()) {
        GProp_GProps props;
        BRepGProp::SurfaceProperties(it.Value(), props);
        const TopoDS_Vertex middle = BRepBuilderAPI_MakeVertex(props.CentreOfMass());
        for (TopExp_Explorer ex(unified, TopAbs_FACE); ex.More(); ex.Next()) {
            if (taken.Contains(ex.Current())) continue;
            BRepExtrema_DistShapeShape d(middle, ex.Current());
            if (d.IsDone() && d.Value() < cx.tolerances.same_point) {
                out.Append(ex.Current());
                taken.Add(ex.Current());
                break;
            }
        }
    }
    return out;
}

/// EVERY WAY A WALL IS TRIED: the body as it is, each of its solids apart, its unified copy. Splitting faces leaves
/// coplanar pieces in a solid, and the offset does not converge on them; for a wall those seams mean nothing.
static WallTry shell_once(const QymContext& cx, const QymShape& body, const TopTools_ListOfShape& open, double offset,
                          const QymGenerated& generated) {
    WallTry first = walls_of(cx, body, open, offset, generated);
    if (first.made) return first;
    if (qym_count(body.shape, TopAbs_SOLID) > 1) {
        WallTry each = walls_per_solid(cx, body, open, offset, generated);
        if (each.made) return each;
    }
    ShapeUpgrade_UnifySameDomain unify(body.shape, Standard_True, Standard_True, Standard_False);
    unify.Build();
    if (unify.Shape().IsNull() || unify.Shape().IsSame(body.shape)) return first;
    QymToolsHistory merged(unify.History());
    QymResultSpec spec;
    spec.operands.push_back(QymOperand{&body, QymCarry::Everything, "shell/unified"});
    const std::unique_ptr<QymShape> unified = qym_result(merged, unify.Shape(), spec);
    if (!unified) return first;
    WallTry again = walls_of(cx, *unified, found_again(cx, unified->shape, open), offset, generated);
    return again.made ? std::move(again) : std::move(first);
}

extern "C" QymStatus qym_build_shell(const QymContext* cx, const QymShellAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("shell", [&]() -> QymStatus {
        const QymStatus need = qym_need("shell", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "shell");
        if (!qym_slice_ok(ask->open)) return qym_fault("shell", "null list of faces to open");
        if (!(ask->thickness > 0.0)) return qym_not_above_zero(QymSizeName::Thickness, "shell");
        if (ask->open.len == 0) return qym_nothing_named(QymNamed::Faces, "shell");
        const QymShape body = qym_own_copy(*ask->source);
        const QymByName by = qym_find_by_name(body, TopAbs_FACE, ask->open);
        const QymLostFacts lost = by.lost;
        const std::vector<TopoDS_Shape> found = qym_elements_of(by);
        if (found.empty()) return qym_names_lost(QymReason::FacesNotFound, lost, "shell/faces");
        TopTools_ListOfShape open;
        for (const TopoDS_Shape& f : found) open.Append(f);
        // THE INNER WALL IS NAMED AFTER ITS OUTER FACE: without a label of its own it took the label of the face it was
        // offset from and could not be told from it. Only a face with a name gives a wall one.
        const QymGenerated wall = [](const QymLabel& from, QymLabel& made) {
            if (from.kind != QymLabelKind::Named) return false;
            made = qym_role_after(QymFaceRole::ShellWall, 0, 0, from.name);
            return true;
        };
        const double t = ask->thickness;
        if (ask->side == QymShellSide::Centred) {
            // A WALL CENTRED ON THE SURFACE: the two halves the shell builds right - t / 2 outward and t / 2 inward
            // from the same surface - fused along it. Grown whole by t / 2 and then hollowed by t, the open face went
            // up by t / 2 with the rest and the hollowing took nothing out: a block 40 x 30 x 10 opened on top came out
            // 16055.5 mm^3, more than the 12000 of the block, with a wall standing 1 mm above the open face.
            WallTry outer = shell_once(*cx, body, open, 0.5 * t, QymGenerated{});
            if (!outer.made) return outer.why;
            WallTry inner = shell_once(*cx, body, open, -0.5 * t, wall);
            if (!inner.made) return inner.why;
            BRepAlgoAPI_Fuse halves;
            if (!qym_boolean(halves, *cx, outer.made->shape, inner.made->shape))
                return shell_not_built(QymShellStage::Halves, "shell/halves",
                                       "the two halves of the wall did not join");
            // the surface the halves met on is glued away: the side of a wall is one face, not two
            QymBuilderHistory history(halves);
            QymResultSpec spec;
            spec.operands.push_back(QymOperand{outer.made.get(), QymCarry::Everything, "shell/out"});
            spec.operands.push_back(QymOperand{inner.made.get(), QymCarry::RecipeOnly, "shell/in"});
            spec.unify = QymUnify::Merge;
            return qym_hand_out(qym_result(history, halves.Shape(), spec), out, "shell/result");
        }
        const double offset = ask->side == QymShellSide::Outward ? t : -t;
        WallTry walled = shell_once(*cx, body, open, offset, wall);
        if (!walled.made) {
            // tried first, then judged: a body of several shells is shelled solid by solid before it is refused
            uint32_t shells = 0;
            for (TopExp_Explorer ex(body.shape, TopAbs_SHELL); ex.More(); ex.Next()) ++shells;
            if (shells > 1) {
                QymReasonFacts facts = qym_facts();
                facts.shell_of_multi_shell_body.shells = shells;
                return qym_refuse_with(QymReason::ShellOfMultiShellBody, facts, "shell", "the shells were not walled");
            }
            return walled.why;
        }
        // A SHELL THAT HOLLOWED NOTHING IS NOT A SHELL. Measured on a 30 x 18 x 12 box: at a thickness of 12 the kernel
        // returned the blank itself, six faces, area 2232.00, and the node stood as built. A hollow part has strictly
        // less volume than the solid one.
        if (ask->side == QymShellSide::Inward) {
            const double before = qym_exact_volume(body);
            if (before > 1e-9 && qym_exact_volume(*walled.made) >= before - 1e-6)
                return shell_not_built(QymShellStage::Wall, "shell/wall", "the wall hollowed nothing");
        }
        return qym_hand_out(std::move(walled.made), out, "shell/result");
    });
}

// --- the thickening of a face ----------------------------------------------------------------------------------------

/// The tolerance the offset of a thickened face is built within.
constexpr double THICKEN_TOLERANCE = 1.0e-4;

/// THE LABELS OF A THICKENED PLATE, by its recipe: `from` (the faces it was raised from, in `source`) keeps each its
/// label, the face each generates is `Thickened` after it, and the wall an edge sweeps is `ThickenWall` after the
/// edge. On the thickening of a SHEET the offset reports no wall at all (measured: `Generated` and `Modified` empty
/// for 4 boundary edges of 4); a wall touches its face exactly along its own edge, which stays in the result, so it is
/// found by that adjacency - topology, not a coordinate.
static void label_plate(QymShape& q, const QymShape& source, const TopoDS_Shape& from, QymHistory& made) {
    for (TopExp_Explorer ex(from, TopAbs_FACE); ex.More(); ex.Next()) {
        const QymLabel own = label_of(source.faces, ex.Current());
        if (own.kind != QymLabelKind::Named) continue;
        if (!q.faces.IsBound(ex.Current())) q.faces.Bind(ex.Current(), own);
        for (TopTools_ListIteratorOfListOfShape it(made.Generated(ex.Current())); it.More(); it.Next())
            if (it.Value().ShapeType() == TopAbs_FACE && !q.faces.IsBound(it.Value()))
                q.faces.Bind(it.Value(), qym_role_after(QymFaceRole::Thickened, 0, 0, own.name));
    }
    TopTools_IndexedDataMapOfShapeListOfShape e2f;
    TopExp::MapShapesAndAncestors(q.shape, TopAbs_EDGE, TopAbs_FACE, e2f);
    for (TopExp_Explorer ex(from, TopAbs_EDGE); ex.More(); ex.Next()) {
        const QymLabel edge = label_of(source.edges, ex.Current());
        if (edge.kind != QymLabelKind::Named) continue;
        const QymLabel wall = qym_role_after(QymFaceRole::ThickenWall, 0, 0, edge.name);
        for (TopTools_ListIteratorOfListOfShape it(made.Generated(ex.Current())); it.More(); it.Next())
            if (it.Value().ShapeType() == TopAbs_FACE && !q.faces.IsBound(it.Value())) q.faces.Bind(it.Value(), wall);
        const int at = e2f.FindIndex(ex.Current());
        if (at < 1) continue;
        for (TopTools_ListIteratorOfListOfShape it(e2f.FindFromIndex(at)); it.More(); it.Next())
            if (!q.faces.IsBound(it.Value())) q.faces.Bind(it.Value(), wall);
    }
}

/// The history of a thickening by offset, asked of the offset itself.
struct OffsetMade : QymHistory {
    explicit OffsetMade(BRepOffset_MakeOffset& m) : mk(m) {}
    const TopTools_ListOfShape& Modified(const TopoDS_Shape& s) override { return mk.Modified(s); }
    const TopTools_ListOfShape& Generated(const TopoDS_Shape& s) override { return mk.Generated(s); }
    bool Removed(const TopoDS_Shape& s) override { return mk.IsDeleted(s); }
    BRepOffset_MakeOffset& mk;
};

/// THE PLATE of `from` (a face of `source`, or the whole of a sheet) offset by `thickness` into a closed solid: the
/// face, its offset copy and the sides, not a lone second surface.
static std::unique_ptr<QymShape> offset_plate(const QymShape& source, const TopoDS_Shape& from, double thickness) {
    BRepOffset_MakeOffset mk;
    mk.Initialize(from, thickness, THICKEN_TOLERANCE, BRepOffset_Skin, Standard_False, Standard_False, GeomAbs_Arc,
                  Standard_True);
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
        const QymLabel own = label_of(source.faces, face);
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
        const QymShape source = qym_own_copy(*ask->source);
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
        const QymShape other = itself ? QymShape() : qym_own_copy(*ask->join.into.body);
        const QymShape& into = itself ? source : other;
        BRepAlgoAPI_Fuse join;
        if (!qym_boolean(join, *cx, into.shape, plate->shape))
            return qym_refuse(QymReason::PlateNotJoined, "thicken/join", "the plate did not join the part");
        QymBuilderHistory history(join);
        QymResultSpec spec;
        spec.operands.push_back(QymOperand{&into, QymCarry::Everything, "thicken"});
        spec.operands.push_back(QymOperand{plate.get(), QymCarry::RecipeOnly, "thicken/plate"});
        spec.unify = QymUnify::Merge;
        return qym_hand_out(qym_result(history, join.Shape(), spec), out, "thicken/result");
    });
}

// --- faces offset into a sheet ---------------------------------------------------------------------------------------

/// THE RADIUS A ROUND FACE WOULD BE MOVED PAST: moved in by its radius a cylinder closes on its axis, past it it turns
/// inside out, and the offset answers only "no result". Which way the face moves is told by its normal at its middle:
/// away from the axis for the outside of a shaft, towards it for the wall of a hole. Below zero when none is.
static double past_radius(const std::vector<TopoDS_Shape>& faces, double dist) {
    for (const TopoDS_Shape& f : faces) {
        BRepAdaptor_Surface surface(TopoDS::Face(f));
        if (surface.GetType() != GeomAbs_Cylinder) continue;
        const gp_Cylinder cylinder = surface.Cylinder();
        const bool outward = faces_out(TopoDS::Face(f), cylinder);
        const double towards_axis = outward ? -dist : dist;
        const double r = cylinder.Radius();
        if (towards_axis >= r - 1e-9) return r;
    }
    return -1.0;
}

/// DID THE FACE GO THE DISTANCE, AND DOES IT FACE THE SAME WAY: the middle of `f0` moved `dist` along its normal lies
/// on `f1`, and `f1` points where `f0` did. A cylinder of radius 10 moved in by 12 comes back a cylinder of radius 2
/// turned inside out, its normal reversed, and is refused.
static bool went_the_distance(const TopoDS_Face& f0, const TopoDS_Face& f1, double dist) {
    const QymFaceMiddle middle = qym_face_middle(f0);
    const gp_Pnt p0 = middle.point;
    const gp_Vec n0 = middle.normal;
    if (!middle.has_normal()) return true;  // a degenerate middle tells nothing
    const gp_Pnt want = p0.Translated(n0 * dist);
    GeomAPI_ProjectPointOnSurf onto(want, BRep_Tool::Surface(f1));
    if (onto.NbPoints() == 0) return false;
    Standard_Real pu = 0.0;
    Standard_Real pv = 0.0;
    onto.LowerDistanceParameters(pu, pv);
    gp_Pnt p1;
    gp_Vec du;
    gp_Vec dv;
    BRepAdaptor_Surface(f1).D1(pu, pv, p1, du, dv);
    gp_Vec n1 = du.Crossed(dv);
    if (f1.Orientation() == TopAbs_REVERSED) n1.Reverse();
    return n1.Magnitude() > gp::Resolution() && n1.Dot(n0) > 0.0 &&
           p1.Distance(want) <= 1e-3 * std::max(1.0, std::abs(dist));
}

/// A SIMPLE OFFSET BUILT BY ITS OWN MODIFIER: `BRepOffset_SimpleOffset` run by a `BRepTools_Modifier` kept here, so the
/// image of every face and edge is asked of it. `BRepOffset_MakeSimpleOffset` runs the same modifier inside and answers
/// no image (measured: `Modified` null for every face of the top of a block lifted 5). A degenerated edge stays so.
struct SimpleOffset {
    BRepTools_Modifier mod;
    TopoDS_Shape result;
    SimpleOffset(const TopoDS_Shape& shell, double dist) : mod(shell) {
        mod.Perform(new BRepOffset_SimpleOffset(shell, dist, Precision::Confusion()));
        if (!mod.IsDone()) return;
        result = mod.ModifiedShape(shell);
        BRep_Builder bb;
        for (TopExp_Explorer ex(shell, TopAbs_EDGE); ex.More(); ex.Next())
            if (BRep_Tool::Degenerated(TopoDS::Edge(ex.Current())))
                bb.Degenerated(TopoDS::Edge(mod.ModifiedShape(ex.Current())), Standard_True);
    }
};

/// One face taken into the sheet: the face of the body, its copy, and the label the sheet gives it.
struct TakenFace {
    TopoDS_Shape source;
    std::unique_ptr<BRepBuilderAPI_Copy> copy;
    QymLabel label;
};

/// The face of `out` the taken face `t` became through `history`, checked to have gone the distance, labelled into
/// `faces`; false when it has no single image or did not go the distance. The face is read as it stands in `out`,
/// with the orientation `out` gives it: the image the history hands out may face the other way, and its normal read
/// reversed refused the top and the front of a block lifted 5 apart as turned inside out.
static bool label_one_moved(QymHistory& history, const TopoDS_Shape& out, const TakenFace& t, double dist,
                            QymLabels& faces) {
    TopTools_IndexedMapOfShape standing;
    TopExp::MapShapes(out, TopAbs_FACE, standing);
    const TopTools_ListOfShape& images = history.Modified(t.copy->Shape());
    if (images.Extent() != 1) return false;
    const int at = standing.FindIndex(images.First());
    if (at < 1) return false;
    const TopoDS_Face now = TopoDS::Face(standing(at));
    if (!went_the_distance(TopoDS::Face(t.copy->Shape()), now, dist)) return false;
    faces.Bind(now, t.label);
    return true;
}

/// The face of `out` each taken face became through `history`, as [`label_one_moved`] tells it; false when one did not
/// move.
static bool label_moved(QymHistory& history, const TopoDS_Shape& out, const std::vector<TakenFace>& taken, double dist,
                        QymLabels& faces) {
    for (const TakenFace& t : taken)
        if (!label_one_moved(history, out, t, dist, faces)) return false;
    return true;
}

extern "C" QymStatus qym_build_offset_faces(const QymContext* cx, const QymOffsetAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("offset faces", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("offset faces", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "offset faces");
        if (!qym_slice_ok(ask->faces)) return qym_fault("offset faces", "null list of faces");
        if (ask->faces.len == 0) return qym_nothing_named(QymNamed::Faces, "offset faces");
        // the body is only read: every face taken is copied with its surface before it is moved
        const QymShape& body = *ask->source;
        const QymByName by = qym_find_by_name(body, TopAbs_FACE, ask->faces);
        const QymLostFacts lost = by.lost;
        const std::vector<TopoDS_Shape> found = qym_elements_of(by);
        if (found.empty()) return qym_names_lost(QymReason::FacesNotFound, lost, "offset faces/faces");
        const double dist = ask->distance;
        const double radius = past_radius(found, dist);
        if (radius > 0.0) {
            QymReasonFacts facts = qym_facts();
            facts.offset_past_radius.radius = radius;
            return qym_refuse_with(QymReason::OffsetPastRadius, facts, "offset faces",
                                   "a round face moved past its axis");
        }
        BRep_Builder bb;
        TopoDS_Shell shell;
        bb.MakeShell(shell);
        std::vector<TakenFace> taken;
        for (const TopoDS_Shape& f : found) {
            TakenFace t;
            t.source = f;
            t.copy = std::make_unique<BRepBuilderAPI_Copy>(f);
            t.label = qym_role_after(QymFaceRole::Instance, 0, 0, label_of(body.faces, f).name);
            if (t.copy->Shape().IsNull()) continue;
            bb.Add(shell, t.copy->Shape());
            taken.push_back(std::move(t));
        }
        QymLabels faces;
        TopoDS_Shape result;
        // what moved each taken face: the offset of them all, or one of its own; none for a copy in place
        std::vector<SimpleOffset*> moved_by(taken.size(), nullptr);
        std::vector<std::unique_ptr<SimpleOffset>> alone;
        std::unique_ptr<SimpleOffset> together;
        if (std::abs(dist) < gp::Resolution()) {
            result = shell;
            for (const TakenFace& t : taken) faces.Bind(t.copy->Shape(), t.label);
        } else {
            // Faces meeting smoothly move as one sheet; faces meeting at a sharp edge - the top and the front of a
            // block - move apart, each a sheet of its own in one surface body. They hold together only when the sheet
            // they make is sound: at a sharp edge the shell tears.
            together = std::make_unique<SimpleOffset>(shell, dist);
            QymModifierHistory together_made(together->mod);
            if (!together->result.IsNull() && BRepCheck_Analyzer(together->result).IsValid() &&
                label_moved(together_made, together->result, taken, dist, faces)) {
                result = together->result;
                for (SimpleOffset*& by : moved_by) by = together.get();
            } else {
                faces.Clear();
                TopoDS_Compound apart;
                bb.MakeCompound(apart);
                for (size_t k = 0; k < taken.size(); ++k) {
                    TopoDS_Shell one;  // the simple offset takes a shell, not a bare face
                    bb.MakeShell(one);
                    bb.Add(one, taken[k].copy->Shape());
                    alone.push_back(std::make_unique<SimpleOffset>(one, dist));
                    SimpleOffset& own = *alone.back();
                    QymModifierHistory own_made(own.mod);
                    if (own.result.IsNull())
                        return qym_refuse(QymReason::EmptyResult, "offset faces/move", "a face could not be offset");
                    if (!label_one_moved(own_made, own.result, taken[k], dist, faces))
                        return qym_refuse(QymReason::EmptyResult, "offset faces/move",
                                          "a face did not go the distance or turned inside out");
                    moved_by[k] = &own;
                    for (TopExp_Explorer ex(own.result, TopAbs_FACE); ex.More(); ex.Next()) bb.Add(apart, ex.Current());
                }
                result = apart;
            }
        }
        if (result.IsNull() || !BRepCheck_Analyzer(result).IsValid())
            return qym_refuse(QymReason::EmptyResult, "offset faces/check",
                              "the sheet of the faces moved is not sound");
        // the face across each edge of a taken face in the body, carried by what took it: the copy, then its offset
        QymLabels beside;
        for (size_t k = 0; k < taken.size(); ++k) {
            QymBuilderHistory copied(*taken[k].copy);
            if (moved_by[k] == nullptr) {
                qym_note_beside(body, taken[k].source, copied, beside);
                continue;
            }
            QymModifierHistory offset(moved_by[k]->mod);
            QymChainHistory both(copied, offset);
            qym_note_beside(body, taken[k].source, both, beside);
        }
        std::unique_ptr<QymShape> made = qym_born(result, [&](QymShape& q, QymCounters&) {
            q.faces = faces;
            q.beside = beside;
        });
        return qym_hand_out(std::move(made), out, "offset faces/result");
    });
}
