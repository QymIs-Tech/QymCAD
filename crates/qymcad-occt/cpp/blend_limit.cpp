// THE LIMITING CASE OF A BLEND, BUILT EXACTLY: `qym_build_blend_limit`. A chamfer or a fillet whose size eats a face
// whole - a leg as high as the side it lies on, a radius as high as the step it rounds - is refused by the kernel at
// its size: the blend surface lands exactly on the far edge of the face and the algorithm meets the degenerate strip it
// would leave. Built a hair smaller with the strip taken out, the result is off the drawing by the step (measured: 7e-6
// to 1.2e-2 mm^3 on blocks of 4e3 to 1.2e4 mm^3).
//
// Where every edge is a straight line between two planar faces meeting convexly, the blend is a prism: its section,
// across the edge, is the corner the blend takes off - a triangle for a chamfer, the corner less a circle for a fillet -
// and it runs the length of the edge. That prism, carried past both ends, is cut from the body: one boolean, exact to
// the drawing, the eaten face gone with no strip. Past the ends of an edge whose end faces bound the body the prism
// meets nothing; where it would (an edge ending against a wall), a face of the prism other than the blend's is left in
// the body, and the construction refuses: what bounds the material it took off is then not the blend alone.
//
// Bevels asked mitred are this construction at the size asked: where edges asked meet at a vertex, their prisms carried
// past it cut one another along the mitre lines, and no patch fills the corner.

#include "common.hpp"

#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepBuilderAPI_MakeEdge.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBuilderAPI_MakeWire.hxx>
#include <BRepClass_FaceClassifier.hxx>
#include <BRepPrimAPI_MakePrism.hxx>
#include <BRepTools.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <ChFi3d.hxx>
#include <GC_MakeArcOfCircle.hxx>
#include <ShapeUpgrade_UnifySameDomain.hxx>
#include <TopExp.hxx>
#include <TopoDS_Shape.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedDataMap.hxx>
#include <NCollection_IndexedMap.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>

#include <algorithm>
#include <cmath>
#include <limits>
#include <utility>
#include <vector>
#include <NCollection_List.hxx>
#include <NCollection_Map.hxx>
#include "collections.hpp"

namespace {

/// The probe a little way off the middle of an edge that tells which side of it a face lies on: a thousandth of a
/// millimetre, or a thousandth of the edge when that is shorter.
constexpr double PROBE_OFF_EDGE = 1e-3;
/// How near a probe must stand to a face to count as on it, beside the edge.
constexpr double PROBE_ON_FACE = 1e-7;
/// Two faces meet convexly when going into either goes into the body beside the other by more than this cosine.
constexpr double CONVEX_COSINE = 1e-9;
/// An edge shorter than this has no direction to run a prism along.
constexpr double SHORTEST_EDGE = 1e-6;

/// The blend a limiting construction builds: a fillet of `radius`, or a chamfer of legs `first` on the reference face
/// and `second` on the other - asked by a leg and an angle, the second leg is the one each edge's faces make of it.
enum class LimitForm { Fillet, Chamfer };

/// AN EDGE AND ITS TWO FACES AS THE BLEND SEES THEM: where it runs, and the directions across it - into each face, and
/// out of each face.
struct Corner {
    gp_Pnt start;
    gp_Dir along;
    double length;
    gp_Vec into_first;
    gp_Vec into_second;
    gp_Vec out_first;
    gp_Vec out_second;
    TopoDS_Face first;
    TopoDS_Face second;
};

/// WHETHER THE BLEND LANDS ON ITS FACES: the point `reach` off the edge, across it into `face`, at its start, its middle
/// and its end, is on the face - inside it or on its boundary. A size past the face is no limiting case but a blend
/// rolling over the edge of the next one, which the kernel refuses and this construction does not build either
/// (measured: a chamfer of 10.5 on a side 10 high came in green, the bottom of the block cut).
bool lands_on(const Corner& c, const TopoDS_Face& face, const gp_Vec& reach, double same_point) {
    for (double t : {0.0, 0.5, 1.0}) {
        const gp_Pnt at = c.start.Translated(gp_Vec(c.along) * (c.length * t)).Translated(reach);
        BRepClass_FaceClassifier cls(face, at, same_point);
        if (cls.State() == TopAbs_OUT) return false;
    }
    return true;
}

/// The outward normal of a planar face; false where the face is not a plane.
bool plane_out(const TopoDS_Face& f, gp_Vec& out) {
    BRepAdaptor_Surface s(f, false);
    if (s.GetType() != GeomAbs_Plane) return false;
    gp_Dir n = s.Plane().Axis().Direction();
    if (f.Orientation() == TopAbs_REVERSED) n.Reverse();
    out = gp_Vec(n);
    return true;
}

/// The direction across the edge, lying in `face`, that goes into the face: of the two, the one whose point a little
/// way off the middle of the edge the face holds.
bool into_face(const TopoDS_Face& face, const gp_Vec& out, const Corner& c, const gp_Pnt& middle, gp_Vec& into) {
    gp_Vec across = out.Crossed(gp_Vec(c.along));
    if (across.Magnitude() < gp::Resolution()) return false;
    across.Normalize();
    const double reach = std::min(PROBE_OFF_EDGE, c.length * PROBE_OFF_EDGE);
    for (double sign : {1.0, -1.0}) {
        BRepClass_FaceClassifier cls(face, middle.Translated(across * (sign * reach)), PROBE_ON_FACE);
        if (cls.State() == TopAbs_IN) {
            into = across * sign;
            return true;
        }
    }
    return false;
}

/// The corner of `edge`, the first face chosen as the asymmetric chamfer chooses its reference - the one of the two the
/// side asked names (`qym_reference_pair`), the face in `reference` where it is one of them - or false where the edge
/// is not a straight line between two planar faces meeting convexly.
bool corner_of(const TopoDS_Edge& edge, const QymShapeAncestors& faces_of,
               QymReferenceFaceTag side, const std::vector<TopoDS_Face>& reference, Corner& c) {
    BRepAdaptor_Curve curve(edge);
    if (curve.GetType() != GeomAbs_Line || !faces_of.Contains(edge)) return false;
    const QymShapeList& faces = faces_of.FindFromKey(edge);
    if (faces.Extent() != 2) return false;
    const QymLegFaces legs = qym_reference_pair(faces, side);
    c.first = legs.first;
    c.second = legs.second;
    for (const TopoDS_Face& face : reference)
        if (c.second.IsSame(face)) std::swap(c.first, c.second);
    const gp_Pnt a = curve.Value(curve.FirstParameter());
    const gp_Pnt b = curve.Value(curve.LastParameter());
    c.length = a.Distance(b);
    if (c.length < SHORTEST_EDGE) return false;
    c.start = a;
    c.along = gp_Dir(gp_Vec(a, b));
    if (!plane_out(c.first, c.out_first) || !plane_out(c.second, c.out_second)) return false;
    const gp_Pnt middle = a.Translated(gp_Vec(a, b) * 0.5);
    if (!into_face(c.first, c.out_first, c, middle, c.into_first)) return false;
    if (!into_face(c.second, c.out_second, c, middle, c.into_second)) return false;
    // convex: going into either face goes into the body beside the other
    return c.into_first.Dot(c.out_second) < -CONVEX_COSINE && c.into_second.Dot(c.out_first) < -CONVEX_COSINE;
}

/// Where a rounding of `radius` on the corner `c` touches each face, off the edge: the circle touches a face where it
/// lies `radius` from the other, `radius / tan(angle / 2)` from the edge.
double touch_of(const Corner& c, double radius) {
    return radius / std::tan(c.into_first.Angle(c.into_second) / 2.0);
}

/// How far a face runs across an edge of it.
enum class Across {
    /// Every side of the outer boundary of the face is straight: `width` holds.
    Measured,
    /// A side of its outer boundary is curved, and the width is not measured: the kernel tells.
    Unmeasured,
};

/// The width of `face` across the corner `c`, from the edge along `into`, and the side that bounds it.
struct FaceWidth {
    Across across;
    double width;
    TopoDS_Edge facing;
};

/// The sine below which a side runs along the measure and is not crossed by it: `tol::DIRECTION`.
constexpr double ALONG_SINE = 1e-12;

/// THE WIDTH OF A FACE ACROSS AN EDGE OF IT: from the start, the middle and the end of the edge, as a blend landing on
/// the face is looked at (`lands_on`), the distance along `into` to the nearest side of its outer boundary where the
/// measure leaves the face; the sides meeting the edge at its ends run across and are passed over, and a side met
/// where the face goes on past it (the corner of a step the ray from an end of the edge grazes) is no bound. Holes
/// are left to the kernel.
FaceWidth width_across(const Corner& c, const TopoDS_Edge& edge, const TopoDS_Face& face, const gp_Vec& into,
                       double tol) {
    FaceWidth out{Across::Measured, std::numeric_limits<double>::infinity(), TopoDS_Edge()};
    gp_Vec normal;
    if (!plane_out(face, normal)) return FaceWidth{Across::Unmeasured, 0.0, TopoDS_Edge()};
    const gp_Vec u = into.Normalized();
    const TopoDS_Wire outer = BRepTools::OuterWire(face);
    for (TopExp_Explorer ex(outer, TopAbs_EDGE); ex.More(); ex.Next()) {
        const TopoDS_Edge side = TopoDS::Edge(ex.Current());
        if (side.IsSame(edge)) continue;
        TopoDS_Vertex shared;
        if (TopExp::CommonVertex(side, edge, shared)) continue;
        BRepAdaptor_Curve curve(side);
        if (curve.GetType() != GeomAbs_Line) return FaceWidth{Across::Unmeasured, 0.0, TopoDS_Edge()};
        const gp_Pnt a = curve.Value(curve.FirstParameter());
        const gp_Vec v(a, curve.Value(curve.LastParameter()));
        const double det = u.Crossed(v).Dot(normal);
        if (std::abs(det) <= ALONG_SINE * v.Magnitude()) continue;
        const double slack = tol / v.Magnitude();
        for (double t : {0.0, 0.5, 1.0}) {
            const gp_Pnt p = c.start.Translated(gp_Vec(c.along) * (c.length * t));
            const gp_Vec w(p, a);
            const double d = w.Crossed(v).Dot(normal) / det;
            const double at = w.Crossed(u).Dot(normal) / det;
            if (!(d > tol && at > -slack && at < 1.0 + slack && d < out.width)) continue;
            BRepClass_FaceClassifier past(face, p.Translated(u * (d + PROBE_OFF_EDGE)), PROBE_ON_FACE);
            if (past.State() != TopAbs_OUT) continue;
            out.width = d;
            out.facing = side;
        }
    }
    if (out.facing.IsNull()) return FaceWidth{Across::Unmeasured, 0.0, TopoDS_Edge()};
    return out;
}

/// THE SECTION OF THE PRISM A BLEND TAKES OFF: laid out from `on_first` on the first face to `on_second` on the second -
/// straight for a chamfer, an arc of `radius` about `centre` for a fillet - and closed outside the body.
struct Section {
    gp_Vec on_first;
    gp_Vec on_second;
    LimitForm form;
    gp_Vec centre;
    double radius;
};

/// The prism of `sec` along the corner `c`, carried `past` beyond both ends; the face the blend side of the section
/// sweeps is given back in `surface`. Null where it was not built.
TopoDS_Shape prism_of(const Corner& c, const Section& sec, double past, TopoDS_Face& surface) {
    const gp_Pnt origin = c.start.Translated(gp_Vec(c.along) * -past);
    const auto at = [&](const gp_Vec& v) { return origin.Translated(v); };
    const double out = 2.0 * (sec.on_first.Magnitude() + sec.on_second.Magnitude()) + 1.0;
    const gp_Vec p1 = sec.on_first;
    const gp_Vec p2 = sec.on_first + c.out_first * out;
    const gp_Vec p3 = (c.out_first + c.out_second) * out;
    const gp_Vec p4 = sec.on_second + c.out_second * out;
    const gp_Vec p5 = sec.on_second;
    BRepBuilderAPI_MakeWire wire;
    wire.Add(BRepBuilderAPI_MakeEdge(at(p1), at(p2)).Edge());
    wire.Add(BRepBuilderAPI_MakeEdge(at(p2), at(p3)).Edge());
    wire.Add(BRepBuilderAPI_MakeEdge(at(p3), at(p4)).Edge());
    wire.Add(BRepBuilderAPI_MakeEdge(at(p4), at(p5)).Edge());
    TopoDS_Edge side;
    if (sec.form == LimitForm::Fillet) {
        const gp_Vec toward = (gp_Vec(0, 0, 0) - sec.centre).Normalized();
        const gp_Vec middle = sec.centre + toward * sec.radius;
        GC_MakeArcOfCircle arc(at(p5), at(middle), at(p1));
        if (!arc.IsDone()) return TopoDS_Shape();
        side = BRepBuilderAPI_MakeEdge(arc.Value()).Edge();
    } else {
        side = BRepBuilderAPI_MakeEdge(at(p5), at(p1)).Edge();
    }
    wire.Add(side);
    if (!wire.IsDone()) return TopoDS_Shape();
    // the wire joins the edges at shared vertices and may hold a copy of the one added: the prism sweeps the copy
    side = wire.Edge();
    BRepBuilderAPI_MakeFace face(wire.Wire(), true);
    if (!face.IsDone()) return TopoDS_Shape();
    BRepPrimAPI_MakePrism prism(face.Face(), gp_Vec(c.along) * (c.length + 2.0 * past));
    if (!prism.IsDone()) return TopoDS_Shape();
    const QymShapeList& swept = prism.Generated(side);
    if (swept.Extent() != 1) return TopoDS_Shape();
    surface = TopoDS::Face(swept.First());
    return prism.Shape();
}

/// The refusal of a limiting construction that does not apply to these edges.
QymStatus not_built(const char* what) {
    QymReasonFacts facts = qym_facts();
    facts.blend_not_built.scope = QymEdgeScope::TheseEdges;
    facts.blend_not_built.came = QymBlendCame::NotBuilt;
    return qym_refuse_with(QymReason::BlendNotBuilt, facts, "blend/limit", what);
}

/// How an edge joins its faces: two faces tangent along it, two faces at an angle, or not two faces.
enum class Joint { Smooth, Sharp, Other };

/// How `edge` joins its faces, by the kernel's own test of tangent faces.
Joint joint_of(const TopoDS_Shape& edge, const QymShapeAncestors& faces_of) {
    const TopoDS_Edge& e = TopoDS::Edge(edge);
    if (BRep_Tool::Degenerated(e) || !faces_of.Contains(e)) return Joint::Other;
    const QymShapeList& faces = faces_of.FindFromKey(e);
    if (faces.Extent() != 2) return Joint::Other;
    return ChFi3d::IsTangentFaces(e, TopoDS::Face(faces.First()), TopoDS::Face(faces.Last())) ? Joint::Smooth
                                                                                               : Joint::Sharp;
}

/// Whether a tangent edge runs on from `edge` at one of its ends, as the kernel's walk of a tangent chain finds one: at
/// the vertex a sharp edge beside it, and every other edge there a smooth joint.
bool runs_on(const TopoDS_Edge& edge, const QymShapeAncestors& faces_of, const QymShapeAncestors& edges_at) {
    TopoDS_Vertex first;
    TopoDS_Vertex last;
    TopExp::Vertices(edge, first, last);
    for (const TopoDS_Vertex& v : {first, last}) {
        if (v.IsNull() || !edges_at.Contains(v)) continue;
        const QymShapeList& at = edges_at.FindFromKey(v);
        for (const TopoDS_Shape& next : at) {
            if (next.IsSame(edge) || joint_of(next, faces_of) != Joint::Sharp) continue;
            bool rest_smooth = true;
            for (const TopoDS_Shape& other : at)
                if (!other.IsSame(edge) && !other.IsSame(next) && joint_of(other, faces_of) != Joint::Smooth)
                    rest_smooth = false;
            if (rest_smooth) return true;
        }
    }
    return false;
}

/// An edge asked: the edge and its place in the ask.
struct LimitEdge {
    TopoDS_Edge edge;
    uint32_t place;
};

/// The prism of every edge asked and the blend surface each sweeps, labelled `Blend` after the edge's name.
struct Prisms {
    QymShapeList tools;
    QymShapeList sides;
    TopoDS_Compound all;
    std::vector<TopoDS_Face> surfaces;
    std::vector<QymLabel> labels;
};

/// A blend laid on its edge: the corner and the section, kept to tell whether two blends cross on a face they share.
struct Laid {
    Corner corner;
    Section section;
    TopoDS_Edge edge;
};

/// Whether the strip `b` takes off `face` holds `p`: within the length of its edge, from the edge of `b` itself to
/// short of the line where `b` touches the face by more than `tol`. A point on the edge of `b` is held: a wall 2
/// thick, both edges of its top rounded R2, laid each blend's line of touch on the other's edge, and the cut landed a
/// ridge of 369.13 mm^3 no rounding draws; bevelled 2, a roof of 340 mm^3.
bool strip_holds(const Laid& b, const TopoDS_Face& face, const gp_Pnt& p, double tol) {
    const gp_Vec from(b.corner.start, p);
    const double s = from.Dot(gp_Vec(b.corner.along));
    if (s <= tol || s >= b.corner.length - tol) return false;
    const auto inside = [&](const TopoDS_Face& f, const gp_Vec& on) {
        if (!f.IsSame(face)) return false;
        const double d = from.Dot(on.Normalized());
        return d > -tol && d < on.Magnitude() - tol;
    };
    return inside(b.corner.first, b.section.on_first) || inside(b.corner.second, b.section.on_second);
}

/// WHETHER BLEND `a` CROSSES INTO THE STRIP OF `b` on a face they share: where `a` touches the face, at the middle of
/// its edge, stands inside the strip `b` takes off. Meeting only along that line is the limiting case and builds (a
/// cube of 4, its upright edges R2: a cylinder); past it each takes what the other leaves and the cut lands a body no
/// blend draws (R2.5: 42.7 mm^3 of mesh, six faces, four rounds meeting in cusps). The middle of the edge alone is
/// looked at: two strips of unequal length may cross past it unseen.
bool crosses(const Laid& a, const Laid& b, double tol) {
    const gp_Pnt middle = a.corner.start.Translated(gp_Vec(a.corner.along) * (0.5 * a.corner.length));
    return strip_holds(b, a.corner.first, middle.Translated(a.section.on_first), tol) ||
           strip_holds(b, a.corner.second, middle.Translated(a.section.on_second), tol);
}

}  // namespace

// THE BLEND ON THE EDGES NAMED, BUILT AS THE PRISMS IT TAKES OFF. Refused where an edge is not a straight line between
// planar faces meeting convexly, where two edges asked share a vertex (their corner is a blend of its own) unless the
// bevels are mitred, meeting along mitre lines there, where a
// tangent edge runs on from one reaching along the chain, where the blend reaches past a face it lies on, or where a
// prism takes off more than the blend.
extern "C" QymStatus qym_build_blend_limit(const QymContext* cx, const QymBlendLimitAsk* ask, QymShape** out) noexcept {
    return qym_guarded("blend/limit", [&]() -> QymStatus {
        if (out != nullptr) *out = nullptr;
        const QymStatus need =
            qym_need("blend/limit", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "blend/limit");
        if (!qym_slice_ok(ask->edges)) return qym_fault("blend/limit", "a list of edges with items behind a null pointer");
        if (ask->edges.len == 0) return qym_nothing_named(QymNamed::Edges, "blend/limit");
        const QymBlendLimit& how = ask->blend;
        LimitForm form = LimitForm::Fillet;
        double a = 0.0;
        double b = 0.0;
        QymReferenceFaceTag side = QymReferenceFaceTag::FirstSide;
        const QymName* reference_name = nullptr;
        std::optional<double> angle;
        if (how.tag == QymBlendLimitTag::Fillet) {
            a = how.fillet.radius;
            if (!(a > 0.0)) return qym_not_above_zero(QymSizeName::Radius, "blend/limit");
        } else if (how.tag == QymBlendLimitTag::Chamfer) {
            form = LimitForm::Chamfer;
            a = how.chamfer.first;
            b = how.chamfer.second;
            if (!(a > 0.0) || !(b > 0.0)) return qym_not_above_zero(QymSizeName::Leg, "blend/limit");
            side = how.chamfer.from.tag;
            if (side == QymReferenceFaceTag::Face) reference_name = &how.chamfer.from.face.face;
        } else if (how.tag == QymBlendLimitTag::LegAndAngle) {
            form = LimitForm::Chamfer;
            a = how.leg_and_angle.leg;
            angle = how.leg_and_angle.angle;
            if (!(a > 0.0)) return qym_not_above_zero(QymSizeName::Leg, "blend/limit");
            if (!(*angle > 0.0)) return qym_not_above_zero(QymSizeName::Angle, "blend/limit");
            side = how.leg_and_angle.from.tag;
            if (side == QymReferenceFaceTag::Face) reference_name = &how.leg_and_angle.from.face.face;
        } else {
            return qym_fault("blend/limit", "a limiting blend of no known form");
        }
        if (ask->corners != QymBlendCorners::Apart && ask->corners != QymBlendCorners::Mitred)
            return qym_fault("blend/limit", "a meeting of corners of no known form");
        const bool mitred = ask->corners == QymBlendCorners::Mitred;
        if (mitred && form != LimitForm::Chamfer) return not_built("a rounding has no mitred corner");
        // ON A COPY: a boolean may move the tolerances of what it is handed, and the body held shares its faces with
        // the body the door built stepped back - cut on the body itself, the strips of a rim that body leaves were no
        // longer told apart, and a pinched rim landed as one face
        const QymShape body = qym_own_copy(*ask->source);
        // the edges named, each once (a walk of the body meets an edge once for each face it bounds), every one asked
        std::vector<LimitEdge> edges;
        const QymByName by = qym_find_by_name(body, TopAbs_EDGE, ask->edges);
        if (by.lost.missing > 0) return qym_names_lost(QymReason::EdgesNotFound, by.lost, "blend/limit/edges");
        for (const QymFoundByName& one : by.found) edges.push_back(LimitEdge{TopoDS::Edge(one.element), one.place});
        std::vector<TopoDS_Face> reference;
        if (reference_name != nullptr) {
            const QymByName faces = qym_find_by_name(body, TopAbs_FACE, *reference_name);
            if (faces.found.empty())
                return qym_names_lost(QymReason::FacesNotFound, faces.lost, "blend/limit/reference");
            for (const QymFoundByName& one : faces.found) reference.push_back(TopoDS::Face(one.element));
        }
        QymShapeAncestors faces_of;
        TopExp::MapShapesAndAncestors(body.shape, TopAbs_EDGE, TopAbs_FACE, faces_of);
        // reaching along the tangent chain, the blend is the kernel's walk of the chain, which prisms of the edges
        // asked do not make
        if (ask->chain == QymChainReach::Tangent) {
            QymShapeAncestors edges_at;
            TopExp::MapShapesAndAncestors(body.shape, TopAbs_VERTEX, TopAbs_EDGE, edges_at);
            for (const LimitEdge& one : edges)
                if (runs_on(one.edge, faces_of, edges_at)) return not_built("a tangent edge runs on from an edge asked");
        } else if (ask->chain != QymChainReach::Asked) {
            return qym_fault("blend/limit", "a reach along tangent edges of no known form");
        }
        Prisms prisms;
        std::vector<Laid> laid;
        BRep_Builder bld;
        bld.MakeCompound(prisms.all);
        // MITRED, the bevels of edges meeting at a vertex are carried past it and cross one another: what each takes
        // off ends where another's plane cuts it, along the mitre line between them - no patch fills the corner
        // (measured: three edges of a block of 10 at a corner bevelled 3, 885.25 mm^3 left, the apex 1.5 in from the
        // corner each way, every bevel built alone as the kernel builds it to 0 mm^3)
        QymShapeSet ends;
        for (const LimitEdge& one : edges) {
            for (TopExp_Explorer v(one.edge, TopAbs_VERTEX); v.More(); v.Next())
                if (!ends.Add(v.Current()) && !mitred) return not_built("two edges asked meet at a corner");
            Corner c;
            if (!corner_of(one.edge, faces_of, side, reference, c))
                return not_built("an edge is not a straight line between planar faces meeting convexly");
            Section sec{gp_Vec(), gp_Vec(), form, gp_Vec(), 0.0};
            if (angle) {
                const std::optional<double> second = qym_second_leg(a, *angle, c.out_first.Angle(c.out_second));
                if (!second) return not_built("the angle runs the bevel past the other face of an edge");
                b = *second;
            }
            if (form == LimitForm::Chamfer) {
                sec.on_first = c.into_first * a;
                sec.on_second = c.into_second * b;
            } else {
                const double touch = touch_of(c, a);
                sec.on_first = c.into_first * touch;
                sec.on_second = c.into_second * touch;
                sec.centre = sec.on_first - c.out_first * a;
                sec.radius = a;
            }
            if (!lands_on(c, c.first, sec.on_first, cx->tolerances.same_point) ||
                !lands_on(c, c.second, sec.on_second, cx->tolerances.same_point))
                return not_built("the blend reaches past a face it lies on");
            laid.push_back(Laid{c, sec, one.edge});
            TopoDS_Face surface;
            const TopoDS_Shape prism = prism_of(c, sec, 2.0 * (a + b) + 1.0, surface);
            if (prism.IsNull()) return not_built("the prism of a blend was not built");
            const QymLabel* label = body.edges.Seek(one.edge);
            prisms.surfaces.push_back(surface);
            prisms.labels.push_back(qym_role_after(QymFaceRole::Blend, one.place, 0, label->name));
            for (TopExp_Explorer f(prism, TopAbs_FACE); f.More(); f.Next())
                if (!f.Current().IsSame(surface)) prisms.sides.Append(f.Current());
            prisms.tools.Append(prism);
            bld.Add(prisms.all, prism);
        }
        // mitred, two bevels of one corner cut each other along their mitre line wherever their strips reach: the
        // check is for strips of edges apart (three edges of a block of 10 at a corner bevelled 1 at 80 deg, the
        // strip 5.67 wide past the middle of the next edge, mitre as the stand of their prisms gives, 928.3459 mm^3)
        const auto meet = [&](size_t i, size_t j) {
            TopoDS_Vertex shared;
            return TopExp::CommonVertex(laid[i].edge, laid[j].edge, shared);
        };
        for (size_t i = 0; i < laid.size(); ++i)
            for (size_t j = 0; j < laid.size(); ++j)
                if (i != j && !(mitred && meet(i, j)) && crosses(laid[i], laid[j], cx->tolerances.same_point))
                    return not_built("two blends cross on a face they share");
        BRepAlgoAPI_Cut algo;
        QymShapeList args;
        args.Append(body.shape);
        if (!qym_boolean_many(algo, *cx, args, prisms.tools)) return not_built("the prisms were not cut from the body");
        const TopoDS_Shape cut_out = algo.Shape();
        // THE MEASURE OF THE CONSTRUCTION: what bounds the material taken off is the surface of each blend and nothing
        // else. A face of a prism left in the body - a prism carried past the end of an edge into a wall - took off
        // what the blend does not, and the construction refuses rather than land a body off its drawing (measured on
        // a frame whose rim was rounded, a prism each into the walls at the corners: 21 mm^3 more than the blend)
        QymShapeIndex left;
        TopExp::MapShapes(cut_out, TopAbs_FACE, left);
        for (QymShapeList::Iterator f(prisms.sides); f.More(); f.Next()) {
            if (left.Contains(f.Value())) return not_built("a prism reached past the blend into the body");
            for (QymShapeList::Iterator m(algo.Modified(f.Value())); m.More(); m.Next())
                if (left.Contains(m.Value())) return not_built("a prism reached past the blend into the body");
        }
        // A cut splits what a blend leaves whole: the edge of a face the prism ends on in two along one line, a face
        // in two pieces in one plane. A blend gives one edge and one face there; so does the cut, merged in its plane
        // and along its line (measured: unmerged, a rounding gave four edges an end of two edges, which swapped with
        // the other end on a second rebuild). Only what the cut touched: two faces it left as they were stay two,
        // though they lie on one surface (measured: the two quarters of a rounding of a rim 2 thick, on one axis,
        // merged into a half round the chamfer after it never reached)
        ShapeUpgrade_UnifySameDomain unify(cut_out, true, true, false);
        QymShapeSet kept_faces;
        for (TopExp_Explorer f(body.shape, TopAbs_FACE); f.More(); f.Next())
            if (algo.Modified(f.Current()).IsEmpty() && !algo.IsDeleted(f.Current())) kept_faces.Add(f.Current());
        for (TopAbs_ShapeEnum ty : {TopAbs_EDGE, TopAbs_VERTEX}) {
            QymShapeAncestors around;
            TopExp::MapShapesAndAncestors(cut_out, ty, TopAbs_FACE, around);
            for (int i = 1; i <= around.Extent(); ++i) {
                bool untouched = true;
                for (QymShapeList::Iterator f(around(i)); f.More() && untouched; f.Next())
                    untouched = kept_faces.Contains(f.Value());
                if (untouched) unify.KeepShape(around.FindKey(i));
            }
        }
        unify.Build();
        if (unify.Shape().IsNull()) return not_built("the body with the prisms cut did not merge back");
        // the surface of each blend labelled after its edge, as the blend labels it; nothing else of a prism is left
        std::unique_ptr<QymShape> tool = qym_born(prisms.all, [&](QymShape& made, QymCounters&) {
            for (size_t k = 0; k < prisms.surfaces.size(); ++k) made.faces.Bind(prisms.surfaces[k], prisms.labels[k]);
        });
        if (!tool) return qym_fault("blend/limit/tool", "the prisms came back as nothing");
        QymBuilderHistory cutting(algo);
        QymToolsHistory merging(unify.History());
        QymChainHistory history(cutting, merging);
        QymResultSpec spec;
        spec.operands.push_back(QymOperand{&body, QymCarry::Everything, "blend/limit"});
        spec.operands.push_back(QymOperand{tool.get(), QymCarry::RecipeOnly, "blend/limit/tool"});
        std::unique_ptr<QymShape> made = qym_result(history, unify.Shape(), spec);
        if (!made) return qym_fault("blend/limit/result", "the kernel reported success and returned nothing");
        if (qym_validity(*made) == QymValidity::Broken) return not_built("the body with the prisms cut is not sound");
        return qym_hand_out(std::move(made), out, "blend/limit");
    });
}

// THE LARGEST ROUNDING THE FACES BESIDE EACH EDGE HOLD, measured on the planar faces before any build: a rounding r of
// a straight edge between two planes touches each face `touch_of(c, r)` off the edge, so a face w wide across it holds
// up to w tan(angle / 2); two parallel edges asked on one face share its width, w / (cot of the one half angle + cot of
// the other). Measured on walls 2 thick at 60, 90 and 120 deg: the kernel refuses exactly past it and the exact
// construction builds at it. An edge not between planes, or a face with a curved side of its outer boundary, is not
// measured (`Unbounded`): the kernel tells. A chamfer is not measured.
extern "C" QymStatus qym_blend_room(const QymContext* cx, const QymBlendLimitAsk* ask, QymRoomOut* rooms) noexcept {
    return qym_guarded("blend/room", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("blend/room", {{"null context", cx}, {"null request", ask}, {"null output", rooms}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "blend/room");
        if (!qym_slice_ok(ask->edges))
            return qym_fault("blend/room", "a list of edges with items behind a null pointer");
        const size_t count = ask->edges.len;
        for (size_t i = 0; i < count; ++i) rooms[i] = QymRoomOut{QymRoomTag::Unbounded, 0.0};
        if (ask->blend.tag != QymBlendLimitTag::Fillet) return qym_ok();
        const QymShape& body = *ask->source;
        QymShapeAncestors faces_of;
        TopExp::MapShapesAndAncestors(body.shape, TopAbs_EDGE, TopAbs_FACE, faces_of);
        // every edge asked with its corner, in the order of the ask; one that is no corner is left unbounded
        std::vector<TopoDS_Edge> edges(count);
        std::vector<Corner> corners(count);
        std::vector<char> cornered(count, 0);
        const std::vector<TopoDS_Face> none;
        for (const QymFoundByName& one : qym_find_by_name(body, TopAbs_EDGE, ask->edges).found) {
            const size_t at = one.place;
            if (at >= count) continue;
            edges[at] = TopoDS::Edge(one.element);
            cornered[at] = corner_of(edges[at], faces_of, QymReferenceFaceTag::FirstSide, none, corners[at]) ? 1 : 0;
        }
        const double tol = cx->tolerances.same_point;
        for (size_t i = 0; i < count; ++i) {
            if (cornered[i] == 0) continue;
            const Corner& c = corners[i];
            double largest = std::numeric_limits<double>::infinity();
            for (int k = 0; k < 2; ++k) {
                const TopoDS_Face& face = k == 0 ? c.first : c.second;
                const FaceWidth w = width_across(c, edges[i], face, k == 0 ? c.into_first : c.into_second, tol);
                if (w.across == Across::Unmeasured) continue;
                double shared = touch_of(c, 1.0);
                for (size_t j = 0; j < count; ++j)
                    if (j != i && cornered[j] != 0 && edges[j].IsSame(w.facing) &&
                        corners[j].along.IsParallel(c.along, ALONG_SINE))
                        shared += touch_of(corners[j], 1.0);
                largest = std::min(largest, w.width / shared);
            }
            if (std::isfinite(largest)) rooms[i] = QymRoomOut{QymRoomTag::Holds, largest};
        }
        return qym_ok();
    });
}

