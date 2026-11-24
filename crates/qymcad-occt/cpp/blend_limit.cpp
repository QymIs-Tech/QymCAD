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
// Bevels asked mitred are read here and built by the tools of `blend_mitre.cpp`, at the size asked.

#include "blend_tools.hpp"

#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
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
#include <TopExp.hxx>
#include <TopoDS_Shape.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedDataMap.hxx>
#include <NCollection_IndexedMap.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>

#include <set>
#include <algorithm>
#include <cmath>
#include <limits>
#include <utility>
#include <vector>
#include <NCollection_List.hxx>
#include <NCollection_Map.hxx>
#include "collections.hpp"

namespace {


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

/// Whether the blend lands on its faces: the point `reach` off the edge, across it into `face`, at its start, its middle
/// and its end, is on the face (`qym_all_on_face`).
bool lands_on(const Corner& c, const TopoDS_Face& face, const gp_Vec& reach, double same_point) {
    const auto at = [&](double t) { return c.start.Translated(gp_Vec(c.along) * (c.length * t)).Translated(reach); };
    return qym_all_on_face(face, {at(0.0), at(0.5), at(1.0)}, same_point);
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

/// The corner of the edge of `one`, the first face chosen as the asymmetric chamfer chooses its reference - the one of
/// the two the side asked names (`qym_reference_pair`), the face in `reference` where it is one of them, the other where
/// `one` is turned - or false where the edge is not a straight line between two planar faces meeting convexly.
bool corner_of(const QymLimitEdge& one, const QymShapeAncestors& faces_of,
               QymReferenceFaceTag side, const std::vector<TopoDS_Face>& reference, Corner& c) {
    const TopoDS_Edge& edge = one.edge;
    BRepAdaptor_Curve curve(edge);
    if (curve.GetType() != GeomAbs_Line || !faces_of.Contains(edge)) return false;
    const QymShapeList& faces = faces_of.FindFromKey(edge);
    if (faces.Extent() != 2) return false;
    const QymLegFaces legs = qym_legs_of(faces, side, reference, one.turn);
    c.first = legs.first;
    c.second = legs.second;
    const gp_Pnt a = curve.Value(curve.FirstParameter());
    const gp_Pnt b = curve.Value(curve.LastParameter());
    c.length = a.Distance(b);
    if (c.length < QYM_SHORTEST_EDGE) return false;
    c.start = a;
    c.along = gp_Dir(gp_Vec(a, b));
    if (!plane_out(c.first, c.out_first) || !plane_out(c.second, c.out_second)) return false;
    const gp_Pnt middle = a.Translated(gp_Vec(a, b) * 0.5);
    if (!qym_into_face(c.first, c.out_first, c.along, middle, c.length, c.into_first)) return false;
    if (!qym_into_face(c.second, c.out_second, c.along, middle, c.length, c.into_second)) return false;
    return qym_lean_between(c.out_first, c.into_first, c.out_second, c.into_second) == QymLean::Convex;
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
        if (std::abs(det) <= QYM_ALONG_SINE * v.Magnitude()) continue;
        const double slack = tol / v.Magnitude();
        for (double t : {0.0, 0.5, 1.0}) {
            const gp_Pnt p = c.start.Translated(gp_Vec(c.along) * (c.length * t));
            const gp_Vec w(p, a);
            const double d = w.Crossed(v).Dot(normal) / det;
            const double at = w.Crossed(u).Dot(normal) / det;
            if (!(d > tol && at > -slack && at < 1.0 + slack && d < out.width)) continue;
            BRepClass_FaceClassifier past(face, p.Translated(u * (d + QYM_PROBE_OFF_EDGE)), QYM_PROBE_ON_FACE);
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

}  // namespace

// THE BLEND ON THE EDGES NAMED, BUILT AS THE PRISMS IT TAKES OFF. Refused where an edge is not a straight line between
// planar faces meeting convexly, where two edges asked share a vertex (their corner is a blend of its own), where a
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
        const auto refused = [](const char* what) { return qym_blend_not_built(what, "blend/limit"); };
        const bool mitred = ask->corners == QymBlendCorners::Mitred;
        if (mitred && form != LimitForm::Chamfer) return refused("a rounding has no mitred corner");
        // ON A COPY: a boolean may move the tolerances of what it is handed, and the body held shares its faces with
        // the body the door built stepped back - cut on the body itself, the strips of a rim that body leaves were no
        // longer told apart, and a pinched rim landed as one face
        const QymShape body = qym_own_copy(*ask->source);
        // the edges named, each once (a walk of the body meets an edge once for each face it bounds), every one asked
        std::vector<QymLimitEdge> edges;
        const QymByName by = qym_find_by_name(body, TopAbs_EDGE, ask->edges);
        if (by.lost.missing > 0) return qym_names_lost(QymReason::EdgesNotFound, by.lost, "blend/limit/edges");
        if (!qym_slice_ok(ask->turned)) return qym_fault("blend/limit", "a list of edges turned behind a null pointer");
        std::set<uint64_t> turned;
        for (const QymName& name : qym_items(ask->turned)) turned.insert(name.bits);
        for (const QymFoundByName& one : by.found) {
            const bool turn = turned.count(one.name.bits) > 0;
            edges.push_back(QymLimitEdge{TopoDS::Edge(one.element), one.place,
                                         turn ? QymLegTurn::Turned : QymLegTurn::AsAsked});
        }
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
            for (const QymLimitEdge& one : edges)
                if (runs_on(one.edge, faces_of, edges_at)) return refused("a tangent edge runs on from an edge asked");
        } else if (ask->chain != QymChainReach::Asked) {
            return qym_fault("blend/limit", "a reach along tangent edges of no known form");
        }
        if (mitred) return qym_mitre_bevels(*cx, body, QymMitreAsk{edges, &faces_of, a, b, angle, side, reference}, out);
        QymBlendTools tools;
        std::vector<QymStrip> strips;
        BRep_Builder bld;
        bld.MakeCompound(tools.all);
        QymShapeSet ends;
        for (const QymLimitEdge& one : edges) {
            for (TopExp_Explorer v(one.edge, TopAbs_VERTEX); v.More(); v.Next())
                if (!ends.Add(v.Current())) return refused("two edges asked meet at a corner");
            Corner c;
            if (!corner_of(one, faces_of, side, reference, c))
                return refused("an edge is not a straight line between planar faces meeting convexly");
            Section sec{gp_Vec(), gp_Vec(), form, gp_Vec(), 0.0};
            if (angle) {
                const std::optional<double> second = qym_second_leg(a, *angle, c.out_first.Angle(c.out_second));
                if (!second) return refused("the angle runs the bevel past the other face of an edge");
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
                return refused("the blend reaches past a face it lies on");
            strips.push_back(QymStrip{c.start, c.along, c.length, c.first, c.second, sec.on_first, sec.on_second});
            TopoDS_Face surface;
            const TopoDS_Shape prism = prism_of(c, sec, 2.0 * (a + b) + 1.0, surface);
            if (prism.IsNull()) return refused("the prism of a blend was not built");
            const QymLabel* label = body.edges.Seek(one.edge);
            tools.surfaces.push_back(surface);
            tools.labels.push_back(qym_role_after(QymFaceRole::Blend, one.place, 0, label->name));
            for (TopExp_Explorer f(prism, TopAbs_FACE); f.More(); f.Next())
                if (!f.Current().IsSame(surface)) tools.sides.Append(f.Current());
            tools.removals.Append(prism);
            bld.Add(tools.all, prism);
        }
        for (size_t i = 0; i < strips.size(); ++i)
            for (size_t j = 0; j < strips.size(); ++j)
                if (i != j && qym_strips_cross(strips[i], strips[j], cx->tolerances.same_point))
                    return refused("two blends cross on a face they share");
        return qym_land_blend_tools(*cx, body, tools, out, "blend/limit");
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
            const QymLimitEdge asked{edges[at], static_cast<uint32_t>(at)};
            cornered[at] = corner_of(asked, faces_of, QymReferenceFaceTag::FirstSide, none, corners[at]) ? 1 : 0;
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
                        corners[j].along.IsParallel(c.along, QYM_ALONG_SINE))
                        shared += touch_of(corners[j], 1.0);
                largest = std::min(largest, w.width / shared);
            }
            if (std::isfinite(largest)) rooms[i] = QymRoomOut{QymRoomTag::Holds, largest};
        }
        return qym_ok();
    });
}

