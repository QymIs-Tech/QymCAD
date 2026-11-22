// FACES MOVED ALONG THEIR NORMALS: the sheet of faces of a body offset by a distance, each moved face named after the
// face it was taken from. Works on a copy of its own (`qym_own_copy`) and lands its result through the naming door
// (`qym_result`, `qym_born`).

#include <BRepAdaptor_Surface.hxx>
#include <BRepBuilderAPI_Copy.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepOffset_MakeSimpleOffset.hxx>
#include <BRepOffset_SimpleOffset.hxx>
#include <BRepTools_Modifier.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <GeomAPI_ProjectPointOnSurf.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedMap.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Face.hxx>
#include <gp_Cylinder.hxx>

#include <algorithm>
#include <cmath>
#include <memory>
#include <vector>

#include "common.hpp"
#include <NCollection_List.hxx>
#include <TopoDS_Shape.hxx>
#include "collections.hpp"

// --- faces offset into a sheet ---------------------------------------------------------------------------------------

/// THE RADIUS A ROUND FACE WOULD BE MOVED PAST: moved in by its radius a cylinder closes on its axis, past it it turns
/// inside out, and the offset answers only "no result". Which way the face moves is told by its normal at its middle:
/// away from the axis for the outside of a shaft, towards it for the wall of a hole. Below zero when none is.
static double past_radius(const std::vector<TopoDS_Shape>& faces, double dist) {
    for (const TopoDS_Shape& f : faces) {
        BRepAdaptor_Surface surface(TopoDS::Face(f));
        if (surface.GetType() != GeomAbs_Cylinder) continue;
        const gp_Cylinder cylinder = surface.Cylinder();
        const bool outward = qym_faces_out(TopoDS::Face(f), cylinder);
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
    double pu = 0.0;
    double pv = 0.0;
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
                bb.Degenerated(TopoDS::Edge(mod.ModifiedShape(ex.Current())), true);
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
    QymShapeIndex standing;
    TopExp::MapShapes(out, TopAbs_FACE, standing);
    const QymShapeList& images = history.Modified(t.copy->Shape());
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
            t.label = qym_role_after(QymFaceRole::Instance, 0, 0, qym_label_of(body.faces, f).name);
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
