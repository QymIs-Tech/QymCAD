#pragma once
// WHAT THE BUILDING OF THE FACES OF A RECOGNITION WORKS WITH: how finely an edge is laid on a surface and checked, the
// edges and loops as they are laid, the broken line of a polyline's edge, and the questions whether a loop crosses
// itself and whether a face holds a point. Read by `recognised_faces.cpp`.

#include "recognised.hpp"

#include <BRepCheck_Wire.hxx>
#include <BRepClass_FaceClassifier.hxx>
#include <BRepTools.hxx>
#include <BRep_Tool.hxx>
#include <Geom2d_BSplineCurve.hxx>
#include <GeomAPI_ProjectPointOnSurf.hxx>
#include <NCollection_Array1.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Wire.hxx>
#include <gp_Pnt2d.hxx>
#include <gp_Vec2d.hxx>

#include <cmath>

/// An edge that parts from its surface by this many steps has swung off it, and the face is not built.
inline constexpr double QYM_SWUNG_OFF = 10.0;
/// A face holds the point amid its region within this many steps.
inline constexpr double QYM_HOLD_STEPS = 10.0;
/// A sphere's face laid within this of a pole (rad of latitude) is left to the mending, which adds the pole.
inline constexpr double QYM_POLE_MARGIN = 1.0e-3;
/// The tolerance an interpolated curve on a surface is fitted to.
inline constexpr double QYM_FIT_2D = 1.0e-12;
/// The points an edge is laid on a surface by: two per point of it, 8 to 200; checked at four times as many.
inline constexpr size_t QYM_LAY_LEAST = 8;
inline constexpr size_t QYM_LAY_MOST = 200;
/// A polyline on a fitted wall is checked at a point each half millimetre of a piece, 16 to 256 a piece: the wall bends
/// between the points it was fitted to, and a side of 33 mm of a simplified handle measured at 17 points showed 0.004
/// where it stood 0.027 off.
inline constexpr double QYM_WALL_CHECK = 0.5;
inline constexpr double QYM_WALL_CHECK_LEAST = 16.0;
inline constexpr double QYM_WALL_CHECK_MOST = 256.0;
/// A seam of a band is checked at this many pieces.
inline constexpr int QYM_SEAM_CHECKS = 32;
/// The halvings that find where a loop crosses the turn of a band's seam: 2^-60 of a step of the curve's parameter.
inline constexpr int QYM_CUT_HALVINGS = 60;
/// A free form fills its border: degree 3, 15 points a curve, 2 iterations, its own tolerances (2D, 3D in steps,
/// angle, curvature), at most degree 8 and 9 segments.
inline constexpr double QYM_FILL_TOL_2D = 1.0e-5;
inline constexpr double QYM_FILL_TOL_ANGLE = 0.01;
inline constexpr double QYM_FILL_TOL_CURVATURE = 0.1;

/// Whether a loop of `face` crosses itself on the face. Only this one question is asked of a face alone: the whole
/// check of a face out of its body refuses sound rings and helices. `BRepCheck_Wire::InContext` asks the same question
/// itself and three more, so it is not called: on a smooth handle of 146 faces it was half of the time of a trial. A
/// face the check cannot read is taken for crossed.
inline bool qym_crosses_itself(const TopoDS_Face& face) {
    bool crossed = false;
    const QymStatus asked = qym_guarded("recognised/loop", [&]() -> QymStatus {
        for (TopExp_Explorer wx(face, TopAbs_WIRE); wx.More() && !crossed; wx.Next()) {
            BRepCheck_Wire loop(TopoDS::Wire(wx.Current()));
            TopoDS_Edge e1;
            TopoDS_Edge e2;
            crossed = loop.SelfIntersect(face, e1, e2, false) == BRepCheck_SelfIntersectingWire;
        }
        return qym_ok();
    });
    return crossed || !qym_is_ok(asked);
}

/// Whether a face holds the point amid its region, projected on its surface as `onto`, `within` that far; the
/// projection's angle may stand a whole turn off the face's own range, brought into it, or the point of
/// the right piece reads as out and the wrong piece is kept.
inline bool qym_holds(const TopoDS_Face& face, GeomAPI_ProjectPointOnSurf& onto, double within) {
    if (face.IsNull()) return false;
    if (!onto.IsDone() || onto.NbPoints() == 0) return true;
    const occ::handle<Geom_Surface> surf = BRep_Tool::Surface(face);
    double u = 0.0, v = 0.0;
    onto.LowerDistanceParameters(u, v);
    double u0 = 0.0, u1 = 0.0, v0 = 0.0, v1 = 0.0;
    BRepTools::UVBounds(face, u0, u1, v0, v1);
    const auto into = [](double x, double lo, double period) {
        const double y = lo + std::fmod(x - lo, period);
        return y < lo ? y + period : y;
    };
    if (surf->IsUPeriodic()) u = into(u, u0, surf->UPeriod());
    if (surf->IsVPeriodic()) v = into(v, v0, surf->VPeriod());
    BRepClass_FaceClassifier inside(face, gp_Pnt2d(u, v), within);
    return inside.State() != TopAbs_OUT;
}

/// An edge whose tolerance was measured, to stand after all the faces.
struct QymToleranceNeeded {
    TopoDS_Edge edge;
    double tolerance;
};

/// An edge of a loop laid on a surface: its parameters, its points on the surface unwrapped along the loop, and the
/// parameters it is checked at.
struct QymLaid {
    uint32_t edge;
    QymRunWay way;
    std::vector<double> t;
    std::vector<gp_Pnt2d> uv;
    std::vector<double> check;
    /// A piece of the edge cut where the seam of a band meets it, laid in its stead; null for the edge itself.
    TopoDS_Edge piece;
    /// Whether the edge is a polyline: its curve on the surface is broken where the edge is.
    bool broken = false;
};

/// THE BROKEN LINE OF A POLYLINE'S EDGE ON ITS SURFACE: straight between the parameters the edge is laid at, moved by
/// `by`. A cubic through the same points swings off a line that turns at its corners: measured on a smooth handle, the
/// borders of its cylinders stood up to 2.17 mm off their edges, under a tolerance of 1.36 mm.
inline occ::handle<Geom2d_BSplineCurve> qym_broken_line(const QymLaid& one, const gp_Vec2d& by) {
    const int n = static_cast<int>(one.t.size());
    if (n < 2) return occ::handle<Geom2d_BSplineCurve>();
    NCollection_Array1<gp_Pnt2d> poles(1, n);
    NCollection_Array1<double> knots(1, n);
    NCollection_Array1<int> mults(1, n);
    for (int j = 1; j <= n; ++j) {
        poles.SetValue(j, one.uv[static_cast<size_t>(j) - 1].Translated(by));
        knots.SetValue(j, one.t[static_cast<size_t>(j) - 1]);
        mults.SetValue(j, j == 1 || j == n ? 2 : 1);
    }
    return new Geom2d_BSplineCurve(poles, knots, mults, 1);
}

/// An edge cut in two where the seam of a band meets it: the edge, and its two pieces in the order of its parameter.
struct QymCut {
    TopoDS_Edge whole;
    TopoDS_Edge first;
    TopoDS_Edge second;
    /// The corner between the pieces.
    TopoDS_Vertex corner;
};

/// One step of a walk round a loop: an edge of the loop as it is used, or a piece of one cut, laid in its stead.
struct QymWalkStep {
    QymEdgeUse use;
    TopoDS_Edge piece;
};

/// A loop laid on a surface: its edges, where it starts and ends in the parameters, and its first corner.
struct QymLaidLoop {
    std::vector<QymLaid> edges;
    gp_Pnt2d start;
    gp_Pnt2d end;
    TopoDS_Vertex first;
};

/// Who decides which piece of a surface a loop bounds: the mending, by the loop's turn; the loop as laid, its first one
/// turned to hold a bounded piece; or every loop by itself, the face on its left - all a plane needs.
enum class QymTurnDecided { ByMending, AsLaid, ByLoops };
/// Whether the loops go in as given or turned round.
enum class QymLoopsTurned { AsGiven, Reversed };

/// One way of building a face by the mending.
struct QymFaceTry {
    QymTurnDecided decided;
    QymLoopsTurned loops;
};
