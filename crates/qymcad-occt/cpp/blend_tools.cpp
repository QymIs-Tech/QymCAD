// THE TOOLS OF AN EXACT BLEND LANDED ON THE BODY: `qym_land_blend_tools`, the last step the limiting construction
// (`blend_limit.cpp`) and the mitred corner of bevels (`blend_mitre.cpp`) share - the fills united, the removals cut,
// the measure that nothing but the blend bounds what changed, the merge back of what the booleans split, the labels.

#include "blend_tools.hpp"

#include <BRepAdaptor_Curve.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepAlgoAPI_Fuse.hxx>
#include <BRepClass_FaceClassifier.hxx>
#include <GCPnts_AbscissaPoint.hxx>
#include <ShapeUpgrade_UnifySameDomain.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>

#include <algorithm>
#include <memory>
#include <optional>
#include <utility>

#include "collections.hpp"

std::optional<QymBallSection> qym_ball_section(const gp_Dir& out_first, const gp_Dir& out_second, double radius,
                                               QymLean lean) {
    const double cosine = out_first.Dot(out_second);
    if (1.0 + cosine <= QYM_NORMAL_FLOOR || 1.0 - cosine <= QYM_NORMAL_FLOOR) return std::nullopt;
    // the centre stands at `radius` from each tangent plane: -radius / (1 + cos) (n1 + n2) inside a convex edge, +
    // outside a concave one, (n1 + n2) bisecting the faces; it touches each face `radius` back along its normal
    const double side = lean == QymLean::Convex ? -1.0 : 1.0;
    const gp_Vec centre = (gp_Vec(out_first) + gp_Vec(out_second)) * (side * radius / (1.0 + cosine));
    return QymBallSection{centre, centre - gp_Vec(out_first) * (side * radius),
                          centre - gp_Vec(out_second) * (side * radius)};
}

QymStatus qym_chamfer_size_sound(const QymChamferSize& size, const char* where) {
    switch (size.tag) {
        case QymChamferSizeTag::Equal:
            if (!(size.equal.leg > 0.0)) return qym_not_above_zero(QymSizeName::Leg, where);
            return qym_ok();
        case QymChamferSizeTag::TwoLegs:
            if (!(size.two_legs.first > 0.0) || !(size.two_legs.second > 0.0))
                return qym_not_above_zero(QymSizeName::Leg, where);
            return qym_ok();
        case QymChamferSizeTag::LegAndAngle:
            if (!(size.leg_and_angle.leg > 0.0)) return qym_not_above_zero(QymSizeName::Leg, where);
            if (!(size.leg_and_angle.angle > 0.0)) return qym_not_above_zero(QymSizeName::Angle, where);
            return qym_ok();
    }
    return qym_fault(where, "a chamfer size of no known form");
}

QymStatus qym_blend_not_built(const char* what, const char* where) {
    QymReasonFacts facts = qym_facts();
    facts.blend_not_built.scope = QymEdgeScope::TheseEdges;
    facts.blend_not_built.came = QymBlendCame::NotBuilt;
    return qym_refuse_with(QymReason::BlendNotBuilt, facts, where, what);
}

bool qym_into_face(const TopoDS_Face& face, const gp_Vec& out, const gp_Dir& along, const gp_Pnt& at, double length,
                   gp_Vec& into) {
    gp_Vec across = out.Crossed(gp_Vec(along));
    if (across.Magnitude() < gp::Resolution()) return false;
    across.Normalize();
    const double reach = std::min(QYM_PROBE_OFF_EDGE, length * QYM_PROBE_OFF_EDGE);
    for (double sign : {1.0, -1.0}) {
        // the probe off a curved face is taken to the nearest point of it before it is told in or out
        BRepClass_FaceClassifier cls(face, at.Translated(across * (sign * reach)), QYM_PROBE_ON_FACE);
        if (cls.State() == TopAbs_IN) {
            into = across * sign;
            return true;
        }
    }
    return false;
}

std::optional<gp_Vec> qym_into_by_wire(const TopoDS_Face& face, const TopoDS_Edge& edge, const gp_Vec& out,
                                       const gp_Dir& along) {
    std::optional<TopAbs_Orientation> runs;
    for (TopExp_Explorer e(face, TopAbs_EDGE); e.More(); e.Next()) {
        if (!e.Current().IsSame(edge)) continue;
        const TopAbs_Orientation o = e.Current().Orientation();
        if (runs || (o != TopAbs_FORWARD && o != TopAbs_REVERSED)) return std::nullopt;
        runs = o;
    }
    if (!runs) return std::nullopt;
    const gp_Vec way = *runs == TopAbs_FORWARD ? gp_Vec(along) : -gp_Vec(along);
    gp_Vec into = out.Crossed(way);
    if (into.Magnitude() < gp::Resolution()) return std::nullopt;
    into.Normalize();
    return into;
}

bool qym_all_on_face(const TopoDS_Face& face, std::initializer_list<gp_Pnt> points, double same_point) {
    for (const gp_Pnt& p : points) {
        BRepClass_FaceClassifier cls(face, p, same_point);
        if (cls.State() == TopAbs_OUT) return false;
    }
    return true;
}

void qym_left_in(const QymShapeIndex& result, QymHistory& history, const TopoDS_Shape& from, QymShapeList& into) {
    if (result.Contains(from)) into.Append(from);
    for (QymShapeList::Iterator m(history.Modified(from)); m.More(); m.Next())
        if (result.Contains(m.Value())) into.Append(m.Value());
}

std::optional<QymLean> qym_lean_between(const gp_Vec& out1, const gp_Vec& into1, const gp_Vec& out2,
                                        const gp_Vec& into2) {
    const double in_second = into1.Dot(out2);
    const double in_first = into2.Dot(out1);
    if (in_second < -QYM_CONVEX_COSINE && in_first < -QYM_CONVEX_COSINE) return QymLean::Convex;
    if (in_second > QYM_CONVEX_COSINE && in_first > QYM_CONVEX_COSINE) return QymLean::Concave;
    return std::nullopt;
}

std::optional<QymLean> qym_lean_of_edge(const TopoDS_Edge& edge, const QymShapeAncestors& faces_of) {
    if (!qym_bladeable(edge, faces_of)) return std::nullopt;
    const QymShapeList& faces = faces_of.FindFromKey(edge);
    const BRepAdaptor_Curve curve(edge);
    const double t = qym_half_length_parameter(edge);
    gp_Pnt mid;
    gp_Vec d1;
    curve.D1(t, mid, d1);
    if (d1.Magnitude() <= gp::Resolution()) return std::nullopt;
    const double length = GCPnts_AbscissaPoint::Length(curve);
    // a face beside the edge at its middle: its normal out of the body and the direction into it
    struct Beside {
        gp_Vec out;
        gp_Vec into;
    };
    const auto beside = [&](const TopoDS_Face& face) -> std::optional<Beside> {
        gp_Dir n;
        if (!qym_normal_at(edge, face, t, mid, n)) return std::nullopt;
        Beside b{gp_Vec(n), gp_Vec()};
        if (const std::optional<gp_Vec> by_wire = qym_into_by_wire(face, edge, b.out, gp_Dir(d1))) {
            b.into = *by_wire;
            return b;
        }
        if (!qym_into_face(face, b.out, gp_Dir(d1), mid, length, b.into)) return std::nullopt;
        return b;
    };
    const std::optional<Beside> first = beside(TopoDS::Face(faces.First()));
    const std::optional<Beside> second = beside(TopoDS::Face(faces.Last()));
    if (!first || !second) return std::nullopt;
    return qym_lean_between(first->out, first->into, second->out, second->into);
}

TopoDS_Face qym_first_leg(const QymShapeList& faces, const TopoDS_Face& base, const std::vector<TopoDS_Face>& reference,
                          QymLegTurn turn) {
    TopoDS_Face first = base;
    for (const TopoDS_Face& face : reference)
        for (QymShapeList::Iterator it(faces); it.More(); it.Next())
            if (it.Value().IsSame(face)) first = TopoDS::Face(it.Value());
    if (turn == QymLegTurn::AsAsked) return first;
    return TopoDS::Face(faces.First().IsSame(first) ? faces.Last() : faces.First());
}

QymLegFaces qym_legs_of(const QymShapeList& faces, QymReferenceFaceTag side, const std::vector<TopoDS_Face>& reference,
                        QymLegTurn turn) {
    const TopoDS_Face first = qym_first_leg(faces, qym_reference_pair(faces, side).first, reference, turn);
    const TopoDS_Face second = TopoDS::Face(faces.First().IsSame(first) ? faces.Last() : faces.First());
    return QymLegFaces{first, second};
}

namespace {

/// Whether the strip `b` takes off `face` holds `p`.
bool strip_holds(const QymStrip& b, const TopoDS_Face& face, const gp_Pnt& p, double tol) {
    const gp_Vec from(b.start, p);
    const double s = from.Dot(gp_Vec(b.along));
    if (s <= tol || s >= b.length - tol) return false;
    const auto inside = [&](const TopoDS_Face& f, const gp_Vec& on) {
        if (!f.IsSame(face)) return false;
        const double d = from.Dot(on.Normalized());
        return d > -tol && d < on.Magnitude() - tol;
    };
    return inside(b.first, b.on_first) || inside(b.second, b.on_second);
}

}  // namespace

bool qym_strips_cross(const QymStrip& a, const QymStrip& b, double tol) {
    const gp_Pnt middle = a.start.Translated(gp_Vec(a.along) * (0.5 * a.length));
    return strip_holds(b, a.first, middle.Translated(a.on_first), tol) ||
           strip_holds(b, a.second, middle.Translated(a.on_second), tol);
}

QymStatus qym_land_blend_tools(const QymContext& cx, const QymShape& body, const QymBlendTools& tools, QymShape** out,
                               const char* where) {
    // the fills first, then the removals: at a corner of bevels going in and out the two are laid apart - the tools of
    // the two edges going one way end on the plane of the bevel of the third - so the order does not change the body;
    // it is fixed so two builds run the same
    QymImagesHistory unchanged;
    BRepAlgoAPI_Fuse fuse;
    BRepAlgoAPI_Cut cut;
    std::optional<QymBuilderHistory> fusing;
    std::optional<QymBuilderHistory> cutting;
    TopoDS_Shape now = body.shape;
    if (!tools.fills.IsEmpty()) {
        QymShapeList args;
        args.Append(now);
        if (!qym_boolean_many(fuse, cx, args, tools.fills, QymGaps::Kept))
            return qym_blend_not_built("the fills were not laid on the body", where);
        now = fuse.Shape();
        fusing.emplace(fuse);
    }
    if (!tools.removals.IsEmpty()) {
        QymShapeList args;
        args.Append(now);
        if (!qym_boolean_many(cut, cx, args, tools.removals, QymGaps::Kept))
            return qym_blend_not_built("the tools were not cut from the body", where);
        now = cut.Shape();
        cutting.emplace(cut);
    }
    QymHistory& laid = fusing ? static_cast<QymHistory&>(*fusing) : unchanged;
    QymHistory& taken = cutting ? static_cast<QymHistory&>(*cutting) : unchanged;
    QymChainHistory booleans(laid, taken);
    // THE MEASURE OF THE CONSTRUCTION: what bounds the material taken off or laid on is the surface of each blend and
    // nothing else. A side of a tool left in the body - a prism carried past the end of an edge into a wall, a fill
    // standing out past the end of its edge - took off or laid on what the blend does not, and the construction refuses
    // rather than land a body off its drawing (measured on a frame whose rim was rounded, a prism each into the walls
    // at the corners: 21 mm^3 more than the blend)
    QymShapeIndex left;
    TopExp::MapShapes(now, TopAbs_FACE, left);
    for (QymShapeList::Iterator f(tools.sides); f.More(); f.Next()) {
        QymShapeList kept;
        qym_left_in(left, booleans, f.Value(), kept);
        if (!kept.IsEmpty()) return qym_blend_not_built("a tool reached past the blend into the body", where);
    }
    // A boolean splits what a blend leaves whole: the edge of a face a tool ends on in two along one line, a face in
    // two pieces in one plane. A blend gives one edge and one face there; so does the construction, merged in its plane
    // and along its line (measured: unmerged, a rounding gave four edges an end of two edges, which swapped with the
    // other end on a second rebuild). Only what the booleans touched: two faces they left as they were stay two, though
    // they lie on one surface (measured: the two quarters of a rounding of a rim 2 thick, on one axis, merged into a
    // half round the chamfer after it never reached)
    ShapeUpgrade_UnifySameDomain unify(now, true, true, false);
    QymShapeSet kept_faces;
    for (TopExp_Explorer f(body.shape, TopAbs_FACE); f.More(); f.Next())
        if (booleans.Modified(f.Current()).IsEmpty() && !booleans.Removed(f.Current())) kept_faces.Add(f.Current());
    for (TopAbs_ShapeEnum ty : {TopAbs_EDGE, TopAbs_VERTEX}) {
        QymShapeAncestors around;
        TopExp::MapShapesAndAncestors(now, ty, TopAbs_FACE, around);
        for (int i = 1; i <= around.Extent(); ++i) {
            bool untouched = true;
            for (QymShapeList::Iterator f(around(i)); f.More() && untouched; f.Next())
                untouched = kept_faces.Contains(f.Value());
            if (untouched) unify.KeepShape(around.FindKey(i));
        }
    }
    unify.Build();
    if (unify.Shape().IsNull()) return qym_blend_not_built("the body with the tools landed did not merge back", where);
    // the surface of each blend labelled after its edge, as the blend labels it; nothing else of a tool is left
    std::unique_ptr<QymShape> tool = qym_born(tools.all, [&](QymShape& made, QymCounters&) {
        for (size_t k = 0; k < tools.surfaces.size(); ++k) made.faces.Bind(tools.surfaces[k], tools.labels[k]);
    });
    if (!tool) return qym_fault(where, "the tools came back as nothing");
    QymToolsHistory merging(unify.History());
    QymChainHistory history(booleans, merging);
    QymResultSpec spec;
    spec.operands.push_back(QymOperand{&body, QymCarry::Everything, where});
    spec.operands.push_back(QymOperand{tool.get(), QymCarry::RecipeOnly, where});
    std::unique_ptr<QymShape> made = qym_result(history, unify.Shape(), spec);
    if (!made) return qym_fault(where, "the kernel reported success and returned nothing");
    if (qym_validity(*made, cx.parallel) == QymValidity::Broken)
        return qym_blend_not_built("the body with the tools landed is not sound", where);
    return qym_hand_out(std::move(made), out, where);
}
