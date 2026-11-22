// WHAT AN EDGE OF A BLEND IS: whether it can carry one (`qym_bladeable`), and the angle between its two faces at a point
// of it (`qym_faces_apart`) - read by the blends of `blend.cpp`, the bevel by an angle and the rounding by a chord
// (`blend_chord.cpp`).

#include "build.hpp"

#include <BRepAdaptor_Curve.hxx>
#include <BRep_Tool.hxx>

/// AN EDGE A BLEND CAN RUN ALONG: not the point of a pole (no line at all), not the seam of a round face (the face
/// meets itself there, nothing to round), and with a face on either side. Handed to the kernel, the bevel of every edge
/// of a ball cut by a quarter crashed the program outright (SIGSEGV in the corner of three bevels at the pole). An edge
/// closed on one of its faces and bounding another is still an edge: the cut lying along a seam leaves one so, and
/// that is what the moving of seams is for.
bool qym_bladeable(const TopoDS_Edge& e, const QymShapeAncestors& e2f) {
    if (BRep_Tool::Degenerated(e) || !e2f.Contains(e)) return false;
    const QymShapeList& faces = e2f.FindFromKey(e);
    return faces.Extent() == 2 && !faces.First().IsSame(faces.Last());
}

/// The angle between the normals out of faces `a` and `b` of `edge` at the parameter `t` of its curve, radians.
std::optional<double> qym_faces_apart(const TopoDS_Edge& edge, const TopoDS_Face& a, const TopoDS_Face& b, double t) {
    const gp_Pnt at = BRepAdaptor_Curve(edge).Value(t);
    gp_Dir on_a;
    gp_Dir on_b;
    if (!qym_normal_at(edge, a, t, at, on_a) || !qym_normal_at(edge, b, t, at, on_b)) return std::nullopt;
    return on_a.Angle(on_b);
}
