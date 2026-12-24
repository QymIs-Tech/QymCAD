// FILLETS AND CHAMFERS OF NAMED EDGES: `qym_build_fillet` and `qym_build_chamfer`. One builds a blend at the size
// asked or refuses in words; the step back, the limiting construction and the edge-by-edge trials are the door's.
// A blend that meets the seam of a round face at the end of an edge is tried on the body with that seam moved half a
// turn away (`blend_seams.cpp`), and every result is checked to stand inside its body and, a solid's, keep a volume. A
// sheet takes a blend as a solid does.

#include "blend_job.hpp"
#include "blend_tools.hpp"
#include "build.hpp"

#include <BRepAdaptor_Curve.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepCheck_Result.hxx>
#include <BRepFilletAPI_MakeChamfer.hxx>
#include <BRepFilletAPI_MakeFillet.hxx>
#include <ChFiDS_ErrorStatus.hxx>
#include <BRep_Tool.hxx>
#include <NCollection_Array1.hxx>
#include <TopExp.hxx>
#include <gp_Pnt2d.hxx>
#include <TopoDS_Shape.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedDataMap.hxx>
#include <NCollection_IndexedMap.hxx>
#include <TopoDS.hxx>

#include <OSD_Parallel.hxx>

#include <algorithm>
#include <cmath>
#include <type_traits>
#include <map>
#include <set>
#include <string>
#include <NCollection_List.hxx>
#include <NCollection_Map.hxx>
#include "collections.hpp"

namespace qym_blend {

/// The reference face of a chamfer of two legs or of a leg and an angle, or null for the symmetric form.
const QymReferenceFace* reference_of(const QymChamferSize& size) {
    switch (size.tag) {
        case QymChamferSizeTag::TwoLegs: return &size.two_legs.from;
        case QymChamferSizeTag::LegAndAngle: return &size.leg_and_angle.from;
        case QymChamferSizeTag::Equal: return nullptr;
    }
    return nullptr;
}

/// The faces of `body` labelled with the document's name `name`.
std::vector<TopoDS_Face> faces_named(const QymShape& body, QymName name) {
    std::vector<TopoDS_Face> out;
    for (const QymFoundByName& one : qym_find_by_name(body, TopAbs_FACE, name).found)
        out.push_back(TopoDS::Face(one.element));
    return out;
}

/// WHAT THE KERNEL TOLD OF A BLEND IT DID NOT BUILD: the stage it came to - a vertex where the blends could not be
/// joined first, then the cause of the first faulty chain of edges that has one - and what it told of each edge asked,
/// one place an edge asked.
struct BlendFaults {
    QymBlendCame stage = QymBlendCame::NotBuilt;
    std::vector<QymEdgeFault> at;
};

/// The fault of an edge of a chain the kernel gave this status; `Unsaid` for one it gave no cause.
QymEdgeFault fault_of(ChFiDS_ErrorStatus status) {
    switch (status) {
        case ChFiDS_StartsolFailure: return QymEdgeFault::NoStart;
        case ChFiDS_WalkingFailure: return QymEdgeFault::WalkStopped;
        case ChFiDS_TwistedSurface: return QymEdgeFault::Twisted;
        case ChFiDS_StripesCross: return QymEdgeFault::Crossing;
        case ChFiDS_FaceEaten: return QymEdgeFault::FaceEaten;
        case ChFiDS_Ok:
        case ChFiDS_Error: return QymEdgeFault::Unsaid;
    }
    return QymEdgeFault::Unsaid;
}

/// The stage a blend came to where the fault of an edge is `fault`; `NotBuilt` where the kernel gave no cause.
QymBlendCame stage_at(QymEdgeFault fault) {
    switch (fault) {
        case QymEdgeFault::NoStart: return QymBlendCame::NoStart;
        case QymEdgeFault::WalkStopped: return QymBlendCame::WalkStopped;
        case QymEdgeFault::Twisted: return QymBlendCame::Twisted;
        case QymEdgeFault::Corner: return QymBlendCame::Corner;
        case QymEdgeFault::Crossing: return QymBlendCame::Crossing;
        case QymEdgeFault::FaceEaten: return QymBlendCame::FaceEaten;
        case QymEdgeFault::NotSound: return QymBlendCame::NotSound;
        case QymEdgeFault::OverCeiling: return QymBlendCame::OverCeiling;
        case QymEdgeFault::Clear:
        case QymEdgeFault::Unsaid: return QymBlendCame::NotBuilt;
    }
    return QymBlendCame::NotBuilt;
}

/// WHAT THE KERNEL TELLS OF THE BLEND `mk` DID NOT BUILD, read in one pass: each faulty vertex names the edges asked
/// that meet at it (`Corner`), each faulty chain the edges asked it holds (by `IsSame`, so every piece of an edge cut
/// in two answers to its place), with its status; an edge named twice keeps what was told of it first. The index of a
/// faulty chain and of an edge in it is checked against what the builder holds before it is read: one past them carries
/// no spine and is dereferenced unchecked by the kernel. Reported behaviour: a rounding refused read its faulty chain
/// past the chains held and the program fell.
template <class Maker>
BlendFaults faults_of(const Maker& mk, const BlendEdges& found, size_t asked) {
    BlendFaults out;
    out.at.assign(asked, QymEdgeFault::Clear);
    const auto name = [&](const TopoDS_Shape& edge, QymEdgeFault fault) {
        for (const AskedEdge& one : found.edges)
            if (one.place < asked && one.edge.IsSame(edge) && out.at[one.place] == QymEdgeFault::Clear)
                out.at[one.place] = fault;
    };
    for (int i = 1; i <= mk.NbFaultyVertices(); ++i) {
        const TopoDS_Vertex vertex = mk.FaultyVertex(i);
        if (vertex.IsNull()) continue;
        for (const AskedEdge& one : found.edges) {
            TopoDS_Vertex first;
            TopoDS_Vertex last;
            TopExp::Vertices(one.edge, first, last);
            if (first.IsSame(vertex) || last.IsSame(vertex)) name(one.edge, QymEdgeFault::Corner);
        }
        if (out.stage == QymBlendCame::NotBuilt) out.stage = QymBlendCame::Corner;
    }
    for (int i = 1; i <= mk.NbFaultyContours(); ++i) {
        const int contour = mk.FaultyContour(i);
        if (contour < 1 || contour > mk.NbContours()) continue;
        const QymEdgeFault fault = fault_of(mk.StripeStatus(contour));
        for (int j = 1; j <= mk.NbEdges(contour); ++j) name(mk.Edge(contour, j), fault);
        if (out.stage == QymBlendCame::NotBuilt) out.stage = stage_at(fault);
    }
    return out;
}

/// THE WORDS THE KERNEL GAVE for a blend it did not build: those of the first faulty vertex, else of the first faulty
/// chain of edges (the message of the exception that stopped it, as the kernel keeps it); empty where it said nothing.
template <class Maker>
std::string told_by(const Maker& mk) {
    for (int i = 1; i <= mk.NbFaultyVertices(); ++i) {
        const TCollection_AsciiString said = mk.FaultyVertexMessage(i);
        if (!said.IsEmpty()) return said.ToCString();
    }
    for (int i = 1; i <= mk.NbFaultyContours(); ++i) {
        const int contour = mk.FaultyContour(i);
        if (contour < 1 || contour > mk.NbContours()) continue;
        const TCollection_AsciiString said = mk.StripeMessage(contour);
        if (!said.IsEmpty()) return said.ToCString();
    }
    return std::string();
}

/// THE REFUSAL OF A BLEND THE KERNEL DID NOT BUILD: a symmetric chamfer that found no start on its faces - its leg past
/// what they hold - says its leg; every other blend says which edges it was asked and the stage it came to.
QymStatus not_built(const BlendJob& job, const char* where, const char* what,
                    QymBlendCame came = QymBlendCame::NotBuilt) {
    QymReasonFacts facts = qym_facts();
    // a chamfer of sets says no one leg: the share of its sizes that builds is said instead
    if (job.form == BlendForm::Chamfer && job.chamfer_own.empty() && job.chamfer->tag == QymChamferSizeTag::Equal &&
        (came == QymBlendCame::NoStart || came == QymBlendCame::NotBuilt)) {
        facts.chamfer_too_big.leg = job.chamfer->equal.leg;
        return qym_refuse_with(QymReason::ChamferTooBig, facts, where, what);
    }
    facts.blend_not_built.scope = job.scope;
    facts.blend_not_built.came = came;
    return qym_refuse_with(QymReason::BlendNotBuilt, facts, where, what);
}

/// THE FACES A BLEND MAKES, LABELLED BY ITS RECIPE. The surface a fillet or a chamfer builds has no source in the
/// recipe but the edge it grew from, a corner patch none but the vertex where blended edges meet: a fillet and a
/// chamfer are labelled alike (measured on a scenario document: a chamfer labelling nothing left 6 faces with no
/// source). The surface of edge `k` of the ask is `Blend` after the edge's name; a corner patch is `Corner` of the
/// lowest place among the edges asked meeting at its vertex, piece 0 at the start of that edge as it runs and 1 at its
/// end (labelled after the edge alone, the patches at the two ends of one edge took one label and the second became a
/// piece of the first, by the order the vertices were walked in, measured on the corners of a cube).
void label_blend_faces(BRepBuilderAPI_MakeShape& mk, const QymShape& body, const BlendEdges& found, size_t asked,
                       QymShape& made) {
    QymShapeSet done;
    std::map<uint32_t, uint32_t> surface_pieces;
    for (const AskedEdge& one : found.edges) {
        uint32_t& piece = surface_pieces[one.place];
        const QymLabel label = qym_role_after(QymFaceRole::Blend, one.place, 0, one.name);
        for (QymShapeList::Iterator it(mk.Generated(one.edge)); it.More(); it.Next()) {
            if (it.Value().IsNull() || it.Value().ShapeType() != TopAbs_FACE || !done.Add(it.Value())) continue;
            qym_give_piece(made, it.Value(), label, piece);
        }
    }
    QymPlaces place_of;
    for (const AskedEdge& one : found.edges)
        if (!place_of.IsBound(one.edge)) place_of.Bind(one.edge, one.place);
    QymShapeAncestors v2e;
    TopExp::MapShapesAndAncestors(body.shape, TopAbs_VERTEX, TopAbs_EDGE, v2e);
    std::map<uint32_t, uint32_t> corner_pieces;
    for (int vi = 1; vi <= v2e.Extent(); ++vi) {
        const TopoDS_Shape& vertex = v2e.FindKey(vi);
        const uint32_t* lowest = nullptr;
        TopoDS_Shape lowest_edge;
        for (QymShapeList::Iterator it(v2e.FindFromIndex(vi)); it.More(); it.Next()) {
            const uint32_t* at = place_of.Seek(it.Value());
            if (at != nullptr && (lowest == nullptr || *at < *lowest)) {
                lowest = at;
                lowest_edge = it.Value();
            }
        }
        if (lowest == nullptr) continue;
        const bool at_start = TopExp::FirstVertex(TopoDS::Edge(lowest_edge), false).IsSame(vertex);
        const uint32_t end = at_start ? 0U : 1U;
        uint32_t& piece = corner_pieces[*lowest * 2U + end];
        const QymLabel label = qym_role(QymFaceRole::Corner, *lowest, end);
        for (QymShapeList::Iterator it(mk.Generated(vertex)); it.More(); it.Next()) {
            if (it.Value().IsNull() || it.Value().ShapeType() != TopAbs_FACE || !done.Add(it.Value())) continue;
            qym_give_piece(made, it.Value(), label, piece);
        }
    }
    // THE EDGES THE BLEND PICKED UP ON ITS OWN: the kernel continues a surface across tangent neighbours, and those
    // faces are generated by an edge no one named. Their recipe is the same, the surface after its edge, labelled with
    // the place past the ask; without it 2 to 4 faces an operation were left with no source (measured). Only an edge
    // whose name no other edge of the body carries: two edges sharing one name gave their surfaces one label, and a
    // reference led to two faces (measured: a mirror gave 7 such pairs of 20 edges).
    std::map<uint64_t, uint32_t> carried;
    QymShapeIndex edges;
    TopExp::MapShapes(body.shape, TopAbs_EDGE, edges);
    for (int i = 1; i <= edges.Extent(); ++i) {
        const QymLabel* label = body.edges.Seek(edges(i));
        if (label != nullptr && label->kind == QymLabelKind::Named) ++carried[label->name.bits];
    }
    const uint32_t past_the_ask = static_cast<uint32_t>(asked);
    for (int i = 1; i <= edges.Extent(); ++i) {
        const QymLabel* label = body.edges.Seek(edges(i));
        if (label == nullptr || label->kind != QymLabelKind::Named || carried[label->name.bits] != 1) continue;
        if (place_of.IsBound(edges(i))) continue;
        uint32_t piece = 0;
        const QymLabel surface = qym_role_after(QymFaceRole::Blend, past_the_ask, 0, label->name);
        for (QymShapeList::Iterator it(mk.Generated(edges(i))); it.More(); it.Next()) {
            const TopoDS_Shape& face = it.Value();
            if (face.IsNull() || face.ShapeType() != TopAbs_FACE) continue;
            const QymLabel* has = made.faces.Seek(face);
            if (made.split_of.IsBound(face) || (has != nullptr && qym_label_is_recipe(*has)) || !done.Add(face)) {
                ++piece;
                continue;
            }
            qym_give_piece(made, face, surface, piece);
        }
    }
}

/// Whether every contour of `mk` holds one radius: the kernel joins edges tangent to one another into one contour, and
/// rounds a contour of edges given different radii by the order they were added in (measured: a line R1 and the arc
/// beside it R2, 7865.41 mm^3 added one way and 7872.90 the other).
bool one_radius_a_contour(BRepFilletAPI_MakeFillet& mk) {
    for (int ic = 1; ic <= mk.NbContours(); ++ic)
        if (!mk.IsConstant(ic)) return false;
    return true;
}

/// THE CEILING OF THE TOLERANCE OF A SOUND BLEND, past that of a result: a rounding stopped where its chain goes on
/// ends in a run-out the kernel lays with its vertices at 3.2e-3 (3.8e-3 bevelled) until the stopped end is cut by a
/// plane, and a corner of three roundings R0.3 on a ball cut across its seam lands sound at 1.13e-2; the blends this
/// refuses came out at 54.4 mm and 3e4, and the kernel's flat corner of a convex and a concave bevel at 0.024 to 0.109,
/// which the exact bevels build instead.
constexpr double QYM_BLEND_RESULT_CEILING = 2e-2;


/// THE EDGES ASKED WHOSE BLEND LEFT A FACE `bad` CALLS AT FAULT, each named `fault`: a face of a rounding or a bevel
/// is labelled `Blend` and a corner patch `Corner`, both by the place of the edge in the ask ([`label_blend_faces`]),
/// so a face found at fault names its edge. A face of the body that is no blend's names none - a refusal past the
/// blend's own faces names no edge rather than every one.
template <class Bad>
std::vector<QymEdgeFault> faults_of_faces(const QymShape& made, size_t asked, QymEdgeFault fault, Bad bad) {
    std::vector<QymEdgeFault> faults(asked, QymEdgeFault::Clear);
    for (TopExp_Explorer f(made.shape, TopAbs_FACE); f.More(); f.Next()) {
        const QymLabel* label = made.faces.Seek(f.Current());
        if (label == nullptr || (label->role != QymFaceRole::Blend && label->role != QymFaceRole::Corner)) continue;
        if (label->index >= asked || !bad(TopoDS::Face(f.Current()))) continue;
        faults[label->index] = fault;
    }
    return faults;
}

/// Whether the check of `made` finds `face`, or an edge or a vertex of it, at fault.
bool face_unsound(const BRepCheck_Analyzer& check, const TopoDS_Face& face) {
    const auto at_fault = [&](const TopoDS_Shape& shape) {
        const occ::handle<BRepCheck_Result>& result = check.Result(shape);
        if (result.IsNull()) return false;
        for (const BRepCheck_Status status : result->Status())
            if (status != BRepCheck_NoError) return true;
        return false;
    };
    if (at_fault(face)) return true;
    for (TopExp_Explorer e(face, TopAbs_EDGE); e.More(); e.Next())
        if (at_fault(e.Current())) return true;
    return false;
}

/// Whether `face`, or an edge or a vertex of it, is looser than `ceiling`, or a curve of an edge stands off it past it.
bool face_past(const TopoDS_Face& face, double ceiling) {
    if (BRep_Tool::Tolerance(face) > ceiling || qym_largest_curve_off_face(face) > ceiling) return true;
    for (TopExp_Explorer e(face, TopAbs_EDGE); e.More(); e.Next())
        if (BRep_Tool::Tolerance(TopoDS::Edge(e.Current())) > ceiling) return true;
    for (TopExp_Explorer v(face, TopAbs_VERTEX); v.More(); v.Next())
        if (BRep_Tool::Tolerance(TopoDS::Vertex(v.Current())) > ceiling) return true;
    return false;
}

/// The contours of a rounding asked rolled along their edges that the kernel built kept to their surface.
uint32_t laid_on_surface(BRepFilletAPI_MakeFillet& mk) {
    uint32_t laid = 0;
    for (int contour = 1; contour <= mk.NbContours(); ++contour) laid += mk.IsLaidOnSurface(contour) ? 1 : 0;
    return laid;
}
/// None of a bevel: it is built as it was asked.
template <class Maker>
uint32_t laid_on_surface(Maker&) {
    return 0;
}

/// THE BLEND BUILT ON `body` and labelled: the edges named looked up again on it (a body with its seams moved carries
/// them on other edges), added, built - blends at once on other threads alike - and the result
/// passed through the door of results. Built but not sound is a failure too: a rounding against a seam that goes
/// straight on from the end of its edge comes back as a body the check refuses.
template <class Maker>
Tried finish(Maker& mk, size_t added, const QymShape& body, const BlendJob& job, const BlendEdges& found, Seams seams) {
    if (added == 0) return Tried{not_built(job, "blend/edges", "no edge asked can carry a blend"), nullptr};
    // AN EXCEPTION OF THE BUILD IS A BLEND NOT BUILT: the walk of the kernel throwing on its own data is its way of
    // failing these edges, said as where it stopped, and the door tries what it tries after a blend not built
    // (measured: a full-width end of one edge of a tee of two cylinders of R5 rounded R2 where only two edges meet is
    // not built)
    // a stop asked of the call is heard between the stripes, the corners and the pairs of the build and at the steps
    // of the walk of a stripe: it ends the blend there, before any other try of it
    occ::handle<QymProgress> progress = new QymProgress(job.cx->stop);
    try {
        OCC_CATCH_SIGNALS
        mk.Build(progress->Start());
    } catch (Standard_Failure const& failure) {
        qym_count_blend(*job.cx, mk);
        return Tried{not_built(job, "blend/build", failure.what()), nullptr};
    }
    qym_count_blend(*job.cx, mk);
    if (mk.IsStopped()) throw QymStopped();
    if (!mk.IsDone()) {
        const std::string told = told_by(mk);
        const char* what = told.empty() ? "the kernel could not blend these edges at this size" : told.c_str();
        BlendFaults faults = faults_of(mk, found, job.names.size());
        return Tried{not_built(job, "blend/build", what, faults.stage), nullptr, std::move(faults.at)};
    }
    // A BLEND DONE THAT MADE NO FACE IS A BLEND NOT BUILT: a kernel saying done for a cube of 10 rounded R5.001 on all
    // its edges and handing back the cube as it was, 1000 mm^3 and 6 faces, is not taken for a rounding
    if (!made_a_face(mk, found))
        return Tried{not_built(job, "blend/build", "the kernel said done and made no face of the blend"), nullptr};
    QymBuilderHistory history(mk);
    QymResultSpec spec;
    spec.operands.push_back(QymOperand{&body, QymCarry::Everything, "blend"});
    // the lines the moving of seams left are glued away: the part keeps the faces it had, with the blend on it
    spec.unify = seams == Seams::Moved ? QymUnify::Merge : QymUnify::Keep;
    spec.recipe = [&](QymShape& made, QymCounters&) { label_blend_faces(mk, body, found, job.names.size(), made); };
    std::unique_ptr<QymShape> made = qym_result(history, mk.Shape(), spec);
    if (!made) return Tried{qym_fault("blend/result", "the kernel reported success and returned nothing"), nullptr};
    // the face a blend eats is laid by the kernel itself (the fork's stretches of a curve on a face eaten): no face of
    // the result is taken apart after it; the memos of the seams moved are forgotten
    if (seams == Seams::Moved) qym_forget_memos(*made);
    // A FACE EATEN DOWN TO NOTHING, left standing as a face of no area, is taken out first: a wall of an L 2 thick, the
    // two upper edges of its outer corner rounded R2, came back broken at 726.430669 mm^3 with ten faces and the heal
    // left it so; with the crack taken out, nine faces, sound, the same volume.
    if (qym_validity(*made, job.cx->parallel) == QymValidity::Broken &&
        !qym_drop_slivers(*job.cx, *made, QYM_CRACK_WIDTH_FLOOR).has_value())
        return Tried{qym_fault("blend/slivers", "the blend with its eaten face taken out came back with no result"),
                     nullptr};
    // A ROUNDING OR A BEVEL OF AN EDGE RUNNING INTO THE POLE OF A BALL comes back with a face its check calls wrongly
    // turned, the geometry right: a quarter cut out of a ball of R5 through its poles, a rounding R0.5 of the edge on
    // the cut, 391.726264 mm^3 before and after the heal, and 391.726271 with the ball turned so that no pole lies on
    // the edge. Healed where the heal keeps the volume; refused where it does not.
    if (qym_validity(*made, job.cx->parallel) == QymValidity::Broken) {
        QymHealed heal =
            qym_healed(*job.cx, *made, QymHealAsk{"blend/heal", QymRepairAsk::Value, QymHealCheck::KeepingVolume});
        if (heal.fault == QymHealFault::OverCeiling) return Tried{qym_over_ceiling(heal, "blend/heal"), nullptr};
        std::unique_ptr<QymShape> healed = std::move(heal.shape);
        if (!healed) {
            const char* what = "the kernel gave a blend that is not a sound solid";
            const BRepCheck_Analyzer check(made->shape);
            std::vector<QymEdgeFault> faults = faults_of_faces(
                *made, job.names.size(), QymEdgeFault::NotSound,
                [&](const TopoDS_Face& face) { return face_unsound(check, face); });
            return Tried{not_built(job, "blend/check", what, QymBlendCame::NotSound), nullptr, std::move(faults)};
        }
        made = std::move(healed);
    }
    // A SOUND BLEND PAST THE CEILING OF ITS TOLERANCE IS REFUSED, not landed: a rounding of an edge 25 long R0.5 came
    // out sound with a vertex 54.4 mm wide, another with a curve 3e4 off its face, from bodies that held 9.5e-3 and
    // 5e-6. No blend of 22 cases of blocks, cylinders, cones, tori, seams and poles came past 1e-3. Tightening the
    // tolerance instead would change the vertices the result shares with the body it was made of, which is held.
    const double ceiling = std::max(qym_tolerance_ceiling(*job.cx, body.shape), QYM_BLEND_RESULT_CEILING);
    // what the tolerances say and how far a curve of an edge stands off its face, whichever is the larger: a curve 3e4
    // off its face hid under a tolerance within the ceiling
    const double left =
        std::max(qym_largest_tolerance(made->shape), qym_largest_curve_off(made->shape, job.cx->parallel));
    // refused as a blend not built past the ceiling, its edges named by the faces past it
    if (left > ceiling) {
        std::vector<QymEdgeFault> faults =
            faults_of_faces(*made, job.names.size(), QymEdgeFault::OverCeiling,
                            [&](const TopoDS_Face& face) { return face_past(face, ceiling); });
        const char* what = "the blend left a tolerance past the ceiling";
        return Tried{not_built(job, "blend/result", what, QymBlendCame::OverCeiling), nullptr, std::move(faults)};
    }
    made->contours_laid_on_surface = laid_on_surface(mk);
    return Tried{qym_ok(), std::move(made)};
}

/// The blend of `job` tried once on `body`.
Tried attempt(const QymShape& body, const BlendJob& job, Seams seams) {
    const BlendEdges found = edges_named(body, job.names);
    const QymShapeAncestors e2f = faces_of_edges(body.shape);
    if (job.form == BlendForm::Fillet) {
        // a chord turned past what the faces of an edge leave room for is refused in words, not left sharp
        if (job.radius->tag == QymFilletRadiusTag::TiltedChord && !tilt_fits(body, job, found, e2f))
            return Tried{qym_refuse(QymReason::FilletChordTilt, job.step,
                                    "the chord is turned past what the faces of an edge leave room for"),
                         nullptr};
        BRepFilletAPI_MakeFillet mk(body.shape);
        // every maker is set up with the same edges, the one handed out and the chord's trials alike: one count
        size_t added = 0;
        const auto prepare = [&](BRepFilletAPI_MakeFillet& maker) {
            propagate(maker, job, found);
            added = add_fillet_edges(maker, body, job, found, e2f);
            qym_lay_section(maker, job.section, job.rho);
        };
        if (job.radius->tag == QymFilletRadiusTag::RunOut) {
            prepare(mk);
            switch (qym_runout_rounding(mk, body.shape, e2f, job.radius->run_out)) {
                case QymRanOut::RanOut: break;
                case QymRanOut::NoEnd:
                    return Tried{not_built(job, "blend/run-out", "no end of a contour runs out", QymBlendCame::Unasked),
                                 nullptr};
                case QymRanOut::Shorter:
                    return Tried{not_built(job, "blend/run-out", "the run-out lays the law of a shorter share",
                                           QymBlendCame::Unasked),
                                 nullptr};
            }
        } else if (job.radius->tag == QymFilletRadiusTag::PerEdge) {
            prepare(mk);
            if (!one_radius_a_contour(mk))
                return Tried{qym_refuse(QymReason::FilletRadiiAlongOneChain, job.step,
                                        "two radii asked on one chain of tangent edges"),
                             nullptr};
        } else if (job.radius->tag != QymFilletRadiusTag::Chord) {
            prepare(mk);
        } else {
            switch (qym_chord_rounding(mk, e2f, job.radius->chord.width, prepare, body.shape)) {
                case QymChordLaid::Laid: break;
                case QymChordLaid::FacesTangent:
                    return Tried{
                        qym_refuse(QymReason::FilletChordTangent, job.step,
                                   "the faces of an edge meet smoothly: no rounding touches them a chord apart"),
                        nullptr};
                case QymChordLaid::NoNormals:
                    return Tried{not_built(job, "blend/chord", "a face of an edge has no normal where its law is laid"),
                                 nullptr};
            }
        }
        return finish(mk, added, body, job, found, seams);
    }
    BRepFilletAPI_MakeChamfer mk(body.shape);
    propagate(mk, job, found);
    const size_t added = add_chamfer_edges(mk, body, job, found, e2f);
    if (!one_size_a_contour(mk, job, found))
        return Tried{qym_refuse(QymReason::ChamferSizesAlongOneChain, job.step,
                                "two sizes asked on one chain of tangent edges"),
                     nullptr};
    return finish(mk, added, body, job, found, seams);
}


/// Whether the edges asked are every edge of the body that can carry a blend.
QymEdgeScope scope_of(const QymShape& body, const BlendEdges& found) {
    const QymShapeAncestors e2f = faces_of_edges(body.shape);
    QymShapeSet asked;
    for (const AskedEdge& one : found.edges) asked.Add(one.edge);
    for (int i = 1; i <= e2f.Extent(); ++i)
        if (qym_bladeable(TopoDS::Edge(e2f.FindKey(i)), e2f) && !asked.Contains(e2f.FindKey(i)))
            return QymEdgeScope::TheseEdges;
    return QymEdgeScope::EveryEdge;
}

/// THE BLEND OF `job` ON `handed`, ITS WAY OF RUNNING OFF A FACE SET: built and checked, or refused.
QymStatus blend_once(const QymContext& cx, const QymShape& handed, BlendJob& job, QymShape** out,
                     QymEdgeFault* faults) {
    if (job.names.empty()) return qym_nothing_named(QymNamed::Edges, job.step);
    // a sheet takes a blend as a solid does, the edge where two of its faces meet rounded; a body of no face does not
    if (qym_kind_of(handed.shape) == QymBodyKind::Empty)
        return qym_refuse(QymReason::NeedsSolid, job.step, "a body of no face takes no blend");
    if (!TopExp_Explorer(handed.shape, TopAbs_EDGE).More())
        return qym_refuse(QymReason::BodyHasNoEdges, job.step, "the body has no edges at all");
    const BlendEdges found = edges_named(handed, job.names);
    if (found.edges.empty())
        return qym_names_lost(QymReason::EdgesNotFound, QymLostFacts{found.missing, found.held}, job.step);
    job.scope = scope_of(handed, found);
    // a size with a reference face - the chamfer's, a set's or a fillet's of two legs - needs the faces of the edges
    bool referred = job.chamfer != nullptr && reference_of(*job.chamfer) != nullptr;
    for (const auto& own : job.chamfer_own) referred = referred || reference_of(own.second) != nullptr;
    referred = referred || (job.radius != nullptr && (job.radius->tag == QymFilletRadiusTag::TwoLegs ||
                                                      job.radius->tag == QymFilletRadiusTag::TiltedChord));
    const QymShapeAncestors e2f = referred ? faces_of_edges(handed.shape) : QymShapeAncestors();
    for (const AskedEdge& one : found.edges) {
        if (!referred || !e2f.Contains(one.edge)) continue;
        const QymReferenceFace* from = legs_from(job, one.name);
        if (from == nullptr || from->tag == QymReferenceFaceTag::Face) continue;
        const QymShapeList& faces = e2f.FindFromKey(one.edge);
        const TopoDS_Face reference = qym_reference_pair(faces, from->tag).first;
        const QymLabel* label = handed.faces.Seek(reference);
        if (label != nullptr) job.sides[one.name.bits].push_back(*label);
    }
    const QymStatus laid = chamfer_laid(handed, found, e2f, job);
    if (!qym_is_ok(laid)) return laid;
    // the edges picked only, ending inside their tangent chain, are cut flat across the spine there whatever angle the
    // faces of the chain meet at along it, as a blend stopped so is in a pro-CAD: the kernel caps the end on whatever
    // face it ends at; only the exact construction of the limit, whose prisms cut an end at one angle, keeps the rule
    // of one angle (`qym_stop_angle_held`)
    // A CORNER OF BEVELS STANDING BACK no farther than a bevel reaches across is no corner: the patch between the cut
    // ends folds over (a block of 10, bevels of 2: standing back 2 it came inverted though the kernel's check passed
    // it, 1.5 was not built; from 2.5 on it meets the bevels to 0.06 deg)
    if (job.form == BlendForm::Chamfer && job.setback > 0.0 && job.setback <= job.reach) {
        return qym_blend_not_built("the corner stands back no farther than a bevel reaches", "chamfer/corner");
    }
    // AN EDGE ALONG A SEAM IS BLENDED ON THE BODY WITH ITS SEAMS MOVED OFF FIRST, as the released program took it. The
    // cut lying on the seam leaves its edge with two traces on the round face though the face meets it once; handed as
    // it is the kernel crashes in the corner of three bevels at a pole, and a copy of the body - which keeps the trace
    // the face uses - builds blends that are not the blend: measured on a ball of R5 with the quarter at its seam cut
    // out, a bevel of 0.5 on the copy reached 1.45 mm past the body and was refused (`BlendPastBody`), a rounding by
    // vertices 1.00 mm past, a bevel of 0.5 x 0.3 1.80 mm past; on the body with its seam moved the bevel leaves
    // 452.2424 mm^3, the volume of the same bevel with the quarter turned half a turn away from the seam (452.2424) and
    // of the released program (452.24).
    const QymOnSeam seam = qym_along_a_seam(handed, edges_of(found));
    const bool on_seam = seam != QymOnSeam::None;
    const QymShape own = qym_own_copy(cx, handed);
    // the copy is the blend's own: its edges on planes given their curves once, which the blend, its checks and the
    // classifier read edge by edge
    qym_store_plane_curves(cx, own.shape);
    Tried moved_try{qym_ok(), nullptr};
    bool moved_tried = false;
    if (on_seam) {
        // the seams are read and moved on the body as handed: the copy loses the second trace that tells the edge lies
        // on the seam. Reported behaviour: the seam is moved ON THE HELD SOURCE BODY, which is the remembered result
        // of the node before this one, and a held shape is never to change; the move belongs on a copy that keeps the
        // closure of the seam (`BRepBuilderAPI_Copy` with its geometry copied, or `BRepTools_ReShape` on a copy),
        // checked by a probe that hashes the source before and after a blend
        std::unique_ptr<QymShape> moved =
            qym_blend_seams_moved_off(cx, handed, edges_of(found), QymSeamTurn::Half, QYM_SEAM_ON_END);
        if (moved) {
            moved_tried = true;
            moved_try = attempt(*moved, job, Seams::Moved);
            if (qym_is_ok(moved_try.status) && qym_is_ok(qym_kept_in(cx, handed, *moved_try.made, job.reach))) {
                return qym_hand_out(std::move(moved_try.made), out, job.step);
            }
        }
    }
    // EVERY OTHER BLEND, and one along a seam the moving did not carry, is tried on a copy: measured on a quarter cut
    // out at the seam, a rounding R0.5, a bevel of 0.5, a bevel of 0.5 x 0.3 and every edge rounded R0.3, the body as
    // handed refused all four on a cone and three on a torus; the copy took them all, each within 1e-6 of the volume of
    // the same blend turned half a turn from the seam, every edge of the cone within 1e-5 (229.425569 against
    // 229.424571 mm^3): the patch the kernel fills a corner of three roundings with follows the order of its sides
    Tried tried = attempt(own, job, Seams::AsHanded);
    if (!qym_is_ok(tried.status) && on_seam) {
        if (!moved_tried && seam == QymOnSeam::Wire)
            return qym_refuse(QymReason::BlendSeamStuck, "blend/seam",
                              "an edge lies along the seam of a round face, and the seam could not be moved off it");
        if (moved_tried && !qym_is_ok(moved_try.status)) tried = std::move(moved_try);
    } else if (!qym_is_ok(tried.status)) {
        // a seam on the end of an edge is moved away and the blend tried once more; then a straight seam under the
        // end of the stripe, within twice the blend's size of the end, moved to the eighth of a turn farthest from the
        // corners of its face. Measured on the plate of three bosses R5 rounded R2 along its sides (the person's own
        // part): the seam of the boss 1.13 mm round from the end of the right side, not on it, the side ate the boss
        // (5638 mm^3 for 6069); the farthest eighth there is a quarter on, and the side builds (6069.2129), where half
        // a turn lays the seam under the end of the left side instead. A fault in these tries leaves the first
        // refusal standing, the fault's words joined to its own
        try {
            OCC_CATCH_SIGNALS
            const std::vector<TopoDS_Edge> named = edges_of(edges_named(own, job.names));
            std::unique_ptr<QymShape> moved =
                qym_blend_seams_moved_off(cx, own, named, QymSeamTurn::Half, QYM_SEAM_ON_END);
            if (moved) {
                Tried again = attempt(*moved, job, Seams::Moved);
                if (qym_is_ok(again.status)) tried = std::move(again);
            }
            if (!qym_is_ok(tried.status)) {
                const QymSeamNear under_the_end{QymSeamWhere::UnderTheEnd, 2.0 * job.reach};
                std::unique_ptr<QymShape> farther =
                    qym_blend_seams_moved_off(cx, own, named, QymSeamTurn::FarthestFromCorners, under_the_end);
                // taken only kept within the body, as a blend on a seam moved is: else the first refusal stands
                if (farther) {
                    Tried again = attempt(*farther, job, Seams::Moved);
                    if (qym_is_ok(again.status) && qym_is_ok(qym_kept_in(cx, handed, *again.made, job.reach)))
                        tried = std::move(again);
                }
            }
        } catch (Standard_Failure const& failure) {
            const char* said = failure.what();
            const std::string words = std::string(tried.status.detail.text, tried.status.detail.len) +
                                      "; off the seams: " + (said != nullptr ? said : "a fault with no words");
            return qym_refuse_with(tried.status.reason, tried.status.facts, "blend/seam", words.c_str());
        }
    }
    if (!qym_is_ok(tried.status)) {
        for (size_t k = 0; k < tried.faults.size() && k < job.names.size(); ++k) faults[k] = tried.faults[k];
        return tried.status;
    }
    const QymStatus kept = qym_kept_in(cx, handed, *tried.made, job.reach);
    if (!qym_is_ok(kept)) return kept;
    return qym_hand_out(std::move(tried.made), out, job.step);
}

/// The names of a request's list of edges.
std::vector<QymName> names_of(const QymSlice<QymName>& edges) {
    std::vector<QymName> out;
    for (const QymName& name : qym_items(edges)) out.push_back(name);
    return out;
}

/// What a blend is asked of the span of each edge: its kind, its start and end shares, the edges given a span of their
/// own, and the name of the blend its refusals are said in.
struct SpanAsk {
    QymPartial partial;
    double start;
    double end;
    QymSlice<QymEdgeSpanRow> own;
    const char* what;
};

// THE SPAN OF EACH EDGE A BLEND WORKS, a fillet's or a chamfer's: the whole edge as asked; else the edges cut at the
// ends of their spans and the middle pieces worked alone - stopped at the cuts, cut square there by the kernel's cap. A
// span from the very start to the very end of its edge cuts nothing; every span so, the edges are worked whole, the
// reach along tangent edges held to the edges asked as any span holds it.
QymStatus blend_span(const QymContext& cx, const QymShape& source, BlendJob& job, const SpanAsk& span, QymShape** out,
                     QymEdgeFault* faults) {
    if (span.partial == QymPartial::Whole) return blend(cx, source, job, out, faults);
    if (span.partial != QymPartial::Span || !(span.start >= 0.0) || !(span.end <= 1.0) || !(span.start < span.end))
        return qym_fault(span.what, "a span of an edge of no known form, or past the edge");
    if (!qym_slice_ok(span.own)) return qym_fault(span.what, "a list of spans with items behind a null pointer");
    QymSpans spans{QymSpanShares{span.start, span.end}, {}};
    for (const QymEdgeSpanRow& row : qym_items(span.own)) {
        if (!(row.start >= 0.0) || !(row.end <= 1.0) || !(row.start < row.end))
            return qym_fault(span.what, "a span of an edge of its own past the edge");
        if (!spans.own.emplace(row.edge.bits, QymSpanShares{row.start, row.end}).second)
            return qym_fault(span.what, "an edge given two spans of its own");
    }
    job.chain = QymChainReach::Asked;
    const auto whole = [](const QymSpanShares& s) { return s.start <= 0.0 && s.end >= 1.0; };
    if (whole(spans.shares) &&
        std::all_of(spans.own.begin(), spans.own.end(), [&](const auto& own) { return whole(own.second); }))
        return blend(cx, source, job, out, faults);
    const std::unique_ptr<QymShape> cut = qym_spans_cut(cx, source, job.names, spans, job.windows);
    if (!cut) return qym_blend_not_built("the edges could not be cut at the ends of the span", span.what);
    return blend(cx, *cut, job, out, faults);
}

}  // namespace qym_blend

using namespace qym_blend;

extern "C" QymStatus qym_build_fillet(const QymContext* cx, const QymFilletAsk* ask, QymShape** out,
                                     QymEdgeFault* faults) noexcept {
    return qym_guarded("fillet", [&]() -> QymStatus {
        if (out != nullptr) *out = nullptr;
        const QymStatus need = qym_need(
            "fillet",
            {{"null context", cx}, {"null request", ask}, {"null output", out}, {"null list of faults", faults}});
        if (!qym_is_ok(need)) return need;
        if (qym_slice_ok(ask->edges))
            for (size_t k = 0; k < ask->edges.len; ++k) faults[k] = QymEdgeFault::Clear;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "fillet");
        if (!qym_slice_ok(ask->edges)) return qym_fault("fillet", "a list of edges with items behind a null pointer");
        double reach = 0.0;
        if (ask->radius.tag == QymFilletRadiusTag::Constant) {
            reach = ask->radius.constant.radius;
            if (!(reach > 0.0)) return qym_not_above_zero(QymSizeName::Radius, "fillet");
        } else if (ask->radius.tag == QymFilletRadiusTag::Varied) {
            const QymVertexRadii& radii = ask->radius.varied;
            if (!qym_slice_ok(radii.at) || !qym_slice_ok(radii.along))
                return qym_fault("fillet", "a list of radii with items behind a null pointer");
            if (!(radii.fallback > 0.0)) return qym_not_above_zero(QymSizeName::Radius, "fillet");
            if (radii.transition != QymRadiusTransition::Smooth && radii.transition != QymRadiusTransition::Straight)
                return qym_fault("fillet", "a transition of a radius of no known form");
            reach = radii.fallback;
            for (const QymRadiusAt& at : qym_items(radii.at)) {
                // zero at a vertex brings the rounding to a point there
                if (!(at.radius >= 0.0) || !std::isfinite(at.radius))
                    return qym_not_above_zero(QymSizeName::Radius, "fillet");
                reach = std::max(reach, at.radius);
            }
            // where a point stands and how many at one share are refused in words before the kernel is asked (the
            // operation's span, the rebuild): here they are faults of the request
            std::map<uint64_t, std::set<double>> placed;
            for (const QymRadiusAlong& at : qym_items(radii.along)) {
                if (!(at.radius > 0.0) || !std::isfinite(at.radius))
                    return qym_not_above_zero(QymSizeName::Radius, "fillet");
                if (!(at.share > 0.0) || !(at.share < 1.0))
                    return qym_fault("fillet", "a radius along an edge not strictly between its ends");
                if (!placed[at.edge.bits].insert(at.share).second)
                    return qym_fault("fillet", "two radii at one point of an edge");
                reach = std::max(reach, at.radius);
            }
        } else if (ask->radius.tag == QymFilletRadiusTag::PerEdge) {
            const QymEdgeRadii& radii = ask->radius.per_edge;
            if (!qym_slice_ok(radii.at)) return qym_fault("fillet", "a list of radii with items behind a null pointer");
            if (!(radii.fallback > 0.0)) return qym_not_above_zero(QymSizeName::Radius, "fillet");
            reach = radii.fallback;
            std::set<uint64_t> named;
            for (const QymEdgeRadiusRow& at : qym_items(radii.at)) {
                if (!(at.radius > 0.0) || !std::isfinite(at.radius))
                    return qym_not_above_zero(QymSizeName::Radius, "fillet");
                if (!named.insert(at.edge.bits).second)
                    return qym_fault("fillet", "an edge given a radius of its own twice");
                reach = std::max(reach, at.radius);
            }
        } else if (ask->radius.tag == QymFilletRadiusTag::RunOut) {
            reach = ask->radius.run_out.radius;
            if (!(reach > 0.0)) return qym_not_above_zero(QymSizeName::Radius, "fillet");
            if (!(ask->radius.run_out.over > 0.0) || !(ask->radius.run_out.over <= 1.0))
                return qym_fault("fillet", "a run-out over no share of its end edge");
        } else if (ask->radius.tag == QymFilletRadiusTag::Chord) {
            // the rounding stands within its chord of the edge, whatever its radius
            reach = ask->radius.chord.width;
            if (!(reach > 0.0)) return qym_not_above_zero(QymSizeName::Chord, "fillet");
        } else if (ask->radius.tag == QymFilletRadiusTag::TwoLegs) {
            // a leg on each face, the first on the face its reference names; the rounding stands within the longer
            const QymTwoLegs& legs = ask->radius.two_legs;
            const bool sized = legs.first > 0.0 && legs.second > 0.0;
            if (!sized || !std::isfinite(legs.first) || !std::isfinite(legs.second))
                return qym_not_above_zero(QymSizeName::Leg, "fillet");
            reach = std::max(legs.first, legs.second);
        } else if (ask->radius.tag == QymFilletRadiusTag::TiltedChord) {
            // a chord turned about its middle stands within its width of the edge, whatever its tilt; a tilt of a
            // quarter turn or more lays no leg on one face whatever the faces
            const QymTiltedChord& chord = ask->radius.tilted_chord;
            reach = chord.width;
            if (!(reach > 0.0) || !std::isfinite(reach)) return qym_not_above_zero(QymSizeName::Chord, "fillet");
            if (!std::isfinite(chord.tilt) || !(std::abs(chord.tilt) < M_PI / 2.0))
                return qym_fault("fillet", "a chord turned a quarter turn or more");
        } else {
            return qym_fault("fillet", "a fillet radius of no known form");
        }
        if (!qym_slice_ok(ask->turned)) return qym_fault("fillet", "a list of edges turned behind a null pointer");
        if (!chain_known(ask->chain)) return qym_fault("fillet", "a reach along tangent edges of no known form");
        if (!overflow_known(ask->overflow)) return qym_fault("fillet", "a way of running off a face of no known form");
        if (!qym_section_known(ask->section, ask->rho))
            return qym_fault("fillet", "a curve across a rounding of no known form, or a conic's shoulder past (0, 1)");
        if (!(ask->setback >= 0.0) || !std::isfinite(ask->setback))
            return qym_not_above_zero(QymSizeName::Distance, "fillet");
        BlendJob job{cx, BlendForm::Fillet, &ask->radius, nullptr, names_of(ask->edges), reach,
                     QymEdgeScope::TheseEdges, "fillet", {}, ask->chain, ask->setback, ask->section, ask->rho, {}, {}};
        job.overflow = ask->overflow;
        for (const QymName& name : qym_items(ask->turned)) job.turned.insert(name.bits);
        return blend_span(*cx, *ask->source, job,
                          SpanAsk{ask->partial, ask->part_start, ask->part_end, ask->own_spans, "fillet"}, out, faults);
    });
}

extern "C" QymStatus qym_build_chamfer(const QymContext* cx, const QymChamferAsk* ask, QymShape** out,
                                     QymEdgeFault* faults) noexcept {
    return qym_guarded("chamfer", [&]() -> QymStatus {
        if (out != nullptr) *out = nullptr;
        const QymStatus need = qym_need(
            "chamfer",
            {{"null context", cx}, {"null request", ask}, {"null output", out}, {"null list of faults", faults}});
        if (!qym_is_ok(need)) return need;
        if (qym_slice_ok(ask->edges))
            for (size_t k = 0; k < ask->edges.len; ++k) faults[k] = QymEdgeFault::Clear;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "chamfer");
        if (!qym_slice_ok(ask->edges)) return qym_fault("chamfer", "a list of edges with items behind a null pointer");
        std::optional<BlendJob> job;
        const QymStatus made = chamfer_job(cx, ask, job);
        if (!qym_is_ok(made)) return made;
        return blend_span(*cx, *ask->source, *job,
                          SpanAsk{ask->partial, ask->part_start, ask->part_end, ask->own_spans, "chamfer"}, out, faults);
    });
}

// THE EDGES A BLEND OF THESE EDGES TAKES: `qym_ask_blend_chain`. The maker of a fillet set to reach as the blend
// reaches, the edges asked added as the blend adds them (each sharp one once), and the chains it laid read without a
// build: the kernel lays the chain of an edge in `Add`, and it is the chain the build rounds (measured on a block with
// its uprights rounded R5, a stadium and a plate of 171 edges: every edge of the chain took a face of the rounding,
// none past it; 0.2 to 1.1 ms against 3 to 5.5 ms a build). The radius lays no chain: one is given. What the tool
// lights before Enter as the edges the blend will take.
extern "C" QymStatus qym_ask_blend_chain(const QymContext* cx, const QymBlendChainAsk* ask, QymRows** rows) noexcept {
    return qym_guarded("ask/blend-chain", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("ask/blend-chain", {{"null context", cx}, {"null request", ask}, {"null rows", rows}});
        if (!qym_is_ok(need)) return need;
        *rows = nullptr;
        if (!qym_alive(ask->shape)) return qym_not_held(QymInput::Asked, "ask/blend-chain");
        if (!qym_slice_ok(ask->edges))
            return qym_fault("ask/blend-chain", "a list of edges with items behind a null pointer");
        if (!chain_known(ask->chain))
            return qym_fault("ask/blend-chain", "a reach along tangent edges of no known form");
        const QymShape& body = *ask->shape;
        const BlendEdges found = edges_named(body, names_of(ask->edges));
        const QymShapeAncestors e2f = faces_of_edges(body.shape);
        QymShapeSet taken;
        std::vector<QymLabel> out;
        for (const std::vector<TopoDS_Edge>& chain : qym_chains_of(body, found, e2f, ask->chain)) {
            for (const TopoDS_Edge& edge : chain) {
                const QymLabel* label = body.edges.Seek(edge);
                if (taken.Add(edge) && label != nullptr) out.push_back(*label);
            }
        }
        return qym_hand_out(qym_rows_of(std::move(out)), rows, "ask/blend-chain");
    });
}
