// WALLS OF A THICKNESS: the shell of a body, its faces opened and walls left; the plate a face is thickened into is
// `thicken.cpp`'s. It works on a copy of its own (`qym_own_copy`) or only reads its body, and lands its result through
// the naming door (`qym_result`, `qym_born`).

#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRepAlgoAPI_Cut.hxx>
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
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <GProp_GProps.hxx>
#include <Precision.hxx>
#include <ShapeBuild_ReShape.hxx>
#include <ShapeFix_ShapeTolerance.hxx>
#include <ShapeFix_Solid.hxx>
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

#include "planes.hpp"
#include "common.hpp"
#include "build.hpp"
#include "shell.hpp"

#include <NCollection_List.hxx>
#include <NCollection_Map.hxx>
#include "collections.hpp"

// --- the shell -------------------------------------------------------------------------------------------------------

/// The looser tolerance of the third configuration, with the internal edges removed: what the first two do not close.
constexpr double SHELL_LOOSE_TOLERANCE = 1.0e-2;

/// The share of the body's volume an inward copy cut out of it by hand may stand outside it by: the copy and the cut
/// are measured apart, and of the shells of the checks of the bridge the most a copy inside its body stood out by was
/// 6.8e-9 of it; a copy run out through the front wall of a tray stood out by 1.36e-2 (95.5 of 7023.1 mm^3). The
/// measure holds for a copy of solids apart and turned outward, as the offset gives them; a copy standing out by less
/// than this share passes.
constexpr double SHELL_COPY_OUTSIDE = 1.0e-4;

/// One attempt at a wall: the walled body, or why there is none.
struct WallTry {
    std::unique_ptr<QymShape> made;
    QymStatus why = qym_ok();
    /// The inner edges asked rounded r - t that stay sharp in `made`.
    uint32_t inner_sharp = 0;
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
        if (!qym_listed(open, ex.Current())) BRepBndLib::AddOptimal(ex.Current(), kept, false, false);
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

/// The side of a flat face `face` across one of its straight edges: the plane beside it, and the line they share.
struct BevelSide {
    TopoDS_Face beside;
    gp_Dir normal;
    gp_Lin line;
    double length;
};

/// Whether the wall of signed `offset` swallows the flat strip `face` of `body`: a bevel, a plane of two long straight
/// sides each shared with a plane it meets at an angle, convex for a wall inward (concave outward). The offset planes
/// beside it meet before it, and the strip vanishes, where the wall t is past its width w over
/// tan(aA / 2) + tan(aB / 2), aA and aB the turns of its sides: a bevel of leg 1 of a block of 10, 45 deg each side,
/// is 1.414 wide and a wall of 2 inward swallows it (t (tan 22.5 deg) 2 = 1.657), one of leg 3 (4.243 wide) it does
/// not. Taken off the copy, the faces it joined meet sharp inside the wall. A long side on a face of `open` has no
/// wall on that side to meet: the wall keeps its thickness under the bevel there (a cavity of 256.03 mm^3), and the
/// strip stays; its short ends on an open face do not matter (the upright bevels of a block opened at its top go).
static bool a_bevel_swallowed(const QymContext& cx, const QymShapeAncestors& faces_of, const QymShapeList& open,
                              const TopoDS_Face& face, double offset) {
    const std::optional<gp_Dir> out = qym_plane_out(face);
    if (!out) return false;
    const gp_Dir normal = *out;
    std::vector<BevelSide> sides;
    for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next()) {
        const TopoDS_Edge edge = TopoDS::Edge(ex.Current());
        if (BRep_Tool::Degenerated(edge) || !faces_of.Contains(edge)) continue;
        BRepAdaptor_Curve curve(edge);
        if (curve.GetType() != GeomAbs_Line) continue;
        for (QymShapeList::Iterator it(faces_of.FindFromKey(edge)); it.More(); it.Next()) {
            if (it.Value().IsSame(face)) continue;
            const TopoDS_Face other = TopoDS::Face(it.Value());
            const std::optional<gp_Dir> beside = qym_plane_out(other);
            if (!beside) continue;
            const gp_Dir across = *beside;
            if (normal.Angle(across) < cx.tolerances.tangent) continue;
            const double length = curve.LastParameter() - curve.FirstParameter();
            sides.push_back(BevelSide{other, across, curve.Line(), length});
        }
    }
    if (sides.size() < 2) return false;
    // the two longest sides are the strip's; they run side by side
    std::sort(sides.begin(), sides.end(), [](const BevelSide& a, const BevelSide& b) { return a.length > b.length; });
    const BevelSide& a = sides[0];
    const BevelSide& b = sides[1];
    if (!a.line.Direction().IsParallel(b.line.Direction(), cx.tolerances.tangent)) return false;
    if (qym_listed(open, a.beside) || qym_listed(open, b.beside)) return false;
    // convex where the plane beside a side leans away from the strip: the way across the strip from that side,
    // in the plane of the strip, against the normal of the plane beside it
    const auto convex = [&](const BevelSide& side, const BevelSide& far) {
        const gp_Vec into(side.line.Location(), far.line.Location());
        const gp_Vec along(side.line.Direction());
        const gp_Vec inward = into - along * into.Dot(along);
        return inward.Dot(gp_Vec(side.normal)) < 0.0;
    };
    const bool wanted = offset < 0.0 ? convex(a, b) && convex(b, a) : !convex(a, b) && !convex(b, a);
    if (!wanted) return false;
    const double width = a.line.Distance(b.line.Location());
    const double turns = std::tan(0.5 * normal.Angle(a.normal)) + std::tan(0.5 * normal.Angle(b.normal));
    const double reach = std::abs(offset) * turns;
    return reach >= width;
}

/// The roundings and the bevels of `body` a wall of signed `offset` swallows ([`a_bevel_swallowed`]): faces not
/// opened, each a rounding ([`qym_a_rounding`]),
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
        if (qym_listed(open, face)) continue;
        const std::optional<double> tightest = qym_tightest_toward(face, offset);
        if (tightest && *tightest <= std::abs(offset) + cx.tolerances.same_point && qym_a_rounding(cx, faces_of, face))
            out.Append(face);
        else if (a_bevel_swallowed(cx, faces_of, open, face, offset))
            out.Append(face);
    }
    // THE CORNER PATCHES BETWEEN THEM: where a rounding of a foot R2 rolls round an upright R1, the B-spline patch of
    // the corner meets the roundings beside it 2.5 to 3.3 deg off tangent, is no rounding by `qym_a_rounding`, and
    // stays while its neighbours go - the defeaturing then projects on it for more than 13 minutes. A curved face,
    // neither a plane nor a cylinder, sharing an edge with a rounding taken off goes with it: the outline rounded so
    // defeatures in 1.09 s and walls 1.5 and 2 inward sound (2843 and 3658 mm^3)
    QymShapeSet taken;
    for (QymShapeList::Iterator it(out); it.More(); it.Next())
        taken.Add(it.Value());
    QymShapeList patches;
    for (TopExp_Explorer ex(body, TopAbs_FACE); ex.More(); ex.Next()) {
        const TopoDS_Face face = TopoDS::Face(ex.Current());
        if (taken.Contains(face) || qym_listed(open, face)) continue;
        const GeomAbs_SurfaceType kind = BRepAdaptor_Surface(face).GetType();
        if (kind == GeomAbs_Plane || kind == GeomAbs_Cylinder) continue;
        bool beside = false;
        for (TopExp_Explorer edges(face, TopAbs_EDGE); edges.More() && !beside; edges.Next()) {
            if (!faces_of.Contains(edges.Current())) continue;
            for (QymShapeList::Iterator it(faces_of.FindFromKey(edges.Current())); it.More(); it.Next())
                beside = beside || (!it.Value().IsSame(face) && taken.Contains(it.Value()));
        }
        if (beside) patches.Append(face);
    }
    out.Append(patches);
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
/// a wall of 2 outward, came out rounded at its corners (1268.1 mm^3) where walls offset from sharp edges meet sharp
/// (14 x 14 x 12 - 1000 = 1352 mm^3). The rounded join stays where it adds no face: walled inward, a convex body has no
/// join to round, and the frame opened top and bottom with its rim rounded R1 left a face with no triangles when its
/// walls met by intersection (a mesh of 14379 of 19178.5 mm^3).
static std::unique_ptr<QymShape> thick_walls(const Walls& walls, const QymResultSpec& spec, BRepOffset_Error& told) {
    const QymShape& body = walls.body;
    const QymShapeList& open = walls.open;
    const double offset = walls.offset;
    // a stop asked of the call is heard inside each offset: the shell ends there, no other way is tried after it
    occ::handle<QymProgress> progress = new QymProgress(walls.stop);
    const auto heard = [](BRepOffsetAPI_MakeThickSolid& mk) {
        if (mk.MakeOffset().Error() == BRepOffset_UserBreak) throw QymStopped();
    };
    BRepOffsetAPI_MakeThickSolid met;
    const bool met_built = built([&] {
        met.MakeThickSolidByJoin(body.shape, open, offset, SHELL_JOIN_TOLERANCE, BRepOffset_Skin, true, false,
                                 GeomAbs_Intersection, false, progress->Start());
        met.Build();
    });
    heard(met);
    std::unique_ptr<QymShape> sharp = met_built ? thick_solid(met, spec, walls, told) : nullptr;
    {
        BRepOffsetAPI_MakeThickSolid rounded;
        const bool rounded_built = built([&] {
            rounded.MakeThickSolidByJoin(body.shape, open, offset, SHELL_JOIN_TOLERANCE, BRepOffset_Skin, false, false,
                                         GeomAbs_Arc, false, progress->Start());
            rounded.Build();
        });
        heard(rounded);
        std::unique_ptr<QymShape> made = rounded_built ? thick_solid(rounded, spec, walls, told) : nullptr;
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
                                   GeomAbs_Intersection, true, progress->Start());
        loose.Build();
    });
    heard(loose);
    return loosened ? thick_solid(loose, spec, walls, told) : nullptr;
}

/// THE HISTORY OF A WALL BY HAND: what the cut made of each face of the body, and the faces of the wall each face of
/// the body generates - the faces of the cut its offset copy became, carried through the roundings taken off the copy
/// and the closed faces cut. The cut alone generates nothing: the copy is no operand of it. A face opened generates no
/// wall; its rim is what the cut made of it.
struct WallByHand : QymHistory {
    explicit WallByHand(BRepAlgoAPI_Cut& wall) : cut(wall) {}
    const QymShapeList& Modified(const TopoDS_Shape& s) override { return cut.Modified(s); }
    const QymShapeList& Generated(const TopoDS_Shape& s) override {
        const QymShapeList* found = born.Seek(s);
        return found != nullptr ? *found : cut.Generated(s);
    }
    bool Removed(const TopoDS_Shape& s) override { return cut.Removed(s); }
    /// The wall `image` of the cut generated by the face `face` of the body.
    void Born(const TopoDS_Shape& face, const TopoDS_Shape& image) {
        QymShapeList* list = born.ChangeSeek(face);
        if (list == nullptr) list = born.Bound(face, QymShapeList());
        for (QymShapeList::Iterator it(*list); it.More(); it.Next())
            if (it.Value().IsSame(image)) return;
        list->Append(image);
    }
    QymBuilderHistory cut;
    QymShapeMap<QymShapeList> born;
};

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
    const QymTakenOff plain = qym_taken_off(cx, body.shape, rounds);
    TopoDS_Shape inner = plain.shape;
    // the closed faces cut so no seam lies on an edge (`qym_divided_closed`); the copy is cut out of the body as handed
    const QymDividedClosed divided = qym_divided_closed(inner);
    inner = divided.shape;
    // the kernel's full mode heals a narrow face that vanishes in the offset; the fork runs it on curved faces too
    // (SetCompleteOnCurved). Where the full mode fails on a curved body, the older mode is tried, which does not heal.
    const bool flat = all_flat(inner);
    const auto offset_copy = [&](BRepOffset_MakeOffset& copy, const QymOffsetMode mode) {
        copy.Initialize(inner, offset, SHELL_JOIN_TOLERANCE, BRepOffset_Skin, mode == QymOffsetMode::Complete || flat,
                        false, GeomAbs_Intersection);
        copy.SetCompleteOnCurved(mode == QymOffsetMode::Complete && !flat);
        // every image of an opened face, as the roundings taken off and the cut of the closed faces left it
        for (QymShapeList::Iterator it(walls.open); it.More(); it.Next()) {
            const QymShapeList images = plain.images(it.Value());
            for (QymShapeList::Iterator image(images); image.More(); image.Next())
                for (TopExp_Explorer face(qym_after_cut(divided, image.Value()), TopAbs_FACE); face.More(); face.Next())
                    copy.SetOffsetOnFace(TopoDS::Face(face.Current()), 0.0);
        }
        return qym_offset_ran(copy, walls.stop);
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
    // AN INWARD COPY LIES INSIDE THE BODY, meeting it at the open faces only: the cut takes the copy away whole, the
    // wall the body less the copy. A copy run out through a wall cuts that wall through and leaves it open.
    if (!outward) {
        const double whole = qym_exact_volume(body, walls.lanes);
        const double outside =
            qym_solids_volume(wall.Shape(), walls.lanes) - (whole - qym_solids_volume(other, walls.lanes));
        if (outside > SHELL_COPY_OUTSIDE * whole)
            return wall_refused(shell_not_built(QymShellStage::Offset, "shell/offset",
                                                "the offset copy runs out through a wall of the body"));
    }
    // the copy meets the body along the open faces and the walls beside them: their pieces on one plane are glued back
    WallByHand walled_by(wall);
    for (TopExp_Explorer fx(body.shape, TopAbs_FACE); fx.More(); fx.Next()) {
        if (qym_listed(walls.open, fx.Current())) continue;
        // the face on the copy: as the roundings taken off left it, as the cut of the closed faces rebuilt it
        const QymShapeList on_copy = plain.images(fx.Current());
        for (QymShapeList::Iterator it(on_copy); it.More(); it.Next())
            for (TopExp_Explorer piece(qym_after_cut(divided, it.Value()), TopAbs_FACE); piece.More(); piece.Next())
                for (QymShapeList::Iterator g(copy.Generated(piece.Current())); g.More(); g.Next()) {
                    const QymShapeList& images = wall.Modified(g.Value());
                    if (images.IsEmpty() && !wall.IsDeleted(g.Value())) walled_by.Born(fx.Current(), g.Value());
                    for (QymShapeList::Iterator w(images); w.More(); w.Next()) walled_by.Born(fx.Current(), w.Value());
                }
    }
    QymResultSpec merged = spec;
    merged.unify = QymUnify::Merge;
    std::unique_ptr<QymShape> walled = qym_result(walled_by, wall.Shape(), merged);
    if (!walled || !walled_the_way(*walled, walls))
        return wall_refused(shell_not_built(QymShellStage::Wall, "shell/wall", "the wall left no body"));
    // the roundings taken off where the wall is thinner than part of them: their inner edge rounded r - t there
    if (!rounds.IsEmpty()) {
        // the inner edges of the roundings taken off; one left on the copy has a wall of its own
        QymShapeList off;
        for (QymShapeList::Iterator it(rounds); it.More(); it.Next())
            if (plain.images(it.Value()).IsEmpty()) off.Append(it.Value());
        InnerRounded rounded = qym_inner_rounded(cx, InnerAsk{walls, off, *walled, spec});
        if (rounded.made && walled_the_way(*rounded.made, walls)) return wall_made(std::move(rounded.made));
        // the wall stands with its inner edges sharp where their rounding was not built: said beside the body
        WallTry sharp = wall_made(std::move(walled));
        sharp.inner_sharp = rounded.asked;
        return sharp;
    }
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
    // solid gives a body the checks refuse, while a block with an upright edge rounded R2 walled 2 inward has a sharp
    // inner corner
    const QymShapeList rounds = swallowed_rounds(cx, body.shape, open, offset);
    BRepOffset_Error told = BRepOffset_NoError;
    const Walls walls{body, open, offset, cx.parallel, cx.stop};
    // a thick solid that came back broken is kept only for when the wall by hand builds nothing: the triangle 60 x 10
    // with bosses R8 at its corners opened at its top came back as a broken 25657 mm^3 by the sharp join, which no
    // healing mends, where the wall by hand builds it sound, 11514.7 mm^3; where the hand builds nothing, the broken
    // one goes on to be mended as before
    std::unique_ptr<QymShape> broken;
    if (rounds.IsEmpty()) {
        std::unique_ptr<QymShape> made = thick_walls(walls, spec, told);
        if (made && qym_sound(made->shape, walls.lanes)) return wall_made(std::move(made));
        broken = std::move(made);
    }
    WallTry by = by_hand(cx, walls, rounds, spec, told);
    if (!by.made && broken) return wall_made(std::move(broken));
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
    uint32_t inner_sharp = 0;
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
        // the memos of the whole body - its volume among them - are not this solid's
        qym_forget_memos(one);
        WallTry walled = walls_of(cx, one, mine, offset, generated);
        if (!walled.made) return walled;
        inner_sharp += walled.inner_sharp;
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
    WallTry each = wall_made(std::move(made));
    each.inner_sharp = inner_sharp;
    return each;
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
    // A SEAM AN EDGE RUNS ON FROM moved to the eighth of a turn farthest from every corner of its face: a plate with a
    // half-boss R8 on its back edge, its seam on one end of its foot rounding R1, is refused by every way of the wall;
    // the seam a quarter turn on, it is walled
    std::vector<TopoDS_Edge> every;
    for (TopExp_Explorer ex(body.shape, TopAbs_EDGE); ex.More(); ex.Next()) every.push_back(TopoDS::Edge(ex.Current()));
    if (const std::unique_ptr<QymShape> turned =
            qym_blend_seams_moved_off(cx, body, every, QymSeamTurn::FarthestFromCorners, QYM_SEAM_ON_END)) {
        WallTry moved = walls_of(cx, *turned, found_again(cx, turned->shape, open), offset, generated);
        if (moved.made) return moved;
    }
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
    QymShape body = qym_own_copy(cx, source);
    if (qym_largest_tolerance(body.shape) <= cx.tolerances.held) return body;
    QymShape tight = qym_held_copy(cx, source);
    if (!BRepCheck_Analyzer(tight.shape).IsValid()) return body;
    return tight;
}

/// THE WALL OF `body` AS `ask` ASKS IT, handed out to `out`, its notes in `notes`; or why not.
static QymStatus wall_on(const QymContext& cx, const QymShellAsk& ask, const QymShape& body, QymShape** out,
                         QymShellNotes* notes) {
    const QymByName by = qym_find_by_name(body, TopAbs_FACE, ask.open);
    const QymLostFacts lost = by.lost;
    const std::vector<TopoDS_Shape> found = qym_elements_of(by);
    if (found.empty()) return qym_names_lost(QymReason::FacesNotFound, lost, "shell/faces");
    if (ask.chain != QymChainReach::Tangent && ask.chain != QymChainReach::Asked)
        return qym_fault("shell", "a reach along tangent faces of no known form");
    QymShapeList open;
    for (const TopoDS_Shape& f : found) open.Append(f);
    if (ask.chain == QymChainReach::Tangent) open = tangent_chain(body.shape, open);
    // THE INNER WALL IS NAMED AFTER ITS OUTER FACE: without a label of its own it took the label of the face it was
    // offset from and could not be told from it. Only a face with a name gives a wall one.
    const QymGenerated wall = [](const QymLabel& from, QymLabel& made) {
        if (from.kind != QymLabelKind::Named) return false;
        made = qym_role_after(QymFaceRole::ShellWall, 0, 0, from.name);
        return true;
    };
    const double t = ask.thickness;
    if (ask.side == QymShellSide::Centred) {
        // A WALL CENTRED ON THE SURFACE: the two halves the shell builds right - t / 2 outward and t / 2 inward
        // from the same surface - fused along it. Grown whole by t / 2 and then hollowed by t, the open face went
        // up by t / 2 with the rest and the hollowing took nothing out: a block 40 x 30 x 10 opened on top came out
        // 16055.5 mm^3, more than the 12000 of the block, with a wall standing 1 mm above the open face.
        WallTry outer = shell_once(cx, body, open, 0.5 * t, QymGenerated{});
        if (!outer.made) return outer.why;
        WallTry inner = shell_once(cx, body, open, -0.5 * t, wall);
        if (!inner.made) return inner.why;
        BRepAlgoAPI_Fuse halves;
        if (!qym_boolean(halves, cx, outer.made->shape, inner.made->shape, QymGaps::Kept))
            return shell_not_built(QymShellStage::Halves, "shell/halves",
                                   "the two halves of the wall did not join");
        // the surface the halves met on is glued away: the side of a wall is one face, not two
        QymBuilderHistory history(halves);
        QymResultSpec spec;
        spec.operands.push_back(QymOperand{outer.made.get(), QymCarry::Everything, "shell/out"});
        spec.operands.push_back(QymOperand{inner.made.get(), QymCarry::RecipeOnly, "shell/in"});
        spec.unify = QymUnify::Merge;
        const QymStatus handed = qym_hand_out(qym_result(history, halves.Shape(), spec), out, "shell/result");
        if (qym_is_ok(handed)) notes->inner_sharp = outer.inner_sharp + inner.inner_sharp;
        return handed;
    }
    const double offset = ask.side == QymShellSide::Outward ? t : -t;
    WallTry walled = shell_once(cx, body, open, offset, wall);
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
    if (ask.side == QymShellSide::Inward) {
        const double before = qym_exact_volume(body, cx.parallel);
        if (before > 1e-9 && qym_exact_volume(*walled.made, cx.parallel) >= before - 1e-6)
            return shell_not_built(QymShellStage::Wall, "shell/wall", "the wall hollowed nothing");
    }
    const uint32_t inner_sharp = walled.inner_sharp;
    const QymStatus handed = qym_hand_out(std::move(walled.made), out, "shell/result");
    if (qym_is_ok(handed)) notes->inner_sharp = inner_sharp;
    return handed;
}

extern "C" QymStatus qym_build_shell(const QymContext* cx, const QymShellAsk* ask, QymShape** out,
                                     QymShellNotes* notes) noexcept {
    if (out != nullptr) *out = nullptr;
    if (notes != nullptr) *notes = QymShellNotes{0};
    return qym_guarded("shell", [&]() -> QymStatus {
        const QymStatus need = qym_need(
            "shell", {{"null context", cx}, {"null request", ask}, {"null output", out}, {"null notes", notes}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "shell");
        if (!qym_slice_ok(ask->open)) return qym_fault("shell", "null list of faces to open");
        if (!(ask->thickness > 0.0)) return qym_not_above_zero(QymSizeName::Thickness, "shell");
        if (ask->open.len == 0) return qym_nothing_named(QymNamed::Faces, "shell");
        const QymShape body = tightened(*cx, *ask->source);
        const QymStatus first = wall_on(*cx, *ask, body, out, notes);
        // A WALL NOT BUILT ON A BODY LOOSER THAN A RESULT MAY BE is tried on its copy held to that ceiling, only to
        // tell the cause: built there, the looseness of the body refuses it; not built there either, the wall itself (a
        // box of 10 walled 6 inward is no wall on any body, its tolerance whatever)
        const double loose = qym_largest_tolerance(body.shape);
        // only a wall the offset did not build is tried so: a face lost or a stop asked is no question of looseness
        if (qym_is_ok(first) || loose <= cx->tolerances.held || first.reason != QymReason::ShellNotBuilt) return first;
        QymShape* tried = nullptr;
        QymShellNotes tried_notes{0};
        const QymStatus held = wall_on(*cx, *ask, qym_held_copy(*cx, *ask->source), &tried, &tried_notes);
        delete tried;
        if (!qym_is_ok(held)) return first;
        return qym_refuse_past_ceiling(QymPastCeiling{QymPastWhose::Body, loose, cx->tolerances.held},
                                       "shell/tolerance",
                                       "the body is too loose for its faces to be offset; its copy held walls");
    });
}
