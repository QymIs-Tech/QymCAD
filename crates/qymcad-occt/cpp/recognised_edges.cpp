// THE CORNERS AND THE EDGES OF A RECOGNISED BODY: a curve per edge, trimmed at its corners, and a vertex per corner
// that spans the curves ending in it. The faces are built on them in `recognised_faces.cpp`.

#include "recognised.hpp"

#include <BRepBuilderAPI_MakeEdge.hxx>
#include <BRep_Builder.hxx>
#include <ElCLib.hxx>
#include <GeomAPI_PointsToBSpline.hxx>
#include <Geom_BSplineCurve.hxx>
#include <Geom_Circle.hxx>
#include <Geom_Ellipse.hxx>
#include <Geom_Line.hxx>
#include <NCollection_Array1.hxx>
#include <TopoDS_Edge.hxx>
#include <gp_Circ.hxx>
#include <gp_Elips.hxx>
#include <gp_Lin.hxx>
#include <gp_Pnt.hxx>

#include <algorithm>
#include <cmath>

namespace {

/// A curve ends this near its start (in its parameter) is no curve.
constexpr double QYM_NO_RANGE = 1.0e-12;
/// How many tolerances a curve through an edge's points keeps to: loosely four, closely one.
constexpr double QYM_HOLD_LOOSE = 4.0;
constexpr double QYM_HOLD_CLOSE = 1.0;

/// How far the angle `b` lies past `a` turning forwards, in [0, 2 pi).
double qym_ahead(double a, double b) {
    const double d = std::fmod(b - a, 2.0 * M_PI);
    return d < 0.0 ? d + 2.0 * M_PI : d;
}

/// A curve of an edge, trimmed at its corners.
struct QymPiece {
    occ::handle<Geom_Curve> curve;
    double u0 = 0.0;
    double u1 = 0.0;
    gp_Pnt start;
};

/// Whether a circle or an ellipse runs the way the edge's points run: through its middle point on the way to its end.
/// AN ARC KNOWN BY ITS ENDS ALONE GOES THE SHORT WAY: with no point between them the middle one is the end itself,
/// every way round passed through it, and an arc of 0.017 mm on a gear became most of a circle of 32.9 - its face took
/// 3408 mm^2 for a triangle of 4e-6.
template <class Conic>
bool qym_forwards(const Conic& conic, const std::vector<gp_Pnt>& p, QymRecEndsTag ends) {
    const bool closed = ends == QymRecEndsTag::Closed;
    const double t0 = ElCLib::Parameter(conic, p.front());
    const double tm = ElCLib::Parameter(conic, p[closed ? 1 : p.size() / 2]);
    const double tz = ElCLib::Parameter(conic, p.back());
    if (closed) return qym_ahead(t0, tm) < M_PI;
    if (p.size() < 3) return qym_ahead(t0, tz) <= M_PI;
    return qym_ahead(t0, tm) <= qym_ahead(t0, tz);
}

/// The range of a conic from `p0` to `p1` the way it turns, a whole turn where the edge closes.
template <class Conic>
void qym_conic_range(const Conic& conic, const gp_Pnt& p0, const gp_Pnt& p1, QymRecEndsTag ends, QymPiece& pc) {
    pc.u0 = ElCLib::Parameter(conic, p0);
    if (ends == QymRecEndsTag::Closed) {
        pc.u1 = pc.u0 + 2.0 * M_PI;
        return;
    }
    pc.u1 = pc.u0 + qym_ahead(pc.u0, ElCLib::Parameter(conic, p1));
    if (pc.u1 <= pc.u0 + QYM_NO_RANGE) pc.u1 += 2.0 * M_PI;
}

/// THE CURVE OF AN EDGE: a line, a circle or an ellipse where the recognition found one, a polyline through its points
/// beside a region left as mesh, a B-spline through them otherwise. Null where it cannot be made.
QymPiece qym_piece(const QymRecEdge& edge, const std::vector<gp_Pnt>& at, double step) {
    QymPiece pc;
    std::vector<gp_Pnt> p;
    for (const QymPoint3& q : qym_items(edge.points)) p.push_back(qym_pnt(q));
    if (p.size() < 2) return pc;
    const QymRecEndsTag ends = edge.ends.tag;
    const bool closed = ends == QymRecEndsTag::Closed;
    const gp_Pnt p0 = closed ? p.front() : at[edge.ends.between.start];
    const gp_Pnt p1 = closed ? p.front() : at[edge.ends.between.end];
    gp_Dir d;
    gp_Dir x;
    switch (edge.curve.tag) {
        case QymRecCurveTag::Line: {
            if (closed || !qym_dir(edge.curve.line.direction, d)) return pc;
            const gp_Lin line(qym_pnt(edge.curve.line.origin), d);
            pc.u0 = ElCLib::Parameter(line, p0);
            pc.u1 = ElCLib::Parameter(line, p1);
            if (pc.u1 <= pc.u0) return pc;
            pc.curve = new Geom_Line(line);
            break;
        }
        case QymRecCurveTag::Circle: {
            if (!qym_dir(edge.curve.circle.axis, d)) return pc;
            const gp_Pnt c = qym_pnt(edge.curve.circle.centre);
            gp_Circ circ(gp_Ax2(c, d), edge.curve.circle.radius);
            if (!qym_forwards(circ, p, ends)) circ = gp_Circ(gp_Ax2(c, d.Reversed()), edge.curve.circle.radius);
            qym_conic_range(circ, p0, p1, ends, pc);
            pc.curve = new Geom_Circle(circ);
            break;
        }
        case QymRecCurveTag::Ellipse: {
            const QymEllipse& e = edge.curve.ellipse;
            if (!qym_dir(e.normal, d) || !qym_dir(e.major_direction, x)) return pc;
            const gp_Pnt c = qym_pnt(e.centre);
            gp_Elips elips(gp_Ax2(c, d, x), e.major, e.minor);
            if (!qym_forwards(elips, p, ends)) elips = gp_Elips(gp_Ax2(c, d.Reversed(), x), e.major, e.minor);
            qym_conic_range(elips, p0, p1, ends, pc);
            pc.curve = new Geom_Ellipse(elips);
            break;
        }
        case QymRecCurveTag::Polyline: {
            // A POLYLINE through the points as they are: an edge beside a region left as mesh has to meet the sides of
            // its triangles exactly, and a smooth curve through the same points bows off them between
            if (closed) p.push_back(p.front());
            std::vector<gp_Pnt> q;
            for (const gp_Pnt& one : p)
                if (q.empty() || one.Distance(q.back()) > QYM_NO_RANGE) q.push_back(one);
            if (q.size() < 2) return pc;
            const int n = static_cast<int>(q.size());
            NCollection_Array1<gp_Pnt> poles(1, n);
            NCollection_Array1<double> knots(1, n);
            NCollection_Array1<int> mults(1, n);
            double run = 0.0;
            for (int k = 0; k < n; ++k) {
                if (k > 0) run += q[static_cast<size_t>(k)].Distance(q[static_cast<size_t>(k) - 1]);
                poles.SetValue(k + 1, q[static_cast<size_t>(k)]);
                knots.SetValue(k + 1, run);
                mults.SetValue(k + 1, (k == 0 || k == n - 1) ? 2 : 1);
            }
            pc.curve = new Geom_BSplineCurve(poles, knots, mults, 1);
            pc.u0 = pc.curve->FirstParameter();
            pc.u1 = pc.curve->LastParameter();
            break;
        }
        case QymRecCurveTag::Through: {
            if (closed) p.push_back(p.front());
            NCollection_Array1<gp_Pnt> arr(1, static_cast<int>(p.size()));
            for (size_t k = 0; k < p.size(); ++k) arr.SetValue(static_cast<int>(k) + 1, p[k]);
            const double hold = edge.curve.through.hold == QymHold::Close ? QYM_HOLD_CLOSE : QYM_HOLD_LOOSE;
            GeomAPI_PointsToBSpline fit(arr, 1, 3, GeomAbs_C1, hold * step);
            if (!fit.IsDone()) return pc;
            pc.curve = fit.Curve();
            pc.u0 = pc.curve->FirstParameter();
            pc.u1 = pc.curve->LastParameter();
            break;
        }
    }
    if (!pc.curve.IsNull()) pc.start = pc.curve->Value(pc.u0);
    return pc;
}

}  // namespace

void qym_edges_and_corners(const QymContext& cx, const QymRecognisedAsk& ask, QymRecognisedFaces& built) {
    BRep_Builder B;
    std::vector<gp_Pnt> at;
    for (const QymPoint3& p : qym_items(ask.vertices)) at.push_back(qym_pnt(p));
    std::vector<double> reach(at.size(), built.step);
    std::vector<QymPiece> pieces;
    for (const QymRecEdge& edge : qym_items(ask.edges)) {
        qym_hear(cx);
        pieces.push_back(qym_piece(edge, at, built.step));
        const QymPiece& pc = pieces.back();
        if (pc.curve.IsNull() || edge.ends.tag != QymRecEndsTag::Between) continue;
        const uint32_t ends[2] = {edge.ends.between.start, edge.ends.between.end};
        for (int end = 0; end < 2; ++end) {
            const gp_Pnt on = pc.curve->Value(end == 0 ? pc.u0 : pc.u1);
            reach[ends[end]] = std::max(reach[ends[end]], QYM_HALF_AGAIN * on.Distance(at[ends[end]]));
        }
    }
    built.corners.resize(at.size());
    for (size_t i = 0; i < at.size(); ++i) B.MakeVertex(built.corners[i], at[i], reach[i]);
    built.edges.resize(pieces.size());
    for (size_t e = 0; e < pieces.size(); ++e) {
        qym_hear_at(cx, e);
        const QymPiece& pc = pieces[e];
        const QymRecEdge& edge = ask.edges.ptr[e];
        if (pc.curve.IsNull()) {
            ++built.lost_edges;
            continue;
        }
        TopoDS_Vertex v0;
        TopoDS_Vertex v1;
        if (edge.ends.tag == QymRecEndsTag::Closed) {
            B.MakeVertex(v0, pc.start, QYM_HALF_AGAIN * built.step);
            v1 = v0;
        } else {
            v0 = built.corners[edge.ends.between.start];
            v1 = built.corners[edge.ends.between.end];
        }
        BRepBuilderAPI_MakeEdge mk(pc.curve, v0, v1, pc.u0, pc.u1);
        if (mk.IsDone())
            built.edges[e] = mk.Edge();
        else
            ++built.lost_edges;
    }
}
