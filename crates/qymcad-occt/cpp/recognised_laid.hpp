#pragma once
// WHAT THE BUILDING OF THE FACES OF A RECOGNITION WORKS WITH: how finely an edge is laid on a surface and checked, the
// edges and loops as they are laid, and the question whether a loop crosses itself. Read by `recognised_faces.cpp`.

#include "recognised.hpp"

#include <BRepCheck_Wire.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Wire.hxx>
#include <gp_Pnt2d.hxx>

/// An edge that parts from its surface by this many steps has swung off it, and the face is not built.
inline constexpr double QYM_SWUNG_OFF = 100.0;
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
};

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

/// Who decides which piece of a closed surface a loop bounds: the mending, by the loop's turn, or the loop as laid.
enum class QymTurnDecided { ByMending, AsLaid };
/// Whether the loops go in as given or turned round.
enum class QymLoopsTurned { AsGiven, Reversed };

/// One way of building a face by the mending.
struct QymFaceTry {
    QymTurnDecided decided;
    QymLoopsTurned loops;
};
