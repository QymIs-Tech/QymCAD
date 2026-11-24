// THE ANGLE ACROSS AN EDGE OF A BLEND: the angle between its two faces at a point of it (`qym_faces_apart`) - read by
// the blends of `blend.cpp`, the bevel by an angle and the rounding by a chord (`blend_chord.cpp`) - and the curve
// across a rounding laid on its contours (`qym_lay_section`). Whether an edge can carry a blend at all is
// `qym_bladeable` of `common.hpp`, which the questions read too.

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

/// Whether `section` is a curve across a rounding the bridge knows, its one number `rho` in its range: a conic's
/// shoulder strictly inside (0, 1), the leg of a curve continuous in curvature strictly inside (0, 0.5), as the
/// kernel's section takes it.
bool qym_section_known(QymFilletSection section, double rho) {
    if (section == QymFilletSection::Conic) return rho > 0.0 && rho < 1.0;
    if (section == QymFilletSection::CurvatureContinuous) return rho > 0.0 && rho < 0.5;
    return section == QymFilletSection::Circular;
}

/// The curve `section` laid on every contour of `mk` with its one number `rho` - the shoulder of a conic, the leg of a
/// curve continuous in curvature: the kernel takes it per contour, so it is laid once the edges are added; the arc of
/// the radius is the kernel's own and lays nothing.
void qym_lay_section(BRepFilletAPI_MakeFillet& mk, QymFilletSection section, double rho) {
    if (section == QymFilletSection::Circular) return;
    BlendFunc_SectionFamily family;
    family.Kind = section == QymFilletSection::Conic ? BlendFunc_ConicSection : BlendFunc_CurvatureContinuousSection;
    if (section == QymFilletSection::Conic) family.Rho = rho;
    if (section == QymFilletSection::CurvatureContinuous) family.Leg = rho;
    for (int ic = 1; ic <= mk.NbContours(); ++ic) mk.SetSection(family, ic);
}
