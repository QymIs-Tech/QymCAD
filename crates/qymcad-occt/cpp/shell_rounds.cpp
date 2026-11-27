// THE ROUNDINGS OF A BODY TOLD: whether a face is a rounding, and the sides it runs on into tangentially - the one
// job owned here, read by the wall that swallows roundings (`shell.cpp`) and by the inner rounding (`shell_inner.cpp`).

#include <BRepAdaptor_Curve.hxx>
#include <BRep_Tool.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>

#include "common.hpp"
#include "shell.hpp"

namespace {

/// How many stations along an edge two faces are read tangent at, its ends left out: a rounding runs on into its
/// sides all along, an arc drawn to meet them at an angle is degrees off at every one.
constexpr int TANGENT_STATIONS = 5;

/// Whether `face` and `beside` meet tangentially all along `edge`: their normals out of the body within
/// `tol::TANGENT` at every station (`qym_normal_at`). The kernel's continuity of faces reads the B-spline of a
/// rounding whose radius varies 1 to 3 as meeting its sides at an angle where their normals stand 0.0000 deg apart. Not
/// the smooth junction of a listing (`qym_meets_smoothly`, 1.5 deg at the middle): a corner patch meets the roundings
/// beside it 2.5 to 3.3 deg off and is no rounding, and an arc drawn near tangent at its middle is none either.
bool tangent_along(const QymContext& cx, const TopoDS_Edge& edge, const TopoDS_Face& face, const TopoDS_Face& beside) {
    const BRepAdaptor_Curve curve(edge);
    const double t0 = curve.FirstParameter();
    const double t1 = curve.LastParameter();
    for (int k = 1; k <= TANGENT_STATIONS; ++k) {
        const double t = t0 + (t1 - t0) * k / (TANGENT_STATIONS + 1);
        const gp_Pnt at = curve.Value(t);
        gp_Dir a;
        gp_Dir b;
        if (!qym_normal_at(edge, face, t, at, a) || !qym_normal_at(edge, beside, t, at, b)) return false;
        if (a.Angle(b) > cx.tolerances.tangent) return false;
    }
    return true;
}

}  // namespace

/// The faces `face` runs on into tangentially along an edge it shares with each (`tangent_along`), each once.
QymShapeList qym_rounding_sides(const QymContext& cx, const QymShapeAncestors& faces_of, const TopoDS_Face& face) {
    // the faces it runs on into, each once: one side split in two edges is still one face
    QymShapeSet seen;
    QymShapeList sides;
    for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next()) {
        const TopoDS_Edge edge = TopoDS::Edge(ex.Current());
        if (BRep_Tool::Degenerated(edge) || !faces_of.Contains(edge)) continue;
        for (QymShapeList::Iterator it(faces_of.FindFromKey(edge)); it.More(); it.Next()) {
            if (it.Value().IsSame(face) || seen.Contains(it.Value())) continue;
            if (tangent_along(cx, edge, face, TopoDS::Face(it.Value())) && seen.Add(it.Value()))
                sides.Append(it.Value());
        }
    }
    return sides;
}

/// Whether `face` of `body` is a rounding: it runs on tangentially into two faces beside it at least - the two lines
/// its rolling ball touched - whatever its surface and its edges (an arc's cylinder, a torus of a curved edge, a ball
/// of a corner, a B-spline of a varying radius or of a curve continuous in curvature). Taken off, the faces it joined
/// meet where they would without it.
bool qym_a_rounding(const QymContext& cx, const QymShapeAncestors& faces_of, const TopoDS_Face& face) {
    return qym_rounding_sides(cx, faces_of, face).Extent() >= 2;
}
