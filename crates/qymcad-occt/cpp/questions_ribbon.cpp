// THE RIBBON OF A ROUNDING ASKED OF AN EDGE: `qym_ask_blend_ribbon`, at stations along an edge the section of the ball
// of the radius asked rolling along it between its two faces - its centre and the points it touches each face at -
// what the view draws where the rounding is refused, so the person sees where it runs past a face. The ball stands
// inside the body at a convex edge and outside it at a concave one; each face is taken as its tangent plane at the
// station, which the section of a rounding of the radius meets exactly on planes and closely on gently bent faces.

#include "blend_tools.hpp"
#include "common.hpp"

#include <BRepAdaptor_Curve.hxx>
#include <TopExp.hxx>
#include <TopoDS.hxx>

#include <vector>

namespace {

/// The most stations an edge is asked at: `StationCount::MOST` of the port, checked again here as every entry checks
/// what crosses the boundary (`docs/FFI.md`).
constexpr uint32_t MOST_STATIONS = 1000;

}  // namespace

QymStatus qym_ask_blend_ribbon(const QymContext* cx, const QymBlendRibbonAsk* ask, QymRows** rows) noexcept {
    return qym_guarded("ask/blend-ribbon", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("ask/blend-ribbon", {{"null context", cx}, {"null request", ask}, {"null rows", rows}});
        if (!qym_is_ok(need)) return need;
        *rows = nullptr;
        if (!qym_alive(ask->shape)) return qym_not_held(QymInput::Asked, "ask/blend-ribbon");
        if (ask->stations == 0 || ask->stations > MOST_STATIONS)
            return qym_fault("ask/blend-ribbon", "stations asked past 1..MOST_STATIONS");
        if (!(ask->radius > 0.0) || !std::isfinite(ask->radius))
            return qym_not_above_zero(QymSizeName::Radius, "ask/blend-ribbon");
        const QymByName by = qym_find_by_name(*ask->shape, TopAbs_EDGE, ask->edge);
        if (by.found.empty()) return qym_names_lost(QymReason::EdgesNotFound, by.lost, "ask/blend-ribbon");
        const TopoDS_Edge edge = TopoDS::Edge(by.found.front().element);
        QymShapeAncestors e2f;
        TopExp::MapShapesAndAncestors(ask->shape->shape, TopAbs_EDGE, TopAbs_FACE, e2f);
        std::vector<QymRibbonRow> out;
        // an edge with no two faces of its own, or that goes neither way, has no ball rolling along it
        const std::optional<QymLean> lean = qym_bladeable(edge, e2f) ? qym_lean_of_edge(edge, e2f) : std::nullopt;
        if (!lean) return qym_hand_out(qym_rows_of(std::move(out)), rows, "ask/blend-ribbon");
        const TopoDS_Face first = TopoDS::Face(e2f.FindFromKey(edge).First());
        const TopoDS_Face second = TopoDS::Face(e2f.FindFromKey(edge).Last());
        const BRepAdaptor_Curve curve(edge);
        const double from = curve.FirstParameter();
        const double to = curve.LastParameter();
        for (uint32_t i = 0; i < ask->stations; ++i) {
            // the stations from end to end, both ends among them, so the ribbon runs the whole edge
            const double share = ask->stations == 1 ? 0.5 : static_cast<double>(i) / (ask->stations - 1.0);
            const double t = from + (to - from) * share;
            const gp_Pnt at = curve.Value(t);
            gp_Dir out_first;
            gp_Dir out_second;
            if (!qym_normal_at(edge, first, t, at, out_first) || !qym_normal_at(edge, second, t, at, out_second))
                continue;
            const std::optional<QymBallSection> ball = qym_ball_section(out_first, out_second, ask->radius, *lean);
            if (!ball) continue;
            const auto off = [&](const gp_Vec& step) { return qym_point_of(at.Translated(step)); };
            out.push_back(QymRibbonRow{qym_point_of(at), off(ball->centre), off(ball->on_first), off(ball->on_second)});
        }
        return qym_hand_out(qym_rows_of(std::move(out)), rows, "ask/blend-ribbon");
    });
}
