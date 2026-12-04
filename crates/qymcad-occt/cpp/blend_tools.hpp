// THE EXACT BLEND BUILT AS THE TOOLS IT TAKES OFF AND LAYS ON: what the limiting construction (`blend_limit.cpp`) and
// the mitred corner of bevels (`blend_mitre.cpp`) share - an edge asked, the refusal of a construction that does not
// apply, the probes of faces, and the one door that lands the tools on the body (`qym_land_blend_tools`) - and the ask
// the first hands the second (`qym_mitre_bevels`).

#pragma once

#include "common.hpp"

#include <TopoDS_Compound.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>

#include <initializer_list>
#include <optional>
#include <vector>

/// WHICH WAY THE LEGS OF AN EDGE LIE: as the side asked names them, or turned - the first leg on the other face of the
/// pair. A chamfer of two legs turns the edges asked so one by one, as a person flips the bevel of one edge.
enum class QymLegTurn { AsAsked, Turned };

/// THE SIZE OF ONE EDGE OF AN EXACT BLEND: a radius or the first leg `first`, the second leg `second` - or the angle
/// it is made of on each edge's faces - and the side and faces the first leg is laid on. The blend's own size, or the
/// size of the set the edge stands in.
struct QymEdgeSize {
    double first = 0.0;
    double second = 0.0;
    std::optional<double> angle;
    QymReferenceFaceTag side = QymReferenceFaceTag::FirstSide;
    std::vector<TopoDS_Face> reference;
};

/// An edge asked: the edge, its place in the ask, which way its legs lie, and its size.
struct QymLimitEdge {
    TopoDS_Edge edge;
    uint32_t place;
    /// Which way its legs lie.
    QymLegTurn turn = QymLegTurn::AsAsked;
    /// Its size.
    QymEdgeSize size;
};

/// THE TOOLS OF AN EXACT BLEND: the solids laid on the body (`fills`, the bevel of an edge going in fills the corner)
/// and taken off it (`removals`), every one in `all`; the faces of them that are the blend (`surfaces`, each labelled
/// by the label beside it), and the faces that bound no blend (`sides`) - one of those left in the body is material
/// the blend does not take off or lay on, and the construction refuses.
struct QymBlendTools {
    QymShapeList fills;
    QymShapeList removals;
    QymShapeList sides;
    TopoDS_Compound all;
    std::vector<TopoDS_Face> surfaces;
    std::vector<QymLabel> labels;
};

/// The probe a little way off an edge that tells which side of it a face lies on: a thousandth of a millimetre, or a
/// thousandth of the edge when that is shorter.
constexpr double QYM_PROBE_OFF_EDGE = 1e-3;
/// How near a probe must stand to a face to count as on it, beside the edge.
constexpr double QYM_PROBE_ON_FACE = 1e-7;
/// The sine below which two directions run along one another: `tol::DIRECTION`.
constexpr double QYM_ALONG_SINE = 1e-12;
/// An edge shorter than this has no direction to run a tool along.
constexpr double QYM_SHORTEST_EDGE = 1e-6;
/// Two faces meet convexly when going into either goes into the body beside the other by more than this cosine, and
/// concavely when it goes out of it by more.
constexpr double QYM_CONVEX_COSINE = 1e-9;

/// Which way an edge goes: convex - its blend takes material off - or concave - its blend lays material on.
enum class QymLean { Convex, Concave };

/// WHICH WAY AN EDGE GOES between faces looking `out1` and `out2`, going `into1` and `into2` across it: convex where
/// going into either goes into the body beside the other, concave where it goes out of it; none where they meet
/// smoothly (`QYM_CONVEX_COSINE`).
std::optional<QymLean> qym_lean_between(const gp_Vec& out1, const gp_Vec& into1, const gp_Vec& out2,
                                        const gp_Vec& into2);

/// WHICH WAY AN EDGE OF THE BODY GOES, asked or not, told at its middle (`qym_half_length_parameter`); none where it
/// has not two faces of its own, or they meet smoothly there. The listing of the edges tells each sharp edge by it, and
/// a rounding chosen by rule takes the convex or the concave ones.
std::optional<QymLean> qym_lean_of_edge(const TopoDS_Edge& edge, const QymShapeAncestors& faces_of);

/// The refusal of a blend not built on these edges - an exact construction that does not apply, a corner the kernel is
/// not handed - said at `where`.
QymStatus qym_blend_not_built(const char* what, const char* where);

/// THE SECTION OF THE BALL OF A ROUNDING at a point of an edge, as offsets from that point: the centre of the ball of
/// `radius` touching the tangent planes of the two faces - looking out along `out_first` and `out_second` - and its two
/// points of touch, inside the body at a convex edge and outside it at a concave one. None where the faces look one way
/// or opposite ways: no ball fits between. The one reading of a rolling ball's section, for the exact construction of
/// a blend and the ribbon of a rounding asked.
struct QymBallSection {
    gp_Vec centre;
    gp_Vec on_first;
    gp_Vec on_second;
};
std::optional<QymBallSection> qym_ball_section(const gp_Dir& out_first, const gp_Dir& out_second, double radius,
                                               QymLean lean);

/// WHETHER A CHAMFER SIZE CAN BE BUILT: of a known form, each leg and the angle above zero; the one check of a size
/// the build of a chamfer and its exact construction both read. `where` names the step in its refusals.
QymStatus qym_chamfer_size_sound(const QymChamferSize& size, const char* where);

/// Whether every one of `points` is on `face` - inside it or on its boundary: where a blend lands, looked at along its
/// edge. A size past the face is a blend rolling over the edge of the next one, which the kernel refuses and the exact
/// constructions do not build either (measured: a chamfer of 10.5 on a side 10 high came in green, the bottom of the
/// block cut).
bool qym_all_on_face(const TopoDS_Face& face, std::initializer_list<gp_Pnt> points, double same_point);

/// The faces `from` became that `result` holds: `from` itself where it stayed, else each of its images by `history`.
void qym_left_in(const QymShapeIndex& result, QymHistory& history, const TopoDS_Shape& from, QymShapeList& into);

/// THE STRIP A BLEND TAKES OFF THE FACES OF A STRAIGHT EDGE: where the edge starts and runs and how long it is, its two
/// faces, and how far across each the blend reaches from the edge.
struct QymStrip {
    gp_Pnt start;
    gp_Dir along;
    double length;
    TopoDS_Face first;
    TopoDS_Face second;
    gp_Vec on_first;
    gp_Vec on_second;
};

/// WHETHER BLEND `a` CROSSES INTO THE STRIP OF `b` on a face they share: where `a` touches the face, at the middle of
/// its edge, stands inside the strip `b` takes off - within the length of its edge, from the edge of `b` itself to
/// short of the line where `b` touches the face by more than `tol`. Meeting only along that line is the limiting case
/// and builds (a cube of 4, its upright edges R2: a cylinder); past it each takes what the other leaves and the cut
/// lands a body no blend draws (R2.5: 42.7 mm^3 of mesh, six faces, four rounds meeting in cusps). A point on the edge
/// of `b` is held: a wall 2 thick, both edges of its top rounded R2, laid each blend's line of touch on the other's
/// edge, and the cut landed a ridge of 369.13 mm^3 no rounding draws; bevelled 2, a roof of 340 mm^3. The middle of the
/// edge alone is looked at: two strips of unequal length may cross past it unseen.
bool qym_strips_cross(const QymStrip& a, const QymStrip& b, double tol);

/// THE DIRECTION INTO A FACE ACROSS ITS EDGE at the point `at` of the edge, where the edge runs `along` and the face
/// looks `out`: of the two directions square to both, the one whose point a little way off the edge the face holds -
/// a thousandth of a millimetre, or a thousandth of `length` when that is shorter. False where neither is held.
bool qym_into_face(const TopoDS_Face& face, const gp_Vec& out, const gp_Dir& along, const gp_Pnt& at, double length,
                   gp_Vec& into);

/// THE DIRECTION INTO A FACE ACROSS ITS EDGE BY THE WAY THE EDGE RUNS IN IT: the material of a face lies on the left of
/// each of its edges, run as its wire runs them and looked at along the face's outward normal `out`, so the way into it
/// is `out` across the edge run that way - exact, and with no probe classified against the face. `along` is the
/// direction of the edge's own curve. None where the edge runs both ways in the face (a seam) or neither (an inner
/// edge): the probe answers there. A probe classified walks every edge of the face twice over: on the cap of a plate
/// of 400 holes, 1 604 edges asked twice for each of its 1 604 edges, half the time of its rebuild.
std::optional<gp_Vec> qym_into_by_wire(const TopoDS_Face& face, const TopoDS_Edge& edge, const gp_Vec& out,
                                       const gp_Dir& along);

/// THE FACE THE FIRST LEG OF AN EDGE LIES ON, from `base` - the face the side asked names: the face in `reference`
/// where it is one of the two faces of the edge, then the other of the two where `turn` turns it. The one choice of
/// the chamfer, its exact limit, its mitre and the question of its legs.
TopoDS_Face qym_first_leg(const QymShapeList& faces, const TopoDS_Face& base, const std::vector<TopoDS_Face>& reference,
                          QymLegTurn turn);

/// The faces of an edge as its legs: the first as the asymmetric chamfer chooses its reference - the one of the two the
/// side asked names (`qym_reference_pair`), the face in `reference` where it is one of them - both swapped where `turn`
/// turns them.
QymLegFaces qym_legs_of(const QymShapeList& faces, QymReferenceFaceTag side, const std::vector<TopoDS_Face>& reference,
                        QymLegTurn turn);

/// WHAT A MITRED BEVEL IS ASKED, read once by the door of the limiting construction: the edges, the faces of every edge
/// of the body, the first leg, the second - or the angle it is made of - and the side and faces the first is laid on.
struct QymMitreAsk {
    std::vector<QymLimitEdge> edges;
    const QymShapeAncestors* faces_of;
};

/// The bevels of the edges asked with their corners mitred, built as the tools they take off and lay on. Defined in
/// `blend_mitre.cpp`.
QymStatus qym_mitre_bevels(const QymContext& cx, const QymShape& body, const QymMitreAsk& ask, QymShape** out);

/// THE BODY WITH THE TOOLS LANDED: the fills united with `body`, then the removals cut from it, merged back where the
/// booleans split what the blend leaves whole, the surface of each blend labelled; refused where a side of a tool is
/// left in the body or the body is not sound. `where` names the construction in its refusals.
QymStatus qym_land_blend_tools(const QymContext& cx, const QymShape& body, const QymBlendTools& tools, QymShape** out,
                               const char* where);
