// WALLS OF A THICKNESS: the shell of a body (faces opened, walls left) and the plate a face is thickened into. Each
// works on a copy of its own (`qym_own_copy`) or only reads its body, and lands its result through the naming door
// (`qym_result`, `qym_born`).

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

#include <algorithm>

#include "common.hpp"
#include "shell.hpp"


#include <NCollection_List.hxx>
#include <NCollection_Map.hxx>
#include "collections.hpp"

// --- the shell -------------------------------------------------------------------------------------------------------

/// The looser tolerance of the third configuration, with the internal edges removed: what the first two do not close.
constexpr double SHELL_LOOSE_TOLERANCE = 1.0e-2;

/// One attempt at a wall: the walled body, or why there is none.
struct WallTry {
    std::unique_ptr<QymShape> made;
    QymStatus why = qym_ok();
};

/// The mode the closed copy of a body is offset in by hand: the full mode of intersection, which heals a face vanishing
/// in the offset, or the older one, which does not.
enum class QymOffsetMode { Complete, Older };

/// The cause `error` of the kernel's offset as the refusal says it.
static QymOffsetCause offset_cause_of(BRepOffset_Error error) {
    switch (error) {
        case BRepOffset_BadNormalsOnGeometry: return QymOffsetCause::BadNormals;
        case BRepOffset_C0Geometry: return QymOffsetCause::C0Geometry;
        case BRepOffset_NotConnectedShell: return QymOffsetCause::NotConnected;
        case BRepOffset_CannotTrimEdges: return QymOffsetCause::CannotTrimEdges;
        case BRepOffset_CannotFuseVertices: return QymOffsetCause::CannotFuseVertices;
        case BRepOffset_CannotExtentEdge: return QymOffsetCause::CannotExtendEdge;
        case BRepOffset_MixedConnectivity: return QymOffsetCause::MixedConnectivity;
        case BRepOffset_DegeneratedFace: return QymOffsetCause::DegeneratedFace;
        case BRepOffset_NoOffsetFaces: return QymOffsetCause::NoOffsetFaces;
        case BRepOffset_NoError:
        case BRepOffset_UnknownError:
        case BRepOffset_NullOffset:
        case BRepOffset_UserBreak: return QymOffsetCause::Unsaid;
    }
    return QymOffsetCause::Unsaid;
}

/// A shell refused at `stage` with the cause the kernel's offset told.
static QymStatus shell_not_built_by(QymShellStage stage, BRepOffset_Error error, const char* where, const char* what) {
    QymReasonFacts facts = qym_facts();
    facts.shell_not_built.stage = stage;
    facts.shell_not_built.cause = offset_cause_of(error);
    return qym_refuse_with(QymReason::ShellNotBuilt, facts, where, what);
}

/// A shell refused at `stage` with no cause the kernel told.
static QymStatus shell_not_built(QymShellStage stage, const char* where, const char* what) {
    return shell_not_built_by(stage, BRepOffset_NoError, where, what);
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
static bool keeps_the_outside(const QymShape& body, const QymShape& made, const QymShapeList& open) {
    Bnd_Box kept;
    for (TopExp_Explorer ex(body.shape, TopAbs_FACE); ex.More(); ex.Next()) {
        bool opened = false;
        for (QymShapeList::Iterator it(open); it.More() && !opened; it.Next())
            opened = it.Value().IsSame(ex.Current());
        if (!opened) BRepBndLib::AddOptimal(ex.Current(), kept, false, false);
    }
    if (kept.IsVoid()) return true;
    Bnd_Box wall;
    BRepBndLib::Add(made.shape, wall, false);
    wall.Enlarge(SHELL_LOOSE_TOLERANCE);
    return !wall.IsOut(kept.CornerMin()) && !wall.IsOut(kept.CornerMax());
}

/// Whether a wall of signed `offset` is a wall and not the blank handed back - a solid, and inward it holds less than
/// the body, outward it holds other than the body - the wall alone, the body its cavity, which on a block holds less
/// than the block (a block 40 x 30 x 10 opened on top, a wall of 1 outward: 2743.46 of 12000 mm^3). A configuration of
/// the thick solid can report success and hand back the blank: measured on a block of 10 with one top edge rounded R1,
/// opened at the top, the walls of 0.2 to 0.9 inward came back with the volume of the block, where the next
/// configuration builds them. Held to "more than the body" outward, every outward wall was refused, and a wall centred
/// on the surface kept its inner half alone (2424 of 5167.46 mm^3 on that block).
static bool walled_the_way(const QymShape& made, const Walls& walls) {
    // a wall is a solid: the thick solid hands a block of 20 rounded R2 walled 0.5 outward as faces with no inside,
    // and the attempts after it take their turn
    if (qym_kind_of(made.shape) != QymBodyKind::Solid) return false;
    const double before = qym_exact_volume(walls.body, walls.lanes);
    const double after = qym_exact_volume(made, walls.lanes);
    return walls.offset < 0.0 ? after < before - 1e-6 && keeps_the_outside(walls.body, made, walls.open)
                              : std::abs(after - before) > 1e-6;
}

/// The thick solid of `body`, the faces `open` opened, by its history, or null when this configuration fails or hands
/// back a body its wall did not change.
static std::unique_ptr<QymShape> thick_solid(BRepOffsetAPI_MakeThickSolid& mk, const QymResultSpec& spec,
                                             const Walls& walls, BRepOffset_Error& told) {
    // the cause the kernel told of an offset that failed, kept for the refusal when no attempt builds
    if (mk.MakeOffset().Error() != BRepOffset_NoError) told = mk.MakeOffset().Error();
    if (!mk.IsDone() || mk.Shape().IsNull()) return nullptr;
    QymBuilderHistory history(mk);
    std::unique_ptr<QymShape> made = qym_result(history, mk.Shape(), spec);
    if (made && !walled_the_way(*made, walls)) return nullptr;
    return made;
}

/// The angle under which two faces meeting along an edge meet tangentially, radians: the faces a fillet leaves meet to
/// rounding (about 1e-12), and an arc drawn to meet its neighbours at an angle meets them degrees off.
static const double QYM_TANGENT_ANGLE = 1e-4;

/// Whether `face` of `body` is a rounding: it runs on tangentially into two faces beside it at least - the two lines
/// its rolling ball touched - whatever its surface and its edges (an arc's cylinder, a torus of a curved edge, a ball
/// of a corner, a B-spline of a varying radius or of a curve continuous in curvature). Taken off, the faces it joined
/// meet where they would without it.
static bool a_rounding(const QymShapeAncestors& faces_of, const TopoDS_Face& face) {
    // the faces it runs on into, each once: one side split in two edges is still one face
    QymShapeSet tangent;
    for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next()) {
        const TopoDS_Edge edge = TopoDS::Edge(ex.Current());
        if (BRep_Tool::Degenerated(edge) || !faces_of.Contains(edge)) continue;
        for (QymShapeList::Iterator it(faces_of.FindFromKey(edge)); it.More(); it.Next()) {
            if (it.Value().IsSame(face)) continue;
            if (BRepLib::ContinuityOfFaces(edge, face, TopoDS::Face(it.Value()), QYM_TANGENT_ANGLE) >= GeomAbs_G1)
                tangent.Add(it.Value());
        }
    }
    return tangent.Extent() >= 2;
}

/// The roundings of `body` a wall of signed `offset` swallows: faces not opened, each a rounding ([`a_rounding`]),
/// whose tightest radius toward the side the wall goes ([`qym_tightest_toward`]) is at most the wall - the convex
/// roundings of a wall inward, the concave ones of a wall outward; the wall of a hole a wall inward goes away from is
/// not among them. Their offsets turn inside out, and the faces they joined meet sharp inside the wall.
static QymShapeList swallowed_rounds(const QymContext& cx, const TopoDS_Shape& body, const QymShapeList& open,
                                     double offset) {
    QymShapeAncestors faces_of;
    TopExp::MapShapesAndAncestors(body, TopAbs_EDGE, TopAbs_FACE, faces_of);
    QymShapeList out;
    for (TopExp_Explorer ex(body, TopAbs_FACE); ex.More(); ex.Next()) {
        const TopoDS_Face face = TopoDS::Face(ex.Current());
        bool opened = false;
        for (QymShapeList::Iterator it(open); it.More(); it.Next())
            opened = opened || it.Value().IsSame(face);
        if (opened) continue;
        const std::optional<double> tightest = qym_tightest_toward(face, offset);
        if (tightest && *tightest <= std::abs(offset) + cx.tolerances.same_point && a_rounding(faces_of, face))
            out.Append(face);
    }
    return out;
}

/// Whether every face of `shape` is flat: the offset of such a body runs the kernel's full mode, which heals a face
/// that vanishes in the offset (a narrow bevel), where a curved face leaves it the older mode that does not.
static bool all_flat(const TopoDS_Shape& shape) {
    for (TopExp_Explorer ex(shape, TopAbs_FACE); ex.More(); ex.Next())
        if (BRepAdaptor_Surface(TopoDS::Face(ex.Current())).GetType() != GeomAbs_Plane) return false;
    return true;
}

/// ONE ATTEMPT OF THE KERNEL AT A WALL, its fault its own failure: an exception of the kernel inside it (a prism of no
/// length where a face open runs on tangentially, a map read for a face it never held, a fault of the boolean of its
/// edges) gives no wall, and the attempts after it are tried; let through, it ended the shell as a fault of the kernel
/// before any other way was tried (a block of 10 with an edge rounded R1, opened at its top and walled 0.5 inward, came
/// to a fault where the older mode builds it, 187.535 mm^3). Only the kernel's work runs inside: the bridge's own
/// history and labels of what it built run outside, so a fault of the bridge is told as one.
template <class Attempt>
static bool built(Attempt attempt) {
    try {
        OCC_CATCH_SIGNALS
        attempt();
        return true;
    } catch (Standard_Failure const&) {
        return false;
    }
}

/// THE WALL BY THE THICK SOLID of OCCT, the three ways it is asked in turn; none where all three give up.
///
/// THE FACES EXTENDED TO THEIR INTERSECTION where the rounded join rounds what was sharp: a block of 10 opened on top,
/// a wall of 2 outward, came out rounded at its corners (1268.1 mm^3) where the walls of a pro-CAD shell meet sharp (14
/// x 14 x 12 - 1000 = 1352 mm^3). The rounded join stays where it adds no face: walled inward, a convex body has no
/// join to round, and the frame opened top and bottom with its rim rounded R1 left a face with no triangles when its
/// walls met by intersection (a mesh of 14379 of 19178.5 mm^3).
static std::unique_ptr<QymShape> thick_walls(const Walls& walls, const QymResultSpec& spec, BRepOffset_Error& told) {
    const QymShape& body = walls.body;
    const QymShapeList& open = walls.open;
    const double offset = walls.offset;
    BRepOffsetAPI_MakeThickSolid met;
    std::unique_ptr<QymShape> sharp = built([&] {
        met.MakeThickSolidByJoin(body.shape, open, offset, SHELL_JOIN_TOLERANCE, BRepOffset_Skin, true, false,
                                 GeomAbs_Intersection);
        met.Build();
    }) ? thick_solid(met, spec, walls, told)
       : nullptr;
    {
        BRepOffsetAPI_MakeThickSolid rounded;
        std::unique_ptr<QymShape> made = built([&] {
            rounded.MakeThickSolidByJoin(body.shape, open, offset, SHELL_JOIN_TOLERANCE);
            rounded.Build();
        }) ? thick_solid(rounded, spec, walls, told)
           : nullptr;
        if (made) {
            // and only a sound one: walls met by intersection have left a face with no triangles
            const bool sharp_is_better = sharp &&
                                         qym_count(sharp->shape, TopAbs_FACE) < qym_count(made->shape, TopAbs_FACE) &&
                                         qym_sound(sharp->shape, walls.lanes);
            return sharp_is_better ? std::move(sharp) : std::move(made);
        }
    }
    if (sharp) return sharp;
    // a looser tolerance, and the internal edges removed
    BRepOffsetAPI_MakeThickSolid loose;
    const bool loosened = built([&] {
        loose.MakeThickSolidByJoin(body.shape, open, offset, SHELL_LOOSE_TOLERANCE, BRepOffset_Skin, true, false,
                                   GeomAbs_Intersection, true);
        loose.Build();
    });
    return loosened ? thick_solid(loose, spec, walls, told) : nullptr;
}

/// ONE SET OF ATTEMPTS AT A WALL, for any shape it is handed: the body as it is, one solid of a body of several, the
/// unified copy of the body. `offset` is signed: below zero the wall goes inward. THE WALL BY HAND: inward, a shrunk
/// copy of the solid cut out of it; outward, the solid cut out of a grown copy of it. The faces to open are offset by
/// nothing, so the copy meets the body there and the cut leaves them open, the walls at their rim their full thickness
/// whatever angle they meet the open face at - a bevel or a draft beside the open face keeps its wall. The roundings
/// the wall swallows are taken off the copy first: their offsets turn inside out, and the faces they joined meet sharp
/// inside the wall. This takes what the thick solid gives up on - a shell after a BLIND hole, where the face being
/// removed carries the rim of the pocket, a wall over roundings it swallows - on either side.
static WallTry by_hand(const QymContext& cx, const Walls& walls, const QymShapeList& rounds, const QymResultSpec& spec,
                       BRepOffset_Error told) {
    const QymShape& body = walls.body;
    const double offset = walls.offset;
    const bool outward = offset > 0.0;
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
    // A SEAM ON AN EDGE OF THE BODY leaves no closed copy: a plate 60 x 40 x 10 with bosses R8 standing on its side
    // faces, their seams on the lines where they meet those faces, offset by -2 came back done with no shape. The
    // closed faces are cut in three first, so no seam lies on an edge: the same plate walled 2 inward holds 12900.1
    // mm^3 of the 12899.9 drawn. The cut leaves the geometry as it is; the copy is cut out of the body as handed.
    ShapeUpgrade_ShapeDivideClosed divide(inner);
    divide.SetNbSplitPoints(2);
    const bool divided = divide.Perform() && divide.Status(ShapeExtend_DONE) && !divide.Result().IsNull();
    if (divided) inner = divide.Result();
    // the kernel's full mode heals a narrow face that vanishes in the offset; the fork runs it on curved faces too
    // (SetCompleteOnCurved). Where the full mode fails on a curved body, the older mode is tried, which does not heal.
    const bool flat = all_flat(inner);
    const auto offset_copy = [&](BRepOffset_MakeOffset& copy, const QymOffsetMode mode) {
        copy.Initialize(inner, offset, SHELL_JOIN_TOLERANCE, BRepOffset_Skin, mode == QymOffsetMode::Complete || flat,
                        false, GeomAbs_Intersection);
        copy.SetCompleteOnCurved(mode == QymOffsetMode::Complete && !flat);
        for (QymShapeList::Iterator it(walls.open); it.More(); it.Next()) {
            TopoDS_Shape on_inner = it.Value();
            if (plained) {
                const QymShapeList& modified = plain.Modified(it.Value());
                if (modified.Extent() == 1) on_inner = modified.First();
            }
            // an opened face the cut split, or whose edges it split, is looked up as rebuilt
            if (divided) on_inner = divide.GetContext()->Apply(on_inner);
            for (TopExp_Explorer face(on_inner, TopAbs_FACE); face.More(); face.Next())
                copy.SetOffsetOnFace(TopoDS::Face(face.Current()), 0.0);
        }
        return qym_offset_ran(copy);
    };
    BRepOffset_MakeOffset complete;
    BRepOffset_MakeOffset older;
    const bool by_complete = offset_copy(complete, QymOffsetMode::Complete);
    if (!by_complete && !flat) offset_copy(older, QymOffsetMode::Older);
    BRepOffset_MakeOffset& copy = by_complete || flat ? complete : older;
    if (!copy.IsDone() || copy.Shape().IsNull()) {
        const BRepOffset_Error error = copy.Error() != BRepOffset_NoError ? copy.Error() : told;
        return wall_refused(
            shell_not_built_by(QymShellStage::Offset, error, "shell/offset", "the faces could not be offset"));
    }
    const TopoDS_Shape other = qym_offset_solid(copy.Shape());
    if (other.IsNull()) {
        return wall_refused(
            shell_not_built(QymShellStage::Offset, "shell/offset", "the offset shell did not close into a solid"));
    }
    if (other.ShapeType() != TopAbs_SOLID && other.ShapeType() != TopAbs_COMPSOLID &&
        other.ShapeType() != TopAbs_COMPOUND) {
        return wall_refused(
            shell_not_built(QymShellStage::Offset, "shell/offset", "the offset is neither a solid nor a shell"));
    }
    // inward the shrunk copy is cut out of the body; outward the body is cut out of the grown copy
    BRepAlgoAPI_Cut wall;
    const bool cut = outward ? qym_boolean(wall, cx, other, body.shape, QymGaps::Kept)
                             : qym_boolean(wall, cx, body.shape, other, QymGaps::Kept);
    if (!cut) return wall_refused(shell_not_built(QymShellStage::Wall, "shell/wall", "the copy could not be cut out"));
    // the copy meets the body along the open faces and the walls beside them: their pieces on one plane are glued back
    QymBuilderHistory walled_by(wall);
    QymResultSpec merged = spec;
    merged.unify = QymUnify::Merge;
    std::unique_ptr<QymShape> walled = qym_result(walled_by, wall.Shape(), merged);
    if (!walled || !walled_the_way(*walled, walls))
        return wall_refused(shell_not_built(QymShellStage::Wall, "shell/wall", "the wall left no body"));
    return wall_made(std::move(walled));
}

/// THE WALLS OF `body` WITH `open` OPENED at the signed `offset`: the thick solid of the kernel where the wall swallows
/// no rounding, by hand otherwise or where the thick solid gave up, the thick solid again where the hand failed.
static WallTry walls_of(const QymContext& cx, const QymShape& body, const QymShapeList& open, double offset,
                        const QymGenerated& generated) {
    if (open.IsEmpty()) return wall_refused(shell_not_built(QymShellStage::Opening, "shell/faces", "no face to open"));
    QymResultSpec spec;
    spec.operands.push_back(QymOperand{&body, QymCarry::Everything, "shell"});
    spec.generated = generated;
    // A WALL THAT SWALLOWS A ROUNDING, either way, is built by hand from the first: the offset of a rounding of radius
    // r toward a wall of t >= r has no surface, and at t == r (a radius of nought, a degenerated offset) the thick
    // solid gives a body the checks refuse, while a pro-CAD shell builds a block with an upright edge rounded R2 walled
    // 2 inward with a sharp inner corner
    const QymShapeList rounds = swallowed_rounds(cx, body.shape, open, offset);
    BRepOffset_Error told = BRepOffset_NoError;
    const Walls walls{body, open, offset, cx.parallel};
    if (rounds.IsEmpty()) {
        if (std::unique_ptr<QymShape> made = thick_walls(walls, spec, told)) return wall_made(std::move(made));
    }
    WallTry by = by_hand(cx, walls, rounds, spec, told);
    // the roundings taken off and the wall still not built by hand: the thick solid has its turn too
    if (!by.made && !rounds.IsEmpty()) {
        if (std::unique_ptr<QymShape> made = thick_walls(walls, spec, told)) return wall_made(std::move(made));
    }
    // neither built: the lid taken off the skin of the whole body, which keeps every rounding at its own place
    if (!by.made) {
        std::unique_ptr<QymShape> made = qym_capped_walls(cx, walls, spec);
        if (made && walled_the_way(*made, walls)) return wall_made(std::move(made));
    }
    return by;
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
static WallTry walls_per_solid(const QymContext& cx, const QymShape& body, const QymShapeList& open,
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
        QymShapeList mine;
        for (TopExp_Explorer fx(solids[i], TopAbs_FACE); fx.More(); fx.Next())
            for (QymShapeList::Iterator it(open); it.More(); it.Next())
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
            QymShapeIndex elements;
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
static QymShapeList found_again(const QymContext& cx, const TopoDS_Shape& unified,
                                        const QymShapeList& open) {
    QymShapeList out;
    QymShapeSet taken;
    for (QymShapeList::Iterator it(open); it.More(); it.Next()) {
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
static WallTry shell_once(const QymContext& cx, const QymShape& body, const QymShapeList& open, double offset,
                          const QymGenerated& generated) {
    WallTry first = walls_of(cx, body, open, offset, generated);
    if (first.made) return first;
    if (qym_count(body.shape, TopAbs_SOLID) > 1) {
        WallTry each = walls_per_solid(cx, body, open, offset, generated);
        if (each.made) return each;
    }
    ShapeUpgrade_UnifySameDomain unify(body.shape, true, true, false);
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

/// THE FACES OPENED WITH THEIR TANGENT CHAIN: each face of `open` and every face of `body` running on from one of them
/// across an edge the two meet smoothly along (`qym_meets_smoothly`), grown as a wave - the rim of a box rounded
/// along its top edges opened with its top. A face asked twice is opened once.
static QymShapeList tangent_chain(const TopoDS_Shape& body, const QymShapeList& open) {
    QymShapeAncestors e2f;
    TopExp::MapShapesAndAncestors(body, TopAbs_EDGE, TopAbs_FACE, e2f);
    QymShapeSet taken;
    QymShapeList out;
    std::vector<TopoDS_Shape> wave;
    for (QymShapeList::Iterator it(open); it.More(); it.Next())
        if (taken.Add(it.Value())) {
            out.Append(it.Value());
            wave.push_back(it.Value());
        }
    while (!wave.empty()) {
        const TopoDS_Shape face = wave.back();
        wave.pop_back();
        for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next()) {
            const TopoDS_Edge edge = TopoDS::Edge(ex.Current());
            if (!e2f.Contains(edge) || BRep_Tool::Degenerated(edge)) continue;
            const QymShapeList& faces = e2f.FindFromKey(edge);
            const BRepAdaptor_Curve curve(edge);
            const double t = 0.5 * (curve.FirstParameter() + curve.LastParameter());
            if (faces.Extent() != 2 || !qym_meets_smoothly(edge, faces, t, curve.Value(t))) continue;
            for (QymShapeList::Iterator f(faces); f.More(); f.Next())
                if (taken.Add(f.Value())) {
                    out.Append(f.Value());
                    wave.push_back(f.Value());
                }
        }
    }
    return out;
}

/// THE BODY A SHELL IS BUILT ON: a copy of its own, its tolerances brought down to the ceiling of a result where they
/// stand past it and the body stays sound so - the offset reads the largest tolerance of a vertex as its own
/// (`BRepOffset_MakeOffset`, `EvalMax`) and judges by it which faces meet tangentially, so a body left at millimetres
/// by its blends takes the faces of a rounding for faces meeting at an angle. A body the bringing down breaks is
/// walled as it was handed.
static QymShape tightened(const QymContext& cx, const QymShape& source) {
    QymShape body = qym_own_copy(source);
    if (qym_largest_tolerance(body.shape) <= cx.tolerances.held) return body;
    QymShape tight = qym_own_copy(source);
    ShapeFix_ShapeTolerance limit;
    limit.LimitTolerance(tight.shape, Precision::Confusion(), cx.tolerances.held);
    if (!BRepCheck_Analyzer(tight.shape).IsValid()) return body;
    return tight;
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
        const QymShape body = tightened(*cx, *ask->source);
        // a wall not built on a body still looser than a result may be is said as that: the offset reads the largest
        // tolerance of a vertex of the body as its own and judges the faces tangent or not by it
        const double loose = qym_largest_tolerance(body.shape);
        const auto refused = [&](const QymStatus& why) {
            return loose > cx->tolerances.held
                       ? qym_refuse_over_ceiling(loose, cx->tolerances.held, "shell/tolerance",
                                                 "the body is too loose for its faces to be offset")
                       : why;
        };
        const QymByName by = qym_find_by_name(body, TopAbs_FACE, ask->open);
        const QymLostFacts lost = by.lost;
        const std::vector<TopoDS_Shape> found = qym_elements_of(by);
        if (found.empty()) return qym_names_lost(QymReason::FacesNotFound, lost, "shell/faces");
        if (ask->chain != QymChainReach::Tangent && ask->chain != QymChainReach::Asked)
            return qym_fault("shell", "a reach along tangent faces of no known form");
        QymShapeList open;
        for (const TopoDS_Shape& f : found) open.Append(f);
        if (ask->chain == QymChainReach::Tangent) open = tangent_chain(body.shape, open);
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
            if (!outer.made) return refused(outer.why);
            WallTry inner = shell_once(*cx, body, open, -0.5 * t, wall);
            if (!inner.made) return refused(inner.why);
            BRepAlgoAPI_Fuse halves;
            if (!qym_boolean(halves, *cx, outer.made->shape, inner.made->shape, QymGaps::Kept))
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
            return refused(walled.why);
        }
        // A SHELL THAT HOLLOWED NOTHING IS NOT A SHELL. Measured on a 30 x 18 x 12 box: at a thickness of 12 the kernel
        // returned the blank itself, six faces, area 2232.00, and the node stood as built. A hollow part has strictly
        // less volume than the solid one.
        if (ask->side == QymShellSide::Inward) {
            const double before = qym_exact_volume(body, cx->parallel);
            if (before > 1e-9 && qym_exact_volume(*walled.made, cx->parallel) >= before - 1e-6)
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
