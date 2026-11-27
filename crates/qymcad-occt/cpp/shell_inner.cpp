// THE INNER EDGES OF A WALL BY HAND ROUNDED: where a rounding the wall swallowed was thicker than the wall along its
// edge, the inner edge between the walls of the two faces it joined is rounded by the radius left, r - t, at each
// station along it, so the wall keeps its thickness round the inner edge. The one job owned here: that inner rounding.

#include <BRepAdaptor_Curve.hxx>
#include <BRepFilletAPI_MakeFillet.hxx>
#include <BRep_Tool.hxx>
#include <GeomAPI_ProjectPointOnCurve.hxx>
#include <Geom_Curve.hxx>
#include <NCollection_Array1.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Solid.hxx>
#include <gp_Pnt2d.hxx>

#include <optional>
#include <vector>

#include "common.hpp"
#include "shell.hpp"

namespace {

/// The stations along an inner edge its law of the radius is read at: the 33 points a law of a run-out or a chord lays.
constexpr int QYM_INNER_STATIONS = 33;

/// The least radius left (r - t) an inner edge is rounded at, mm: under it the station is sharp. TO MEASURE at the
/// first run: the least radius the walk of the kernel rounds a straight edge between two planes at, ended square.
constexpr double QYM_INNER_FLOOR = 0.05;

/// Where a rolling ball touches a side of a rounding: the point, and the side's normal out of the body there.
struct Contact {
    gp_Pnt at;
    gp_Dir out;
};

/// The point of `face` along its edge `edge` nearest `p`, and the normal of `face` out of the body there; none where
/// the point does not project or the face has no normal there.
std::optional<Contact> contact_on(const TopoDS_Edge& edge, const TopoDS_Face& face, const gp_Pnt& p) {
    double t0 = 0.0, t1 = 0.0;
    const occ::handle<Geom_Curve> curve = BRep_Tool::Curve(edge, t0, t1);
    if (curve.IsNull()) return std::nullopt;
    // the nearest point within the edge, an end where the nearest of the curve lies past it
    GeomAPI_ProjectPointOnCurve onto(p, curve, t0, t1);
    double t = curve->Value(t0).Distance(p) <= curve->Value(t1).Distance(p) ? t0 : t1;
    if (onto.NbPoints() > 0 && onto.LowerDistance() < curve->Value(t).Distance(p)) t = onto.LowerDistanceParameter();
    Contact c{curve->Value(t), gp_Dir()};
    if (!qym_normal_at(edge, face, t, c.at, c.out)) return std::nullopt;
    return c;
}

/// THE RADIUS OF THE ROUNDING `face` IN ITS SECTION NEAREST `p`: the ball rolling between its sides `sides` touches
/// each along the edge it shares with it, and the chord d between the two points it touches and the angle a between
/// the sides' normals there give r = d / (2 sin(a / 2)). The curvature of the face across it is no measure of r where
/// the radius varies: the face twists, and read so a rounding of R1 to R3 by a smooth law came 0.07 short at z 15.5.
/// Exact where the two points nearest `p` are the one ball's - sides flat along the edge, or turned about its axis; on
/// curved sides that bend apart along it they may be two balls', and r reads long by about the square of their shift
/// along the spine over d. None where a side meets it along no edge or the sides stand within `parallel` radians.
std::optional<double> radius_at(const TopoDS_Face& face, const QymShapeList& sides, const gp_Pnt& p,
                                double parallel) {
    std::vector<Contact> touched;
    for (QymShapeList::Iterator it(sides); it.More(); it.Next()) {
        std::optional<Contact> best;
        for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next()) {
            const TopoDS_Edge edge = TopoDS::Edge(ex.Current());
            bool shared = false;
            for (TopExp_Explorer other(it.Value(), TopAbs_EDGE); other.More() && !shared; other.Next())
                shared = other.Current().IsSame(edge);
            if (!shared) continue;
            const std::optional<Contact> c = contact_on(edge, TopoDS::Face(it.Value()), p);
            if (c && (!best || c->at.Distance(p) < best->at.Distance(p))) best = c;
        }
        if (!best) return std::nullopt;
        touched.push_back(*best);
    }
    if (touched.size() != 2) return std::nullopt;
    const double turn = touched[0].out.Angle(touched[1].out);
    if (turn < parallel) return std::nullopt;
    return touched[0].at.Distance(touched[1].at) / (2.0 * std::sin(0.5 * turn));
}

/// The edge of `walled` between the walls named after the faces `a` and `b` of the body, as the wall generator names
/// them (`qym_role_after(ShellWall, 0, 0, name)`); null where there is none.
TopoDS_Edge inner_edge(const QymShape& walled, const QymLabel& a, const QymLabel& b) {
    const QymLabel wall_a = qym_role_after(QymFaceRole::ShellWall, 0, 0, a.name);
    const QymLabel wall_b = qym_role_after(QymFaceRole::ShellWall, 0, 0, b.name);
    QymShapeAncestors faces_of;
    TopExp::MapShapesAndAncestors(walled.shape, TopAbs_EDGE, TopAbs_FACE, faces_of);
    for (int i = 1; i <= faces_of.Extent(); ++i) {
        if (faces_of(i).Extent() != 2) continue;
        const QymLabel* first = walled.faces.Seek(faces_of(i).First());
        const QymLabel* last = walled.faces.Seek(faces_of(i).Last());
        if (first == nullptr || last == nullptr) continue;
        if ((qym_same_label(*first, wall_a) && qym_same_label(*last, wall_b)) ||
            (qym_same_label(*first, wall_b) && qym_same_label(*last, wall_a)))
            return TopoDS::Edge(faces_of.FindKey(i));
    }
    return TopoDS_Edge();
}

}  // namespace

InnerRounded qym_inner_rounded(const QymContext& cx, const InnerAsk& ask) {
    const QymShape& body = ask.walls.body;
    const double t = std::abs(ask.walls.offset);
    QymShapeAncestors faces_of;
    TopExp::MapShapesAndAncestors(body.shape, TopAbs_EDGE, TopAbs_FACE, faces_of);
    BRepFilletAPI_MakeFillet fillet(ask.walled.shape);
    uint32_t laid = 0;
    for (QymShapeList::Iterator it(ask.rounds); it.More(); it.Next()) {
        const TopoDS_Face face = TopoDS::Face(it.Value());
        // the two faces the rounding joined, by their labels: its sides, not its ends
        std::vector<QymLabel> beside;
        // the pieces of a chain of roundings running on into each other are roundings taken off too, no sides
        QymShapeList sides;
        const QymShapeList touching = qym_rounding_sides(cx, faces_of, face);
        for (QymShapeList::Iterator f(touching); f.More(); f.Next())
            if (!qym_listed(ask.rounds, f.Value())) sides.Append(f.Value());
        for (QymShapeList::Iterator f(sides); f.More(); f.Next()) {
            const QymLabel* label = body.faces.Seek(f.Value());
            if (label == nullptr || label->kind != QymLabelKind::Named) continue;
            bool known = false;
            for (const QymLabel& seen : beside) known = known || qym_same_label(seen, *label);
            if (!known) beside.push_back(*label);
        }
        if (beside.size() != 2) continue;
        const TopoDS_Edge edge = inner_edge(ask.walled, beside[0], beside[1]);
        if (edge.IsNull()) continue;
        // the radius left at each station along the inner edge
        BRepAdaptor_Curve curve(edge);
        NCollection_Array1<gp_Pnt2d> law(1, QYM_INNER_STATIONS);
        double most = 0.0;
        bool read = true;
        for (int i = 0; i < QYM_INNER_STATIONS; ++i) {
            const double share = static_cast<double>(i) / (QYM_INNER_STATIONS - 1);
            const double along = curve.FirstParameter() + share * (curve.LastParameter() - curve.FirstParameter());
            const gp_Pnt at = curve.Value(along);
            const std::optional<double> r = radius_at(face, sides, at, cx.tolerances.parallel);
            if (!r) {
                read = false;
                break;
            }
            // where the rounding was no thicker than the wall the edge keeps the least radius the walk takes: sharp
            // but for (1 - pi/4) floor^2 a millimetre of it (2.7e-3 mm^3 over an edge of 5 at 0.05)
            const double left = std::max(*r - t, QYM_INNER_FLOOR);
            most = std::max(most, left);
            law(i + 1) = gp_Pnt2d(share, left);
        }
        // rounded where some of the edge keeps a radius of its own; an edge sharp all along stays sharp
        if (!read || most <= QYM_INNER_FLOOR) continue;
        fillet.Add(edge);
        fillet.SetRadius(law, fillet.NbContours(), 1);
        ++laid;
    }
    InnerRounded out;
    out.asked = laid;
    if (laid == 0) return out;
    try {
        OCC_CATCH_SIGNALS
        fillet.Build();
    } catch (Standard_Failure const&) {
        return out;
    }
    if (!fillet.IsDone() || fillet.Shape().IsNull()) return out;
    QymBuilderHistory history(fillet);
    QymResultSpec spec = ask.spec;
    spec.operands.clear();
    spec.operands.push_back(QymOperand{&ask.walled, QymCarry::Everything, "shell/inner rounding"});
    out.made = qym_result(history, fillet.Shape(), spec);
    return out;
}
