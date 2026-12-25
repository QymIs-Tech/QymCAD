// THE PRISM TOOL: the regions of a profile extruded along the normal of their plane, as far as the reach says - a fixed
// span, the ends of a one-sided cut met with the body it cuts, through the whole of a body, or up to a face of one. It
// builds ONLY the tool; the boolean with the body is the separate call `qym_build_boolean`, so the door measures the
// tool's volume for the intent check. The regions are read, fused and labelled by the one way of `build.cpp`.

#include <BRepAdaptor_Surface.hxx>
#include <BRepAlgoAPI_Common.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepAlgoAPI_Splitter.hxx>
#include <BRepBndLib.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepExtrema_DistShapeShape.hxx>
#include <IntCurvesFace_Intersector.hxx>
#include <BRepClass_FaceClassifier.hxx>
#include <BRepPrimAPI_MakeHalfSpace.hxx>
#include <BRepPrimAPI_MakePrism.hxx>
#include <BRepPrimAPI_MakeSweep.hxx>
#include <BRepTools.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <Bnd_Box.hxx>
#include <GeomAbs_SurfaceType.hxx>
#include <Precision.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopLoc_Location.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedMap.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Vertex.hxx>
#include <gp_Pnt2d.hxx>
#include <gp_Trsf.hxx>
#include <algorithm>

#include "build.hpp"

namespace {

/// The angle within which a face's plane stands parallel to the sketch (radians): parallel to rounding, the tool ends
/// on the plane exactly rather than being trimmed by it.
constexpr double QYM_PARALLEL_ANGLE = 1e-9;
/// How many times the run the face as bounded gives a run up to a flat face grows to reach the plane of the face under a
/// region off it: the bottom of a trough sloped 1 in 2 under rings off its face asked 2.4 times; a plane all but along
/// the run is cut off here.
constexpr double QYM_PLANE_REACH = 100.0;
/// An end of a one-sided cut this near the far side of the body (a thousandth of its span, at least 1e-4 mm) is taken
/// as meant to reach it.
constexpr double QYM_TOUCH_SHARE = 1e-3;
constexpr double QYM_TOUCH_LEAST = 1e-4;
/// An end of a cut on the sketch plane, which usually lies on a face of the body, set back by a micrometre: OCCT does
/// not cut through a face it only touches and leaves a cap behind, 0.1 mm shaves a visible step where there is
/// material behind the plane, and 1e-3 removes the coplanarity unseen.
constexpr double QYM_SET_BACK = 1e-3;
/// How far each way about the foot of the sketch's origin a plane a prism goes up to is laid as a face, mm: the longest
/// length a sketch takes (`Limits::MAX_SKETCH_LENGTH`, 10 000 mm), so the face spans any profile.
constexpr double QYM_PLANE_SPAN = 1e4;

/// Where a prism tool reaches along the normal of its plane, from `start` for `length`; `up_to` a face whose surface
/// ends the tool where it is not a plane parallel to the sketch.
struct Reach {
    double start = 0.0;
    double length = 0.0;
    TopoDS_Face up_to;
    /// Where the sketch's side of the face `up_to` trims to stands along the normal: the start asked, which is the far
    /// end of the run when the face lies behind it.
    double kept_side = 0.0;
    /// Which crossing of `up_to` the tool stops at.
    QymCrossing crossing = QymCrossing::First;
};

/// The faces a region of a tool up to several faces chooses among: the one its run meets nearest its sketch side, else
/// the first. Empty up to one face, which the reach names.
using Choices = std::vector<TopoDS_Face>;

/// How far a body reaches along the normal of the plane, from its origin.
struct Along {
    double min;
    double max;
};

/// THE DEPTHS ALONG THE NORMAL OF `plane` the corners of the box from `lo` to `hi` stand at: the one projection of a
/// box onto the normal. A box laid in the axes of the world spans more than what it boxes on a plane that is not; it
/// bounds a run, never tells where a face stands ([`depths`]).
Along along_box(const gp_Pnt& lo, const gp_Pnt& hi, const gp_Ax3& plane) {
    const gp_Vec n(plane.Direction());
    Along out{1e300, -1e300};
    for (int k = 0; k < 8; ++k) {
        const gp_Pnt c = qym_box_corner(lo, hi, k);
        const double d = gp_Vec(plane.Location(), c).Dot(n);
        out.min = std::min(out.min, d);
        out.max = std::max(out.max, d);
    }
    return out;
}

/// The exact box of a body (remembered on it) laid along the normal; false where it holds nothing.
bool along_of(const QymContext& cx, const QymShape& body, const gp_Ax3& plane, Along& out) {
    QymBoundsOut box{};
    const QymBoundsAsk ask{&body, QymBoxMethod::Exact};
    if (!qym_is_ok(qym_ask_bounds(&cx, &ask, &box)) || box.state != QymBoxState::Spanned) return false;
    out = along_box(gp_Pnt(box.min.x, box.min.y, box.min.z), gp_Pnt(box.max.x, box.max.y, box.max.z), plane);
    return true;
}

/// BOUNDS OF THE FAR SIDES OF A BODY WITHOUT ITS EXACT BOX, along the normal: `outer` holds the exact box - the box of
/// the poles of its curves and surfaces (a B-spline lies within its poles, every other surface is boxed by enclosing
/// bounds), widened by its tolerances - and `inner` lies within it: the box of its vertices, each drawn in by its own
/// tolerance. `inner` holds nothing where the body has no vertex.
struct AlongBounds {
    Along outer;
    Along inner;
};

/// The slack of the exact box against the two bounds, in mm: what its search may overshoot the geometry by.
constexpr double QYM_BOX_SLACK = 1e-6;

/// The bounds of `body` along the normal of the plane; false where the poles hold nothing.
bool along_bounds(const QymShape& body, const gp_Ax3& plane, AlongBounds& out) {
    Bnd_Box poles;
    BRepBndLib::Add(body.shape, poles, false);
    if (poles.IsVoid()) return false;
    const Along poles_along = along_box(poles.CornerMin(), poles.CornerMax(), plane);
    out.outer = Along{poles_along.min - QYM_BOX_SLACK, poles_along.max + QYM_BOX_SLACK};
    const gp_Vec n(plane.Direction());
    out.inner = Along{1e300, -1e300};
    for (TopExp_Explorer ex(body.shape, TopAbs_VERTEX); ex.More(); ex.Next()) {
        const TopoDS_Vertex& v = TopoDS::Vertex(ex.Current());
        const double d = gp_Vec(plane.Location(), BRep_Tool::Pnt(v)).Dot(n);
        const double slack = BRep_Tool::Tolerance(v) + QYM_BOX_SLACK;
        out.inner.min = std::min(out.inner.min, d + slack);
        out.inner.max = std::max(out.inner.max, d - slack);
    }
    return true;
}

/// Whether an end at `at` is farther than `touch` from a far side that lies anywhere from `low` to `high`.
bool clear_of(double at, double low, double high, double touch) { return at - high > touch || low - at > touch; }

/// The micrometre an end on the sketch plane is set back by (`QYM_SET_BACK`).
void set_back(const QymContext& cx, double& lo, double& hi) {
    if (std::abs(lo) < cx.tolerances.same_point) lo -= QYM_SET_BACK;
    if (std::abs(hi) < cx.tolerances.same_point) hi += QYM_SET_BACK;
}

/// THE ENDS OF A ONE-SIDED CUT MET WITH THE BODY IT CUTS: an end that almost reaches the far side of the body is
/// carried past it (`QYM_TOUCH_*`, `QYM_PAST_*`), an end on the sketch plane set back (`QYM_SET_BACK`).
Reach one_sided(const QymContext& cx, const gp_Ax3& plane, const QymSpanReach& span, const QymShape& body) {
    double lo = span.start;
    double hi = span.start + span.length;
    const double past = qym_past(span.length);
    const bool high_end = hi > cx.tolerances.same_point;
    const bool low_end = lo < -cx.tolerances.same_point;
    // THE EXACT BOX ONLY WHERE AN END MAY TOUCH: an end farther from the far side than the widest touch, wherever
    // between its bounds the exact far side lies, is left as it is, as the exact box would leave it. The exact box of
    // an imported body of B-spline faces took 140 ms of a 200 ms cut through it; the bounds take under a millisecond.
    bool near_by = high_end || low_end;
    AlongBounds bounds{};
    if (near_by && along_bounds(body, plane, bounds)) {
        const double widest = std::max((bounds.outer.max - bounds.outer.min) * QYM_TOUCH_SHARE, QYM_TOUCH_LEAST);
        const bool high_clear = !high_end || clear_of(hi, bounds.inner.max, bounds.outer.max, widest);
        const bool low_clear = !low_end || clear_of(lo, bounds.outer.min, bounds.inner.min, widest);
        near_by = !(high_clear && low_clear);
    }
    Along along{};
    if (near_by && along_of(cx, body, plane, along)) {
        const double touch = std::max((along.max - along.min) * QYM_TOUCH_SHARE, QYM_TOUCH_LEAST);
        if (hi > cx.tolerances.same_point && std::abs(hi - along.max) <= touch) hi = along.max + past;
        if (lo < -cx.tolerances.same_point && std::abs(lo - along.min) <= touch) lo = along.min - past;
    }
    set_back(cx, lo, hi);
    return Reach{lo, hi - lo, TopoDS_Face()};
}

/// THE BOX OF THE REGIONS of a prism on its sketch plane, their outer loops built as the tool builds them; void for
/// none.
QymStatus regions_box(const QymContext& cx, const gp_Ax3& plane, const QymSlice<QymWire>& regions, Bnd_Box& box) {
    for (uint32_t k = 0; k < regions.len; ++k) {
        QymBuiltWire wire;
        const QymStatus built = qym_wire_build(cx, plane, regions.ptr[k], QymFaceRole::Wall, k, wire);
        if (!qym_is_ok(built)) return built;
        BRepBndLib::Add(wire.outer.wire, box);
    }
    return qym_ok();
}

/// WHERE THE PLANE `on` STANDS UNDER THE REGIONS, along the normal of `plane`: the depths at which the run from each
/// corner of `regions` meets it - the face as it is bounded gives a run its length, its plane may stand farther under a
/// region off the face, as the face extended would end it. `false` for no regions and a plane along the run.
bool plane_under(const QymContext& cx, const gp_Ax3& plane, const gp_Pln& on, const Bnd_Box& regions, Along& depths) {
    if (regions.IsVoid()) return false;
    const gp_Vec n(plane.Direction());
    const gp_Vec normal(on.Axis().Direction());
    const double across = n.Dot(normal);
    if (std::abs(across) < cx.tolerances.parallel) return false;
    depths = Along{1e300, -1e300};
    for (int k = 0; k < 8; ++k) {
        const gp_Pnt c = qym_box_corner(regions.CornerMin(), regions.CornerMax(), k);
        const double at = gp_Vec(plane.Location(), c).Dot(n) + gp_Vec(c, on.Location()).Dot(normal) / across;
        depths.min = std::min(depths.min, at);
        depths.max = std::max(depths.max, at);
    }
    return true;
}

/// THE REACH OF A PRISM UP TO `face` from `start` along the normal of `plane`, toward the face or the way the person
/// turned it: a face of a plane parallel to the sketch ends the tool on it exactly; any other face lets the tool run
/// past the face's far point that way, to be cut by its surface. A face only on the other side of the way turned, or on
/// the start, is refused.
/// A flat face whose plane stands farther under a region off it ends that region on its plane ([`plane_under`]).
QymStatus up_to(const QymContext& cx, const gp_Ax3& plane, double start, const TopoDS_Face& face, QymUpToWay way,
               const Bnd_Box& regions, Reach& out) {
    const double same = cx.tolerances.same_point;
    const gp_Vec n(plane.Direction());
    const BRepAdaptor_Surface surf(face, false);
    if (surf.GetType() == GeomAbs_Plane &&
        surf.Plane().Axis().IsParallel(gp_Ax1(plane.Location(), plane.Direction()), QYM_PARALLEL_ANGLE)) {
        // a plane parallel to the sketch: the tool ends on it exactly, on the side asked
        const double at = gp_Vec(plane.Location(), surf.Plane().Location()).Dot(n);
        // toward the plane: forward where it lies ahead of the start
        const bool forward = way == QymUpToWay::Forward || (way == QymUpToWay::Toward && at > start);
        if (forward && at > start + same) {
            out = Reach{start, at - start, TopoDS_Face()};
            return qym_ok();
        }
        if (!forward && at < start - same) {
            out = Reach{at, start - at, TopoDS_Face()};
            return qym_ok();
        }
        return qym_refuse(QymReason::FaceNotAhead, "prism/reach", "the face lies on the start or the other side");
    }
    // any other face: the tool runs the way asked past the face's far point there and is cut by its surface
    Bnd_Box box;
    BRepBndLib::AddOptimal(face, box, false, false);
    if (box.IsVoid()) return qym_refuse(QymReason::FaceNotAhead, "prism/reach", "the face holds no point");
    const Along spans = along_box(box.CornerMin(), box.CornerMax(), plane);
    double far_off = spans.max;
    double near_side = spans.min;
    // toward the face: forward where any of the face as bounded lies ahead of the start, else back to it
    const bool forward = way == QymUpToWay::Forward || (way == QymUpToWay::Toward && far_off > start + same);
    // a flat face: its plane under a region off the face ends that region, on the side chosen alone, at most
    // QYM_PLANE_REACH times the run the face as bounded gives - a plane all but along the run meets it far off.
    // Reported behaviour: rings of a sketch over a trough extruded up to one face of its bottom, partly beyond that
    // face, built nothing.
    Along under{};
    if (surf.GetType() == GeomAbs_Plane && plane_under(cx, plane, surf.Plane(), regions, under)) {
        const double span = std::max(std::abs(far_off - start), std::abs(start - near_side));
        if (forward) {
            far_off = std::max(far_off, std::min(under.max, start + QYM_PLANE_REACH * span));
        } else {
            near_side = std::min(near_side, std::max(under.min, start - QYM_PLANE_REACH * span));
        }
    }
    if (forward && far_off > start + same) {
        const double past = qym_past(far_off - start);
        out = Reach{start, far_off - start + past, face, start};
        return qym_ok();
    }
    if (!forward && near_side < start - same) {
        const double past = qym_past(start - near_side);
        out = Reach{near_side - past, start - near_side + past, face, start};
        return qym_ok();
    }
    return qym_refuse(QymReason::FaceNotAhead, "prism/reach", "the face lies on the start or the other side");
}

/// THE REACH OF A PRISM UP TO SEVERAL FACES: one run from the nearest start to the farthest end the faces reached the
/// way asked give, every face it reaches a choice of the regions, each region cut by the face its own run meets
/// ([`met_first`]). A face the way asked does not reach is passed over; none reached is refused as one face is.
QymStatus up_to_faces(const QymContext& cx, const gp_Ax3& plane, const QymUpToFaceReach& up, const QymByName& by,
                      const Bnd_Box& regions, Reach& out, Choices& choices) {
    QymStatus last = qym_ok();
    bool any = false;
    bool behind = false;
    double lo = 0.0;
    double hi = 0.0;
    for (const QymFoundByName& one : by.found) {
        const TopoDS_Face face = TopoDS::Face(one.element);
        Reach each;
        const QymStatus reached = up_to(cx, plane, up.start, face, up.way, regions, each);
        if (!qym_is_ok(reached)) {
            last = reached;
            continue;
        }
        // one side of the start, the first face's: toward faces on both sides, a run through the sketch plane would
        // have no cap on it to be cut from
        const bool back = each.start < up.start - cx.tolerances.same_point;
        if (any && back != behind) continue;
        behind = back;
        lo = any ? std::min(lo, each.start) : each.start;
        hi = any ? std::max(hi, each.start + each.length) : each.start + each.length;
        any = true;
        choices.push_back(face);
    }
    if (!any) return last;
    // past the far end, as a tool up to one face that is no plane parallel to the sketch runs past it: every region
    // is cut by the surface of its face, and a cut on the tool's own end leaves nothing
    const double past = qym_past(hi - lo);
    if (behind) {
        lo -= past;
    } else {
        hi += past;
    }
    out.start = lo;
    out.length = hi - lo;
    out.up_to = choices.front();
    out.kept_side = up.start;
    out.crossing = up.crossing;
    return qym_ok();
}

/// How far a prism tool reaches, resolved against the body it works on.
QymStatus reach_of(const QymContext& cx, const gp_Ax3& plane, const QymPrismReach& reach, const Bnd_Box& regions,
                   Reach& out, Choices& choices) {
    switch (reach.tag) {
        case QymPrismReachTag::Span: {
            const QymSpanReach& span = reach.span;
            if (!(span.length > 0.0)) return qym_not_above_zero(QymSizeName::Distance, "prism/reach");
            if (span.ends.tag == QymToolEndsTag::Kept) {
                out = Reach{span.start, span.length, TopoDS_Face()};
                return qym_ok();
            }
            if (span.ends.tag != QymToolEndsTag::OneSidedCut) return qym_fault("prism/reach", "unknown ends of a span");
            if (!qym_alive(span.ends.one_sided_cut.against)) return qym_not_held(QymInput::Source, "prism/reach");
            out = one_sided(cx, plane, span, *span.ends.one_sided_cut.against);
            return qym_ok();
        }
        case QymPrismReachTag::ThroughAll: {
            const QymThroughAllReach& all = reach.through_all;
            if (!qym_alive(all.against)) return qym_not_held(QymInput::Source, "prism/reach");
            Along along{};
            if (!along_of(cx, *all.against, plane, along))
                return qym_refuse(QymReason::EmptyResult, "prism/reach", "the body to cut through holds nothing");
            const double past = qym_past(along.max - along.min);
            double lo = 0.0;
            double hi = 0.0;
            switch (all.way) {
                case QymWay::Forward:
                    hi = std::max(along.max, 0.0) + past;
                    break;
                case QymWay::Backward:
                    lo = std::min(along.min, 0.0) - past;
                    break;
                case QymWay::BothWays:
                    lo = std::min(along.min, 0.0) - past;
                    hi = std::max(along.max, 0.0) + past;
                    break;
                default:
                    return qym_fault("prism/reach", "unknown way");
            }
            // an end on the sketch plane is set back only where that plane lies on a side of the body: from a plane
            // inside it, a set-back of 1 um took 0.1 mm^3 more out of a 10 x 10 profile cut through all
            const bool inside = along.min < -cx.tolerances.same_point && along.max > cx.tolerances.same_point;
            if (!inside) set_back(cx, lo, hi);
            out = Reach{lo, hi - lo, TopoDS_Face()};
            return qym_ok();
        }
        case QymPrismReachTag::UpToFace: {
            const QymUpToFaceReach& up = reach.up_to_face;
            if (!qym_alive(up.body)) return qym_not_held(QymInput::Source, "prism/reach");
            const QymByName by = qym_find_by_name(*up.body, TopAbs_FACE, up.faces);
            if (by.found.empty()) return qym_names_lost(QymReason::FacesNotFound, by.lost, "prism/reach");
            if (by.found.size() == 1) {
                const TopoDS_Face face = TopoDS::Face(by.found.front().element);
                const QymStatus reached = up_to(cx, plane, up.start, face, up.way, regions, out);
                out.crossing = up.crossing;
                return reached;
            }
            return up_to_faces(cx, plane, up, by, regions, out, choices);
        }
        case QymPrismReachTag::UpToPlane: {
            const QymUpToPlaneReach& up = reach.up_to_plane;
            gp_Pln pln;
            if (!qym_pln(up.plane, pln)) return qym_fault("prism/reach", "the plane has no normal");
            // a plane along the tool is never reached: the run would only end past the face laid of it
            if (std::abs(pln.Axis().Direction().Dot(plane.Direction())) < QYM_PARALLEL_ANGLE)
                return qym_refuse(QymReason::FaceNotAhead, "prism/reach", "the plane runs along the tool");
            // a face of the plane about the foot of the sketch's origin, wide enough for any sketch; where it is
            // oblique the tool is trimmed by the plane's whole surface
            const TopoDS_Face face = qym_plane_face(pln, plane.Location(), QYM_PLANE_SPAN);
            return up_to(cx, plane, up.start, face, up.way, regions, out);
        }
    }
    return qym_fault("prism/reach", "unknown reach");
}

/// THE DEPTHS ALONG THE NORMAL OF `plane` a shape spans, boxed in the plane's own axes: a cap of a tool on a tilted
/// sketch spans no depth, as a box in the axes of the world would make it ([`along_box`]).
Along depths(const TopoDS_Shape& shape, const gp_Ax3& plane) {
    gp_Trsf into;
    into.SetTransformation(plane);
    Bnd_Box box;
    BRepBndLib::Add(shape.Moved(TopLoc_Location(into)), box);
    if (box.IsVoid()) return Along{1e300, -1e300};
    return Along{box.CornerMin().Z(), box.CornerMax().Z()};
}

/// How far a flat cap boxed in the plane's axes may span along the normal and still stand at a depth, mm: the box is
/// widened by the shape's tolerance, about 1e-7 each way.
constexpr double QYM_CAP_FLAT = 1e-5;

/// A POINT INSIDE `face`, not on its boundary: the middle of its parameters where it falls inside (a region of any
/// shape - an L or a ring - has its centroid outside it or in its hole), else the first of a grid of 7 x 7 that does;
/// false where none does.
bool point_inside(const TopoDS_Face& face, gp_Pnt& out) {
    double u0 = 0.0, u1 = 0.0, v0 = 0.0, v1 = 0.0;
    BRepTools::UVBounds(face, u0, u1, v0, v1);
    const BRepAdaptor_Surface surface(face);
    for (int k = -1; k < 49; ++k) {
        const double su = k < 0 ? 0.5 : (1 + k % 7) / 8.0;
        const double sv = k < 0 ? 0.5 : (1 + k / 7) / 8.0;
        const gp_Pnt2d uv(u0 + (u1 - u0) * su, v0 + (v1 - v0) * sv);
        BRepClass_FaceClassifier inside(face, uv, Precision::Confusion());
        if (inside.State() == TopAbs_IN) {
            out = surface.Value(uv.X(), uv.Y());
            return true;
        }
    }
    return false;
}

/// A POINT INSIDE THE CAP OF THE RUN OF A REGION standing at the depth `kept` along the normal of `plane`: the cap on
/// the sketch's side; false where the run has none there.
bool cap_point(const TopoDS_Shape& run, const gp_Ax3& plane, double kept, gp_Pnt& out) {
    for (TopExp_Explorer ex(run, TopAbs_FACE); ex.More(); ex.Next()) {
        const TopoDS_Face cap = TopoDS::Face(ex.Current());
        const Along on = depths(cap, plane);
        if (std::abs(on.min - kept) > QYM_CAP_FLAT || std::abs(on.max - kept) > QYM_CAP_FLAT) continue;
        if (point_inside(cap, out)) return true;
    }
    return false;
}

/// THE FACE OF THE CHOICES THE RUN OF ONE REGION MEETS NEAREST ITS SKETCH SIDE: the face the line from a point inside
/// the region's cap along the run crosses first; where it crosses none (a region only partly over the faces), the
/// face the run meets inside it nearest the sketch side - a face whose edge only lies on the run's wall, as the next
/// step of a stair does beside a region drawn flush with it, is not met; the first face where the run meets none,
/// which then cuts it by its surface as a tool up to one face is cut.
TopoDS_Face met_first(const QymContext& cx, const TopoDS_Shape& run, const gp_Ax3& plane, const Reach& reach,
                      const Choices& choices) {
    const double same = cx.tolerances.same_point;
    TopoDS_Face best;
    double best_off = 0.0;
    const auto take = [&](const TopoDS_Face& face, double off) {
        if (best.IsNull() || off < best_off) {
            best = face;
            best_off = off;
        }
    };
    gp_Pnt from;
    if (cap_point(run, plane, reach.kept_side, from)) {
        const gp_Lin along(from, plane.Direction());
        for (const TopoDS_Face& face : choices) {
            IntCurvesFace_Intersector crossing(face, same);
            crossing.Perform(along, -Precision::Infinite(), Precision::Infinite());
            if (!crossing.IsDone()) continue;
            for (int k = 1; k <= crossing.NbPnt(); ++k) take(face, std::abs(crossing.WParameter(k)));
        }
        if (!best.IsNull()) return best;
    }
    const gp_Vec n(plane.Direction());
    for (const TopoDS_Face& face : choices) {
        BRepExtrema_DistShapeShape dist(run, face);
        if (!dist.IsDone() || dist.Value() > same) continue;
        for (int k = 1; k <= dist.NbSolution(); ++k) {
            if (dist.SupportTypeShape2(k) != BRepExtrema_IsInFace) continue;
            const double at = gp_Vec(plane.Location(), dist.PointOnShape2(k)).Dot(n);
            take(face, std::abs(at - reach.kept_side));
        }
    }
    return best.IsNull() ? choices.front() : best;
}

/// THE PRISM OF ONE REGION CUT BY THE SURFACE OF THE FACE IT REACHES, kept up to the crossing asked: the pieces of the
/// tool on the sketch's side of the surface (the side of the region's own cap on the sketch, not of the sketch's
/// origin) are found; up to the first crossing the piece standing on that cap is kept, up to the last the pieces past
/// the far crossing are taken away. A piece standing on the cap that runs on to the far end of the tool is a face that
/// does not cover the region, refused. The new end is labelled as the region's end cap.
QymStatus trimmed_by(const QymContext& cx, const TopoDS_Face& face, const gp_Ax3& plane, const Reach& reach,
                     uint32_t region, std::unique_ptr<QymShape>& island) {
    const double same = cx.tolerances.same_point;
    const double kept = reach.kept_side;
    const double far_end = kept > reach.start + same ? reach.start : reach.start + reach.length;
    // the cap of the region on the sketch's side, a point inside it the side of the surface is told by
    gp_Pnt near_by;
    if (!cap_point(island->shape, plane, kept, near_by))
        return qym_fault("prism/up-to", "the tool has no cap on the sketch's side");
    const TopoDS_Face whole = BRepBuilderAPI_MakeFace(BRep_Tool::Surface(face), Precision::Confusion()).Face();
    BRepPrimAPI_MakeHalfSpace half(whole, near_by);
    const std::unique_ptr<QymShape> side = qym_born(half.Solid(), [&](QymShape& made, QymCounters&) {
        for (TopExp_Explorer ex(made.shape, TopAbs_FACE); ex.More(); ex.Next())
            made.faces.Bind(ex.Current(), qym_role(QymFaceRole::CapEnd, region, 0));
    });
    if (!side) return qym_fault("prism/up-to", "the half-space of the face was not made");
    BRepAlgoAPI_Common common;
    if (!qym_boolean(common, cx, island->shape, side->shape, QymGaps::Kept) ||
        qym_kind_of(common.Shape()) != QymBodyKind::Solid)
        return qym_refuse(QymReason::EmptyResult, "prism/up-to", "the face does not end the tool");
    // the pieces on the sketch's side: the one standing on the cap, and those past the far crossing
    BRep_Builder builder;
    TopoDS_Compound standing;
    TopoDS_Compound beyond;
    builder.MakeCompound(standing);
    builder.MakeCompound(beyond);
    int stands = 0;
    int past = 0;
    for (TopExp_Explorer ex(common.Shape(), TopAbs_SOLID); ex.More(); ex.Next()) {
        const Along on = depths(ex.Current(), plane);
        const bool on_cap = on.min <= kept + QYM_CAP_FLAT && on.max >= kept - QYM_CAP_FLAT;
        if (on_cap && on.min <= far_end + QYM_CAP_FLAT && on.max >= far_end - QYM_CAP_FLAT)
            return qym_refuse(QymReason::EmptyResult, "prism/up-to", "the face does not cover the region");
        builder.Add(on_cap ? standing : beyond, ex.Current());
        (on_cap ? stands : past) += 1;
    }
    if (stands == 0) return qym_refuse(QymReason::EmptyResult, "prism/up-to", "the face does not end the tool");
    QymBuilderHistory history(common);
    QymResultSpec spec;
    spec.operands.push_back(QymOperand{island.get(), QymCarry::Everything, "prism"});
    spec.operands.push_back(QymOperand{side.get(), QymCarry::RecipeOnly, "prism/up-to"});
    if (reach.crossing == QymCrossing::First || past == 0) {
        std::unique_ptr<QymShape> made = qym_result(history, standing, spec);
        if (!made) return qym_fault("prism/up-to", "the cut tool was lost");
        island = std::move(made);
        return qym_ok();
    }
    // up to the last crossing: the tool less the pieces past it, which carry the surface's cut as their faces
    const std::unique_ptr<QymShape> far_off = qym_result(history, beyond, spec);
    if (!far_off) return qym_fault("prism/up-to", "the pieces past the face were lost");
    BRepAlgoAPI_Cut cut;
    if (!qym_boolean(cut, cx, island->shape, far_off->shape, QymGaps::Kept) ||
        qym_kind_of(cut.Shape()) != QymBodyKind::Solid)
        return qym_refuse(QymReason::EmptyResult, "prism/up-to", "the face does not end the tool");
    QymBuilderHistory cut_history(cut);
    QymResultSpec cut_spec;
    cut_spec.operands.push_back(QymOperand{island.get(), QymCarry::Everything, "prism"});
    cut_spec.operands.push_back(QymOperand{far_off.get(), QymCarry::RecipeOnly, "prism/up-to"});
    std::unique_ptr<QymShape> made = qym_result(cut_history, cut.Shape(), cut_spec);
    if (!made) return qym_fault("prism/up-to", "the cut tool was lost");
    island = std::move(made);
    return qym_ok();
}

/// Whether the faces a run goes up to closed the tool of a region ([`split_by_faces`]).
enum class EndedBy {
    /// The faces close it: the piece on the cap is the tool.
    Faces,
    /// They do not: the tool is left as it was, for the one face its run meets to end it.
    OneFace,
};

/// THE PRISM OF ONE REGION ENDED BY EVERY FACE OF THE CHOICES AT ONCE: the tool split by the faces as they are bounded
/// (`BRepAlgoAPI_Splitter`, non-destructive), the piece standing on the region's cap kept, where the faces close it -
/// a run across the edge two of them meet at ends on both, each part of it on the face it meets. `ended` is
/// [`EndedBy::OneFace`] and the tool is left as it was where they do not close it (the piece on the cap runs on to the
/// tool's far end, or no piece stands on the cap): the region is then cut by the one face its run meets ([`met_first`],
/// [`trimmed_by`]).
/// The new ends are labelled as the region's end cap. Reported behaviour: rings over the keel of a trough whose two
/// bottom faces were both picked built nothing, each cut by one face's surface that ran out through the other.
QymStatus split_by_faces(const QymContext& cx, const Choices& choices, const gp_Ax3& plane, const Reach& reach,
                         uint32_t region, std::unique_ptr<QymShape>& island, EndedBy& ended) {
    ended = EndedBy::OneFace;
    const double same = cx.tolerances.same_point;
    const double kept = reach.kept_side;
    const double far_end = kept > reach.start + same ? reach.start : reach.start + reach.length;
    BRep_Builder builder;
    TopoDS_Compound faces;
    builder.MakeCompound(faces);
    for (const TopoDS_Face& face : choices) builder.Add(faces, face);
    // each face its own piece of the end cap: a run across the edge two faces meet at ends on both, two faces
    const std::unique_ptr<QymShape> ends = qym_born(faces, [&](QymShape& made, QymCounters&) {
        uint32_t piece = 0;
        for (TopExp_Explorer ex(made.shape, TopAbs_FACE); ex.More(); ex.Next()) {
            made.faces.Bind(ex.Current(), qym_role(QymFaceRole::CapEnd, region, piece));
            piece += 1;
        }
    });
    if (!ends) return qym_fault("prism/up-to", "the faces to end the tool were not held");
    BRepAlgoAPI_Splitter split;
    if (!qym_split_by(split, cx, island->shape, ends->shape, QymCutterAs::Faces)) return qym_ok();
    TopoDS_Compound standing;
    builder.MakeCompound(standing);
    int stands = 0;
    for (TopExp_Explorer ex(split.Shape(), TopAbs_SOLID); ex.More(); ex.Next()) {
        const Along on = depths(ex.Current(), plane);
        if (on.min > kept + QYM_CAP_FLAT || on.max < kept - QYM_CAP_FLAT) continue;
        // a piece on the cap that runs on to the far end is not closed by the faces
        if (on.min <= far_end + QYM_CAP_FLAT && on.max >= far_end - QYM_CAP_FLAT) return qym_ok();
        builder.Add(standing, ex.Current());
        stands += 1;
    }
    if (stands == 0) return qym_ok();
    QymBuilderHistory history(split);
    QymResultSpec spec;
    spec.operands.push_back(QymOperand{island.get(), QymCarry::Everything, "prism"});
    spec.operands.push_back(QymOperand{ends.get(), QymCarry::RecipeOnly, "prism/up-to"});
    std::unique_ptr<QymShape> made = qym_result(history, standing, spec);
    if (!made) return qym_fault("prism/up-to", "the tool ended by the faces was lost");
    island = std::move(made);
    ended = EndedBy::Faces;
    return qym_ok();
}

}  // namespace

extern "C" QymStatus qym_build_prism(const QymContext* cx, const QymPrismAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("prism", [&]() -> QymStatus {
        const QymStatus need = qym_need("prism", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        gp_Ax3 plane;
        if (!qym_ax3(ask->profiles.plane, plane)) return qym_fault("prism", "the sketch plane has no axes");
        // the box of the regions, for a run up to a face or a plane alone: the plane under a region off the face
        Bnd_Box regions;
        if (ask->reach.tag == QymPrismReachTag::UpToFace || ask->reach.tag == QymPrismReachTag::UpToPlane) {
            const QymStatus boxed = regions_box(*cx, plane, ask->profiles.regions, regions);
            if (!qym_is_ok(boxed)) return boxed;
        }
        Reach reach;
        Choices choices;
        const QymStatus resolved = reach_of(*cx, plane, ask->reach, regions, reach, choices);
        if (!qym_is_ok(resolved)) return resolved;
        if (!(reach.length > 0.0)) return qym_not_above_zero(QymSizeName::Distance, "prism/reach");
        const gp_Vec n(plane.Direction());
        gp_Ax3 from = plane;
        from.Translate(n * reach.start);
        const gp_Vec run = n * reach.length;
        const QymIslandSweep sweep = [&](const TopoDS_Face& face, std::unique_ptr<BRepPrimAPI_MakeSweep>& made) {
            auto mk = std::make_unique<BRepPrimAPI_MakePrism>(face, run);
            if (!mk->IsDone()) return qym_refuse(QymReason::EmptyResult, "prism/build", "the region did not extrude");
            made = std::move(mk);
            return qym_ok();
        };
        QymIslandFinish finish;
        if (!reach.up_to.IsNull()) {
            finish = [&](uint32_t region, std::unique_ptr<QymShape>& island) {
                // several faces up to the first crossing: the faces end the run together where they close it
                if (choices.size() > 1 && reach.crossing == QymCrossing::First) {
                    EndedBy ended = EndedBy::OneFace;
                    const QymStatus split = split_by_faces(*cx, choices, plane, reach, region, island, ended);
                    if (!qym_is_ok(split) || ended == EndedBy::Faces) return split;
                }
                const TopoDS_Face face =
                    choices.size() > 1 ? met_first(*cx, island->shape, plane, reach, choices) : reach.up_to;
                return trimmed_by(*cx, face, plane, reach, region, island);
            };
        }
        std::unique_ptr<QymShape> made;
        const QymStatus built =
            qym_islands_swept(*cx, from, ask->profiles.regions, QymFaceRole::Wall, sweep, finish, made);
        if (!qym_is_ok(built)) return built;
        return qym_hand_out(std::move(made), out, "prism/result");
    });
}
