// THE ANGLE ACROSS AN EDGE OF A BLEND: the angle between its two faces at a point of it (`qym_faces_apart`) - read by
// the blends of `blend.cpp`, the bevel by an angle and the rounding by a chord (`blend_chord.cpp`). Whether an edge can
// carry a blend at all is `qym_bladeable` of `common.hpp`, which the questions read too.

#include "build.hpp"

#include <BRepAdaptor_Curve.hxx>
#include <BRep_Tool.hxx>

/// The angle between the normals out of faces `a` and `b` of `edge` at the parameter `t` of its curve, radians.
std::optional<double> qym_faces_apart(const TopoDS_Edge& edge, const TopoDS_Face& a, const TopoDS_Face& b, double t) {
    const gp_Pnt at = BRepAdaptor_Curve(edge).Value(t);
    gp_Dir on_a;
    gp_Dir on_b;
    if (!qym_normal_at(edge, a, t, at, on_a) || !qym_normal_at(edge, b, t, at, on_b)) return std::nullopt;
    return on_a.Angle(on_b);
}
