// THE ROUNDING RUN OUT TO NOTHING: `qym_runout_rounding`, the law that brings a rounding down to a radius of zero at an
// end of its contour where it cannot end at its full radius - where an edge goes on from that end along the contour
// (two cylinders of one radius crossing: their four edges meet tangent) or where a face of the end edge closes to a
// point there (the apex of a cone). The kernel ends a rounding at such a vertex only as a point: a radius of exactly
// zero there takes its singular corner, any other radius leaves the body open (measured on one edge of a tee of R5
// rounded R2: a constant radius came back with one free edge, a law down to zero sound).

#include "build.hpp"

#include <BRepAdaptor_Curve.hxx>
#include <BRep_Tool.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>
#include <gp_Pnt2d.hxx>

#include <algorithm>
#include <cmath>
#include <optional>

namespace {

/// The points the law of a radius is laid at along an end edge, its ends included: 32 spans, as the rounding by a
/// chord.
constexpr int RUN_POINTS = 33;
/// The most of one edge a ramp runs over where both ends of a contour of one edge run out: half of it, so the two meet
/// at its middle at the full radius.
constexpr double BOTH_ENDS = 0.5;

/// The direction along `edge` away from its vertex `v`, or none where the edge has no direction there. Keyed by the
/// vertex, not by the edge's orientation in a wire as the joints of a sweep are (`way_at` of `build_sweep.cpp`): an end
/// of a contour is a vertex, and the edges meeting it there stand in no wire together.
std::optional<gp_Dir> away_from(const TopoDS_Edge& edge, const TopoDS_Vertex& v) {
    const BRepAdaptor_Curve curve(edge);
    const bool at_first = TopExp::FirstVertex(edge).IsSame(v);
    gp_Pnt p;
    gp_Vec d;
    curve.D1(at_first ? curve.FirstParameter() : curve.LastParameter(), p, d);
    if (d.Magnitude() <= QYM_NORMAL_FLOOR) return std::nullopt;
    gp_Dir out(d);
    if (!at_first) out.Reverse();
    return out;
}

/// What a rounding meets at the end `v` of its contour, along the end edge `last`.
struct EndOf {
    const TopoDS_Edge& last;
    const TopoDS_Vertex& v;
};

/// Whether the rounding must run out at the end `end` of its contour: an edge not of the contour goes on from the end
/// along the end edge, or a face of the end edge closes to a point there. Told by the directions of the edges, not by
/// the tangency of faces the kernel's walk of a chain follows (`runs_on` of `blend_limit.cpp`): the edges going on from
/// the end of an edge of a tee are sharp edges between the same two round faces, and the apex of a cone is no joint.
bool runs_out_at(const EndOf& end, const QymShapeAncestors& e2f, const QymShapeAncestors& v2e,
                 const QymShapeSet& contour) {
    if (e2f.Contains(end.last))
        for (QymShapeList::Iterator f(e2f.FindFromKey(end.last)); f.More(); f.Next())
            for (TopExp_Explorer e(f.Value(), TopAbs_EDGE); e.More(); e.Next()) {
                const TopoDS_Edge seam = TopoDS::Edge(e.Current());
                if (BRep_Tool::Degenerated(seam) &&
                    (TopExp::FirstVertex(seam).IsSame(end.v) || TopExp::LastVertex(seam).IsSame(end.v)))
                    return true;
            }
    const std::optional<gp_Dir> back = away_from(end.last, end.v);
    if (!back || !v2e.Contains(end.v)) return false;
    for (QymShapeList::Iterator it(v2e.FindFromKey(end.v)); it.More(); it.Next()) {
        const TopoDS_Edge other = TopoDS::Edge(it.Value());
        if (contour.Contains(other) || BRep_Tool::Degenerated(other)) continue;
        const std::optional<gp_Dir> on = away_from(other, end.v);
        if (on && on->Dot(back->Reversed()) > QYM_SMOOTH_COSINE) return true;
    }
    return false;
}

/// The smooth step from 0 to 1 over `u` in [0, 1]: 3u^2 - 2u^3, flat at both ends, so the ramp meets the full radius
/// tangent and the end exactly at zero.
double smooth_step(double u) {
    const double t = std::clamp(u, 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

/// Which ends of one edge of a contour run out, and over what share of it.
struct Ramp {
    bool at_start;
    bool at_end;
    double over;
};

/// The law of `radius` along an edge, ramped down to zero at the ends `ramp` names.
NCollection_Array1<gp_Pnt2d> ramp_law(double radius, const Ramp& ramp) {
    NCollection_Array1<gp_Pnt2d> law(1, RUN_POINTS);
    for (int i = 0; i < RUN_POINTS; ++i) {
        const double x = static_cast<double>(i) / (RUN_POINTS - 1);
        double r = radius;
        if (ramp.at_start) r *= smooth_step(x / ramp.over);
        if (ramp.at_end) r *= smooth_step((1.0 - x) / ramp.over);
        law.SetValue(i + 1, gp_Pnt2d(x, r));
    }
    return law;
}

}  // namespace

QymRanOut qym_runout_rounding(BRepFilletAPI_MakeFillet& mk, const TopoDS_Shape& body, const QymShapeAncestors& e2f,
                              const QymRunOut& run) {
    QymShapeAncestors v2e;
    TopExp::MapShapesAndAncestors(body, TopAbs_VERTEX, TopAbs_EDGE, v2e);
    bool ran = false;
    bool as_asked = false;
    for (int ic = 1; ic <= mk.NbContours(); ++ic) {
        const int count = mk.NbEdges(ic);
        if (mk.Closed(ic) || count < 1) continue;
        QymShapeSet contour;
        for (int j = 1; j <= count; ++j) contour.Add(mk.Edge(ic, j));
        const TopoDS_Vertex first = mk.FirstVertex(ic);
        const TopoDS_Vertex last = mk.LastVertex(ic);
        const bool from_start = runs_out_at(EndOf{mk.Edge(ic, 1), first}, e2f, v2e, contour);
        const bool to_end = runs_out_at(EndOf{mk.Edge(ic, count), last}, e2f, v2e, contour);
        ran = ran || from_start || to_end;
        as_asked = as_asked || ((from_start || to_end) && !(count == 1 && from_start && to_end && run.over > BOTH_ENDS));
        for (int j = 1; j <= count; ++j) {
            Ramp ramp{j == 1 && from_start, j == count && to_end, run.over};
            if (ramp.at_start && ramp.at_end) ramp.over = std::min(ramp.over, BOTH_ENDS);
            if (ramp.at_start || ramp.at_end)
                mk.SetRadius(ramp_law(run.radius, ramp), ic, j);
            else
                mk.SetRadius(run.radius, ic, j);
        }
    }
    if (!ran) return QymRanOut::NoEnd;
    return as_asked ? QymRanOut::RanOut : QymRanOut::Shorter;
}
