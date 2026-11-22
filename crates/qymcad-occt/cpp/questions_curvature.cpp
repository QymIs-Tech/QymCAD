// THE CURVATURE OF THE FACES OF AN EDGE ACROSS IT: `qym_ask_edge_curvature`, at stations along an edge the normal
// curvature of each of its two faces in the direction square to the edge in the face's tangent plane - positive where
// the face bends away from its outward normal, as a convex face does - what tells a rounding that meets its faces
// tangent only (the curvature jumps across the line) from one that meets them with its curvature too (G2: the two
// agree). OCCT's curvature is the second form over the first along the surface's normal, -1/R on a ball of R whose
// normal points out; it is turned to the face's outward normal and that sign.

#include "common.hpp"

#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRepLProp_SLProps.hxx>
#include <BRep_Tool.hxx>
#include <Geom2d_Curve.hxx>
#include <TopExp.hxx>
#include <TopoDS.hxx>

#include <vector>

namespace {

/// The most stations an edge is asked at: `StationCount::MOST` of the port, checked again here as every entry checks
/// what crosses the boundary (`docs/FFI.md`).
constexpr uint32_t MOST_STATIONS = 1000;

/// The point of an edge a curvature is read at: its parameter, the point there and the direction the edge runs.
struct EdgeAt {
    double t;
    gp_Pnt at;
    gp_Dir along;
};

/// The normal curvature of `face` in the direction square to the edge `edge` at `where`, signed to the face's outward
/// normal, and that direction; none where the face has no curvature defined there. The normal is read off the same
/// props of order 2 the curvature is, not through `qym_normal_at`, so the two stand at one (u, v).
std::optional<double> across_of(const TopoDS_Edge& edge, const TopoDS_Face& face, const EdgeAt& where, gp_Dir& across) {
    gp_Pnt2d uv;
    if (!qym_mid_on_face(edge, face, where.t, where.at, uv)) return std::nullopt;
    BRepLProp_SLProps props(BRepAdaptor_Surface(face), uv.X(), uv.Y(), 2, QYM_NORMAL_TOLERANCE);
    if (!props.IsNormalDefined() || !props.IsCurvatureDefined()) return std::nullopt;
    gp_Dir normal = props.Normal();
    // the surface's normal turned out of the body with the face, and the curvature turned with it to bend away from
    // that normal: a convex face positive
    const double sign = face.Orientation() == TopAbs_REVERSED ? 1.0 : -1.0;
    if (face.Orientation() == TopAbs_REVERSED) normal.Reverse();
    const gp_Vec square = gp_Vec(normal).Crossed(gp_Vec(where.along));
    if (square.Magnitude() <= QYM_NORMAL_FLOOR) return std::nullopt;
    across = gp_Dir(square);
    if (props.IsUmbilic()) return sign * props.MaxCurvature();
    gp_Dir most;
    gp_Dir least;
    props.CurvatureDirections(most, least);
    const double cos_most = across.Dot(most);
    const double cos_least = across.Dot(least);
    return sign * (props.MaxCurvature() * cos_most * cos_most + props.MinCurvature() * cos_least * cos_least);
}

}  // namespace

QymStatus qym_ask_edge_curvature(const QymContext* cx, const QymEdgeCurvatureAsk* ask, QymRows** rows) noexcept {
    return qym_guarded("ask/edge-curvature", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("ask/edge-curvature", {{"null context", cx}, {"null request", ask}, {"null rows", rows}});
        if (!qym_is_ok(need)) return need;
        *rows = nullptr;
        if (!qym_alive(ask->shape)) return qym_not_held(QymInput::Asked, "ask/edge-curvature");
        if (ask->stations == 0 || ask->stations > MOST_STATIONS)
            return qym_fault("ask/edge-curvature", "stations asked past 1..MOST_STATIONS");
        const QymByName by = qym_find_by_name(*ask->shape, TopAbs_EDGE, ask->edge);
        if (by.found.empty()) return qym_names_lost(QymReason::EdgesNotFound, by.lost, "ask/edge-curvature");
        const TopoDS_Edge edge = TopoDS::Edge(by.found.front().element);
        QymShapeAncestors e2f;
        TopExp::MapShapesAndAncestors(ask->shape->shape, TopAbs_EDGE, TopAbs_FACE, e2f);
        std::vector<QymCurvatureRow> out;
        // an edge with no two faces of its own - a seam, the point of a pole, a free edge - has nothing across it
        if (!qym_bladeable(edge, e2f)) return qym_hand_out(qym_rows_of(std::move(out)), rows, "ask/edge-curvature");
        const TopoDS_Face first = TopoDS::Face(e2f.FindFromKey(edge).First());
        const TopoDS_Face second = TopoDS::Face(e2f.FindFromKey(edge).Last());
        const QymLabel* first_label = ask->shape->faces.Seek(first);
        const QymLabel* second_label = ask->shape->faces.Seek(second);
        const BRepAdaptor_Curve curve(edge);
        const double from = curve.FirstParameter();
        const double to = curve.LastParameter();
        for (uint32_t i = 0; i < ask->stations; ++i) {
            const double t = from + (to - from) * (static_cast<double>(i) + 0.5) / static_cast<double>(ask->stations);
            gp_Pnt at;
            gp_Vec d;
            curve.D1(t, at, d);
            if (d.Magnitude() <= QYM_NORMAL_FLOOR) continue;
            gp_Dir across_first;
            gp_Dir across_second;
            const EdgeAt where{t, at, gp_Dir(d)};
            const std::optional<double> k_first = across_of(edge, first, where, across_first);
            const std::optional<double> k_second = across_of(edge, second, where, across_second);
            if (!k_first || !k_second) continue;
            QymCurvatureRow row{};
            row.at = qym_point_of(at);
            row.across = qym_vec_of(across_first);
            if (first_label != nullptr) row.first_face = *first_label;
            row.first = *k_first;
            if (second_label != nullptr) row.second_face = *second_label;
            row.second = *k_second;
            out.push_back(row);
        }
        return qym_hand_out(qym_rows_of(std::move(out)), rows, "ask/edge-curvature");
    });
}
