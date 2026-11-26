// THE RADIUS OF A VARIABLE FILLET LAID ALONG ITS EDGES: `qym_varied_rounding`, the radii given at vertices and at
// points along the edges laid on every edge of every contour of a maker, each where the contour runs - carried between
// two by the kernel's own S-shaped law, or laid point by point where points or a straight transition ask it. On the
// piece of an edge a span cut, the law runs over the whole edge and the piece takes the radii it has there, so a
// point keeps its place and its radius as the ends of the span move.

#include "blend_job.hpp"

#include <BRepAdaptor_Curve.hxx>

#include <BRep_Tool.hxx>
#include <GCPnts_AbscissaPoint.hxx>
#include <GeomAPI_ProjectPointOnCurve.hxx>
#include <GeomAdaptor_Curve.hxx>
#include <Geom_Curve.hxx>
#include <NCollection_Array1.hxx>
#include <Precision.hxx>
#include <TopExp.hxx>
#include <gp_Pnt2d.hxx>

#include <algorithm>
#include <optional>
#include <vector>

namespace qym_blend {

namespace {

/// How many even steps a smooth law laid point by point takes along an edge, the radii given along it added between:
/// the kernel's own law through points is a curve of its own, and the steps hold it to the smooth step between two
/// radii (`qym_smooth_step`). A straight law needs none: the kernel lays a line between each two points.
constexpr int VARIED_STEPS = 40;

/// The even steps a law of `transition` is laid at along an edge: none for a straight law, whose points are its own.
int steps_of(QymRadiusTransition transition) {
    return transition == QymRadiusTransition::Smooth ? VARIED_STEPS : 1;
}
/// Two points of a law closer than this share of the edge are one point: the kernel's law takes one radius at a share,
/// and a share this close is 1e-6 mm along an edge of 1000, the sameness of a point.
constexpr double VARIED_SAME_SHARE = 1e-9;

/// The way the spine of a fillet runs an edge: as its curve runs, or against it.
enum class Runs { AsCurve, Against };

/// The whole edge a piece was cut from, on the curve they share: the curve bounded to the whole edge's parameters.
struct WholeOn {
    GeomAdaptor_Curve curve;
    double first;
    double last;
};

/// A piece of a whole edge on the curve they share: the piece's parameters, the whole edge, and the way the spine
/// runs them.
struct PieceOn {
    double first;
    double last;
    const WholeOn& whole;
    Runs runs;
};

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

/// The radius the law through `given` - sorted, its first at share 0 and its last at 1 - has at share `x`.
double radius_on(const std::vector<GivenRadius>& given, QymRadiusTransition transition, double x) {
    size_t k = 0;
    while (k + 2 < given.size() && given[k + 1].share <= x) ++k;
    const GivenRadius& a = given[k];
    const GivenRadius& b = given[k + 1];
    const double t = b.share > a.share ? std::clamp((x - a.share) / (b.share - a.share), 0.0, 1.0) : 0.0;
    return carried(LawPiece{a, b, t}, transition);
}

/// The law through `given` - sorted, its first at share 0 and its last at 1 - laid point by point: the even steps and
/// every radius given.
NCollection_Array1<gp_Pnt2d> law_through(const std::vector<GivenRadius>& given, QymRadiusTransition transition) {
    std::vector<double> at;
    const int steps = steps_of(transition);
    for (int i = 0; i <= steps; ++i) at.push_back(static_cast<double>(i) / steps);
    for (const GivenRadius& g : given) at.push_back(g.share);
    std::sort(at.begin(), at.end());
    std::vector<double> shares;
    for (double x : at)
        if (shares.empty() || x - shares.back() > VARIED_SAME_SHARE) shares.push_back(x);
    NCollection_Array1<gp_Pnt2d> law(1, static_cast<int>(shares.size()));
    for (size_t i = 0; i < shares.size(); ++i)
        law.SetValue(static_cast<int>(i) + 1, gp_Pnt2d(shares[i], radius_on(given, transition, shares[i])));
    return law;
}

/// The lengths a piece of a whole edge is read by: the whole edge's, how far along it (as its curve runs) the piece
/// starts, and the piece's own, mm.
struct PieceLengths {
    double whole;
    double before;
    double length;
};

/// THE LAW OF A PIECE OF A WHOLE EDGE A SPAN CUT, read off the law `given` over the whole edge, both by shares of
/// their lengths as the spine runs them - the share of a point is a share of the length of its edge, as the kernel's
/// law takes it. Laid at even steps of the piece and at every radius given that falls on it, so the kink or the peak
/// of a point inside the span stands where it is given.
NCollection_Array1<gp_Pnt2d> law_on_piece(const std::vector<GivenRadius>& given, QymRadiusTransition transition,
                                          const PieceOn& on) {
    const double whole = GCPnts_AbscissaPoint::Length(on.whole.curve, on.whole.first, on.whole.last);
    const PieceLengths lengths{whole, GCPnts_AbscissaPoint::Length(on.whole.curve, on.whole.first, on.first),
                               GCPnts_AbscissaPoint::Length(on.whole.curve, on.first, on.last)};
    const bool against = on.runs == Runs::Against;
    // a share of the piece's spine -> the share of the whole edge's spine there, and back
    const auto of_whole = [&](double u) {
        const double along = lengths.before + (against ? 1.0 - u : u) * lengths.length;
        const double x = lengths.whole > 0.0 ? along / lengths.whole : u;
        return against ? 1.0 - x : x;
    };
    const auto of_piece = [&](double s) {
        const double along = (against ? 1.0 - s : s) * lengths.whole - lengths.before;
        const double u = lengths.length > 0.0 ? along / lengths.length : s;
        return against ? 1.0 - u : u;
    };
    std::vector<double> at;
    const int steps = steps_of(transition);
    for (int i = 0; i <= steps; ++i) at.push_back(static_cast<double>(i) / steps);
    for (const GivenRadius& g : given) {
        const double u = of_piece(g.share);
        if (u > 0.0 && u < 1.0) at.push_back(u);
    }
    std::sort(at.begin(), at.end());
    std::vector<double> shares;
    for (double x : at)
        if (shares.empty() || x - shares.back() > VARIED_SAME_SHARE) shares.push_back(x);
    NCollection_Array1<gp_Pnt2d> law(1, static_cast<int>(shares.size()));
    for (size_t i = 0; i < shares.size(); ++i) {
        const double s = std::clamp(of_whole(shares[i]), 0.0, 1.0);
        law.SetValue(static_cast<int>(i) + 1, gp_Pnt2d(shares[i], radius_on(given, transition, s)));
    }
    return law;
}

/// The parameter of `p` on `curve`, where it lies on it within `tolerance`.
std::optional<double> on_curve(const occ::handle<Geom_Curve>& curve, const gp_Pnt& p, double tolerance) {
    GeomAPI_ProjectPointOnCurve nearest(p, curve);
    if (nearest.NbPoints() == 0 || nearest.LowerDistance() > tolerance) return std::nullopt;
    return nearest.LowerDistanceParameter();
}

/// How many whole turns a window on a periodic curve is moved at most to hold its piece: the parameters a projection
/// gives lie within a period of the curve's own, so two turns reach any piece.
constexpr int MAX_TURNS = 2;

/// The parameters a whole edge runs between on a curve.
struct WindowOn {
    double first;
    double last;
    /// The window moved by `shift` along the parameter.
    WindowOn by(double shift) const { return WindowOn{first + shift, last + shift}; }
};

/// The window `w` found again on `curve`, parameterised anew: its ends projected on it, the end after the start - on a
/// periodic curve a turn on where the projection gave it before, and a closed edge, whose ends are one point, a whole
/// turn long. None where an end does not lie on the curve, or an open curve runs the window backward.
std::optional<WindowOn> found_again(const occ::handle<Geom_Curve>& curve, const QymSpanWindow& w, double tolerance) {
    const std::optional<double> a = on_curve(curve, w.start, tolerance);
    if (!a) return std::nullopt;
    const double period = curve->IsPeriodic() ? curve->Period() : 0.0;
    if (w.start.Distance(w.end) <= tolerance) {
        if (period <= 0.0) return std::nullopt;
        return WindowOn{*a, *a + period};
    }
    std::optional<double> b = on_curve(curve, w.end, tolerance);
    if (!b) return std::nullopt;
    if (period > 0.0)
        while (*b <= *a) *b += period;
    if (*b <= *a) return std::nullopt;
    return WindowOn{*a, *b};
}

/// THE WHOLE EDGE THE PIECE `edge` OF THE NAME `name` WAS CUT FROM, among `windows`: the window of that name whose ends
/// stand on the piece's curve at the window's parameters and hold the piece between them - two whole edges of one
/// name told apart by where they stand; on a curve parameterised anew (the seams moved and healed), its ends found on
/// the curve again, by whole turns on a periodic one. None where no window holds the piece.
std::optional<WholeOn> whole_of(const TopoDS_Edge& edge, QymName name, const std::vector<QymSpanWindow>& windows) {
    double f = 0.0;
    double l = 0.0;
    const occ::handle<Geom_Curve> curve = BRep_Tool::Curve(edge, f, l);
    if (curve.IsNull()) return std::nullopt;
    const double tolerance = std::max(BRep_Tool::Tolerance(edge), Precision::Confusion());
    const double slack = Precision::PConfusion();
    const auto holds = [&](double a, double b) { return a <= f + slack && l <= b + slack; };
    for (const QymSpanWindow& w : windows) {
        if (w.name.bits != name.bits) continue;
        const bool stands = curve->Value(w.first).Distance(w.start) <= tolerance &&
                            curve->Value(w.last).Distance(w.end) <= tolerance;
        if (stands && holds(w.first, w.last))
            return WholeOn{GeomAdaptor_Curve(curve, w.first, w.last), w.first, w.last};
    }
    for (const QymSpanWindow& w : windows) {
        if (w.name.bits != name.bits) continue;
        const std::optional<WindowOn> found = found_again(curve, w, tolerance);
        if (!found) continue;
        WindowOn on = *found;
        // on a periodic curve the window is moved by whole turns until it holds the piece
        const double period = curve->IsPeriodic() ? curve->Period() : 0.0;
        for (int turn = 0; period > 0.0 && turn < MAX_TURNS && on.first > f + slack; ++turn) on = on.by(-period);
        for (int turn = 0; period > 0.0 && turn < MAX_TURNS && on.last < l - slack; ++turn) on = on.by(period);
        if (holds(on.first, on.last)) return WholeOn{GeomAdaptor_Curve(curve, on.first, on.last), on.first, on.last};
    }
    return std::nullopt;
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

bool qym_varied_rounding(BRepFilletAPI_MakeFillet& mk, const QymVertexRadii& radii, const BlendEdges& found,
                         const std::vector<QymSpanWindow>& windows) {
    for (int ic = 1; ic <= mk.NbContours(); ++ic) {
        // the kernel lays a straight law as a line between each two points, a smooth one as its curve through them
        mk.SetRadiusTransition(radii.transition == QymRadiusTransition::Straight ? ChFiDS_RadiusTransition::Straight
                                                                                  : ChFiDS_RadiusTransition::Smooth,
                               ic);
        for (int j = 1; j <= mk.NbEdges(ic); ++j) {
            const TopoDS_Edge& edge = mk.Edge(ic, j);
            const TopoDS_Vertex v0 = TopExp::FirstVertex(edge, true);
            const TopoDS_Vertex v1 = TopExp::LastVertex(edge, true);
            if (v0.IsNull() || v1.IsNull()) continue;
            // the edge as the spine runs it: its parameters turned where the contour takes it reversed
            const BRepAdaptor_Curve curve(edge);
            const double f = curve.FirstParameter();
            const double l = curve.LastParameter();
            const Runs runs = edge.Orientation() == TopAbs_REVERSED ? Runs::Against : Runs::AsCurve;
            const AskedEdge* asked = nullptr;
            for (const AskedEdge& one : found.edges)
                if (one.edge.IsSame(edge)) asked = &one;
            // the whole edge a span cut this piece from: the law runs over the whole edge, read on the piece
            const auto of_name = [&](const QymSpanWindow& w) { return w.name.bits == asked->name.bits; };
            const bool cut = asked != nullptr && std::any_of(windows.begin(), windows.end(), of_name);
            const std::optional<WholeOn> whole = cut ? whole_of(edge, asked->name, windows) : std::nullopt;
            if (cut && !whole) return false;
            const double wf = whole ? whole->first : f;
            const double wl = whole ? whole->last : l;
            const auto on = [&](double share) {
                const double p = runs == Runs::Against ? wl - share * (wl - wf) : wf + share * (wl - wf);
                return whole ? whole->curve.Value(p) : curve.Value(p);
            };
            const SpineEnds ends{on(0.0), on(1.0), on(0.25), on(0.75)};
            std::vector<GivenRadius> given{{0.0, radius_at(radii, ends.start)}};
            if (asked != nullptr)
                for (const GivenRadius& g : along_spine(radii, asked->name, ends)) given.push_back(g);
            given.push_back({1.0, radius_at(radii, ends.end)});
            std::sort(given.begin(), given.end(),
                      [](const GivenRadius& a, const GivenRadius& b) { return a.share < b.share; });
            if (whole) {
                mk.SetRadius(law_on_piece(given, radii.transition, PieceOn{f, l, *whole, runs}), ic, j);
                continue;
            }
            if (given.size() == 2 && radii.transition == QymRadiusTransition::Smooth) {
                mk.SetRadius(given.front().radius, given.back().radius, ic, j);
                continue;
            }
            mk.SetRadius(law_through(given, radii.transition), ic, j);
        }
    }
    return true;
}

}  // namespace qym_blend
