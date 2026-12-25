#pragma once
// WHAT THE SPLIT FILES OF HALF A BUILD WITH beyond `common.hpp`: the reader of a chain of profile edges and the one way
// the regions of a profile are swept (both defined in `build.cpp`, read by `build_prism.cpp` and `build_sweep.cpp`),
// and the moving of seams off the ends of edges to blend (defined in `blend_seams.cpp`, read by `blend.cpp`). One
// declaration each, so a file that defines one and a file that calls it cannot drift apart.

#include "common.hpp"

#include <algorithm>
#include <map>
#include <vector>

#include <BRepFilletAPI_MakeFillet.hxx>
#include <Geom_Plane.hxx>
#include <BRepAdaptor_Curve.hxx>
#include <BRepPrimAPI_MakeSweep.hxx>
#include <TopoDS_Face.hxx>

/// The outer loop of `wire` read onto `plane` as a chain that need not close (a sweep path, a section of a surface
/// loft), each edge labelled for `role` as `qym_wire_build` labels it with region 0; not oriented. `WireVersion`,
/// `NoProfile` for a loop with no edge, `ProfileNotClosed` where the edges do not join end to end. Defined in
/// `build.cpp`.
QymStatus qym_chain_build(const QymContext& cx, const gp_Ax3& plane, const QymWire& wire, QymFaceRole role,
                          QymBuiltLoop& out);

/// THE POINTS A LAW OF A RADIUS IS LAID AT ALONG AN EDGE, its ends included: 32 spans - a rounding by a chord, the ramp
/// of a run-out, the inner rounding of a wall. With them and the corrections, a chord of 4 along the ellipse where a
/// plane at 30 deg cuts a cylinder of R20 holds to a thousandth at eight turns round it, and along the four tangent
/// edges of the cut of an obround to -0.06 .. +0.03 per cent at 34 stations, its joins and their approaches included
/// (the fork reads the law at the point of the elspine it was laid at, `ChFiDS_FilSpine::ComputeLaw`).
constexpr int QYM_LAW_POINTS = 33;

/// What sweeps one face of a profile into a solid: the builder, built; or the refusal of the step.
using QymIslandSweep = std::function<QymStatus(const TopoDS_Face& face, std::unique_ptr<BRepPrimAPI_MakeSweep>& made)>;

/// What is done to the swept solid of one region before the regions are joined (the prism trimmed by the face it
/// reaches); empty for none.
using QymIslandFinish = std::function<QymStatus(uint32_t region, std::unique_ptr<QymShape>& island)>;

/// THE ONE WAY A PROFILE OPERATION SWEEPS ITS REGIONS: the regions read onto `plane` (`qym_wire_build`, walls labelled
/// `role`), fused in their plane into faces, each face swept by `sweep`, its caps labelled `CapStart`/`CapEnd` with the
/// lowest region it holds and each wall after the profile edge it swept, finished by `finish`, and the solids of
/// regions apart joined into one compound. Defined in `build.cpp`.
/// Which labels of the shapes set side by side cross over into the compound.
enum class QymLabelsKept {
    /// Every label: the shapes share none (the copies of a pattern, each labelled as its own instance).
    Every,
    /// The labels a recipe gave: a Positional number of one shape means nothing beside another and is numbered
    /// afresh across the compound (the solids of regions apart).
    Recipe,
};

/// SHAPES SET SIDE BY SIDE in one compound, not united, the labels `kept` says crossing over; a single shape handed on
/// as it is. Defined in `build.cpp`; used by the regions of a profile and by a pattern whose copies stand apart.
std::unique_ptr<QymShape> qym_side_by_side(std::vector<std::unique_ptr<QymShape>>& parts, QymLabelsKept kept);

QymStatus qym_islands_swept(const QymContext& cx, const gp_Ax3& plane, const QymSlice<QymWire>& regions,
                            QymFaceRole role, const QymIslandSweep& sweep, const QymIslandFinish& finish,
                            std::unique_ptr<QymShape>& out);


/// Whether `section` is a curve across a rounding the bridge knows, a conic with its shoulder strictly inside (0, 1).
/// Defined in `blend_edges.cpp`.
bool qym_section_known(QymFilletSection section, double rho);

/// The curve `section` (of shoulder `rho`, a conic) laid on every contour of `mk`, once its edges are added. Defined in
/// `blend_edges.cpp`.
void qym_lay_section(BRepFilletAPI_MakeFillet& mk, QymFilletSection section, double rho);

/// The angle between the normals out of faces `a` and `b` of `edge` at the parameter `t` of its curve, radians; none
/// where a face has no normal there. Defined in `blend_edges.cpp`; read by the bevel by an angle and the rounding by
/// a chord.
std::optional<double> qym_faces_apart(const TopoDS_Edge& edge, const TopoDS_Face& a, const TopoDS_Face& b, double t);

/// The parameter of `curve` a share `x` of its length along it from its start, running the way `edge` runs in the
/// spine of a rounding: from its last vertex where the edge stands reversed there. Defined in `blend_chord.cpp`; read
/// by the rounding by a chord and the inner rounding of a wall.
double qym_spine_parameter_at(const BRepAdaptor_Curve& curve, const TopoDS_Edge& edge, double x);

/// The parameters of the curve of `edge` where it crosses the plane `across`, within its ends (to 1e-9 of a
/// parameter). Defined in `blend_chord.cpp`; read by the rounding by a chord and the inner rounding of a wall.
std::vector<double> qym_crossings_of(const TopoDS_Edge& edge, const occ::handle<Geom_Plane>& across);

/// How the law of a rounding by a chord was laid: laid, refused where the faces of an edge meet smoothly along it, or
/// not laid where a face of an edge has no normal at a point of its law.
enum class QymChordLaid { Laid, FacesTangent, NoNormals };

/// THE ROUNDING OF `mk` BY THE CHORD `chord`: `prepare` sets a maker of `body` up with its edges added and its reach,
/// and the radius of every edge of its contours is laid as a law that keeps the rounding `chord` wide across the edge,
/// corrected by measure where the angle between its faces changes along it. `FacesTangent` where the faces of an edge
/// meet smoothly somewhere along it. Defined in `blend_chord.cpp`.
QymChordLaid qym_chord_rounding(BRepFilletAPI_MakeFillet& mk, const QymShapeAncestors& e2f, double chord,
                                const std::function<void(BRepFilletAPI_MakeFillet&)>& prepare,
                                const TopoDS_Shape& body);

/// The smooth step from 0 to 1 over `u` in [0, 1]: 3u^2 - 2u^3, flat at both ends - the kernel's own law between two
/// radii, and the ramp of a rounding run out, meeting the full radius tangent and the end exactly at zero.
inline double qym_smooth_step(double u) {
    const double t = std::clamp(u, 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

/// Whether a rounding was run out: at an end of a contour at least; at no end, none needing it; or only over less than
/// the share asked, every end that runs out lying on a contour of one edge that runs out at both its ends, whose ramps
/// meet at its middle - the law of a shorter share, already tried.
enum class QymRanOut { RanOut, NoEnd, Shorter };

/// THE ROUNDING OF `mk` RUN OUT TO NOTHING at the ends of its contours that cannot end at its radius - an edge going
/// on from the end along the contour, or a face of the end edge closing to a point there: the radius `run.radius`
/// along every edge, brought down to exactly zero by a smooth step over the share `run.over` of each such end edge.
/// The edges of `mk` added without a radius. Defined in `blend_runout.cpp`.
QymRanOut qym_runout_rounding(BRepFilletAPI_MakeFillet& mk, const TopoDS_Shape& body, const QymShapeAncestors& e2f,
                              const QymRunOut& run);

/// THE CHECK THAT A BLEND OF `source` STANDS WITHIN IT: `made` stands no further past the box of `source` than `reach`,
/// the size of the blend, and keeps a volume above zero and within that box; refused `BlendPastBody` or
/// `BlendVolumeWrong` otherwise. Defined in `blend_kept.cpp`.
QymStatus qym_kept_in(const QymContext& cx, const QymShape& source, const QymShape& made, double reach);

/// How the edges of a blend lie along a seam: `Curves` where one carries two curves on the surface of a face beside it,
/// `Wire` where that face also meets it twice in its wire. The half of a cone split through its seam keeps both curves
/// on its half face, which meets the edge once: there is no seam to move (`ShapeUpgrade_ShapeDivideClosed` refused it),
/// and the edge is blended as any other.
enum class QymOnSeam { None, Curves, Wire };

/// AN EDGE ALONG A SEAM: closed on a round face - the face comes round to it from both sides - and bounding another
/// face too. The cut lying on the seam of a round face leaves its edge so; the kernel handed one crashes outright in
/// the corner of three bevels at a pole (SIGSEGV), and elsewhere fails, so its seam is moved before the blend is tried.
/// Defined in `blend_seams.cpp`.
QymOnSeam qym_along_a_seam(const QymShape& body, const std::vector<TopoDS_Edge>& edges);

/// The shares of the length of each edge a partial fillet's span runs between, `start` before `end`.
struct QymSpanShares {
    double start;
    double end;
};

/// The spans of a partial fillet: `shares` for every edge, `own` for the edges given a span of their own, by the bits
/// of their names.
struct QymSpans {
    QymSpanShares shares;
    std::map<uint64_t, QymSpanShares> own;
};

/// The window of a whole edge cut for its span: its name, the parameters its 3D curve ran between before the cut and
/// the points of the curve there, so a law of the radius laid over the whole edge is read on its middle piece - the
/// points telling apart two whole edges of one name, and finding the window again on a curve parameterised anew.
struct QymSpanWindow {
    QymName name;
    double first;
    double last;
    gp_Pnt start;
    gp_Pnt end;
};

/// THE BODY WITH EACH EDGE NAMED CUT AT THE TWO ENDS OF ITS SPAN (`blend_partial.cpp`): its own span where it has
/// one, else the fillet's; the middle piece keeps the label of the edge; the window of each whole edge written to
/// `windows`; null where no edge named is found or the cut fails.
std::unique_ptr<QymShape> qym_spans_cut(const QymContext& cx, const QymShape& body, const std::vector<QymName>& names,
                                        const QymSpans& spans, std::vector<QymSpanWindow>& windows);

/// How far a seam is moved: half a turn, or to the eighth of a turn standing farthest in angle from every corner of its
/// face, the lines a third and two thirds of a turn on from it too (the cut of closed faces in three lays them there).
enum class QymSeamTurn { Half, FarthestFromCorners };

/// Which seams of the round faces at the ends of the edges to blend are moved.
enum class QymSeamWhere {
    /// A seam with a vertex on an end itself: the seam and the edge each carry their own vertex at the one point,
    /// apart by the tolerances of the two edges.
    OnTheEnd,
    /// A straight seam (of a cylinder or a cone) with a vertex near an end, under the end of the blend's stripe, and
    /// not on the end.
    UnderTheEnd,
};

/// Which seams are moved, and how near an end of an edge their vertex stands.
struct QymSeamNear {
    QymSeamWhere where;
    double within;
};

/// A seam with a vertex on the end of an edge itself.
constexpr QymSeamNear QYM_SEAM_ON_END{QymSeamWhere::OnTheEnd, 1e-5};

/// THE BODY WITH THE SEAMS AT THE ENDS OF `edges` MOVED AWAY as `turn` says, every label carried and healed, a body of
/// its own; null when no seam `near_by` names stands at an end of those edges or it could not be moved. Moved to the
/// corners' farthest, only a seam an edge running on from it touches is moved, and only by the first parameter of its
/// face. Defined in `blend_seams.cpp`.
std::unique_ptr<QymShape> qym_blend_seams_moved_off(const QymContext& cx, const QymShape& body,
                                                     const std::vector<TopoDS_Edge>& edges, QymSeamTurn turn,
                                                     QymSeamNear near_by);
