// THE RADIUS OF A VARIABLE FILLET LAID ALONG ITS EDGES: `qym_varied_rounding`, the radii given at vertices and at
// points along the edges laid on every edge of every contour of a maker, each where the contour runs - carried between
// two by the kernel's own S-shaped law, or laid point by point where points or a straight transition ask it.

#include "blend_job.hpp"

#include <BRepAdaptor_Curve.hxx>

#include <BRep_Tool.hxx>
#include <NCollection_Array1.hxx>
#include <TopExp.hxx>
#include <gp_Pnt2d.hxx>

#include <algorithm>
#include <vector>

namespace qym_blend {

namespace {

/// How many even steps a law laid point by point takes along an edge, the radii given along it added between: the
/// kernel carries the radius between two of its points smoothly, and at 40 a straight law stays within 1e-4 of the
/// straight line at every station, its kink rounded over a fortieth of the edge.
constexpr int VARIED_STEPS = 40;
/// Two points of a law closer than this share of the edge are one point: the kernel's law takes one radius at a share,
/// and a share this close is 1e-6 mm along an edge of 1000, the sameness of a point.
constexpr double VARIED_SAME_SHARE = 1e-9;

/// A radius given at a share of the length of an edge along its spine.
struct GivenRadius {
    double share;
    double radius;
};

/// One piece of a law between two radii given, and how far along it a point stands, a share of it.
struct LawPiece {
    GivenRadius from;
    GivenRadius to;
    double t;
};

/// Where the spine of an edge starts and ends.
struct SpineEnds {
    gp_Pnt start;
    gp_Pnt end;
    /// The points of the edge a quarter and three quarters on as the spine runs it.
    gp_Pnt quarter;
    gp_Pnt three_quarters;
};

/// The radius at a vertex of a fillet of radii at vertices: the radius given at the nearest point within `within`,
/// the fallback where none is that near.
double radius_at(const QymVertexRadii& radii, const gp_Pnt& p) {
    double best = radii.within;
    double out = radii.fallback;
    for (const QymRadiusAt& at : qym_items(radii.at)) {
        const double d = p.Distance(qym_pnt(at.at));
        if (d <= best) {
            best = d;
            out = at.radius;
        }
    }
    return out;
}

/// The radius `transition` carries along `piece`: smoothly, flat at both radii and never past either - the kernel's
/// own law between two radii ([`qym_smooth_step`]) - or straight.
double carried(const LawPiece& piece, QymRadiusTransition transition) {
    const double w = transition == QymRadiusTransition::Smooth ? qym_smooth_step(piece.t) : piece.t;
    return piece.from.radius + w * (piece.to.radius - piece.from.radius);
}

/// The law through `given` - sorted, its first at share 0 and its last at 1 - laid point by point: the even steps and
/// every radius given.
NCollection_Array1<gp_Pnt2d> law_through(const std::vector<GivenRadius>& given, QymRadiusTransition transition) {
    std::vector<double> at;
    for (int i = 0; i <= VARIED_STEPS; ++i) at.push_back(static_cast<double>(i) / VARIED_STEPS);
    for (const GivenRadius& g : given) at.push_back(g.share);
    std::sort(at.begin(), at.end());
    std::vector<double> shares;
    for (double x : at)
        if (shares.empty() || x - shares.back() > VARIED_SAME_SHARE) shares.push_back(x);
    NCollection_Array1<gp_Pnt2d> law(1, static_cast<int>(shares.size()));
    size_t k = 0;
    for (size_t i = 0; i < shares.size(); ++i) {
        const double x = shares[i];
        while (k + 2 < given.size() && given[k + 1].share <= x) ++k;
        const GivenRadius& a = given[k];
        const GivenRadius& b = given[k + 1];
        const double t = b.share > a.share ? std::clamp((x - a.share) / (b.share - a.share), 0.0, 1.0) : 0.0;
        law.SetValue(static_cast<int>(i) + 1, gp_Pnt2d(x, carried(LawPiece{a, b, t}, transition)));
    }
    return law;
}

/// The radii given along the edge named `name` as shares of its spine, which runs between `ends`: a share is counted
/// from the end the request names, so one counted from the end the spine leaves last is turned (1 - s); on a closed
/// edge, whose ends are one point, by the way the request names - its point a quarter on nearer the three quarters of
/// the spine than its quarter turns it.
std::vector<GivenRadius> along_spine(const QymVertexRadii& radii, QymName name, const SpineEnds& ends) {
    std::vector<GivenRadius> out;
    const bool closed = ends.start.Distance(ends.end) <= radii.within;
    for (const QymRadiusAlong& at : qym_items(radii.along)) {
        if (at.edge.bits != name.bits) continue;
        const gp_Pnt from = qym_pnt(at.from);
        const gp_Pnt toward = qym_pnt(at.toward);
        const bool turned = closed ? toward.Distance(ends.three_quarters) < toward.Distance(ends.quarter)
                                   : from.Distance(ends.end) < from.Distance(ends.start);
        out.push_back(GivenRadius{turned ? 1.0 - at.share : at.share, at.radius});
    }
    return out;
}

}  // namespace

void qym_varied_rounding(BRepFilletAPI_MakeFillet& mk, const QymVertexRadii& radii, const BlendEdges& found) {
    for (int ic = 1; ic <= mk.NbContours(); ++ic) {
        for (int j = 1; j <= mk.NbEdges(ic); ++j) {
            const TopoDS_Edge& edge = mk.Edge(ic, j);
            const TopoDS_Vertex v0 = TopExp::FirstVertex(edge, true);
            const TopoDS_Vertex v1 = TopExp::LastVertex(edge, true);
            if (v0.IsNull() || v1.IsNull()) continue;
            // the edge as the spine runs it: its parameters turned where the contour takes it reversed
            const BRepAdaptor_Curve curve(edge);
            const double f = curve.FirstParameter();
            const double l = curve.LastParameter();
            const auto on = [&](double share) {
                return curve.Value(edge.Orientation() == TopAbs_REVERSED ? l - share * (l - f) : f + share * (l - f));
            };
            const SpineEnds ends{BRep_Tool::Pnt(v0), BRep_Tool::Pnt(v1), on(0.25), on(0.75)};
            std::vector<GivenRadius> given{{0.0, radius_at(radii, ends.start)}};
            for (const AskedEdge& one : found.edges) {
                if (!one.edge.IsSame(edge)) continue;
                for (const GivenRadius& g : along_spine(radii, one.name, ends)) given.push_back(g);
                break;
            }
            given.push_back({1.0, radius_at(radii, ends.end)});
            if (given.size() == 2 && radii.transition == QymRadiusTransition::Smooth) {
                mk.SetRadius(given.front().radius, given.back().radius, ic, j);
                continue;
            }
            std::sort(given.begin(), given.end(),
                      [](const GivenRadius& a, const GivenRadius& b) { return a.share < b.share; });
            mk.SetRadius(law_through(given, radii.transition), ic, j);
        }
    }
}

}  // namespace qym_blend
