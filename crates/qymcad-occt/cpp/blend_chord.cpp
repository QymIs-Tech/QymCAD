// THE ROUNDING BY A CHORD: `qym_chord_rounding`, the radius law that keeps the width of a rounding across its edge -
// the distance between the lines where it touches its two faces - at the chord asked. Between faces whose normals stand
// phi apart, a ball of radius R touches them a chord 2 R sin(phi / 2) apart; along an edge whose angle changes the
// radius follows it, laid at `CHORD_POINTS` along each edge of the rounding. On curved faces the ball touches away from
// the edge, where the normals are not those at the edge: the rounding is built, its chord measured across it at the
// same points, and the radii corrected by the share they missed, at most `CHORD_PASSES` times.

#include "build.hpp"

#include <BRepAdaptor_Curve.hxx>
#include <BRep_Tool.hxx>
#include <GCPnts_AbscissaPoint.hxx>
#include <GeomAPI_IntCS.hxx>
#include <Geom_Curve.hxx>
#include <Geom_Plane.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>
#include <gp_Pln.hxx>
#include <gp_Pnt2d.hxx>

#include <algorithm>
#include <cmath>
#include <functional>
#include <optional>
#include <vector>

namespace {

/// The points the law of a radius is laid at along each edge, its ends included: 32 spans. With them and the
/// corrections, a chord of 4 along the ellipse where a plane at 30 deg cuts a cylinder of R20 holds to a thousandth at
/// eight turns round it, and along the four tangent edges of the cut of an obround to -0.06 .. +0.03 per cent at 34
/// stations, its joins and their approaches included (`a_rounding_by_a_chord_keeps_its_width_across_its_edge`; the
/// fork reads the law at the point of the elspine it was laid at, `ChFiDS_FilSpine::ComputeLaw`).
constexpr int CHORD_POINTS = 33;
/// How many times the radii are corrected by the chord measured: along a chain of tangent edges the first build is laid
/// in pieces (its lines as cylinders) and the next walked as one, so the corrections settle from the third.
constexpr int CHORD_PASSES = 5;
/// The share of the chord a rounding may miss and stand: a thousandth, what the probe of the cut cylinder holds.
constexpr double CHORD_WITHIN = 1e-3;
/// Two radii laid closer than this share of the first are one radius: the angle between the faces does not change,
/// the rounding is a ball rolled at one radius, whose chord between planes or along a straight generatrix needs no
/// measure.
constexpr double SAME_RADIUS_SHARE = 1e-9;
/// How far past the ends of an edge's curve a meeting with the plane across the rounding is still on the edge.
constexpr double PARAMETER_SLACK = 1e-9;

/// ONE EDGE OF A CONTOUR OF THE ROUNDING: where it stands in the maker (its contour and its place there), the edge and
/// its two faces, and at each point of its law the parameter of its curve and the radius laid.
struct ChordEdge {
    int contour;
    int index;
    TopoDS_Edge edge;
    TopoDS_Face first;
    TopoDS_Face second;
    std::vector<double> at;
    std::vector<double> radii;
};

/// The parameter of `curve` a share `x` of its length along it from its start, running the way `edge` runs in the
/// rounding's spine: from its last vertex where the edge stands reversed there.
double parameter_at(const BRepAdaptor_Curve& curve, const TopoDS_Edge& edge, double x) {
    const double first = curve.FirstParameter();
    const double last = curve.LastParameter();
    const double length = GCPnts_AbscissaPoint::Length(curve);
    const bool reversed = edge.Orientation() == TopAbs_REVERSED;
    const double from = reversed ? last : first;
    const double along = (reversed ? -1.0 : 1.0) * x * length;
    const GCPnts_AbscissaPoint point(curve, along, from);
    return point.IsDone() ? point.Parameter() : from + x * (reversed ? first - last : last - first);
}

/// The edges of the contours of `mk` and their laws laid out of the angle between their faces.
struct LaidOut {
    QymChordLaid laid;
    std::vector<ChordEdge> edges;
};

/// The law of one edge of a contour laid out of the angle between its faces at each point: `FacesTangent` where they
/// meet smoothly at one - no ball of any radius touches them a chord apart there - `NoNormals` where the edge carries
/// no blend or a face of it has no normal at one.
QymChordLaid laid_on(ChordEdge& one, const QymShapeAncestors& e2f, double chord) {
    if (!qym_bladeable(one.edge, e2f)) return QymChordLaid::NoNormals;
    const QymShapeList& faces = e2f.FindFromKey(one.edge);
    const TopoDS_Face a = TopoDS::Face(faces.First());
    const TopoDS_Face b = TopoDS::Face(faces.Last());
    one.first = a;
    one.second = b;
    const BRepAdaptor_Curve curve(one.edge);
    for (int i = 0; i < CHORD_POINTS; ++i) {
        const double t = parameter_at(curve, one.edge, static_cast<double>(i) / (CHORD_POINTS - 1));
        const std::optional<double> apart = qym_faces_apart(one.edge, a, b, t);
        if (!apart) return QymChordLaid::NoNormals;
        if (std::cos(*apart) > QYM_SMOOTH_COSINE) return QymChordLaid::FacesTangent;
        one.at.push_back(t);
        one.radii.push_back(chord / (2.0 * std::sin(0.5 * *apart)));
    }
    return QymChordLaid::Laid;
}

/// Every edge of the contours of `mk` with its law, or the first that could not be laid and why.
LaidOut laid_out(const BRepFilletAPI_MakeFillet& mk, const QymShapeAncestors& e2f, double chord) {
    LaidOut out{QymChordLaid::Laid, {}};
    for (int ic = 1; ic <= mk.NbContours(); ++ic) {
        for (int j = 1; j <= mk.NbEdges(ic); ++j) {
            ChordEdge one{ic, j, mk.Edge(ic, j), TopoDS_Face(), TopoDS_Face(), {}, {}};
            out.laid = laid_on(one, e2f, chord);
            if (out.laid != QymChordLaid::Laid) return out;
            out.edges.push_back(std::move(one));
        }
    }
    return out;
}

/// Whether every radius laid is one radius.
bool one_radius(const std::vector<ChordEdge>& edges) {
    const double first = edges.front().radii.front();
    for (const ChordEdge& one : edges)
        for (double r : one.radii)
            if (std::abs(r - first) > SAME_RADIUS_SHARE * first) return false;
    return true;
}

/// The law of every edge of `edges` laid on `mk`.
void lay(BRepFilletAPI_MakeFillet& mk, const std::vector<ChordEdge>& edges) {
    for (const ChordEdge& one : edges) {
        NCollection_Array1<gp_Pnt2d> law(1, CHORD_POINTS);
        for (int i = 0; i < CHORD_POINTS; ++i)
            law.SetValue(i + 1, gp_Pnt2d(static_cast<double>(i) / (CHORD_POINTS - 1), one.radii[i]));
        mk.SetRadius(law, one.contour, one.index);
    }
}

/// THE LINES WHERE A ROUNDING TOUCHES THE FACES IT RUNS BETWEEN: the edges of the result between a face of the
/// rounding - every face it made, `NewFaces` of each of its surfaces - and a face that is not. Read of the result as a
/// whole and not by the faces of one edge: along a chain of tangent edges the plane square to an edge near its end
/// already crosses the lines along its neighbour's faces (measured on the cut obround: at the joins of its left round
/// end the lines of its own faces were not crossed at all).
std::vector<TopoDS_Edge> touching_of(BRepFilletAPI_MakeFillet& mk) {
    QymShapeSet blends;
    for (int i = 1; i <= mk.NbSurfaces(); ++i)
        for (QymShapeList::Iterator it(mk.NewFaces(i)); it.More(); it.Next()) blends.Add(it.Value());
    QymShapeAncestors e2f;
    TopExp::MapShapesAndAncestors(mk.Shape(), TopAbs_EDGE, TopAbs_FACE, e2f);
    std::vector<TopoDS_Edge> out;
    for (int i = 1; i <= e2f.Extent(); ++i) {
        const QymShapeList& faces = e2f.FindFromIndex(i);
        if (faces.Extent() == 2 && blends.Contains(faces.First()) != blends.Contains(faces.Last()))
            out.push_back(TopoDS::Edge(e2f.FindKey(i)));
    }
    return out;
}

/// The points of `lines` nearest the sharp edge on either side of it where they cross the plane across it.
struct Across {
    std::optional<gp_Pnt> first;
    std::optional<gp_Pnt> second;
};

/// Where the sharp edge stands at a point of its law: the point, the normals out of its two faces there, and how far
/// from it a line of touch is still its rounding's.
struct SharpAt {
    gp_Pnt at;
    gp_Dir first;
    gp_Dir second;
    double reach;
};

/// Keeps `p` as the crossing on the side of the face whose plane it lies in - nearer the tangent plane of the first
/// face than of the second, it is on the first - if it is the nearest there.
void keep_nearest(Across& out, const SharpAt& sharp, const gp_Pnt& p) {
    const gp_Vec off(sharp.at, p);
    if (off.Magnitude() > sharp.reach) return;
    const bool on_first = std::abs(off.Dot(gp_Vec(sharp.first))) < std::abs(off.Dot(gp_Vec(sharp.second)));
    std::optional<gp_Pnt>& side = on_first ? out.first : out.second;
    if (!side || p.Distance(sharp.at) < side->Distance(sharp.at)) side = p;
}

/// The crossings of `lines` with `across` nearest the sharp edge `sharp` on either side of it.
Across crossings(const std::vector<TopoDS_Edge>& lines, const occ::handle<Geom_Plane>& across, const SharpAt& sharp) {
    Across out;
    for (const TopoDS_Edge& one : lines) {
        double first = 0.0;
        double last = 0.0;
        const occ::handle<Geom_Curve> line = BRep_Tool::Curve(one, first, last);
        if (line.IsNull()) continue;
        GeomAPI_IntCS meet(line, across);
        if (!meet.IsDone()) continue;
        for (int k = 1; k <= meet.NbPoints(); ++k) {
            double u = 0.0;
            double v = 0.0;
            double w = 0.0;
            meet.Parameters(k, u, v, w);
            if (w < std::min(first, last) - PARAMETER_SLACK || w > std::max(first, last) + PARAMETER_SLACK) continue;
            keep_nearest(out, sharp, meet.Point(k));
        }
    }
    return out;
}

/// The chord of a rounding across the edge of `one` at the point `i` of its law: the distance between the points
/// nearest the edge on either side where the plane square to it there crosses the lines the rounding touches its faces
/// along; none where a side is not met within `reach` of the edge or a face has no normal there.
std::optional<double> chord_at(const std::vector<TopoDS_Edge>& lines, const ChordEdge& one, size_t i, double reach) {
    const double t = one.at[i];
    const BRepAdaptor_Curve curve(one.edge);
    gp_Pnt p;
    gp_Vec along;
    curve.D1(t, p, along);
    if (along.Magnitude() <= QYM_NORMAL_FLOOR) return std::nullopt;
    SharpAt sharp{p, gp_Dir(0.0, 0.0, 1.0), gp_Dir(0.0, 0.0, 1.0), reach};
    if (!qym_normal_at(one.edge, one.first, t, p, sharp.first) ||
        !qym_normal_at(one.edge, one.second, t, p, sharp.second))
        return std::nullopt;
    const occ::handle<Geom_Plane> across = new Geom_Plane(gp_Pln(p, gp_Dir(along)));
    const Across met = crossings(lines, across, sharp);
    if (!met.first || !met.second) return std::nullopt;
    return met.first->Distance(*met.second);
}

/// The radii of `edges` corrected by the chord the rounding `mk` built measures at their points; the largest share of
/// the chord missed. A point where no chord was measured keeps its radius.
double corrected(BRepFilletAPI_MakeFillet& mk, std::vector<ChordEdge>& edges, double chord) {
    double missed = 0.0;
    const std::vector<TopoDS_Edge> lines = touching_of(mk);
    for (ChordEdge& one : edges) {
        for (size_t i = 0; i < one.at.size(); ++i) {
            const double reach = 2.0 * one.radii[i] + chord;
            const std::optional<double> measured = chord_at(lines, one, i, reach);
            if (!measured || !(*measured > 0.0)) continue;
            missed = std::max(missed, std::abs(*measured - chord) / chord);
            one.radii[i] *= chord / *measured;
        }
    }
    return missed;
}

}  // namespace

QymChordLaid qym_chord_rounding(BRepFilletAPI_MakeFillet& mk, const QymShapeAncestors& e2f, double chord,
                                const std::function<void(BRepFilletAPI_MakeFillet&)>& prepare,
                                const TopoDS_Shape& body) {
    prepare(mk);
    LaidOut out = laid_out(mk, e2f, chord);
    if (out.laid != QymChordLaid::Laid || out.edges.empty()) return out.laid;
    if (!one_radius(out.edges)) {
        for (int pass = 0; pass < CHORD_PASSES; ++pass) {
            BRepFilletAPI_MakeFillet tried(body);
            prepare(tried);
            lay(tried, out.edges);
            tried.Build();
            if (!tried.IsDone()) break;
            if (corrected(tried, out.edges, chord) <= CHORD_WITHIN) break;
        }
    }
    lay(mk, out.edges);
    return QymChordLaid::Laid;
}
