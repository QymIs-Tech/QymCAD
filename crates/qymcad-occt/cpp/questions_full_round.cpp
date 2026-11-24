// THE FULL ROUND OF A FACE: `qym_ask_full_round`, the radius of the rounding that replaces a flat face between two flat
// sides running the same way along it - the top of a rib - touching all three: the circle inscribed in their section.
// Each plane is n . x = h with n its normal out of the body; the centre c and the radius R stand R inside each,
// n_i . c = h_i - R, three equations in the two coordinates of c across the run and R. The two roundings of that radius
// on the edges of the face with its sides meet at one line of touch on the face and eat it whole, which the blend
// builds (the fork's blends meeting across a face they eat whole).

#include "common.hpp"

#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <gp_Lin.hxx>
#include <TopExp.hxx>
#include <TopoDS.hxx>

#include <algorithm>
#include <cmath>
#include <optional>
#include <vector>

namespace {

/// An edge asked, by its name and as found.
struct NamedEdge {
    QymName name;
    TopoDS_Edge edge;
};

/// The two sides of the face a full round runs between, by their places among the edges found.
struct SidePair {
    size_t first;
    size_t second;
};

/// A straight edge of the face and the flat side beyond it: the line it runs along, the side's plane out of the body.
struct SideEdge {
    QymName name;
    gp_Pnt at;
    gp_Dir along;
    gp_Dir out;
    double length;
};

/// The plane of `face` out of the body at the middle of `edge`, where the face is flat.
std::optional<gp_Dir> flat_out(const TopoDS_Edge& edge, const TopoDS_Face& face) {
    if (BRepAdaptor_Surface(face).GetType() != GeomAbs_Plane) return std::nullopt;
    const BRepAdaptor_Curve curve(edge);
    const double t = 0.5 * (curve.FirstParameter() + curve.LastParameter());
    gp_Dir out;
    if (!qym_normal_at(edge, face, t, curve.Value(t), out)) return std::nullopt;
    return out;
}

/// One equation of the inscribed circle, across the run: `along_u x + along_v y + R = rest`.
struct Equation {
    double along_u;
    double along_v;
    double rest;
};

/// The third column of a determinant of three equations: the ones beside R, or the rests in their place.
enum class Third { Ones, Rests };

/// The determinant of three equations: | a.u a.v t ; b.u b.v t ; c.u c.v t |, `t` their ones or their rests.
double determinant(const Equation& a, const Equation& b, const Equation& c, Third third) {
    const double a3 = third == Third::Rests ? a.rest : 1.0;
    const double b3 = third == Third::Rests ? b.rest : 1.0;
    const double c3 = third == Third::Rests ? c.rest : 1.0;
    return a.along_u * (b.along_v * c3 - b3 * c.along_v) - a.along_v * (b.along_u * c3 - b3 * c.along_u) +
           a3 * (b.along_u * c.along_v - b.along_v * c.along_u);
}

/// The radius inscribed in the planes of `middle`'s face out of the body along `mid_out`, through `mid_at`, and of the
/// two sides `a` and `b`, all square to `run`; none where the three meet in no circle inside.
std::optional<double> inscribed(const gp_Pnt& mid_at, const gp_Dir& mid_out, const SideEdge& a, const SideEdge& b,
                                const gp_Dir& run) {
    // a frame across the run: u, v square to it
    const gp_Dir u = mid_out;
    const gp_Dir v(gp_Vec(run).Crossed(gp_Vec(u)));
    const gp_Pnt origin = mid_at;
    // n_i . (origin + x u + y v) + R = h_i  ->  (n.u) x + (n.v) y + R = h_i - n . origin; R by Cramer's rule
    const auto row = [&](const gp_Dir& n, const gp_Pnt& p) {
        return Equation{n.Dot(u), n.Dot(v), gp_Vec(n).Dot(gp_Vec(origin, p))};
    };
    const Equation top = row(mid_out, mid_at);
    const Equation first = row(a.out, a.at);
    const Equation second = row(b.out, b.at);
    const double d = determinant(top, first, second, Third::Ones);
    if (std::abs(d) <= QYM_NORMAL_FLOOR) return std::nullopt;
    const double r = determinant(top, first, second, Third::Rests) / d;
    if (!(r > 0.0) || !std::isfinite(r)) return std::nullopt;
    return r;
}

}  // namespace

QymStatus qym_ask_full_round(const QymContext* cx, const QymFullRoundAsk* ask, QymFullRoundOut* out) noexcept {
    return qym_guarded("ask/full-round", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("ask/full-round", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_slice_ok(ask->edges)) return qym_fault("ask/full-round", "a list of edges behind a null pointer");
        if (!qym_alive(ask->shape)) return qym_not_held(QymInput::Asked, "ask/full-round");
        const auto none = [] { return qym_refuse(QymReason::FullRoundNotFound, "ask/full-round", "no rib top"); };
        QymShapeAncestors e2f;
        TopExp::MapShapesAndAncestors(ask->shape->shape, TopAbs_EDGE, TopAbs_FACE, e2f);
        // the face every edge asked borders: the face the full round replaces
        std::vector<NamedEdge> edges;
        for (const QymName& name : qym_items(ask->edges)) {
            for (const QymFoundByName& one : qym_find_by_name(*ask->shape, TopAbs_EDGE, name).found)
                edges.push_back(NamedEdge{name, TopoDS::Edge(one.element)});
        }
        if (edges.size() < 2) return none();
        std::optional<TopoDS_Face> middle;
        for (const TopoDS_Shape& candidate : e2f.FindFromKey(edges.front().edge)) {
            const bool shared = std::all_of(edges.begin(), edges.end(), [&](const auto& one) {
                if (!e2f.Contains(one.edge)) return false;
                for (const TopoDS_Shape& f : e2f.FindFromKey(one.edge))
                    if (f.IsSame(candidate)) return true;
                return false;
            });
            if (shared) middle = TopoDS::Face(candidate);
        }
        if (!middle) return none();
        // each straight edge of the face with a flat side beyond it
        std::vector<SideEdge> sides;
        std::optional<gp_Dir> mid_out;
        gp_Pnt mid_at;
        for (const NamedEdge& asked : edges) {
            const TopoDS_Edge& edge = asked.edge;
            const BRepAdaptor_Curve curve(edge);
            if (curve.GetType() != GeomAbs_Line || !qym_bladeable(edge, e2f)) continue;
            const QymShapeList& faces = e2f.FindFromKey(edge);
            const TopoDS_Face side = TopoDS::Face(faces.First().IsSame(*middle) ? faces.Last() : faces.First());
            const std::optional<gp_Dir> side_out = flat_out(edge, side);
            const std::optional<gp_Dir> face_out = flat_out(edge, *middle);
            if (!side_out || !face_out) continue;
            const double t = 0.5 * (curve.FirstParameter() + curve.LastParameter());
            mid_out = face_out;
            mid_at = curve.Value(t);
            sides.push_back(SideEdge{asked.name, curve.Value(t), curve.Line().Direction(), *side_out,
                                     curve.LastParameter() - curve.FirstParameter()});
        }
        if (!mid_out) return none();
        // the two sides running the same way, apart, square to their run: of every such pair the longest
        std::optional<SidePair> pair;
        // square to the run as the tolerance of the program for parallel decides
        const double square_to_run = cx->tolerances.parallel;
        double longest = 0.0;
        for (size_t i = 0; i < sides.size(); ++i) {
            for (size_t j = i + 1; j < sides.size(); ++j) {
                const SideEdge& a = sides[i];
                const SideEdge& b = sides[j];
                if (!a.along.IsParallel(b.along, square_to_run)) continue;
                if (gp_Lin(a.at, a.along).Distance(b.at) <= cx->tolerances.same_point) continue;
                const bool square = std::abs(a.out.Dot(a.along)) <= square_to_run &&
                                    std::abs(b.out.Dot(a.along)) <= square_to_run &&
                                    std::abs(mid_out->Dot(a.along)) <= square_to_run;
                if (!square || a.length + b.length <= longest) continue;
                longest = a.length + b.length;
                pair = SidePair{i, j};
            }
        }
        if (!pair) return none();
        const SideEdge& a = sides[pair->first];
        const SideEdge& b = sides[pair->second];
        const std::optional<double> radius = inscribed(mid_at, *mid_out, a, b, a.along);
        if (!radius) return none();
        *out = QymFullRoundOut{*radius, a.name, b.name};
        return qym_ok();
    });
}
