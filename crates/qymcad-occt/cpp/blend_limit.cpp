// THE LIMITING CASE OF A BLEND, BUILT EXACTLY: `qym_build_blend_limit`. A chamfer or a fillet whose size eats a face
// whole - a leg as high as the side it lies on, a radius as high as the step it rounds - is refused by the kernel at
// its size: the blend surface lands exactly on the far edge of the face and the algorithm meets the degenerate strip it
// would leave. Built a hair smaller with the strip taken out, the result is off the drawing by the step (measured: 7e-6
// to 1.2e-2 mm^3 on blocks of 4e3 to 1.2e4 mm^3).
//
// Where every edge is a straight line between two planar faces meeting convexly, the blend is a prism: its section,
// across the edge, is the corner the blend takes off - a triangle for a chamfer, the corner less a circle for a fillet
// - and it runs the length of the edge. That prism, carried past both ends, is cut from the body: one boolean, exact to
// the drawing, the eaten face gone with no strip. Past the ends of an edge whose end faces bound the body the prism
// meets nothing; where it would (an edge ending against a wall), a face of the prism other than the blend's is left in
// the body, and the construction refuses: what bounds the material it took off is then not the blend alone.
//
// Bevels asked mitred are read here and built by the tools of `blend_mitre.cpp`, at the size asked.

#include "planes.hpp"
#include "blend_job.hpp"
#include "blend_tools.hpp"

#include <BRepBndLib.hxx>
#include <Bnd_Box.hxx>
#include <GeomAPI_ProjectPointOnCurve.hxx>
#include <GeomAPI_ProjectPointOnSurf.hxx>
#include <GCPnts_AbscissaPoint.hxx>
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
#include <ChFiDS_TypeOfConcavity.hxx>
#include <GC_MakeArcOfCircle.hxx>
#include <TopExp.hxx>
#include <TopoDS_Shape.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedDataMap.hxx>
#include <NCollection_IndexedMap.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>

#include <map>
#include <set>
#include <algorithm>
#include <cmath>
#include <limits>
#include <optional>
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

/// Whether the blend lands on its faces: the point `reach` off the edge, across it into `face`, at its start, its
/// middle and its end, is on the face (`qym_all_on_face`).
bool lands_on(const Corner& c, const TopoDS_Face& face, const gp_Vec& reach, double same_point) {
    const auto at = [&](double t) { return c.start.Translated(gp_Vec(c.along) * (c.length * t)).Translated(reach); };
    return qym_all_on_face(face, {at(0.0), at(0.5), at(1.0)}, same_point);
}

/// The corner of the edge of `one`, the first face chosen as the asymmetric chamfer chooses its reference - the one of
/// the two the side asked names (`qym_reference_pair`), the face in `reference` where it is one of them, the other
/// where `one` is turned - and how its faces lean; none where the edge is not a straight line between two planar faces.
std::optional<QymLean> corner_frame(const QymLimitEdge& one, const QymShapeAncestors& faces_of, Corner& c) {
    const TopoDS_Edge& edge = one.edge;
    BRepAdaptor_Curve curve(edge);
    if (curve.GetType() != GeomAbs_Line || !faces_of.Contains(edge)) return std::nullopt;
    const QymShapeList& faces = faces_of.FindFromKey(edge);
    if (faces.Extent() != 2) return std::nullopt;
    const QymLegFaces legs = qym_legs_of(faces, one.size.side, one.size.reference, one.turn);
    c.first = legs.first;
    c.second = legs.second;
    const gp_Pnt a = curve.Value(curve.FirstParameter());
    const gp_Pnt b = curve.Value(curve.LastParameter());
    c.length = a.Distance(b);
    if (c.length < QYM_SHORTEST_EDGE) return std::nullopt;
    c.start = a;
    c.along = gp_Dir(gp_Vec(a, b));
    const std::optional<gp_Dir> out_first = qym_plane_out(c.first);
    const std::optional<gp_Dir> out_second = qym_plane_out(c.second);
    if (!out_first || !out_second) return std::nullopt;
    c.out_first = gp_Vec(*out_first);
    c.out_second = gp_Vec(*out_second);
    const gp_Pnt middle = a.Translated(gp_Vec(a, b) * 0.5);
    if (!qym_into_face(c.first, c.out_first, c.along, middle, c.length, c.into_first)) return std::nullopt;
    if (!qym_into_face(c.second, c.out_second, c.along, middle, c.length, c.into_second)) return std::nullopt;
    return qym_lean_between(c.out_first, c.into_first, c.out_second, c.into_second);
}

/// The corner of the edge of `one` ([`corner_frame`]), or false where the edge is not a straight line between two
/// planar faces meeting convexly: the limiting construction builds a convex corner only.
bool corner_of(const QymLimitEdge& one, const QymShapeAncestors& faces_of, Corner& c) {
    return corner_frame(one, faces_of, c) == QymLean::Convex;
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
    const std::optional<gp_Dir> plane = qym_plane_out(face);
    if (!plane) return FaceWidth{Across::Unmeasured, 0.0, TopoDS_Edge()};
    const gp_Vec normal(*plane);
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

/// THE SECTION OF THE PRISM A BLEND TAKES OFF: laid out from `on_first` on the first face to `on_second` on the second
/// - straight for a chamfer, an arc of `radius` about `centre` for a fillet - and closed outside the body.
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

/// The angle in radians below which the faces of an edge are told tangent in [`concavity_of`]: the one the kernel's
/// walk of a chain gives `ChFi3d::DefineConnectType` when it sets the concavity of a spine, its point corrected alike.
constexpr double CONCAVITY_ANGLE = 1.e-5;

/// How the faces of `edge` meet across it: convex, concave, or neither told.
ChFiDS_TypeOfConcavity concavity_of(const TopoDS_Shape& edge, const QymShapeAncestors& faces_of) {
    const TopoDS_Edge& e = TopoDS::Edge(edge);
    if (BRep_Tool::Degenerated(e) || !faces_of.Contains(e) || faces_of.FindFromKey(e).Extent() != 2)
        return ChFiDS_Other;
    const QymShapeList& faces = faces_of.FindFromKey(e);
    return ChFi3d::DefineConnectType(e, TopoDS::Face(faces.First()), TopoDS::Face(faces.Last()), CONCAVITY_ANGLE,
                                     true);
}

/// Whether a tangent edge runs on from `edge` at one of its ends: at the vertex a sharp edge beside it, not asked
/// itself, its faces meeting alike across (convex on convex, concave on concave), and every other edge there a smooth
/// joint. The kernel's walk of a tangent chain asks the sharp edge and the smooth rest, not the concavity; the
/// concavity is the measured stand-in for where that walk stops: the concave root of a boss on the round corner of a
/// plate, tangent there to the convex outline of its top, is bevelled by the kernel alone (the root asked whole with
/// the outline beside it).
bool runs_on(const TopoDS_Edge& edge, const QymShapeAncestors& faces_of, const QymShapeAncestors& edges_at,
             const QymShapeSet& asked) {
    TopoDS_Vertex first;
    TopoDS_Vertex last;
    TopExp::Vertices(edge, first, last);
    const ChFiDS_TypeOfConcavity own = concavity_of(edge, faces_of);
    for (const TopoDS_Vertex& v : {first, last}) {
        if (v.IsNull() || !edges_at.Contains(v)) continue;
        const QymShapeList& at = edges_at.FindFromKey(v);
        for (const TopoDS_Shape& next : at) {
            if (next.IsSame(edge) || joint_of(next, faces_of) != Joint::Sharp) continue;
            // an edge asked too runs on nothing: the root of a boss split by the seam of its wall is asked whole
            if (concavity_of(next, faces_of) != own || asked.Contains(next)) continue;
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

namespace {

/// THE SIZE OF A CHAMFER AS AN EDGE OF THE EXACT CONSTRUCTION TAKES IT: one leg on both faces, two legs from the side
/// asked, or a leg and an angle from it, each above zero; `reference` the face the side names, where it names one.
QymStatus size_of(const QymChamferSize& asked, QymEdgeSize& size, const QymName*& reference) {
    const QymStatus sound = qym_chamfer_size_sound(asked, "blend/limit");
    if (!qym_is_ok(sound)) return sound;
    const QymReferenceFace* from = nullptr;
    switch (asked.tag) {
        case QymChamferSizeTag::Equal:
            size.first = asked.equal.leg;
            size.second = asked.equal.leg;
            break;
        case QymChamferSizeTag::TwoLegs:
            size.first = asked.two_legs.first;
            size.second = asked.two_legs.second;
            from = &asked.two_legs.from;
            break;
        case QymChamferSizeTag::LegAndAngle:
            size.first = asked.leg_and_angle.leg;
            size.angle = asked.leg_and_angle.angle;
            from = &asked.leg_and_angle.from;
            break;
    }
    if (from != nullptr) {
        size.side = from->tag;
        if (from->tag == QymReferenceFaceTag::Face) reference = &from->face.face;
    }
    return qym_ok();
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
        if (!qym_slice_ok(ask->edges))
            return qym_fault("blend/limit", "a list of edges with items behind a null pointer");
        if (ask->edges.len == 0) return qym_nothing_named(QymNamed::Edges, "blend/limit");
        const QymBlendLimit& how = ask->blend;
        LimitForm form = LimitForm::Fillet;
        // the blend's own size, as each edge takes it but for an edge of a set of a size of its own
        QymEdgeSize own_size;
        const QymName* reference_name = nullptr;
        if (how.tag == QymBlendLimitTag::Fillet) {
            own_size.first = how.fillet.radius;
            if (!(own_size.first > 0.0)) return qym_not_above_zero(QymSizeName::Radius, "blend/limit");
        } else if (how.tag == QymBlendLimitTag::Chamfer || how.tag == QymBlendLimitTag::LegAndAngle) {
            form = LimitForm::Chamfer;
            QymChamferSize as_chamfer;
            if (how.tag == QymBlendLimitTag::Chamfer) {
                as_chamfer.tag = QymChamferSizeTag::TwoLegs;
                as_chamfer.two_legs = how.chamfer;
            } else {
                as_chamfer.tag = QymChamferSizeTag::LegAndAngle;
                as_chamfer.leg_and_angle = how.leg_and_angle;
            }
            const QymStatus read = size_of(as_chamfer, own_size, reference_name);
            if (!qym_is_ok(read)) return read;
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
        const QymShape body = qym_own_copy(*cx, *ask->source);
        // the edges named, each once (a walk of the body meets an edge once for each face it bounds), every one asked
        std::vector<QymLimitEdge> edges;
        const QymByName by = qym_find_by_name(body, TopAbs_EDGE, ask->edges);
        if (by.lost.missing > 0) return qym_names_lost(QymReason::EdgesNotFound, by.lost, "blend/limit/edges");
        if (!qym_slice_ok(ask->turned)) return qym_fault("blend/limit", "a list of edges turned behind a null pointer");
        std::set<uint64_t> turned;
        for (const QymName& name : qym_items(ask->turned)) turned.insert(name.bits);
        // the faces a size names as its reference, found once on the body
        const auto faces_named = [&](const QymName* name, std::vector<TopoDS_Face>& into) -> QymStatus {
            if (name == nullptr) return qym_ok();
            const QymByName faces = qym_find_by_name(body, TopAbs_FACE, *name);
            if (faces.found.empty())
                return qym_names_lost(QymReason::FacesNotFound, faces.lost, "blend/limit/reference");
            for (const QymFoundByName& one : faces.found) into.push_back(TopoDS::Face(one.element));
            return qym_ok();
        };
        const QymStatus own_faces = faces_named(reference_name, own_size.reference);
        if (!qym_is_ok(own_faces)) return own_faces;
        // the sizes of the sets, by the bits of the name of each edge given one
        if (!qym_slice_ok(ask->own))
            return qym_fault("blend/limit", "a list of sizes with items behind a null pointer");
        if (form != LimitForm::Chamfer && ask->own.len > 0) return refused("a rounding has no sizes of its own here");
        std::map<uint64_t, QymEdgeSize> set_sizes;
        for (const QymEdgeChamferRow& row : qym_items(ask->own)) {
            QymEdgeSize size;
            const QymName* row_reference = nullptr;
            const QymStatus read = size_of(row.size, size, row_reference);
            if (!qym_is_ok(read)) return read;
            const QymStatus found_faces = faces_named(row_reference, size.reference);
            if (!qym_is_ok(found_faces)) return found_faces;
            if (!set_sizes.emplace(row.edge.bits, size).second)
                return qym_fault("blend/limit", "an edge given two sizes of its own");
        }
        for (const QymFoundByName& one : by.found) {
            const bool turn = turned.count(one.name.bits) > 0;
            const auto set = set_sizes.find(one.name.bits);
            edges.push_back(QymLimitEdge{TopoDS::Edge(one.element), one.place,
                                         turn ? QymLegTurn::Turned : QymLegTurn::AsAsked,
                                         set == set_sizes.end() ? own_size : set->second});
        }
        QymShapeAncestors faces_of;
        TopExp::MapShapesAndAncestors(body.shape, TopAbs_EDGE, TopAbs_FACE, faces_of);
        // reaching along the tangent chain, the blend is the kernel's walk of the chain, which prisms of the edges
        // asked do not make
        if (ask->chain == QymChainReach::Tangent) {
            QymShapeAncestors edges_at;
            TopExp::MapShapesAndAncestors(body.shape, TopAbs_VERTEX, TopAbs_EDGE, edges_at);
            QymShapeSet asked;
            for (const QymLimitEdge& one : edges)
                asked.Add(one.edge);
            for (const QymLimitEdge& one : edges)
                if (runs_on(one.edge, faces_of, edges_at, asked))
                    return refused("a tangent edge runs on from an edge asked");
        } else if (ask->chain == QymChainReach::Asked) {
            // the prisms cut every end square: an end stopped inside its tangent chain takes that cut only where the
            // faces of the chain keep one angle, the rule the kernel's blend is held to (`qym_stop_angle_held`)
            qym_blend::BlendEdges found{{}, 0, 0};
            for (const QymFoundByName& one : by.found)
                found.edges.push_back(qym_blend::AskedEdge{TopoDS::Edge(one.element), one.place, one.name});
            const QymStatus held = qym_blend::qym_stop_angle_held(*cx, body, found, faces_of);
            if (!qym_is_ok(held)) return held;
        } else {
            return qym_fault("blend/limit", "a reach along tangent edges of no known form");
        }
        if (mitred) return qym_mitre_bevels(*cx, body, QymMitreAsk{edges, &faces_of}, out);
        QymBlendTools tools;
        std::vector<QymStrip> strips;
        BRep_Builder bld;
        bld.MakeCompound(tools.all);
        QymShapeSet ends;
        for (const QymLimitEdge& one : edges) {
            for (TopExp_Explorer v(one.edge, TopAbs_VERTEX); v.More(); v.Next())
                if (!ends.Add(v.Current())) return refused("two edges asked meet at a corner");
            Corner c;
            if (!corner_of(one, faces_of, c))
                return refused("an edge is not a straight line between planar faces meeting convexly");
            Section sec{gp_Vec(), gp_Vec(), form, gp_Vec(), 0.0};
            const double a = one.size.first;
            double b = one.size.second;
            if (one.size.angle) {
                const std::optional<double> second =
                    qym_second_leg(a, *one.size.angle, c.out_first.Angle(c.out_second));
                if (!second) return refused("the angle runs the bevel past the other face of an edge");
                b = *second;
            }
            if (form == LimitForm::Chamfer) {
                sec.on_first = c.into_first * a;
                sec.on_second = c.into_second * b;
            } else {
                const std::optional<QymBallSection> ball =
                    qym_ball_section(gp_Dir(c.out_first), gp_Dir(c.out_second), a, QymLean::Convex);
                if (!ball) return refused("an edge is not a straight line between planar faces meeting convexly");
                sec.on_first = ball->on_first;
                sec.on_second = ball->on_second;
                sec.centre = ball->centre;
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

namespace {

/// The stations along an edge the room of a rounding off a straight line between planes is measured at, as shares of
/// its length: away from its ends, where the faces beside it turn.
constexpr double QYM_ROOM_STATIONS[3] = {0.25, 0.5, 0.75};
/// How far a ray into a face is walked before the room it gives is taken as unbounded, as a share of the diagonal of
/// the body's box, and how many halvings find where it leaves the face: 40 halve the diagonal of a body of a metre
/// below a nanometre.
constexpr double QYM_ROOM_REACH = 1.0;
constexpr int QYM_ROOM_HALVINGS = 40;
/// How near the edge itself, as a share of the width walked, the way out of a face counts as through the edge: a ray
/// across a disc from its rim leaves it on the rim within the halving, far under a thousandth of the diameter.
constexpr double QYM_ROOM_EDGE_NEAR = 1.e-3;

/// How many steps a ray into a face walks before the first point the face does not hold is halved down to: the
/// face may be left and entered again past a hole or a concave side, so the first way out is found by steps, and only
/// the step it lies in is halved - 256 steps of the diagonal of a body of 40 are a sixth of a millimetre each.
constexpr int QYM_ROOM_STEPS = 256;

/// HOW FAR FROM `at` ALONG `into` THE FACE HOLDS A POINT: the first point past which it holds none, found by steps
/// from `at` and halved within its step; half of it where the ray leaves the face through `edge` itself - a rounding
/// of a rim meets itself across the face, as two roundings of opposite sides do. None where the face holds the point
/// `reach` on, or the ray leaves the surface of the face (a face curved across the ray: unmeasured).
std::optional<double> width_along(const TopoDS_Face& face, const TopoDS_Edge& edge, const gp_Pnt& at,
                                  const gp_Vec& into, double reach, double tol) {
    const auto held = [&](double s) {
        const gp_Pnt p = at.Translated(into * s);
        BRepClass_FaceClassifier cls(face, p, tol);
        return cls.State() == TopAbs_IN || cls.State() == TopAbs_ON;
    };
    const auto on_surface = [&](double s) {
        GeomAPI_ProjectPointOnSurf proj(at.Translated(into * s), BRep_Tool::Surface(face));
        return proj.NbPoints() > 0 && proj.LowerDistance() <= tol;
    };
    const double step = reach / QYM_ROOM_STEPS;
    double in = 0.0;
    double out = 0.0;
    for (int k = 1; k <= QYM_ROOM_STEPS; ++k) {
        const double s = k * step;
        if (!held(s)) {
            out = s;
            break;
        }
        in = s;
    }
    if (!(out > 0.0)) return std::nullopt;
    for (int k = 0; k < QYM_ROOM_HALVINGS; ++k) {
        const double mid = 0.5 * (in + out);
        if (held(mid)) in = mid;
        else out = mid;
    }
    if (!on_surface(0.5 * in)) return std::nullopt;
    // left through the edge itself: the ray crossed the face to the other side of a closed edge
    double first = 0.0;
    double last = 0.0;
    const occ::handle<Geom_Curve> line = BRep_Tool::Curve(edge, first, last);
    bool through_itself = false;
    if (!line.IsNull()) {
        GeomAPI_ProjectPointOnCurve back(at.Translated(into * in), line, first, last);
        through_itself = back.NbPoints() > 0 && back.LowerDistance() <= QYM_ROOM_EDGE_NEAR * in;
    }
    return through_itself ? 0.5 * in : in;
}

/// The least room of an edge measured at stations, and the face that holds it.
struct StationRoom {
    double largest;
    TopoDS_Face narrow;
};

/// THE ROOM OF A ROUNDING OF AN EDGE THAT IS NO STRAIGHT LINE BETWEEN PLANES, measured at stations along it: at each,
/// the width of each face beside it along the direction into it, over tan(phi/2) of the angle phi between their
/// normals - where a rounding of radius r touches each face r tan(phi/2) from the edge; the least of every station and
/// face, with the face that holds it. None where no width is measured: a face curved across the ray, or no face beside
/// it ending.
std::optional<StationRoom> room_by_stations(const TopoDS_Edge& edge, const QymShapeAncestors& faces_of, double reach,
                                            double tol) {
    if (!qym_bladeable(edge, faces_of)) return std::nullopt;
    const QymShapeList& faces = faces_of.FindFromKey(edge);
    const TopoDS_Face first = TopoDS::Face(faces.First());
    const TopoDS_Face second = TopoDS::Face(faces.Last());
    const BRepAdaptor_Curve curve(edge);
    const double length = GCPnts_AbscissaPoint::Length(curve);
    std::optional<StationRoom> least;
    for (const double share : QYM_ROOM_STATIONS) {
        const double t = curve.FirstParameter() + share * (curve.LastParameter() - curve.FirstParameter());
        gp_Pnt at;
        gp_Vec d1;
        curve.D1(t, at, d1);
        if (d1.Magnitude() <= gp::Resolution()) continue;
        gp_Dir n1;
        gp_Dir n2;
        if (!qym_normal_at(edge, first, t, at, n1) || !qym_normal_at(edge, second, t, at, n2)) continue;
        const double phi = n1.Angle(n2);
        const double touch = std::tan(0.5 * phi);
        if (!(touch > 0.0) || !std::isfinite(touch)) continue;
        for (int k = 0; k < 2; ++k) {
            const TopoDS_Face& face = k == 0 ? first : second;
            gp_Vec into;
            const gp_Vec out(k == 0 ? n1 : n2);
            if (const std::optional<gp_Vec> by_wire = qym_into_by_wire(face, edge, out, gp_Dir(d1)))
                into = *by_wire;
            else if (!qym_into_face(face, out, gp_Dir(d1), at, length, into))
                continue;
            const std::optional<double> width = width_along(face, edge, at, into, reach, tol);
            if (!width) continue;
            const double room = *width / touch;
            if (!least || room < least->largest) least = StationRoom{room, face};
        }
    }
    return least;
}

/// The name of `face` of `body` told to the person: a face named by a role carries its source's name, so only a face
/// of its own name is told; nothing (0) otherwise.
QymName own_name(const QymShape& body, const TopoDS_Face& face) {
    const QymLabel* label = body.faces.Seek(face);
    return label != nullptr && label->kind == QymLabelKind::Named ? label->name : QymName{0};
}

}  // namespace

// THE LARGEST ROUNDING THE FACES BESIDE EACH EDGE HOLD, measured on the planar faces before any build: a rounding r of
// a straight edge between two planes touches each face `touch_of(c, r)` off the edge, so a face w wide across it holds
// up to w tan(angle / 2); two parallel edges asked on one face share its width, w / (cot of the one half angle + cot of
// the other). Measured on walls 2 thick at 60, 90 and 120 deg: the kernel refuses exactly past it and the exact
// construction builds at it. Any other edge - an arc, a line along a round
// face - is measured at stations along it (`room_by_stations`); a face curved across the way into it is not measured
// (`Unbounded`): the kernel tells. A chamfer is not measured.
extern "C" QymStatus qym_blend_room(const QymContext* cx, const QymBlendLimitAsk* ask, QymRoomOut* rooms) noexcept {
    return qym_guarded("blend/room", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("blend/room", {{"null context", cx}, {"null request", ask}, {"null output", rooms}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "blend/room");
        if (!qym_slice_ok(ask->edges))
            return qym_fault("blend/room", "a list of edges with items behind a null pointer");
        const size_t count = ask->edges.len;
        for (size_t i = 0; i < count; ++i) rooms[i] = QymRoomOut{QymRoomTag::Unbounded, 0.0, QymName{0}};
        if (ask->blend.tag != QymBlendLimitTag::Fillet) return qym_ok();
        const QymShape& body = *ask->source;
        QymShapeAncestors faces_of;
        TopExp::MapShapesAndAncestors(body.shape, TopAbs_EDGE, TopAbs_FACE, faces_of);
        // every edge asked with its corner, in the order of the ask; one that is no corner is left unbounded
        std::vector<TopoDS_Edge> edges(count);
        std::vector<Corner> corners(count);
        std::vector<char> cornered(count, 0);
        for (const QymFoundByName& one : qym_find_by_name(body, TopAbs_EDGE, ask->edges).found) {
            const size_t at = one.place;
            if (at >= count) continue;
            edges[at] = TopoDS::Edge(one.element);
            const QymLimitEdge asked{edges[at], static_cast<uint32_t>(at), QymLegTurn::AsAsked, QymEdgeSize{}};
            // a concave edge holds a rounding as a convex one does: it touches each face r / tan(angle / 2) off the
            // edge, the angle between the faces across the edge, and a face narrower than that is eaten whole
            const std::optional<QymLean> lean = corner_frame(asked, faces_of, corners[at]);
            cornered[at] = lean == QymLean::Convex || lean == QymLean::Concave ? 1 : 0;
        }
        const double tol = cx->tolerances.same_point;
        for (size_t i = 0; i < count; ++i) {
            if (cornered[i] == 0) continue;
            const Corner& c = corners[i];
            double largest = std::numeric_limits<double>::infinity();
            QymName narrow{0};
            for (int k = 0; k < 2; ++k) {
                const TopoDS_Face& face = k == 0 ? c.first : c.second;
                const FaceWidth w = width_across(c, edges[i], face, k == 0 ? c.into_first : c.into_second, tol);
                if (w.across == Across::Unmeasured) continue;
                double shared = touch_of(c, 1.0);
                for (size_t j = 0; j < count; ++j)
                    if (j != i && cornered[j] != 0 && edges[j].IsSame(w.facing) &&
                        corners[j].along.IsParallel(c.along, QYM_ALONG_SINE))
                        shared += touch_of(corners[j], 1.0);
                if (w.width / shared < largest) {
                    largest = w.width / shared;
                    narrow = own_name(body, face);
                }
            }
            if (std::isfinite(largest)) rooms[i] = QymRoomOut{QymRoomTag::Holds, largest, narrow};
        }
        // an edge that is no straight line between planes - an arc, a line along a round face - measured at its
        // stations; its neighbours' share of a face is not taken off, so the room said may stand above what the edge
        // holds beside another rounding
        Bnd_Box box;
        BRepBndLib::Add(body.shape, box);
        const double reach = box.IsVoid() ? 0.0 : QYM_ROOM_REACH * std::sqrt(box.SquareExtent());
        for (size_t i = 0; i < count && reach > 0.0; ++i) {
            if (cornered[i] != 0 || edges[i].IsNull()) continue;
            const std::optional<StationRoom> room = room_by_stations(edges[i], faces_of, reach, tol);
            if (room) rooms[i] = QymRoomOut{QymRoomTag::Holds, room->largest, own_name(body, room->narrow)};
        }
        return qym_ok();
    });
}

