// A HELICAL RIB OR GROOVE FROM AN EXACT PROFILE: threads, augers, and the run-outs at their ends. The one entry of the
// file is `qym_build_helical`: the profile run along a helix about the axis, cut out of the body (a groove) or united
// with it (a rib), the relief grooves and lead-in cones cut after it.
//
// The profile arrives already computed to a standard (ISO 68-1, ISO 2901, DIN 405 and so on) as exact segments and
// arcs, in the plane of the axis: X along the axis, Y radially from the surface of radius `radius` (a groove's negative
// values go inwards, a flight's positive ones outwards). All that happens here is sweeping it along the helix and
// cutting from or adding to the body.

#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepAlgoAPI_Fuse.hxx>
#include <BRepBuilderAPI_MakeEdge.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBuilderAPI_MakePolygon.hxx>
#include <BRepBuilderAPI_MakeSolid.hxx>
#include <BRepBuilderAPI_Transform.hxx>
#include <BRepClass3d_SolidClassifier.hxx>
#include <BRepFill.hxx>
#include <BRepLib.hxx>
#include <BRepMesh_IncrementalMesh.hxx>
#include <BRepPrimAPI_MakeCone.hxx>
#include <BRepPrimAPI_MakeCylinder.hxx>
#include <BRepTools.hxx>
#include <BRepTools_WireExplorer.hxx>
#include <BRep_Tool.hxx>
#include <GCPnts_QuasiUniformDeflection.hxx>
#include <Geom2d_Line.hxx>
#include <Geom2d_TrimmedCurve.hxx>
#include <Geom_ConicalSurface.hxx>
#include <Geom_CylindricalSurface.hxx>
#include <Poly_Triangulation.hxx>
#include <ShapeBuild_ReShape.hxx>
#include <ShapeFix_Shell.hxx>
#include <ShapeFix_Solid.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Shell.hxx>
#include <TopoDS_Solid.hxx>
#include <gp_Pnt2d.hxx>

#include <algorithm>

#include "common.hpp"
#include <NCollection_List.hxx>
#include <TopoDS_Shape.hxx>
#include "collections.hpp"

namespace {

/// THE MOST STARTS (separate helices) a thread or an auger may have. A multi-start thread or an auger has a handful;
/// 64 leaves room for any special case while closing the hole an unlimited count opens: every start is a groove whose
/// faces are labelled up front, and a thread with a billion starts was still running after five minutes (measured)
/// before anything was built.
constexpr uint32_t QYM_MAX_STARTS = 64;

/// The sagitta an arc of the profile is laid out by, in millimetres. For printing that is no loss: 0.01 mm is many
/// times finer than the nozzle, and in exchange the rest of the geometry is built exactly and predictably.
constexpr double QYM_PROFILE_SAG = 0.01;
/// The most points one arc of the profile is laid out as.
constexpr int QYM_ARC_POINTS_MOST = 400;
/// The points a whole circle of the profile is laid out as.
constexpr int QYM_CIRCLE_POINTS = 64;
/// Neighbouring points of the laid-out profile nearer than this are one.
constexpr double QYM_POINT_SAME = 1e-9;

/// The depth a run-out melts down to, as a fraction of the thread's depth. Not taken all the way to zero: the section
/// would degenerate to a point and the body would not build.
constexpr double QYM_RUNOUT_FLOOR = 0.02;
/// Turns per stretch in the middle of the helix. As a single edge over 70 turns the kernel does not build at all; in
/// stretches of 8 turns it builds but the body comes out invalid; at two turns it is valid and fast (70 turns in 7.8 s,
/// 200 turns in 19 s).
constexpr double QYM_TURNS_MIDDLE = 2.0;
/// Turns per stretch in the run-out zones: finer than 0.35 of a turn buys nothing - the same smoothness, but more faces
/// on the tool and a dearer boolean (measured: 0.15 of a turn -> 3.49 s, 0.35 -> 3.23 s, same volume).
constexpr double QYM_TURNS_FINE = 0.35;
/// The gap the faces of the helical body are sewn within: they rest on the very same rails, so only rounding is closed.
constexpr double QYM_HELIX_SEW = 1e-6;
/// The run-outs together take at most this share of the length.
constexpr double QYM_RUNOUT_SHARE = 0.95;

/// One point of the laid-out profile: where it is (x along the axis, y radially) and which edge of the profile it came
/// out of. An arc is laid out as a polyline whose links depend on its radius, so a label must not be given by the
/// point's number - that is traversal order again; the edge's place in the wire does not depend on the laying out.
struct ProfilePoint {
    gp_Pnt2d at;
    size_t edge;
};

/// The profile laid out: its points in running order and the label of every edge they came out of.
struct LaidProfile {
    std::vector<ProfilePoint> points;
    std::vector<QymLabel> labels;
};

/// The points of one edge of the profile from its start up to, not including, its end, in the way the loop runs it.
void lay_edge(const TopoDS_Edge& edge, std::vector<gp_Pnt>& out) {
    BRepAdaptor_Curve c(edge);
    const bool against = edge.Orientation() == TopAbs_REVERSED;
    const double f = c.FirstParameter();
    const double l = c.LastParameter();
    if (c.GetType() == GeomAbs_Line) {
        out.push_back(c.Value(against ? l : f));
        return;
    }
    std::vector<double> at;
    if (c.GetType() == GeomAbs_Circle) {
        const double r = c.Circle().Radius();
        int n = QYM_CIRCLE_POINTS;
        if (!BRep_Tool::IsClosed(edge)) {
            const double step = r > QYM_PROFILE_SAG ? 2.0 * std::acos(1.0 - QYM_PROFILE_SAG / r) : M_PI / 6.0;
            n = static_cast<int>(std::ceil(std::abs(l - f) / std::max(step, 1e-3)));
            n = std::clamp(n, 2, QYM_ARC_POINTS_MOST);
        }
        for (int k = 0; k < n; ++k) at.push_back(f + (l - f) * k / n);
    } else {
        GCPnts_QuasiUniformDeflection laid(c, QYM_PROFILE_SAG);
        if (laid.IsDone())
            for (int k = 1; k < laid.NbPoints(); ++k) at.push_back(laid.Parameter(k));
    }
    if (against) {
        for (double& t : at) t = f + l - t;
    }
    for (double t : at) out.push_back(c.Value(t));
}

/// The outer loop of the built profile laid out as points in the plane of the axis, coincident neighbours dropped.
LaidProfile lay_profile(const QymBuiltLoop& loop, const gp_Pnt& o, const gp_Dir& along, const gp_Dir& out) {
    LaidProfile laid;
    std::vector<gp_Pnt> world;
    size_t place = 0;
    for (BRepTools_WireExplorer ex(loop.wire); ex.More(); ex.Next(), ++place) {
        const TopoDS_Edge& e = ex.Current();
        QymLabel label = place < loop.edges.size() ? loop.edges[place].label : qym_positional(0);
        for (const QymBuiltEdge& b : loop.edges)
            if (b.edge.IsSame(e)) label = b.label;
        world.clear();
        lay_edge(e, world);
        for (const gp_Pnt& p : world) {
            const gp_Vec v(o, p);
            laid.points.push_back(ProfilePoint{gp_Pnt2d(v.Dot(gp_Vec(along)), v.Dot(gp_Vec(out))), laid.labels.size()});
        }
        laid.labels.push_back(label);
    }
    std::vector<ProfilePoint> kept;
    for (const ProfilePoint& p : laid.points)
        if (kept.empty() || kept.back().at.Distance(p.at) > QYM_POINT_SAME) kept.push_back(p);
    while (kept.size() > 2 && kept.front().at.Distance(kept.back().at) < QYM_POINT_SAME) kept.pop_back();
    laid.points.swap(kept);
    return laid;
}

QymStatus helix_not_built(QymHelixStage stage, const char* what) {
    QymReasonFacts facts = qym_facts();
    facts.helix_not_built.stage = stage;
    return qym_refuse_with(QymReason::HelixNotBuilt, facts, "helical", what);
}

/// THE HELICAL MOTION: the frame of the axis, the hand, the lead, and the surface radius the profile stands on.
struct Helix {
    gp_Pnt o;
    gp_Dir d;
    gp_Ax3 axes;
    double radius;
    double sgn;  // +1 right-handed, -1 left: the angle turns the other way, the rise is still upwards
    double asc;  // the rise per radian

    /// A profile point carried by the helical motion through the angle `u`; `sc` the fraction of the thread's depth.
    gp_Pnt point_at(const gp_Pnt2d& p, double u, double sc) const {
        gp_Vec radial = gp_Vec(axes.XDirection()) * (radius + p.Y() * sc);
        radial.Rotate(gp_Ax1(o, d), sgn * u);
        return o.Translated(radial + gp_Vec(d) * (p.X() + u * asc));
    }

    /// The helix of a profile point over [u0, u1]. With a constant depth it is a helix on a CYLINDER; where the depth
    /// melts away (the run-out) it is one on a CONE. Both are built as a straight line in the surface's parameters,
    /// that is, exactly. The cone is oriented so that the radius GROWS with the parameter: OCCT does not accept a
    /// negative half-angle. A null edge where no helix stands.
    TopoDS_Edge rail(const gp_Pnt2d& p, double u0, double u1, double s0, double s1) const {
        const double r0 = radius + p.Y() * s0;
        const double r1 = radius + p.Y() * s1;
        if (r0 <= 1e-7 || r1 <= 1e-7) return TopoDS_Edge();
        const double umag = std::sqrt(1.0 + asc * asc);
        TopoDS_Edge e;
        if (std::abs(r1 - r0) < 1e-12) {
            occ::handle<Geom_CylindricalSurface> cyl = new Geom_CylindricalSurface(axes, r0);
            occ::handle<Geom2d_Line> ln = new Geom2d_Line(gp_Pnt2d(sgn * u0, p.X() + u0 * asc), gp_Dir2d(sgn, asc));
            occ::handle<Geom2d_TrimmedCurve> seg = new Geom2d_TrimmedCurve(ln, 0.0, (u1 - u0) * umag);
            e = BRepBuilderAPI_MakeEdge(seg, cyl).Edge();
        } else {
            const double dz = (u1 - u0) * asc;  // the rise over this stretch
            const double ang = std::atan2(std::abs(r1 - r0), dz);
            if (ang < 1e-6 || ang > M_PI * 0.5 - 1e-6) return TopoDS_Edge();
            const bool grow = r1 > r0;  // which way the parameter takes the radius
            const double zbase = grow ? u0 * asc : u1 * asc;  // the end where the radius is smaller
            const double rbase = grow ? r0 : r1;
            const gp_Dir cdir = grow ? d : gp_Dir(gp_Vec(d) * -1.0);
            const gp_Ax3 cax(o.Translated(gp_Vec(d) * (p.X() + zbase)), cdir, axes.XDirection());
            occ::handle<Geom_ConicalSurface> cone = new Geom_ConicalSurface(cax, ang, rbase);
            // With the axis flipped, only the STARTING angle changes sign: the direction of travel along the parameter
            // stays the same, because the angle is measured from the axis that flipped with it.
            const double asign = grow ? sgn : -sgn;
            const double ustart = grow ? u0 : u1;
            const double dv = dz / std::cos(ang);
            occ::handle<Geom2d_Line> ln =
                new Geom2d_Line(gp_Pnt2d(asign * ustart, 0.0), gp_Dir2d(sgn * (u1 - u0) / dv, 1.0));
            const double len2d = dv * std::sqrt(1.0 + ((u1 - u0) / dv) * ((u1 - u0) / dv));
            occ::handle<Geom2d_TrimmedCurve> seg = new Geom2d_TrimmedCurve(ln, 0.0, len2d);
            e = BRepBuilderAPI_MakeEdge(seg, cone).Edge();
            if (!grow) e.Reverse();  // the pieces run the same way along the axis
        }
        BRepLib::BuildCurves3d(e);
        return e;
    }
};

/// Where the turn runs and how deep, along the axis.
struct HelixSpan {
    std::vector<double> bounds;  // stretch boundaries by angle
    std::function<double(double)> depth;  // the fraction of the depth at a height along the axis
};

/// A tool cut out of the body or united with it, with the labels its recipe gave its faces.
struct LabelledTool {
    TopoDS_Shape shape;
    QymLabels faces;
};

/// The signed volume of the triangulation of a closed shape: honest about which way its shell faces, and cheap on a
/// coarse mesh.
double mesh_volume(const TopoDS_Shape& s) {
    double v = 0.0;
    for (TopExp_Explorer ex(s, TopAbs_FACE); ex.More(); ex.Next()) {
        const TopoDS_Face f = TopoDS::Face(ex.Current());
        TopLoc_Location loc;
        occ::handle<Poly_Triangulation> tr = BRep_Tool::Triangulation(f, loc);
        if (tr.IsNull()) continue;
        const bool rev = f.Orientation() == TopAbs_REVERSED;
        for (int t = 1; t <= tr->NbTriangles(); ++t) {
            int i1 = 0;
            int i2 = 0;
            int i3 = 0;
            tr->Triangle(t).Get(i1, i2, i3);
            const gp_Pnt a = tr->Node(i1).Transformed(loc);
            gp_Pnt b = tr->Node(i2).Transformed(loc);
            gp_Pnt c = tr->Node(i3).Transformed(loc);
            if (rev) std::swap(b, c);
            v += (a.X() * (b.Y() * c.Z() - c.Y() * b.Z()) - a.Y() * (b.X() * c.Z() - c.X() * b.Z()) +
                  a.Z() * (b.X() * c.Y() - c.X() * b.Y())) /
                 6.0;
        }
    }
    return v;
}

/// THE HELICAL BODY OF ONE START, built from faces, not by a sweep. A sweep (`BRepOffsetAPI_MakePipeShell`) over
/// profiles with arcs lies coarsely and unpredictably - measured against Pappus's theorem: a rectangle made of straight
/// lines passes to 0.00 %, while the same rectangle with rounded corners removes NOTHING. Here every point of the
/// profile traces an exact helix, every segment of the profile gives a ruled surface between two neighbouring helices,
/// the ends are closed by flat caps, and it is all sewn into a body. Each face is labelled after its profile edge,
/// start 0.
QymStatus groove_of(const Helix& hx, const LaidProfile& prof, const HelixSpan& span, LabelledTool& out) {
    const std::vector<ProfilePoint>& pts = prof.points;
    const size_t nchunk = span.bounds.size() - 1;
    std::vector<std::vector<TopoDS_Edge>> rails(nchunk);
    for (size_t c = 0; c < nchunk; ++c) {
        const double u0 = span.bounds[c];
        const double u1 = span.bounds[c + 1];
        const double s0 = span.depth(u0 * hx.asc);
        const double s1 = span.depth(u1 * hx.asc);
        for (const ProfilePoint& p : pts) {
            const TopoDS_Edge e = hx.rail(p.at, u0, u1, s0, s1);
            if (e.IsNull()) return helix_not_built(QymHelixStage::Rail, "a rail could not be built from the profile");
            rails[c].push_back(e);
        }
    }
    // The face between two neighbouring helices is a RULED surface on THE SAME edges. A loft makes its own boundary
    // edges, each with its own approximation, so neighbouring faces stop resting on one curve - the sewn shell comes
    // out inconsistent, and a boolean on it removed MORE than the tool's own volume. `BRepFill::Face` reuses the edges.
    BRepBuilderAPI_Sewing sew(QYM_HELIX_SEW);
    struct MadeFace {
        TopoDS_Face face;
        size_t edge;
    };
    std::vector<MadeFace> made;
    for (size_t c = 0; c < nchunk; ++c) {
        for (size_t i = 0; i < pts.size(); ++i) {
            const TopoDS_Face f = BRepFill::Face(rails[c][i], rails[c][(i + 1) % pts.size()]);
            if (f.IsNull()) return helix_not_built(QymHelixStage::Face, "two neighbouring rails spanned no face");
            sew.Add(f);
            made.push_back(MadeFace{f, pts[i].edge});
        }
    }
    for (int end = 0; end < 2; ++end) {  // flat caps at the ends
        const double u = end == 0 ? span.bounds.front() : span.bounds.back();
        BRepBuilderAPI_MakePolygon mp;
        for (const ProfilePoint& p : pts) mp.Add(hx.point_at(p.at, u, span.depth(u * hx.asc)));
        mp.Close();
        if (!mp.IsDone()) return helix_not_built(QymHelixStage::Cap, "an end cap did not close into a loop");
        BRepBuilderAPI_MakeFace mf(mp.Wire(), true);
        if (!mf.IsDone()) return helix_not_built(QymHelixStage::Cap, "the loop of an end cap did not become a face");
        sew.Add(mf.Face());
    }
    sew.Perform();
    const TopoDS_Shape sewn = sew.SewedShape();
    if (sewn.IsNull()) return helix_not_built(QymHelixStage::Sew, "the faces did not sew into a shell");
    for (TopExp_Explorer ex(sewn, TopAbs_SHELL); ex.More(); ex.Next()) {
        const TopoDS_Shell sh = TopoDS::Shell(ex.Current());
        if (!BRep_Tool::IsClosed(sh)) continue;  // an open shell will not become a solid
        // MAKING THE FACE ORIENTATIONS AGREE is required: sewing does not align them, the kernel then computes the
        // solid's volume wrongly (796 instead of 895) and the boolean removed twice the tool's own volume, and on some
        // profiles added material instead of removing it.
        ShapeFix_Shell fix(sh);
        fix.FixFaceOrientation(sh);
        TopoDS_Shell fixed = fix.Shell();
        if (fixed.IsNull()) fixed = sh;
        BRepBuilderAPI_MakeSolid ms(fixed);
        if (!ms.IsDone()) continue;
        TopoDS_Solid sol = ms.Solid();
        qym_face_out(sol);
        // TOLERANCE TOUCH-UP: on a long thread (70 turns, nine stretches) the joins between stretches part by
        // fractions of a micron, and without evening the tolerances out the solid comes out invalid.
        ShapeFix_Solid fs(sol);
        fs.Perform();
        TopoDS_Shape groove = fs.Shape().IsNull() ? TopoDS_Shape(sol) : fs.Shape();
        // WHICH SIDE THE SHELL FACES IS DECIDED FROM THE MESH. The direction of the axis flips the profile's frame and
        // the solid comes out inside out: in a boolean it behaves as its own complement and removes nothing (reported
        // behaviour: along +Z it removed 12.6 cm^3, along -Z nothing). `VolumeProperties` is off by whole multiples on
        // helical surfaces and its sign came out positive both ways; the signed volume of a coarse mesh is honest.
        BRepTools::Clean(groove);
        BRepMesh_IncrementalMesh im(groove, std::max(hx.radius * 0.05, 0.05), false, 0.6, true);
        im.Perform();
        if (mesh_volume(groove) < 0.0) groove.Reverse();
        BRepTools::Clean(groove);
        // the faces the sewing and the fixing recreated carry their labels through both records
        out.shape = groove;
        for (const MadeFace& m : made) {
            TopoDS_Shape img = sew.IsModified(m.face) ? sew.Modified(m.face) : TopoDS_Shape(m.face);
            if (!fs.Context().IsNull()) {
                const TopoDS_Shape fixed_img = fs.Context()->Value(img);
                if (!fixed_img.IsNull()) img = fixed_img;
            }
            if (img.IsNull() || out.faces.IsBound(img)) continue;
            QymLabel label = prof.labels[m.edge];
            label.piece = 0;
            out.faces.Bind(img, label);
        }
        return qym_ok();
    }
    return helix_not_built(QymHelixStage::Sew, "no closed shell came out of the faces of the helix");
}

/// How far past the radius the profile is laid at a diameter is turned down (a hole bored up) for the rest of a fit,
/// mm.
constexpr double QYM_LATHE_PAST = 1.0e-3;

/// A RING TOOL along `ax`, `run` long: in a hole the cylinder of `radius` (outwards as far as it), on a shaft
/// everything between `radius` and `outer` - the relief of a blind end and the diameter turned down for a fit are both
/// one. A null shape when the cut of the core failed.
TopoDS_Shape ring_tool(const QymContext& cx, const gp_Ax2& ax, double radius, double outer, double run, bool inner) {
    if (inner) return BRepPrimAPI_MakeCylinder(ax, radius, run).Shape();
    const TopoDS_Shape big = BRepPrimAPI_MakeCylinder(ax, outer, run).Shape();
    const TopoDS_Shape core = BRepPrimAPI_MakeCylinder(ax, radius, run).Shape();
    BRepAlgoAPI_Cut cut;
    if (!qym_boolean(cut, cx, big, core, QymGaps::Kept)) return TopoDS_Shape();
    return cut.Shape();
}

/// The labels of a relief tool: the principal surface of the ring (its root cylinder) or of the lead-in (its cone).
QymLabels relief_labels(const TopoDS_Shape& tool, QymReliefKind kind, QymHelixEnd end, double root) {
    QymLabels out;
    const QymLabel label = qym_role(QymFaceRole::ThreadRelief, static_cast<uint32_t>(kind), static_cast<uint32_t>(end));
    for (TopExp_Explorer ex(tool, TopAbs_FACE); ex.More(); ex.Next()) {
        BRepAdaptor_Surface as(TopoDS::Face(ex.Current()), false);
        const bool principal = kind != QymReliefKind::LeadIn
                                   ? as.GetType() == GeomAbs_Cylinder && std::abs(as.Cylinder().Radius() - root) < 1e-6
                                   : as.GetType() == GeomAbs_Cone;
        if (principal && !out.IsBound(ex.Current())) out.Bind(ex.Current(), label);
    }
    return out;
}

}  // namespace

extern "C" QymStatus qym_build_helical(const QymContext* cx, const QymHelicalAsk* ask, QymShape** out) noexcept {
    return qym_guarded("helical", [&]() -> QymStatus {
        if (out != nullptr) *out = nullptr;
        const QymStatus need = qym_need("helical", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "helical");
        const double floor = cx->tolerances.same_point;
        double radius = ask->radius;
        double length = ask->run.length;
        const double lead = ask->pitch.lead;
        if (!(radius > floor)) return qym_not_above_zero(QymSizeName::SurfaceRadius, "helical");
        if (!(length > floor)) return qym_not_above_zero(QymSizeName::Length, "helical");
        if (!(lead > floor)) return qym_not_above_zero(QymSizeName::Lead, "helical");
        if (ask->pitch.starts == 0) return qym_not_above_zero(QymSizeName::Starts, "helical");
        if (ask->pitch.starts > QYM_MAX_STARTS) {
            QymReasonFacts facts = qym_facts();
            facts.too_many_starts.starts = ask->pitch.starts;
            facts.too_many_starts.limit = QYM_MAX_STARTS;
            return qym_refuse_with(QymReason::TooManyStarts, facts, "helical", "more starts than a helix takes");
        }
        if (ask->pitch.hand != QymHand::Right && ask->pitch.hand != QymHand::Left)
            return qym_fault("helical", "the hand is no known code");
        if (ask->kind != QymHelixKind::Groove && ask->kind != QymHelixKind::Rib)
            return qym_fault("helical", "the kind is no known code");
        const bool rib = ask->kind == QymHelixKind::Rib;
        const uint32_t ns = ask->pitch.starts;
        gp_Ax1 axis;
        if (!qym_ax1(ask->axis, axis)) return qym_fault("helical", "the axis has no direction");

        const QymShape own = qym_own_copy(*cx, *ask->source);
        const QymShape* base = &own;
        const gp_Pnt o = axis.Location();
        const gp_Dir d = axis.Direction();
        const gp_Dir refx = std::abs(d.Dot(gp_Dir(1, 0, 0))) > 0.9 ? gp_Dir(0, 1, 0) : gp_Dir(1, 0, 0);
        const gp_Dir xu(gp_Vec(refx) - gp_Vec(d) * gp_Vec(refx).Dot(gp_Vec(d)));

        // THE PROFILE through the one reader of a wire, on the plane of the axis: X along it, Y outward
        QymBuiltWire built;
        const gp_Ax3 plane(o, gp_Dir(gp_Vec(d).Crossed(gp_Vec(xu))), d);
        const QymStatus read = qym_wire_build(*cx, plane, ask->profile, QymFaceRole::ThreadGroove, 0, built);
        if (!qym_is_ok(read)) return read;
        LaidProfile prof = lay_profile(built.outer, o, d, xu);
        if (prof.points.size() < 3) return helix_not_built(QymHelixStage::Profile, "fewer than three points came out");
        double py0 = prof.points[0].at.Y();
        double py1 = py0;
        double px0 = prof.points[0].at.X();
        double px1 = px0;
        for (const ProfilePoint& p : prof.points) {
            py0 = std::min(py0, p.at.Y());
            py1 = std::max(py1, p.at.Y());
            px0 = std::min(px0, p.at.X());
            px1 = std::max(px1, p.at.X());
        }
        // AN AUGER'S FLIGHT MUST NOT STICK OUT PAST THE END FACE. The flight's profile is symmetric about the start
        // point, so half its thickness protruded past the shaft's face (measured: +2.56 mm at a thickness of 5). The
        // profile is shifted so the flight begins exactly at the end face, and the sweep shortened by that thickness:
        // the length asked stays the length of the flight rather than of the axis of its middle.
        const double width = px1 - px0;
        if (rib && width > 1e-9 && width < length * 0.9) {
            for (ProfilePoint& p : prof.points) p.at.SetX(p.at.X() - px0);
            length -= width;
        }
        for (const ProfilePoint& p : prof.points)
            if (radius + p.at.Y() <= floor)
                return qym_refuse(QymReason::HelixProfilePastAxis, "helical", "the profile is deeper than the radius");

        double li = ask->run.lead_in > floor ? ask->run.lead_in : 0.0;
        double lo = ask->run.lead_out > floor ? ask->run.lead_out : 0.0;
        if (li + lo > QYM_RUNOUT_SHARE * length) {
            const double sc = QYM_RUNOUT_SHARE * length / (li + lo);
            li *= sc;
            lo *= sc;
        }

        // WHICH SIDE THE GROOVE POINTS comes from the profile, not from the kind: the kind tells a thread from an
        // auger. Taking one for the other narrowed a nut's bore instead of opening it (7.7 mm^3 of interference against
        // 5.3).
        const bool inner = py1 > -py0;
        const double depth_prof = inner ? py1 : -py0;
        const double r_probe = inner ? radius + py1 * 0.5 : radius + py0 * 0.5;
        // THE WHOLE PROFILE MOVES IN when the clearance does not fit into the groove's width, which the pitch caps. The
        // flanks go in on a shaft and out in a hole, where a nut rubs. Measured on an M10x1.5 pair: a ring taking the
        // crest down went from 10.2 mm^3 of interference to 5.3; moving the whole groove took it to nothing. The land
        // between the grooves is turned down by the same amount below (a hole bored up), so the whole fit is taken off
        // the diameter: kept at the stock, the cutter's top (0.15 pitch over it) fell inside the shaft by relief - 0.15
        // pitch and left a closed skin over the thread, 0.106 mm on an M6 x 1 with a fit of 0.2. Reported behaviour: a
        // thread with a fit left a thin wall around it on the shaft.
        if (ask->crest_relief > floor) {
            radius = inner ? radius + ask->crest_relief : radius - ask->crest_relief;
            if (!(radius > floor)) return qym_not_above_zero(QymSizeName::SurfaceRadius, "helical/crest");
        }
        Helix hx{o, d, gp_Ax3(o, d, xu), radius, ask->pitch.hand == QymHand::Left ? -1.0 : 1.0, lead / (2.0 * M_PI)};

        // EACH END is OPEN (the thread comes out at a face) or RUNS INTO the body, asked of the part itself. The end
        // face is looked for only nearby - within the profile's depth twice and a quarter turn, which also covers a
        // chamfer at the rim: searching three turns made "the part ends somewhere" pass for an open end, and on a blind
        // end the turn was extended past it, removing 27 % too much. The search steps by a sixteenth of that reach.
        BRepClass3d_SolidClassifier cls(base->shape);
        const auto material_at = [&](double z) {
            const gp_Vec rad = gp_Vec(hx.axes.XDirection()) * r_probe;
            cls.Perform(o.Translated(rad + gp_Vec(d) * z), 1.0e-6);
            return cls.State() == TopAbs_IN;
        };
        const double look = 2.0 * depth_prof + 0.25 * lead;
        const auto exit_distance = [&](double from, double sign) {
            const int steps = 16;
            for (int i = 1; i <= steps; ++i) {
                const double dz = look * i / steps;
                if (!material_at(from + sign * dz)) return dz;
            }
            return -1.0;  // never came out: the thread runs into the body
        };
        // The overrun only makes sense for a cut: on an auger a flight begun before the shaft hangs in the air.
        const double out_start = rib ? -1.0 : exit_distance(0.0, -1.0);
        const double out_end = rib ? -1.0 : exit_distance(length, 1.0);
        const bool start_open = out_start >= 0.0;
        const bool end_open = out_end >= 0.0;
        // THE OVERRUN BELONGS TO EVERY OPEN END, run-out asked or not. A lathe tool does not float out of the cut: it
        // leaves past the end face, so the turn is carried into the air (its end cap with it) and a run-out asked at an
        // open end means a chamfer, cut below. Reported behaviour: with the overrun switched off by a run-out, the
        // groove melted away at the face, broke off at a wall, and the cone over it erased the thread over the run-out.
        const double ext = start_open ? out_start + lead : 0.0;
        const double ext_end = end_open ? out_end + lead : 0.0;
        // THREAD RELIEF GROOVE at an end inside the body: a circular groove one profile depth deep and as wide as the
        // run-out, the turn ending inside it. Reported behaviour: a printed pair tightened home tore out the incomplete
        // turns of the mating part when the turn merely faded.
        const bool relief_start = !start_open && li > 1e-9;
        const bool relief_end = !end_open && lo > 1e-9;
        // The turn is built straight through the relief zone and the relief then cuts it away, which makes the entry
        // smooth; breaking it off at the relief's edge left a shoulder wall on the crest (reported behaviour). It runs
        // to `length - half the profile's width`, so its material ends exactly at the length mark and the relief eats
        // its tail ("about half a turn of stock after the relief" was reported otherwise).
        const double half_prof = 0.5 * (px1 - px0);
        const double sweep_a = relief_start ? half_prof : 0.0;
        const double sweep_b = relief_end ? std::max(length - half_prof, 0.0) : length;
        HelixSpan span;
        // NO FADING INSIDE THE MATERIAL: the depth tapers only outside the body, where nothing is cut; a turn growing
        // shallower inside ends in a wall nothing mates with.
        span.depth = [=](double z) {
            double sc = 1.0;
            if (ext > 1e-9 && z < sweep_a)
                sc = std::min(sc, QYM_RUNOUT_FLOOR + (1.0 - QYM_RUNOUT_FLOOR) * (1.0 + (z - sweep_a) / ext));
            if (ext_end > 1e-9 && z > sweep_b)
                sc = std::min(sc, QYM_RUNOUT_FLOOR + (1.0 - QYM_RUNOUT_FLOOR) * (1.0 - (z - sweep_b) / ext_end));
            return std::min(1.0, std::max(sc, QYM_RUNOUT_FLOOR));
        };
        // A long thread is cut into stretches BY ANGLE: neighbouring faces of one shell, no boolean, no seams.
        span.bounds.push_back((sweep_a - ext) / hx.asc);
        const auto push_span = [&](double za, double zb, double turns_per) {
            int n = static_cast<int>(std::ceil(((zb - za) / lead) / turns_per));
            if (n < 1) n = 1;
            for (int i = 1; i <= n; ++i) span.bounds.push_back((za + (zb - za) * i / n) / hx.asc);
        };
        const double z_in = (!relief_start && li > 1e-9) ? std::min(li, sweep_b) : sweep_a;
        const double z_out = (!relief_end && lo > 1e-9) ? std::max(length - lo, z_in) : sweep_b;
        if (ext > 1e-9) push_span(sweep_a - ext, sweep_a, QYM_TURNS_FINE);
        if (z_in > sweep_a + 1e-9) push_span(sweep_a, z_in, QYM_TURNS_FINE);
        if (z_out > z_in + 1e-9) push_span(z_in, z_out, QYM_TURNS_MIDDLE);
        if (sweep_b > z_out + 1e-9) push_span(z_out, sweep_b, QYM_TURNS_FINE);
        if (ext_end > 1e-9) push_span(sweep_b, sweep_b + ext_end, QYM_TURNS_FINE);
        if (span.bounds.size() < 2) return qym_refuse(QymReason::HelixTooShort, "helical", "shorter than one span");

        LabelledTool first;
        const QymStatus grooved = groove_of(hx, prof, span, first);
        if (!qym_is_ok(grooved)) return grooved;
        // multiple starts: copies every 360 deg / starts, each face labelled after its edge and its own start
        std::vector<LabelledTool> tools{first};
        for (uint32_t k = 1; k < ns; ++k) {
            gp_Trsf turn;
            turn.SetRotation(gp_Ax1(o, d), 2.0 * M_PI * k / ns);
            BRepBuilderAPI_Transform xf(first.shape, turn, true);
            LabelledTool copy;
            copy.shape = xf.Shape();
            for (QymLabels::Iterator it(first.faces); it.More(); it.Next()) {
                const TopoDS_Shape img = xf.ModifiedShape(it.Key());
                if (img.IsNull() || copy.faces.IsBound(img)) continue;
                QymLabel label = it.Value();
                label.piece = k;
                copy.faces.Bind(img, label);
            }
            tools.push_back(copy);
        }

        // LEAD-IN AND RELIEF, cut as separate operations after the groove: they intersect it, and a boolean of
        // intersecting tools fell apart - with the axis pointing down the cut removed nothing (0 instead of 12.4 cm^3)
        // though the tool was valid.
        std::vector<LabelledTool> reliefs;
        const double r_root = inner ? radius + depth_prof : radius - depth_prof;
        // THE REST OF THE FIT OFF THE DIAMETER: the shaft turned down (the hole bored up) by the radial relief over the
        // length of the thread, carried past an open end as the turn is; a blind end keeps its shoulder. It is cut
        // after the groove: cut from the stock first, the groove cut downwards from the top of a cylinder of 20 across
        // removed nothing (75 mm^3 taken, the turned ring alone, against 650)
        LabelledTool lathe;
        if (!rib && ask->crest_relief > floor) {
            const double from = start_open ? -out_start - lead : 0.0;
            const double to = end_open ? length + out_end + lead : length;
            const gp_Ax2 tax(o.Translated(gp_Vec(d) * from), d);
            // A THOUSANDTH PAST the radius the profile is laid at: turned to it exactly, the crest cylinder stood on
            // the edge of the cutter and one slab of 24 of an M10 x 1.5 bolt at a fit of 0.2 shared no metal with it
            const double r_turn = inner ? ask->radius + ask->crest_relief + QYM_LATHE_PAST
                                        : ask->radius - ask->crest_relief - QYM_LATHE_PAST;
            const TopoDS_Shape turned = ring_tool(*cx, tax, r_turn, ask->radius * 2.0 + 1.0, to - from, inner);
            // a fit asked is never dropped in silence: a thread built without it would bind its mate
            if (turned.IsNull())
                return helix_not_built(QymHelixStage::Pipe, "the diameter was not turned down for the fit");
            lathe = LabelledTool{turned, relief_labels(turned, QymReliefKind::Turned, QymHelixEnd::Start, r_turn)};
        }
        if (!rib && r_root > floor) {
            for (int end = 0; end < 2; ++end) {
                const double run = end == 0 ? li : lo;
                const bool relief_here = end == 0 ? relief_start : relief_end;
                if (run <= 1e-9 || !relief_here) continue;
                const QymHelixEnd which = end == 0 ? QymHelixEnd::Start : QymHelixEnd::End;
                const gp_Ax2 rax(o.Translated(gp_Vec(d) * (end == 0 ? 0.0 : length - run)), d);
                // A LITTLE DEEPER than the root: a relief cylinder coinciding with the root surface gives a solid the
                // check calls valid but the tessellator tears apart (the mesh volume came out larger than the stock).
                const double eps_r = std::max(0.02 * depth_prof, 1.0e-3);
                const double r_rel = inner ? r_root + eps_r : r_root - eps_r;
                const TopoDS_Shape ring = ring_tool(*cx, rax, r_rel, radius * 2.0 + 1.0, run, inner);
                if (ring.IsNull()) continue;
                reliefs.push_back(LabelledTool{ring, relief_labels(ring, QymReliefKind::Ring, which, r_rel)});
            }
            // the lead-in cone on every OPEN end with a run-out: a through nut needs it on both sides; inside the body
            // a cone would be a recess, not a lead-in
            for (int end = 0; end < 2; ++end) {
                const double run = end == 0 ? li : lo;
                const bool open_here = end == 0 ? start_open : end_open;
                if (run <= 1e-9 || !open_here) continue;
                const QymHelixEnd which = end == 0 ? QymHelixEnd::Start : QymHelixEnd::End;
                const gp_Pnt p0 = o.Translated(gp_Vec(d) * (end == 0 ? 0.0 : length));
                const gp_Ax2 ax2(p0, gp_Dir(gp_Vec(d) * (end == 0 ? 1.0 : -1.0)));
                // the root diameter right at the end face, the outer one a lead-in length along
                const TopoDS_Shape cone = BRepPrimAPI_MakeCone(ax2, r_root, radius, run).Shape();
                if (inner) {
                    reliefs.push_back(LabelledTool{cone, relief_labels(cone, QymReliefKind::LeadIn, which, r_root)});
                    continue;
                }
                const double rbig = std::max(radius, r_root) * 2.0 + 1.0;
                const TopoDS_Shape cyl = BRepPrimAPI_MakeCylinder(ax2, rbig, run).Shape();
                BRepAlgoAPI_Cut ring;
                if (!qym_boolean(ring, *cx, cyl, cone, QymGaps::Kept)) continue;
                reliefs.push_back(
                    LabelledTool{ring.Shape(), relief_labels(ring.Shape(), QymReliefKind::LeadIn, which, r_root)});
            }
        }

        // the turned ring of a shaft cut last, after the lead-in cones and the relief rings: cut before the cone of a
        // lead-in at an open end, it left no sound solid (an M16 x 2 at a fit of 0.2 with a lead-in of 1.5,
        // BrokenSolid). The bore of a nut opened up first: cut last, after the lead-in cones of an M20 x 2.5 nut, it
        // left nothing (EmptyResult)
        // where the turned ring stands among the reliefs: its cut is the fit, never dropped in silence
        size_t lathe_at = reliefs.size() + 1;
        if (!lathe.shape.IsNull()) {
            if (inner) {
                reliefs.insert(reliefs.begin(), lathe);
                lathe_at = 0;
            } else {
                reliefs.push_back(lathe);
                lathe_at = reliefs.size() - 1;
            }
        }

        // THE BODY: the base gives all its labels, every tool those its recipe made; the pieces of the crests between
        // turns recorded as pieces of the face they were cut from
        QymShapeList args;
        QymShapeList tool_list;
        args.Append(base->shape);
        std::vector<QymShape> named(tools.size());
        QymResultSpec spec;
        spec.operands.push_back(QymOperand{base, QymCarry::Everything, "helical"});
        // THE CREST IS ONE FACE: the groove cuts the round face of the shaft at its seam on every turn, and the pieces
        // of the crest stood side by side on one cylinder (5 pairs on a shaft of R8 grooved 8 long at a lead of 1.6);
        // merged, the pieces laid on one surface first (`naming_surfaces.cpp`). They are merged by the last cut, after
        // the reliefs: merged before them, a relief ring at the far end of a second thread in one bore came out inside
        // out, 11 820 mm^3 taken instead of 6 736 (Filter-v2, a bore of 34 threaded from both ends).
        spec.unify = reliefs.empty() ? QymUnify::Merge : QymUnify::Keep;
        for (size_t k = 0; k < tools.size(); ++k) {
            tool_list.Append(tools[k].shape);
            named[k].shape = tools[k].shape;
            named[k].faces = tools[k].faces;
            spec.operands.push_back(QymOperand{&named[k], QymCarry::RecipeOnly, "helical/tool"});
        }
        std::unique_ptr<QymShape> q;
        if (rib) {
            BRepAlgoAPI_Fuse algo;
            if (!qym_boolean_many(algo, *cx, args, tool_list, QymGaps::Kept))
                return helix_not_built(QymHelixStage::Pipe, "the helical ribs did not unite with the body");
            QymBuilderHistory history(algo);
            q = qym_result(history, algo.Shape(), spec);
        } else {
            BRepAlgoAPI_Cut algo;
            if (!qym_boolean_many(algo, *cx, args, tool_list, QymGaps::Kept))
                return helix_not_built(QymHelixStage::Pipe, "the helical grooves did not cut out of the body");
            QymBuilderHistory history(algo);
            q = qym_result(history, algo.Shape(), spec);
        }
        if (!q) return helix_not_built(QymHelixStage::Pipe, "the boolean of the helix returned nothing");
        // the crest is merged by the last relief cut; a last relief skipped (it cut nothing, or every relief did) or
        // whose result came back empty leaves the pieces of the crest unmerged, and they are merged here
        bool merged = reliefs.empty();
        for (size_t k = 0; k < reliefs.size(); ++k) {
            const LabelledTool& r = reliefs[k];
            const bool last = k + 1 == reliefs.size();
            BRepAlgoAPI_Cut cut;
            // a relief that does not cut, or cuts the whole body away, leaves the thread as it is: the groove is the
            // work, the relief its finish; the turned ring is the fit asked, and a fit is never dropped in silence
            const bool cut_done = qym_boolean(cut, *cx, q->shape, r.shape, QymGaps::Kept);
            if (!cut_done || qym_kind_of(cut.Shape()) == QymBodyKind::Empty) {
                if (k == lathe_at)
                    return helix_not_built(QymHelixStage::Pipe, "the diameter turned down for the fit left nothing");
                continue;
            }
            QymShape relief;
            relief.shape = r.shape;
            relief.faces = r.faces;
            const QymShape& before = *q;
            QymBuilderHistory history(cut);
            QymResultSpec cut_spec;
            cut_spec.operands.push_back(QymOperand{&before, QymCarry::Everything, "helical"});
            cut_spec.operands.push_back(QymOperand{&relief, QymCarry::RecipeOnly, "helical/relief"});
            cut_spec.unify = last ? QymUnify::Merge : QymUnify::Keep;
            // THE PIECE RECORDS SURVIVE THE RELIEF CUT: they are read after the whole operation, and a cut starting
            // from a clean slate lost the ancestry of the pieces earned by the threading
            cut_spec.recipe = [&](QymShape& n, QymCounters&) {
                for (TopExp_Explorer ex(before.shape, TopAbs_FACE); ex.More(); ex.Next()) {
                    const TopoDS_Shape& f = ex.Current();
                    if (!before.split_of.IsBound(f)) continue;
                    const QymLabel of = before.split_of.Find(f);
                    const uint32_t ix = before.split_index.IsBound(f) ? before.split_index.Find(f) : 1;
                    const QymShapeList& mod = cut.Modified(f);
                    if (mod.IsEmpty()) {
                        if (!n.split_of.IsBound(f) && n.faces.IsBound(f)) {
                            n.split_of.Bind(f, of);
                            n.split_index.Bind(f, ix);
                        }
                        continue;
                    }
                    for (QymShapeList::Iterator it(mod); it.More(); it.Next()) {
                        if (n.split_of.IsBound(it.Value())) continue;
                        n.split_of.Bind(it.Value(), of);
                        n.split_index.Bind(it.Value(), ix);
                    }
                }
            };
            std::unique_ptr<QymShape> next = qym_result(history, cut.Shape(), cut_spec);
            merged = merged || (last && next != nullptr);
            if (next) q = std::move(next);
        }
        if (!merged) {
            qym_unify(*q);
            qym_forget_memos(*q);
        }
        return qym_hand_out(std::move(q), out, "helical/result");
    });
}
