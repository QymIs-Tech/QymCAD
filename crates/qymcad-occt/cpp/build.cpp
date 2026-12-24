// THE TOOLS FROM PROFILES, the reading: the one reader of a profile wire (`qym_wire_build`) and of a chain that need
// not close, and the one way the regions of a profile are fused in their plane, swept and labelled
// (`qym_islands_swept`). A profile operation builds ONLY its tool: the boolean with the body it works on is the
// separate call `qym_build_boolean`, so the door measures the tool's volume for the intent check. The prism is in
// `build_prism.cpp`, the revolve, the sweep and the loft in `build_sweep.cpp`, primitives and hole tools in
// `build_primitive.cpp`. Labels describe themselves (role, index, piece, source); the C++ side makes no names.

#include <BRepAdaptor_Curve.hxx>
#include <BRepAlgoAPI_Fuse.hxx>
#include <BRepBuilderAPI_MakeEdge.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBuilderAPI_MakeWire.hxx>
#include <BRepPrimAPI_MakeSweep.hxx>
#include <BRepTools_WireExplorer.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <Geom_BSplineCurve.hxx>
#include <Geom_Circle.hxx>
#include <Geom_Ellipse.hxx>
#include <Geom_TrimmedCurve.hxx>
#include <ShapeUpgrade_UnifySameDomain.hxx>
#include <Standard_Integer.hxx>
#include <NCollection_Array1.hxx>
#include <gp_Pnt.hxx>
#include <TopExp.hxx>
#include <TopoDS_Shape.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedDataMap.hxx>
#include <NCollection_IndexedMap.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Vertex.hxx>
#include <algorithm>
#include <cstdio>
#include <gp_Circ.hxx>
#include <gp_Elips.hxx>
#include <gp_Pnt2d.hxx>
#include <gp_Vec2d.hxx>

#include "build.hpp"
#include <NCollection_List.hxx>
#include <NCollection_Map.hxx>
#include "collections.hpp"

namespace {

/// An ellipse whose sweep reaches a whole turn within this is whole: a sweep written as a turn misses it by rounding.
constexpr double QYM_WHOLE_SWEEP = 1e-9;
/// Points per edge for the signed area of a loop: a round hole of one circle has no area from its ends alone.
constexpr int QYM_AREA_SAMPLES = 12;
/// The angle within which two circles of a profile stand on one axis (radians): the arcs of one sketch circle are
/// written from one centre and normal, so they agree to rounding.
constexpr double QYM_SAME_AXIS_ANGLE = 1e-9;

/// The plane a wire record is drawn on: its 2D points lifted into the world.
struct Lift {
    gp_Pnt origin;
    gp_Vec x;
    gp_Vec y;
    gp_Dir normal;
    gp_Pnt at(const gp_Pnt2d& p) const { return origin.Translated(x * p.X() + y * p.Y()); }
    gp_Vec along(const gp_Vec2d& v) const { return x * v.X() + y * v.Y(); }
};

Lift lift_of(const gp_Ax3& plane) {
    return Lift{plane.Location(), gp_Vec(plane.XDirection()), gp_Vec(plane.YDirection()), plane.Direction()};
}

/// ONE EDGE OF A WIRE RECORD as read, in the 2D coordinates of its plane, its ends movable for the weld.
struct ReadEdge {
    QymEdgeShapeTag kind = QymEdgeShapeTag::Segment;
    gp_Pnt2d from;
    gp_Pnt2d to;
    gp_Pnt2d centre;
    QymWireTurn turn = QymWireTurn::CounterClockwise;
    double radius = 0.0;
    gp_Vec2d major;
    gp_Vec2d minor;
    double start = 0.0;
    double sweep = 0.0;
    std::vector<gp_Pnt2d> poles;
    std::vector<double> knots;
    QymClosure closure = QymClosure::Open;
    QymLabel label = qym_label_zero();

    /// A circle, a whole ellipse and a closed spline are loops of their own, with no ends to weld.
    bool whole() const {
        if (kind == QymEdgeShapeTag::Circle) return true;
        if (kind == QymEdgeShapeTag::Oval) return std::abs(sweep) >= 2.0 * M_PI - QYM_WHOLE_SWEEP;
        return kind == QymEdgeShapeTag::Spline && closure == QymClosure::Closed;
    }
    gp_Pnt2d oval_at(double w) const { return centre.Translated(major * std::cos(w) + minor * std::sin(w)); }
    gp_Pnt2d first() const {
        if (kind == QymEdgeShapeTag::Oval) return oval_at(start);
        if (kind == QymEdgeShapeTag::Spline) return poles.front();
        return from;
    }
    gp_Pnt2d last() const {
        if (kind == QymEdgeShapeTag::Oval) return oval_at(start + sweep);
        if (kind == QymEdgeShapeTag::Spline) return poles.back();
        return to;
    }
    /// An ellipse is held by its centre and axes and its ends are not moved; the edge beside it is welded instead.
    bool set_last(const gp_Pnt2d& q) {
        if (kind == QymEdgeShapeTag::Oval) return false;
        if (kind == QymEdgeShapeTag::Spline)
            poles.back() = q;
        else
            to = q;
        return true;
    }
    bool set_first(const gp_Pnt2d& q) {
        if (kind == QymEdgeShapeTag::Oval) return false;
        if (kind == QymEdgeShapeTag::Spline)
            poles.front() = q;
        else
            from = q;
        return true;
    }
};

gp_Pnt2d point_of(const QymWirePoint& p) { return gp_Pnt2d(p.x, p.y); }

/// A record of the wire read; `KernelFault` for a record that breaks its own layout.
QymStatus read_edge(const QymWireEdge& rec, ReadEdge& out) {
    const QymEdgeShape& s = rec.shape;
    out.kind = s.tag;
    switch (s.tag) {
        case QymEdgeShapeTag::Segment:
            out.from = point_of(s.segment.from);
            out.to = point_of(s.segment.to);
            return qym_ok();
        case QymEdgeShapeTag::Arc:
            out.from = point_of(s.arc.from);
            out.to = point_of(s.arc.to);
            out.centre = point_of(s.arc.centre);
            out.turn = s.arc.turn;
            return qym_ok();
        case QymEdgeShapeTag::Circle:
            out.centre = point_of(s.circle.centre);
            out.radius = s.circle.radius;
            if (!(out.radius > 0.0)) return qym_fault("profile/edge", "a circle record of no radius");
            return qym_ok();
        case QymEdgeShapeTag::Oval:
            out.centre = point_of(s.oval.centre);
            out.major = gp_Vec2d(s.oval.major.x, s.oval.major.y);
            out.minor = gp_Vec2d(s.oval.minor.x, s.oval.minor.y);
            out.start = s.oval.start;
            out.sweep = s.oval.sweep;
            return qym_ok();
        case QymEdgeShapeTag::Spline: {
            const QymSplineRecord& b = s.spline;
            if (!qym_slice_ok(b.poles) || !qym_slice_ok(b.knots)) return qym_fault("profile/edge", "null spline list");
            if (b.poles.len < 4 || b.knots.len != b.poles.len + 4)
                return qym_fault("profile/edge", "a cubic spline record whose knots do not fit its poles");
            for (const QymWirePoint& p : qym_items(b.poles)) out.poles.push_back(point_of(p));
            for (const double k : qym_items(b.knots)) out.knots.push_back(k);
            out.closure = b.closure;
            return qym_ok();
        }
    }
    return qym_fault("profile/edge", "an edge record of no known shape");
}

/// THE EDGE OF AN ELLIPSE OR AN ARC OF ONE: OCCT wants its major radius first, so axes the other way round are taken as
/// (N, -M) from the angle less a quarter turn - the same points - and the normal is turned over where the minor axis
/// lies clockwise of the major, so the eccentric angle runs the way the sketch runs it.
TopoDS_Edge oval_edge(const ReadEdge& g, const Lift& on) {
    gp_Vec2d m = g.major;
    gp_Vec2d n = g.minor;
    double from = g.start;
    if (n.Magnitude() > m.Magnitude()) {
        const gp_Vec2d was = m;
        m = n;
        n = -was;
        from -= M_PI / 2.0;
    }
    const double a = m.Magnitude();
    const double b = n.Magnitude();
    if (!(b > gp::Resolution())) return TopoDS_Edge();
    const gp_Dir up = m.Crossed(n) >= 0.0 ? on.normal : on.normal.Reversed();
    const gp_Elips el(gp_Ax2(on.at(g.centre), up, gp_Dir(on.along(m))), a, b);
    occ::handle<Geom_Ellipse> curve = new Geom_Ellipse(el);
    if (g.whole()) return BRepBuilderAPI_MakeEdge(curve).Edge();
    if (g.sweep > 0.0) return BRepBuilderAPI_MakeEdge(curve, from, from + g.sweep).Edge();
    TopoDS_Edge e = BRepBuilderAPI_MakeEdge(curve, from + g.sweep, from).Edge();
    e.Reverse();
    return e;
}

/// THE EDGE OF A PIECE OF A SPLINE: the cubic B-spline of its poles and knots as the sketch holds it, the knots that
/// stand together counted into their multiplicities - one edge and one smooth face a piece.
TopoDS_Edge spline_edge(const ReadEdge& g, const Lift& on) {
    const int n = static_cast<int>(g.poles.size());
    NCollection_Array1<gp_Pnt> poles(1, n);
    for (int k = 0; k < n; ++k) poles.SetValue(k + 1, on.at(g.poles[static_cast<size_t>(k)]));
    std::vector<double> at;
    std::vector<int> times;
    for (const double u : g.knots) {
        if (!at.empty() && u == at.back()) {
            ++times.back();
        } else {
            at.push_back(u);
            times.push_back(1);
        }
    }
    const int m = static_cast<int>(at.size());
    NCollection_Array1<double> knots(1, m);
    NCollection_Array1<int> mults(1, m);
    for (int k = 0; k < m; ++k) {
        knots.SetValue(k + 1, at[static_cast<size_t>(k)]);
        mults.SetValue(k + 1, times[static_cast<size_t>(k)]);
    }
    occ::handle<Geom_BSplineCurve> c = new Geom_BSplineCurve(poles, knots, mults, 3);
    return BRepBuilderAPI_MakeEdge(c).Edge();
}

/// The edge of a record in the world; null where OCCT builds none.
TopoDS_Edge edge_of(const ReadEdge& g, const Lift& on) {
    switch (g.kind) {
        case QymEdgeShapeTag::Segment:
            return BRepBuilderAPI_MakeEdge(on.at(g.from), on.at(g.to)).Edge();
        case QymEdgeShapeTag::Arc: {
            const gp_Dir n = g.turn == QymWireTurn::Clockwise ? on.normal.Reversed() : on.normal;
            const gp_Circ circ(gp_Ax2(on.at(g.centre), n), g.from.Distance(g.centre));
            return BRepBuilderAPI_MakeEdge(circ, on.at(g.from), on.at(g.to)).Edge();
        }
        case QymEdgeShapeTag::Circle:
            return BRepBuilderAPI_MakeEdge(gp_Circ(gp_Ax2(on.at(g.centre), on.normal, gp_Dir(on.x)), g.radius)).Edge();
        case QymEdgeShapeTag::Oval:
            return oval_edge(g, on);
        case QymEdgeShapeTag::Spline:
            return spline_edge(g, on);
    }
    return TopoDS_Edge();
}

QymStatus not_closed(const char* what) { return qym_refuse(QymReason::ProfileNotClosed, "profile/loop", what); }

/// ONE LOOP OF A WIRE RECORD BUILT: edges of no length dropped, the ends of neighbours welded within the context's
/// `profile_weld`, the edges joined in running order and labelled. `place` counts the record places of the wire (outer
/// loop first, then the holes), so a positional edge keeps its place whatever was dropped before it. The loop need not
/// close; that is asked by the reader of a profile.
QymStatus read_loop(const QymContext& cx, const Lift& on, const QymWireLoop& loop, QymFaceRole role, uint32_t region,
                    uint32_t& place, QymBuiltLoop& out) {
    if (!qym_slice_ok(loop.edges)) return qym_fault("profile/loop", "null edge list");
    std::vector<ReadEdge> read;
    for (const QymWireEdge& rec : qym_items(loop.edges)) {
        ReadEdge g;
        const QymStatus got = read_edge(rec, g);
        if (!qym_is_ok(got)) return got;
        g.label = rec.role.tag == QymEdgeRoleTag::Named ? qym_role(role, rec.role.named.face, 0)
                                                        : qym_role_wire(role, place, region);
        ++place;
        // A SEGMENT OF NO LENGTH IS NO EDGE: a glyph of a font closes by returning to its first point, and OCCT throws
        // building an edge between two equal points - the whole profile was refused.
        if (g.kind == QymEdgeShapeTag::Segment && g.from.Distance(g.to) < cx.tolerances.same_point) continue;
        read.push_back(std::move(g));
    }
    if (read.empty()) return qym_refuse(QymReason::NoProfile, "profile/loop", "a loop with no edge of any length");
    // THE WELD OF A PROFILE: the ends of neighbouring edges, the last to the first included, nearer than the weld are
    // one point - each edge ends where the next starts. A profile from elsewhere (a drawing exchange file, a font, a
    // file read) may miss closing by less: built as it is, the loop stays open by that much and the face comes out
    // short of it (4000 mm^3 read 3999.9967 for a gap of 1e-4).
    for (size_t i = 0; i < read.size(); ++i) {
        ReadEdge& cur = read[i];
        ReadEdge& next = read[(i + 1) % read.size()];
        if (cur.whole() || next.whole()) continue;
        const gp_Pnt2d e = cur.last();
        const gp_Pnt2d s = next.first();
        if (e.Distance(s) < cx.tolerances.profile_weld && !cur.set_last(s)) next.set_first(e);
    }
    BRepBuilderAPI_MakeWire mkw;
    size_t at = 0;
    for (const ReadEdge& g : read) {
        ++at;
        const TopoDS_Edge e = edge_of(g, on);
        char what[96];
        if (e.IsNull()) {
            std::snprintf(what, sizeof what, "edge %zu of the loop could not be built", at);
            return not_closed(what);
        }
        mkw.Add(e);
        if (!mkw.IsDone()) {
            std::snprintf(what, sizeof what, "edge %zu does not join the edge before it end to end", at);
            return not_closed(what);
        }
        // the builder may rebuild an edge it joins: the label goes to the edge the wire holds
        out.edges.push_back(QymBuiltEdge{mkw.Edge(), g.label});
    }
    out.wire = mkw.Wire();
    return qym_ok();
}

/// The signed area of a closed loop in its plane, from points along its edges in the order the wire runs them: positive
/// counter-clockwise about the plane's normal.
double loop_area(const TopoDS_Wire& w, const Lift& on) {
    std::vector<gp_Pnt2d> pts;
    for (BRepTools_WireExplorer ex(w); ex.More(); ex.Next()) {
        BRepAdaptor_Curve c(ex.Current());
        const double f = c.FirstParameter();
        const double l = c.LastParameter();
        const bool against = ex.Current().Orientation() == TopAbs_REVERSED;
        for (int i = 0; i < QYM_AREA_SAMPLES; ++i) {
            const double s = static_cast<double>(i) / QYM_AREA_SAMPLES;
            const gp_Vec v(on.origin, c.Value(against ? l - (l - f) * s : f + (l - f) * s));
            pts.emplace_back(v.Dot(on.x), v.Dot(on.y));
        }
    }
    double a = 0.0;
    for (size_t i = 0; i < pts.size(); ++i) {
        const gp_Pnt2d& u = pts[i];
        const gp_Pnt2d& v = pts[(i + 1) % pts.size()];
        a += u.X() * v.Y() - v.X() * u.Y();
    }
    return 0.5 * a;
}

/// The loop turned to run counter-clockwise about the normal (`Counter`) or clockwise (`Clock`). OCCT does not check
/// the direction of the loops of a face and silently builds a broken one when a hole runs the same way as the outer
/// loop: the areas add instead of subtracting. Reported behaviour: an outer contour, a nested one and a new pad gave
/// 48835 mm^2 instead of 8948 and an invalid face, the outer loop's edges running clockwise and the hole's
/// counter-clockwise. A loop of no area keeps its direction.
enum class Turning { Counter, Clock };
void orient(QymBuiltLoop& loop, const Lift& on, Turning want) {
    const double a = loop_area(loop.wire, on);
    if ((want == Turning::Counter && a < 0.0) || (want == Turning::Clock && a > 0.0))
        loop.wire = TopoDS::Wire(loop.wire.Reversed());
}

// --- the labels of profile edges carried through the fusion of regions -----------------------------------------------

/// The label a profile edge gives the wall it sweeps, and the region it was drawn in.
struct EdgeTag {
    QymLabel label;
    uint32_t region;
    /// The labels of the edges merged into this one that lost the merge: the walls they swept are absorbed into the
    /// wall this one sweeps.
    std::vector<QymLabel> lost;
};
using EdgeTags = QymShapeMap<EdgeTag>;

/// Two tags meeting on one edge: the label by the merge rule (`qym_label_wins`), whatever the order of the walk, and
/// the lower region. With the first of the walk winning, a circle cut in four took the label of whichever piece the
/// walk met first, and the caps of its region were looked up under it in vain.
void tag_into(EdgeTags& tags, const TopoDS_Shape& edge, const EdgeTag& tag) {
    EdgeTag* held = tags.ChangeSeek(edge);
    if (held == nullptr) {
        tags.Bind(edge, tag);
        return;
    }
    // the loser of the two and every label it had absorbed go on under the winner, so a reference to the wall of either
    // of two lines on one straight finds the one wall they sweep; a Positional number names nothing to be found by
    const bool wins = qym_label_wins(tag.label, held->label);
    const QymLabel& loser = wins ? held->label : tag.label;
    if (!qym_same_label(tag.label, held->label) && loser.kind != QymLabelKind::Positional) held->lost.push_back(loser);
    held->lost.insert(held->lost.end(), tag.lost.begin(), tag.lost.end());
    if (wins) held->label = tag.label;
    held->region = std::min(held->region, tag.region);
}

/// The tags carried through a history: an edge rebuilt hands its tag to what it became, one left as it was keeps it.
void carry_tags(QymHistory& history, EdgeTags& tags) {
    EdgeTags carried;
    for (EdgeTags::Iterator it(tags); it.More(); it.Next()) {
        const QymShapeList images = history.Modified(it.Key());
        if (images.IsEmpty()) {
            if (!history.Removed(it.Key())) tag_into(carried, it.Key(), it.Value());
            continue;
        }
        for (QymShapeList::Iterator im(images); im.More(); im.Next())
            if (im.Value().ShapeType() == TopAbs_EDGE) tag_into(carried, im.Value(), it.Value());
    }
    tags = carried;
}

/// AN ARC OF A PROFILE, the circle it lies on and the label its wall takes.
struct ProfileArc {
    gp_Circ circle;
    gp_Pnt middle;
    QymLabel label;
};

void arcs_of(const TopoDS_Shape& face, const EdgeTags& tags, std::vector<ProfileArc>& out) {
    for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next()) {
        const EdgeTag* tag = tags.Seek(ex.Current());
        const TopoDS_Edge& e = TopoDS::Edge(ex.Current());
        // a whole circle is no arc: it was never cut, and its seam stays where its curve starts
        if (tag == nullptr || BRep_Tool::IsClosed(e)) continue;
        double f = 0.0;
        double l = 0.0;
        const occ::handle<Geom_Curve> c = BRep_Tool::Curve(e, f, l);
        occ::handle<Geom_Circle> circle = occ::down_cast<Geom_Circle>(c);
        if (circle.IsNull()) {
            const occ::handle<Geom_TrimmedCurve> t = occ::down_cast<Geom_TrimmedCurve>(c);
            if (!t.IsNull()) circle = occ::down_cast<Geom_Circle>(t->BasisCurve());
        }
        if (circle.IsNull()) continue;
        out.push_back(ProfileArc{circle->Circ(), c->Value(0.5 * (f + l)), tag->label});
    }
}

/// THE SEAM OF A ROUND FACE MADE OF ARCS STANDS IN THE MIDDLE OF AN ARC, not where two arcs met. The lines of a sketch
/// cut a circle into arcs; the regions fused, the arcs join into one circle, and its one vertex - the seam of the round
/// face the sweep makes of it - stood where the merging left it: on a point where two arcs met, where the other lines
/// touch the circle and where the walls of later steps come to it. A rounding of an edge there met the seam going
/// straight on from its end and was refused at any radius (measured: of eight edges rounded R8.6 one was left out after
/// an edit moved the seam of a round post onto it). The arc is chosen by the recipe - the one whose label wins - never
/// by length or by the order the kernel hands the edges in. Only a circle standing alone, its vertex shared with no
/// other edge, is closed again: a vertex another edge meets holds the outline together.
TopoDS_Shape seams_inside_arcs(const QymContext& cx, const TopoDS_Shape& merged, const std::vector<ProfileArc>& arcs,
                               EdgeTags& tags) {
    QymShapeAncestors v2e;
    TopExp::MapShapesAndAncestors(merged, TopAbs_VERTEX, TopAbs_EDGE, v2e);
    occ::handle<BRepTools_ReShape> re = new BRepTools_ReShape();
    std::vector<TopoDS_Edge> was;
    std::vector<TopoDS_Edge> now;
    QymShapeSet seen;
    const double same = cx.tolerances.same_point;
    for (TopExp_Explorer ex(merged, TopAbs_EDGE); ex.More(); ex.Next()) {
        const TopoDS_Edge e = TopoDS::Edge(ex.Current());
        if (!seen.Add(e) || !BRep_Tool::IsClosed(e)) continue;
        TopoDS_Vertex v0;
        TopoDS_Vertex v1;
        TopExp::Vertices(e, v0, v1);
        const int vi = v0.IsNull() ? 0 : v2e.FindIndex(v0);
        if (vi < 1) continue;
        QymShapeSet meeting;
        for (QymShapeList::Iterator it(v2e.FindFromIndex(vi)); it.More(); it.Next())
            meeting.Add(it.Value());
        if (meeting.Extent() != 1) continue;
        double f = 0.0;
        double l = 0.0;
        const occ::handle<Geom_Circle> circle = occ::down_cast<Geom_Circle>(BRep_Tool::Curve(e, f, l));
        if (circle.IsNull()) continue;
        const gp_Circ c = circle->Circ();
        const ProfileArc* first = nullptr;
        for (const ProfileArc& a : arcs) {
            const bool on_it = a.circle.Location().Distance(c.Location()) < same &&
                               std::abs(a.circle.Radius() - c.Radius()) < same &&
                               a.circle.Axis().IsParallel(c.Axis(), QYM_SAME_AXIS_ANGLE);
            if (on_it && (first == nullptr || qym_label_wins(a.label, first->label))) first = &a;
        }
        if (first == nullptr || BRep_Tool::Pnt(v0).Distance(first->middle) < same) continue;
        const gp_Vec to(c.Location(), first->middle);
        if (!(to.Magnitude() > gp::Resolution())) continue;
        const TopoDS_Edge stands_in =
            BRepBuilderAPI_MakeEdge(gp_Circ(gp_Ax2(c.Location(), c.Axis().Direction(), gp_Dir(to)), c.Radius())).Edge();
        re->Replace(e.Oriented(TopAbs_FORWARD), stands_in.Oriented(TopAbs_FORWARD));
        was.push_back(e);
        now.push_back(stands_in);
    }
    if (was.empty()) return merged;
    const TopoDS_Shape out = re->Apply(merged);
    // no worse than the seam where it was
    if (!qym_sound(out, cx.parallel)) return merged;
    for (size_t i = 0; i < was.size(); ++i) {
        const EdgeTag* tag = tags.Seek(was[i]);
        if (tag == nullptr) continue;
        const EdgeTag kept = *tag;
        tags.UnBind(was[i]);
        tags.Bind(now[i], kept);
    }
    return out;
}

/// ONE FACE A PROFILE SWEEPS: a face of the fused regions and the lowest region it holds.
struct Island {
    TopoDS_Face face;
    uint32_t region;
};

/// THE REGIONS FUSED INTO THE FACES A SWEEP STARTS FROM. Every region in one operation, not one after another:
/// pairwise that was N-1 booleans over a result that kept growing (199 booleans and 2.0 s of the 2.1 a rebuild took on
/// a plate with two hundred holes cut in one node), and the one operation over a list is what the parallel switch can
/// divide. The coplanar faces and collinear edges are then merged, so a contact of two regions leaves no seam in the
/// topology: N prisms and N booleans left doubled edges along the line of contact, which broke chamfers and fillets.
QymStatus islands_of(const QymContext& cx, const gp_Ax3& plane, const QymSlice<QymWire>& regions, QymFaceRole role,
                     std::vector<Island>& out, EdgeTags& tags) {
    if (!qym_slice_ok(regions)) return qym_fault("profile", "null region list");
    if (regions.len == 0) return qym_refuse(QymReason::NoProfile, "profile", "no region was given");
    QymShapeList args;
    QymShapeList tools;
    std::vector<ProfileArc> arcs;
    uint32_t region = 0;
    for (const QymWire& wire : qym_items(regions)) {
        QymBuiltWire built;
        const QymStatus read = qym_wire_build(cx, plane, wire, role, region, built);
        if (!qym_is_ok(read)) return read;
        BRepBuilderAPI_MakeFace mk(gp_Pln(plane), built.outer.wire, true);
        for (const QymBuiltLoop& hole : built.holes) mk.Add(hole.wire);
        if (!mk.IsDone()) return qym_fault("profile/face", "the loops of a region did not make a face");
        // the edges of the profile are its own, built just now: their curves on the plane stored once, which the prism,
        // its caps and every later work on them read (a cap of a plate of 400 holes has 1 604 edges)
        qym_store_plane_curves(cx, mk.Face());
        const auto tag_loop = [&](const QymBuiltLoop& loop) {
            for (const QymBuiltEdge& e : loop.edges) tag_into(tags, e.edge, EdgeTag{e.label, region, {}});
        };
        tag_loop(built.outer);
        for (const QymBuiltLoop& hole : built.holes) tag_loop(hole);
        arcs_of(mk.Face(), tags, arcs);
        (args.IsEmpty() ? args : tools).Append(mk.Face());
        ++region;
    }
    TopoDS_Shape merged = args.First();
    if (!tools.IsEmpty()) {
        BRepAlgoAPI_Fuse fuse;
        if (!qym_boolean_many(fuse, cx, args, tools, QymGaps::Kept))
            return qym_fault("profile/fuse", "the regions did not fuse");
        // the tags go through the fusion too: an edge rebuilt where two regions touch at a point, without its tag,
        // gave its wall no label and its region's caps none (measured: 18 faces under 12 labels, 36 edges under 15)
        QymBuilderHistory history(fuse);
        carry_tags(history, tags);
        merged = fuse.Shape();
    }
    {
        // Unify rebuilds the edges, and the tags by which the walls are labelled go through its history. Not calling
        // it for a single region left seams in the body, and fillets saw two edges instead of one (four chamfers of a
        // part stopped being taken). A unify that fails leaves the faces as the fusion gave them, which is a sound
        // profile with seams, so its failure is not a refusal.
        try {
            OCC_CATCH_SIGNALS
            ShapeUpgrade_UnifySameDomain uni(merged, true, true, false);
            uni.Build();
            if (!uni.Shape().IsNull()) {
                QymToolsHistory history(uni.History());
                carry_tags(history, tags);
                merged = uni.Shape();
            }
        } catch (Standard_Failure const&) {
        }
    }
    merged = seams_inside_arcs(cx, merged, arcs, tags);
    for (TopExp_Explorer ex(merged, TopAbs_FACE); ex.More(); ex.Next()) {
        Island island{TopoDS::Face(ex.Current()), UINT32_MAX};
        for (TopExp_Explorer ed(island.face, TopAbs_EDGE); ed.More(); ed.Next())
            if (const EdgeTag* tag = tags.Seek(ed.Current())) island.region = std::min(island.region, tag->region);
        if (island.region == UINT32_MAX) island.region = 0;
        out.push_back(island);
    }
    if (out.empty()) return qym_fault("profile/face", "the regions fused into no face");
    return qym_ok();
}

/// THE LABELS A SWEEP OF A FACE GIVES ITSELF: the caps by the region, each wall after the profile edge it swept. A cap
/// or wall the result does not hold (the caps of a whole turn) is not bound.
std::unique_ptr<QymShape> island_labelled(BRepPrimAPI_MakeSweep& mk, const Island& island, const EdgeTags& tags) {
    const TopoDS_Shape res = mk.Shape();
    return qym_born(res, [&](QymShape& made, QymCounters&) {
        QymShapeIndex held;
        TopExp::MapShapes(res, TopAbs_FACE, held);
        // a face of the result no label was given yet
        const auto fresh = [&](const TopoDS_Shape& f) {
            return !f.IsNull() && f.ShapeType() == TopAbs_FACE && held.Contains(f) && !made.faces.IsBound(f) &&
                   !made.split_of.IsBound(f);
        };
        const auto bind = [&](const TopoDS_Shape& f, const QymLabel& label) {
            if (fresh(f)) made.faces.Bind(f, label);
        };
        bind(mk.FirstShape(), qym_role(QymFaceRole::CapStart, island.region, 0));
        bind(mk.LastShape(), qym_role(QymFaceRole::CapEnd, island.region, 0));
        for (TopExp_Explorer ex(island.face, TopAbs_EDGE); ex.More(); ex.Next()) {
            const EdgeTag* tag = tags.Seek(ex.Current());
            if (tag == nullptr) continue;
            // A WALL SWEPT ALONG A PATH OF SEVERAL RUNS IS ONE FACE A RUN: the first keeps the label of its edge, every
            // later one is a piece of it in the order the sweep gives them, as a blend surface the kernel splits. Under
            // one label the two walls a side of a square made going up and going on round a corner were one name for
            // two faces.
            bool walled = false;
            uint32_t piece = 0;
            for (QymShapeList::Iterator it(mk.Generated(ex.Current())); it.More(); it.Next()) {
                const TopoDS_Shape& f = it.Value();
                if (!fresh(f)) continue;
                qym_give_piece(made, f, tag->label, piece);
                walled = true;
            }
            if (!walled) continue;
            // a row once for every loser, however many times the edge is walked (a seam edge twice)
            for (const QymLabel& loser : tag->lost) {
                const bool told = std::any_of(made.absorbed.begin(), made.absorbed.end(), [&](const QymAbsorbedRow& r) {
                    return qym_same_label(r.loser, loser) && qym_same_label(r.winner, tag->label);
                });
                if (!told) made.absorbed.push_back(QymAbsorbedRow{loser, tag->label});
            }
        }
    });
}

}  // namespace

std::unique_ptr<QymShape> qym_side_by_side(std::vector<std::unique_ptr<QymShape>>& parts, QymLabelsKept kept) {
    if (parts.size() == 1) return std::move(parts.front());
    BRep_Builder bb;
    TopoDS_Compound comp;
    bb.MakeCompound(comp);
    for (const auto& p : parts) bb.Add(comp, p->shape);
    const auto crosses = [kept](const QymLabel& label) {
        return kept == QymLabelsKept::Every || qym_label_is_recipe(label);
    };
    return qym_born(comp, [&](QymShape& made, QymCounters&) {
        for (const auto& p : parts) {
            for (QymLabels::Iterator it(p->faces); it.More(); it.Next())
                if (crosses(it.Value()) && !made.faces.IsBound(it.Key())) made.faces.Bind(it.Key(), it.Value());
            for (QymLabels::Iterator it(p->edges); it.More(); it.Next())
                if (crosses(it.Value()) && !made.edges.IsBound(it.Key())) made.edges.Bind(it.Key(), it.Value());
            made.absorbed.insert(made.absorbed.end(), p->absorbed.begin(), p->absorbed.end());
        }
    });
}

// --- the one reader of a profile wire --------------------------------------------------------------------------------

QymStatus qym_wire_build(const QymContext& cx, const gp_Ax3& plane, const QymWire& wire, QymFaceRole role,
                         uint32_t region, QymBuiltWire& out) {
    if (wire.version != QYM_WIRE_VERSION) {
        QymReasonFacts facts = qym_facts();
        facts.wire_version.got = wire.version;
        return qym_refuse_with(QymReason::WireVersion, facts, "profile", "a version of the wire records not read");
    }
    if (!qym_slice_ok(wire.holes)) return qym_fault("profile", "null hole list");
    if (wire.outer.edges.len == 0) return qym_refuse(QymReason::NoProfile, "profile", "the outer loop has no edge");
    const Lift on = lift_of(plane);
    uint32_t place = 0;
    out = QymBuiltWire{};
    QymStatus read = read_loop(cx, on, wire.outer, role, region, place, out.outer);
    if (!qym_is_ok(read)) return read;
    if (!BRep_Tool::IsClosed(out.outer.wire)) return not_closed("the outer loop does not close");
    orient(out.outer, on, Turning::Counter);
    for (const QymWireLoop& loop : qym_items(wire.holes)) {
        QymBuiltLoop hole;
        read = read_loop(cx, on, loop, role, region, place, hole);
        if (!qym_is_ok(read)) return read;
        if (!BRep_Tool::IsClosed(hole.wire)) return not_closed("a hole does not close");
        orient(hole, on, Turning::Clock);
        out.holes.push_back(std::move(hole));
    }
    return qym_ok();
}

QymStatus qym_chain_build(const QymContext& cx, const gp_Ax3& plane, const QymWire& wire, QymFaceRole role,
                          QymBuiltLoop& out) {
    if (wire.version != QYM_WIRE_VERSION) {
        QymReasonFacts facts = qym_facts();
        facts.wire_version.got = wire.version;
        return qym_refuse_with(QymReason::WireVersion, facts, "chain", "a version of the wire records not read");
    }
    if (wire.outer.edges.len == 0) return qym_refuse(QymReason::NoProfile, "chain", "the chain has no edge");
    uint32_t place = 0;
    out = QymBuiltLoop{};
    return read_loop(cx, lift_of(plane), wire.outer, role, 0, place, out);
}

QymStatus qym_islands_swept(const QymContext& cx, const gp_Ax3& plane, const QymSlice<QymWire>& regions,
                            QymFaceRole role, const QymIslandSweep& sweep, const QymIslandFinish& finish,
                            std::unique_ptr<QymShape>& out) {
    std::vector<Island> islands;
    EdgeTags tags;
    const QymStatus fused = islands_of(cx, plane, regions, role, islands, tags);
    if (!qym_is_ok(fused)) return fused;
    std::vector<std::unique_ptr<QymShape>> parts;
    for (const Island& island : islands) {
        std::unique_ptr<BRepPrimAPI_MakeSweep> mk;
        const QymStatus swept = sweep(island.face, mk);
        if (!qym_is_ok(swept)) return swept;
        if (!mk || mk->Shape().IsNull()) return qym_fault("profile/sweep", "the sweep succeeded and returned nothing");
        std::unique_ptr<QymShape> part = island_labelled(*mk, island, tags);
        if (!part) return qym_fault("profile/labels", "the swept region was lost");
        if (finish) {
            const QymStatus done = finish(island.region, part);
            if (!qym_is_ok(done)) return done;
        }
        parts.push_back(std::move(part));
    }
    out = qym_side_by_side(parts, QymLabelsKept::Recipe);
    return qym_ok();
}
