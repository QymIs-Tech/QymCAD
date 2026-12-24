// WHERE THE DRAWING OF A RECOGNISED BODY HAS A HOLE: the faces the mesher leaves without triangles, or lays with a side
// of a triangle inside the face that no second triangle meets. Asked by the trial of `recognised.cpp`, so the rounds of
// a recognition mend such a face as one that was not built.

#include "recognised.hpp"

#include <BRep_Tool.hxx>
#include <Poly_PolygonOnTriangulation.hxx>
#include <Poly_Triangulation.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Edge.hxx>

#include <algorithm>
#include <array>
#include <map>
#include <unordered_map>
#include <vector>

namespace {

/// A side of a triangle by its two nodes, whichever way it runs.
uint64_t qym_side_of(int a, int b) {
    const auto low = static_cast<uint64_t>(std::min(a, b));
    const auto high = static_cast<uint64_t>(std::max(a, b));
    return (high << 32U) | low;
}

/// The nodes of the triangles of a face, each under the first of those that stand on the same point: the mesher gives
/// the two banks of a seam nodes of their own there, and its triangles take either.
std::vector<int> qym_met_nodes(const Poly_Triangulation& laid) {
    std::map<std::array<double, 3>, int> first;
    std::vector<int> met(static_cast<size_t>(laid.NbNodes()) + 1, 0);
    for (int i = 1; i <= laid.NbNodes(); ++i) {
        const gp_Pnt at = laid.Node(i);
        met[static_cast<size_t>(i)] = first.try_emplace({at.X(), at.Y(), at.Z()}, i).first->second;
    }
    return met;
}

/// Whether the triangles of a face fill it: what they end at is the border of the face. A side stands on two triangles,
/// or on one and once in the border, or - on a seam - on two and twice in the border: an even count together, and an
/// odd one is the edge of a hole.
bool qym_fills(const TopoDS_Face& face) {
    TopLoc_Location at;
    const occ::handle<Poly_Triangulation> laid = BRep_Tool::Triangulation(face, at);
    if (laid.IsNull()) return false;
    const std::vector<int> node = qym_met_nodes(*laid);
    std::unordered_map<uint64_t, int> met;
    met.reserve(static_cast<size_t>(laid->NbTriangles()) * 2);
    // a side both ends of which stand on one point is no side: a pole, or a flat triangle there
    const auto stands = [&](int one, int other) {
        const int a = node[static_cast<size_t>(one)];
        const int b = node[static_cast<size_t>(other)];
        if (a != b) ++met[qym_side_of(a, b)];
    };
    for (int i = 1; i <= laid->NbTriangles(); ++i) {
        int n[3] = {0, 0, 0};
        laid->Triangle(i).Get(n[0], n[1], n[2]);
        for (int k = 0; k < 3; ++k) stands(n[k], n[(k + 1) % 3]);
    }
    for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next()) {
        const TopoDS_Edge& edge = TopoDS::Edge(ex.Current());
        const occ::handle<Poly_PolygonOnTriangulation> run = BRep_Tool::PolygonOnTriangulation(edge, laid, at);
        if (run.IsNull()) {
            if (BRep_Tool::Degenerated(edge)) continue;
            return false;
        }
        for (int i = 1; i < run->NbNodes(); ++i) stands(run->Node(i), run->Node(i + 1));
    }
    return std::none_of(met.begin(), met.end(), [](const auto& side) { return side.second % 2 != 0; });
}

}  // namespace

QymShapeSet qym_not_filled(const QymContext& cx, const TopoDS_Shape& body, const QymDrawnAt& drawn) {
    qym_lay_triangles(cx, body,
                      QymLayStep{drawn.deflection, drawn.angle, drawn.angle, QymTrianglesHeld::Dropped,
                                 cx.parallel});
    QymShapeSet holed;
    QymShapeIndex faces;
    TopExp::MapShapes(body, TopAbs_FACE, faces);
    for (int i = 1; i <= faces.Extent(); ++i) {
        qym_hear_at(cx, static_cast<size_t>(i));
        if (!qym_fills(TopoDS::Face(faces(i)))) holed.Add(faces(i));
    }
    return holed;
}
