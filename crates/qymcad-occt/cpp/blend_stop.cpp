// WHERE A BLEND OF THE EDGES PICKED STOPS INSIDE THEIR TANGENT CHAIN: the chains the kernel lays from the edges asked
// (`qym_chains_of`, the one door of the edges a blend takes, which the question of the chain reads too), and the rule
// of such a stop - its end is cut square only where the angle between the faces of the chain stays one along it
// (`qym_stop_angle_held`), else the blend built is refused in words; a run-out lays no cut there.

#include "blend_job.hpp"
#include "build.hpp"

#include <BRepAdaptor_Curve.hxx>
#include <BRepFilletAPI_MakeFillet.hxx>

#include <algorithm>
#include <cmath>
#include <limits>
#include <vector>

namespace qym_blend {

std::vector<std::vector<TopoDS_Edge>> qym_chains_of(const QymShape& body, const BlendEdges& found,
                                                    const QymShapeAncestors& e2f, QymChainReach chain) {
    BRepFilletAPI_MakeFillet mk(body.shape);
    reach_along(mk, chain);
    // each sharp edge asked once - a smooth junction of an earlier blend is passed over, as the blend's own choice of
    // edges passes it, or its chain would hold edges the blend does not take
    QymShapeSet seen;
    for (const AskedEdge& one : found.edges) {
        if (!seen.Add(one.edge) || !qym_bladeable(one.edge, e2f)) continue;
        const BRepAdaptor_Curve curve(one.edge);
        const double t = 0.5 * (curve.FirstParameter() + curve.LastParameter());
        if (qym_meets_smoothly(one.edge, e2f.FindFromKey(one.edge), t, curve.Value(t))) continue;
        mk.Add(1.0, one.edge);
    }
    std::vector<std::vector<TopoDS_Edge>> chains;
    for (int contour = 1; contour <= mk.NbContours(); ++contour) {
        std::vector<TopoDS_Edge> edges;
        for (int j = 1; j <= mk.NbEdges(contour); ++j) edges.push_back(mk.Edge(contour, j));
        chains.push_back(std::move(edges));
    }
    return chains;
}

namespace {

/// The stations along each edge of a chain the angle between its faces is read at, as shares of its parameter: away
/// from its ends, where a corner of the chain turns.
constexpr double QYM_STOP_STATIONS[5] = {0.1, 0.3, 0.5, 0.7, 0.9};

/// How far the angle between the faces of a chain may wander, rad, and the chain still meet at one angle: the
/// normals of a B-spline face, or of a face an earlier blend laid, read at stations wander by far less, and a draft of
/// 0.01 deg (1.7e-4 rad) by more.
constexpr double QYM_STOP_ANGLE_HELD = 1e-4;

/// The angle the faces of an edge of `lean` meet at, rad, inside the body, from the angle `apart` between their
/// normals: below pi at a convex edge, above it at a concave one.
double qym_meeting_angle(QymLean lean, double apart) {
    return lean == QymLean::Convex ? M_PI - apart : M_PI + apart;
}

}  // namespace

QymStatus qym_stop_angle_held(const QymContext& /*cx*/, const QymShape& body, const BlendEdges& found,
                              const QymShapeAncestors& e2f) {
    QymShapeSet asked;
    for (const AskedEdge& one : found.edges) asked.Add(one.edge);
    for (const std::vector<TopoDS_Edge>& chain : qym_chains_of(body, found, e2f, QymChainReach::Tangent)) {
        // the edges picked stop inside the chain where it holds an edge not picked
        if (std::all_of(chain.begin(), chain.end(), [&](const TopoDS_Edge& e) { return asked.Contains(e); })) continue;
        double least = std::numeric_limits<double>::infinity();
        double most = -std::numeric_limits<double>::infinity();
        for (const TopoDS_Edge& edge : chain) {
            if (!e2f.Contains(edge) || e2f.FindFromKey(edge).Extent() != 2) continue;
            const QymShapeList& faces = e2f.FindFromKey(edge);
            // the lean read once an edge, at its middle; an edge that goes neither way tells no angle
            const std::optional<QymLean> lean = qym_lean_of_edge(edge, e2f);
            if (!lean) continue;
            const BRepAdaptor_Curve curve(edge);
            for (const double share : QYM_STOP_STATIONS) {
                const double t = curve.FirstParameter() + share * (curve.LastParameter() - curve.FirstParameter());
                const std::optional<double> apart =
                    qym_faces_apart(edge, TopoDS::Face(faces.First()), TopoDS::Face(faces.Last()), t);
                if (!apart) continue;
                const double meet = qym_meeting_angle(*lean, *apart);
                least = std::min(least, meet);
                most = std::max(most, meet);
            }
        }
        if (std::isfinite(least) && most - least > QYM_STOP_ANGLE_HELD) {
            QymReasonFacts facts = qym_facts();
            facts.blend_stop_angle_varies.least = least;
            facts.blend_stop_angle_varies.most = most;
            return qym_refuse_with(QymReason::BlendStopAngleVaries, facts, "blend/stop",
                                   "the blend stops inside a tangent chain whose faces meet at varying angles");
        }
    }
    return qym_ok();
}

}  // namespace qym_blend
