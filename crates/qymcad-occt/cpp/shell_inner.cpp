// THE INNER EDGES OF A WALL BY HAND ROUNDED: where a rounding the wall swallowed was thicker than the wall along its
// edge, the inner edge between the walls of the two faces it joined is rounded by the radius left, r - t, at each
// station along it, so the wall keeps its thickness round the inner edge. The one job owned here: that inner rounding.

#include <BRepAdaptor_Curve.hxx>
#include <BRepFilletAPI_MakeFillet.hxx>
#include <BRepLProp_SLProps.hxx>
#include <BRep_Tool.hxx>
#include <GeomAPI_ProjectPointOnSurf.hxx>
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

/// The radius of curvature of `face` across its rounding at the point of it nearest `p`: its tightest bend there; none
/// where the point does not project or the face does not bend.
std::optional<double> radius_at(const TopoDS_Face& face, const gp_Pnt& p) {
    GeomAPI_ProjectPointOnSurf onto(p, BRep_Tool::Surface(face));
    if (onto.NbPoints() == 0) return std::nullopt;
    double u = 0.0, v = 0.0;
    onto.LowerDistanceParameters(u, v);
    const BRepAdaptor_Surface surface(face);
    BRepLProp_SLProps props(surface, u, v, 2, QYM_NORMAL_TOLERANCE);
    if (!props.IsCurvatureDefined()) return std::nullopt;
    const double k = std::max(std::abs(props.MaxCurvature()), std::abs(props.MinCurvature()));
    if (!(k > 0.0)) return std::nullopt;
    return 1.0 / k;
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
        if (!qym_a_rounding(faces_of, face)) continue;
        // the two faces the rounding joined, by their labels
        std::vector<QymLabel> beside;
        for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next()) {
            if (!faces_of.Contains(ex.Current())) continue;
            for (QymShapeList::Iterator f(faces_of.FindFromKey(ex.Current())); f.More(); f.Next()) {
                if (f.Value().IsSame(face)) continue;
                const QymLabel* label = body.faces.Seek(f.Value());
                if (label == nullptr || label->kind != QymLabelKind::Named) continue;
                bool known = false;
                for (const QymLabel& seen : beside) known = known || qym_same_label(seen, *label);
                if (!known) beside.push_back(*label);
            }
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
            const std::optional<double> r = radius_at(face, at);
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
    (void)cx;
    out.made = qym_result(history, fillet.Shape(), spec);
    return out;
}
