// TRIANGLES AND EDGES OUT OF A HELD SHAPE: the tessellation a body is drawn and written from, faces in the order of the
// shape's unique faces, and the listing of its edges with all the kernel knows of them. The making of a body from a
// mesh is in `mesh_body.cpp`.
//
// THE TESSELLATION IS WRITTEN INTO THE SHAPE ON PURPOSE: the triangles of a face are kept by the face, and a flat face
// bounded by straight edges keeps them from one tessellation to the next (a body made of a mesh comes with its own).
// Two shapes that share a face are kept on one thread by the session (`qym_ask_shares`), so no other thread reads a
// face while its triangles are written.

#include "common.hpp"

#include "blend_tools.hpp"

#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRepLib_ToolTriangulatedShape.hxx>
#include <BRepMesh_IncrementalMesh.hxx>
#include <BRepTools.hxx>
#include <BRep_Tool.hxx>
#include <GCPnts_AbscissaPoint.hxx>
#include <GCPnts_TangentialDeflection.hxx>
#include <GeomAPI_ProjectPointOnSurf.hxx>
#include <GeomLProp_SLProps.hxx>
#include <Geom2d_Curve.hxx>
#include <IMeshData_Status.hxx>
#include <IMeshTools_Parameters.hxx>
#include <Poly_Triangulation.hxx>
#include <Poly_TriangulationParameters.hxx>
#include <TopExp.hxx>
#include <TopoDS_Shape.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedDataMap.hxx>
#include <NCollection_IndexedMap.hxx>
#include <TopoDS.hxx>

#include <algorithm>
#include <NCollection_List.hxx>
#include "collections.hpp"

/// A tessellation: one normal per vertex (zero where it has none), triangles wound outward, a run of triangles per face
/// in the order of the shape's unique faces (a face that did not mesh has a run of none and is counted).
struct QymMesh {
    std::vector<QymPoint3> vertices;
    std::vector<QymVec3> normals;
    std::vector<QymTriangle> triangles;
    std::vector<QymMeshFace> faces;
    uint32_t faces_unmeshed = 0;
};

/// An edge listing: a row per unique edge, the points of their polylines, the vertices of the shape.
struct QymEdges {
    std::vector<QymEdgeRow> rows;
    std::vector<QymPoint3> points;
    std::vector<QymPoint3> vertices;
};

namespace {

/// The steps a face the whole pass left without triangles is tried at on its own, as shares of the deflection asked.
/// The band of a boss's side left under an R2 rounding of its top (an imported frame) meshed at 0.01 mm and not at 0.05
/// or 0.2 - the same step again gave the same hole.
constexpr double QYM_FINER_STEPS[] = {1.0, 0.25, 0.0625, 0.015625};
/// The points an edge is drawn by at the least: this many, and this many a span between the knots of a B-spline. Laid
/// by 24 points along the whole of it, the edge of a side swept from a closed spline of 38 nodes was drawn a polygon
/// whose middle stood 0.55 mm off the edge.
constexpr int QYM_EDGE_POINTS = 24;
constexpr int QYM_POINTS_A_SPAN = 8;
/// The turn between two pieces of a drawn edge at the most, 0.05 rad (about 126 pieces a full turn), and the chord sag
/// of a piece at the most as a share of the edge's length: the rim of a disc of radius 100 drawn by 24 points stood a
/// 24-gon on screen, 2.1 mm off the circle between its corners.
constexpr double QYM_EDGE_ANGLE = 0.05;
constexpr double QYM_EDGE_SAG_SHARE = 1e-4;
/// How far past its range a parameter of an edge may stand and still be read on its curve on a face.
constexpr double QYM_PARAMETER_SLACK = 1e-9;

/// Whether the face meshes the same at any deflection - flat, every edge a straight line - and has triangles already.
bool qym_keeps_its_triangles(const TopoDS_Face& f) {
    TopLoc_Location loc;
    if (BRep_Tool::Triangulation(f, loc).IsNull()) return false;
    if (BRepAdaptor_Surface(f, false).GetType() != GeomAbs_Plane) return false;
    for (TopExp_Explorer ex(f, TopAbs_EDGE); ex.More(); ex.Next()) {
        if (BRep_Tool::Degenerated(TopoDS::Edge(ex.Current()))) continue;
        if (BRepAdaptor_Curve(TopoDS::Edge(ex.Current())).GetType() != GeomAbs_Line) return false;
    }
    return true;
}

/// How far the step of a body may stand from the step its triangles were laid at and still be the step of the same body
/// turned: the step is a share of the diagonal of the box, and a box turned is longer by the root of three at the most.
constexpr double QYM_TURNED_STEP = 1.7320508075688772 * 1.01;

/// Whether the triangles of the face were laid for a body of this size: at the angle asked and at a step the same body
/// turned another way is laid at. An export lays its triangles on a copy, so those of a body are the ones it is drawn by.
bool qym_laid_for(const TopoDS_Face& f, const QymTessellateAsk& ask) {
    TopLoc_Location loc;
    const occ::handle<Poly_Triangulation>& t = BRep_Tool::Triangulation(f, loc);
    if (t.IsNull() || t->Parameters().IsNull()) return false;
    const Poly_TriangulationParameters& laid = *t->Parameters();
    const bool step = laid.HasDeflection() && laid.Deflection() <= ask.deflection * QYM_TURNED_STEP
                      && laid.Deflection() * QYM_TURNED_STEP >= ask.deflection;
    // a face the angle asked left without triangles was laid at the fallback
    return step && laid.HasAngle() && (laid.Angle() == ask.angle || laid.Angle() == ask.fallback);
}

bool qym_has_triangles(const TopoDS_Shape& face) {
    TopLoc_Location loc;
    return !BRep_Tool::Triangulation(TopoDS::Face(face), loc).IsNull();
}

/// A FACE THAT DID NOT MESH IS A HOLE IN THE BODY: tried once more on its own, allowed to come out worse - the whole
/// point is a surface that exists at all - and at a finer step when the drawing's one fails. The global pass gives up
/// on a face whose wires it cannot walk (an imported STEP sews faces with a tolerance of its own, and OCCT then refuses
/// the face); on a reported engine that showed as a missing band of a cylinder - the background through the part. A
/// step that fails is passed over for a finer one; a face no step meshes is counted.
void qym_mesh_again(const TopoDS_Shape& face, double deflection, double angle) {
    for (const double finer : QYM_FINER_STEPS) {
        const QymStatus tried = qym_guarded("mesh/face", [&]() -> QymStatus {
            IMeshTools_Parameters prm;
            prm.Deflection = deflection * finer;
            prm.Angle = angle;
            prm.Relative = false;
            prm.InParallel = false;
            prm.AllowQualityDecrease = true;
            prm.ControlSurfaceDeflection = false;
            const BRepMesh_IncrementalMesh one(face, prm);
            return qym_ok();
        });
        if (qym_is_ok(tried) && qym_has_triangles(face)) return;
    }
}

/// The triangles of one face into the mesh: its nodes placed where the face stands, the normal of the SURFACE at every
/// vertex, not an average of the triangles around it. Reported behaviour: blotches along every rounding, a line along a
/// sphere, a step in the shadow where a rounding meets the face it is tangent to; measured on a sphere of R20, the
/// averaged normal stood up to 6.4 deg off the sphere's own and two sides of its seam 12.75 deg apart.
void qym_add_face(const TopoDS_Face& face, const QymLabel& label, QymMesh& mesh) {
    QymMeshFace record{label, static_cast<uint32_t>(mesh.triangles.size()), 0};
    TopLoc_Location loc;
    const occ::handle<Poly_Triangulation> t = BRep_Tool::Triangulation(face, loc);
    if (t.IsNull()) {
        mesh.faces.push_back(record);
        ++mesh.faces_unmeshed;
        return;
    }
    // OCCT turns the normal with the orientation of the face and takes another way at a pole, where the surface has
    // none of its own; a face whose normals cannot be had is shaded by its triangles
    const QymStatus normals = qym_guarded("mesh/normals", [&]() -> QymStatus {
        BRepLib_ToolTriangulatedShape::ComputeNormals(face, t);
        return qym_ok();
    });
    const bool known = qym_is_ok(normals) && t->HasNormals();
    const gp_Trsf place = loc.Transformation();
    const uint32_t base = static_cast<uint32_t>(mesh.vertices.size());
    for (int i = 1; i <= t->NbNodes(); ++i) {
        mesh.vertices.push_back(qym_point_of(t->Node(i).Transformed(place)));
        if (!known) {
            mesh.normals.push_back(QymVec3{0.0, 0.0, 0.0});
            continue;
        }
        gp_Dir n = gp_Dir(t->Normal(i));
        n.Transform(place);
        mesh.normals.push_back(qym_vec_of(n));
    }
    const bool reversed = face.Orientation() == TopAbs_REVERSED;
    for (int i = 1; i <= t->NbTriangles(); ++i) {
        int n1 = 0, n2 = 0, n3 = 0;
        t->Triangle(i).Get(n1, n2, n3);
        if (reversed) std::swap(n2, n3);
        mesh.triangles.push_back(
            QymTriangle{{base + static_cast<uint32_t>(n1 - 1), base + static_cast<uint32_t>(n2 - 1),
                         base + static_cast<uint32_t>(n3 - 1)}});
    }
    record.count = static_cast<uint32_t>(mesh.triangles.size()) - record.first;
    mesh.faces.push_back(record);
}

}  // namespace

void qym_lay_triangles(const QymContext& cx, const TopoDS_Shape& shape, const QymLayStep& step) {
    // the mesher hears the stop of the call between its steps: a rounding of a grid of thousands of faces is
    // meshed for a second after its blend, and a stop asked meanwhile is heard at the next face
    if (step.held == QymTrianglesHeld::Dropped) {
        IMeshTools_Parameters asked;
        asked.Deflection = step.deflection;
        asked.Angle = step.angle;
        asked.Relative = false;
        asked.InParallel = step.parallel == QymParallel::Pool;
        const occ::handle<QymProgress> heard = new QymProgress(cx.stop);
        // the mesher lays the triangles as it is made
        const BRepMesh_IncrementalMesh mesher(shape, asked, heard->Start());
        if ((mesher.GetStatusFlags() & IMeshData_UserBreak) != 0) throw QymStopped();
    }
    QymShapeIndex faces;
    TopExp::MapShapes(shape, TopAbs_FACE, faces);
    for (int i = 1; i <= faces.Extent(); ++i) {
        qym_hear(cx);
        if (!qym_has_triangles(faces(i))) qym_mesh_again(faces(i), step.deflection, step.angle);
    }
    // a face left without triangles at a fine angle is tried at the coarser fallback: at 0.15 rad the rounded
    // boss of the frame sample was left a face without triangles, at 0.3 it meshed
    for (int i = 1; i <= faces.Extent(); ++i) {
        qym_hear(cx);
        if (!qym_has_triangles(faces(i)) && step.angle < step.fallback)
            qym_mesh_again(faces(i), step.deflection, step.fallback);
    }
}

bool qym_meets_smoothly(const TopoDS_Edge& ed, const QymShapeList& faces, double t, const gp_Pnt& mid) {
    if (faces.Extent() != 2) return false;
    gp_Dir normals[2];
    int got = 0;
    for (QymShapeList::Iterator it(faces); it.More() && got < 2; it.Next()) {
        gp_Dir n;
        if (qym_normal_at(ed, TopoDS::Face(it.Value()), t, mid, n)) normals[got++] = n;
    }
    return got == 2 && normals[0].Dot(normals[1]) > QYM_SMOOTH_COSINE;
}

namespace {

/// THE FACES OF AN EDGE AT ITS MIDDLE: whether they meet smoothly (a tangent junction, nothing to fillet or chamfer -
/// the kernel honestly fails at the boundary of a fillet there), and the normal of the face whose label wins - THE
/// CONNECTOR'S SECONDARY AXIS. An edge has one axis of its own, along itself; without a second the roll of a frame on
/// it is undefined, and taken from the world's Z axis it depended on however the part happens to lie: two parts being
/// mated got different secondary axes and the joint set the part at an arbitrary turn. Which face: the one whose label
/// wins by the rule of every merge - a choice "by geometry" (the smaller normal, say) jumps by 90 deg when the part
/// turns a little in its own frame, and the order of the kernel's map shifts on a rebuild.
void qym_edge_faces_at(const QymShape& s, const TopoDS_Edge& ed, const QymShapeList& faces, double t,
                       const gp_Pnt& mid, QymEdgeRow& row) {
    TopoDS_Face pick;
    const QymLabel* best = nullptr;
    for (QymShapeList::Iterator it(faces); it.More(); it.Next()) {
        const TopoDS_Face& fc = TopoDS::Face(it.Value());
        const QymLabel* label = s.faces.Seek(fc);
        if (pick.IsNull() || (label != nullptr && (best == nullptr || qym_label_wins(*label, *best)))) {
            pick = fc;
            best = label;
        }
    }
    if (qym_meets_smoothly(ed, faces, t, mid)) row.junction = QymJunction::Smooth;
    // A SEAM: one face on both sides, where a closed surface (a cylinder, a sphere) meets itself. It is no corner of
    // the body, so it is drawn as no edge and a pick takes no corner on it. Only one face: a cut lying on the seam of a
    // round face leaves its edge with both traces of the seam on the round face and a flat face on its other side, and
    // told a seam by its traces alone, the edge was drawn as none, and a rounding of every edge passed it over (a
    // quarter cut out of a cylinder at its seam kept that upright edge sharp: 352.148 mm^3 against 352.025 for the
    // same quarter turned away).
    bool one_face = !faces.IsEmpty();
    for (QymShapeList::Iterator it(faces); it.More(); it.Next())
        one_face = one_face && it.Value().IsSame(faces.First());
    if (one_face && BRep_Tool::IsClosed(ed, TopoDS::Face(faces.First()))) row.junction = QymJunction::Seam;
    gp_Dir n;
    if (!pick.IsNull() && qym_normal_at(ed, pick, t, mid, n))
        row.face_normal = QymOptVec3{QymHas::Present, qym_vec_of(n)};
}

/// THE FACES ON THE TWO SIDES OF AN EDGE, each once, by label: what the outline of a face is read from, by the faces
/// that hold the edge now and not by the faces it was made between. A seam lists its one face twice and keeps it once;
/// a face with no label is passed over.
void qym_edge_sides(const QymShape& s, const QymShapeList& faces, QymEdgeRow& row) {
    const QymLabel* first = nullptr;
    for (QymShapeList::Iterator it(faces); it.More(); it.Next()) {
        const QymLabel* label = s.faces.Seek(TopoDS::Face(it.Value()));
        if (label == nullptr || label == first) continue;
        if (first == nullptr) {
            first = label;
            row.first_face = *label;
        } else {
            row.second_face = *label;
            return;
        }
    }
}

/// One edge as the listing gives it; an edge whose curve throws when a point of it is asked for (an offset curve over a
/// basis that starts degenerate) loses its line and its middle, and the rest of the body is still drawn.
QymEdgeRow qym_edge_row(const QymShape& s, const TopoDS_Edge& ed, const QymLabel& label,
                        const QymShapeAncestors& e2f,
                        const QymShapeIndex& vertices, std::vector<QymPoint3>& points) {
    QymEdgeRow row;
    std::memset(&row, 0, sizeof row);
    row.label = label;
    row.circle.shape = QymCurveShape::Other;
    row.face_normal = QymOptVec3{QymHas::Absent, QymVec3{0.0, 0.0, 0.0}};
    row.junction = QymJunction::Sharp;
    row.start_vertex = QymOptIndex{QymHas::Absent, 0};
    row.end_vertex = QymOptIndex{QymHas::Absent, 0};
    row.points_first = static_cast<uint32_t>(points.size());
    const auto vertex_at = [&](const TopoDS_Vertex& v, QymOptIndex& index, QymPoint3& at) {
        if (v.IsNull()) return;
        const int i = vertices.FindIndex(v);
        if (i >= 1) index = QymOptIndex{QymHas::Present, static_cast<uint32_t>(i - 1)};
        at = qym_point_of(BRep_Tool::Pnt(v));
    };
    // the vertices as the edge lies, no orientation applied
    vertex_at(TopExp::FirstVertex(ed), row.start_vertex, row.start);
    vertex_at(TopExp::LastVertex(ed), row.end_vertex, row.end);
    row.middle = row.start;
    if (BRep_Tool::Degenerated(ed)) return row;
    // the faces of its sides before its curve is drawn: an edge whose curve throws is still an edge of its faces
    const int sided = e2f.FindIndex(ed);
    if (sided >= 1) {
        const QymStatus sides = qym_guarded("edges/sides", [&]() -> QymStatus {
            qym_edge_sides(s, e2f.FindFromIndex(sided), row);
            return qym_ok();
        });
        (void)sides;  // an edge whose faces cannot be asked lists none, and no outline of a face takes it
    }
    const size_t before = points.size();
    gp_Pnt mid;
    double t_mid = 0.0;
    const QymStatus drawn = qym_guarded("edges/curve", [&]() -> QymStatus {
        const BRepAdaptor_Curve ac(ed);
        const double f = ac.FirstParameter();
        const double l = ac.LastParameter();
        // a line is drawn through its two ends: its 24 segments (25 points) spent the budget of segments of a frame
        // 24 times as fast on a body of straight edges, and said nothing more
        const bool line = ac.GetType() == GeomAbs_Line;
        if (line) row.circle.shape = QymCurveShape::Straight;
        const int n = line ? 1
                      : ac.GetType() == GeomAbs_BSplineCurve
                          ? std::max(QYM_EDGE_POINTS, QYM_POINTS_A_SPAN * (ac.NbKnots() - 1))
                          : QYM_EDGE_POINTS;
        // a curved edge is laid by its turn and its sag, at least by the even points above: a small rim keeps its 24, a
        // large one gets as many as its curvature asks
        const GCPnts_TangentialDeflection laid =
            line ? GCPnts_TangentialDeflection()
                 : GCPnts_TangentialDeflection(ac, f, l, QYM_EDGE_ANGLE,
                                               QYM_EDGE_SAG_SHARE * GCPnts_AbscissaPoint::Length(ac), n + 1);
        if (!line && laid.NbPoints() > n + 1) {
            for (int k = 1; k <= laid.NbPoints(); ++k) points.push_back(qym_point_of(laid.Value(k)));
        } else {
            for (int k = 0; k <= n; ++k) points.push_back(qym_point_of(ac.Value(f + (l - f) * k / n)));
        }
        // the middle at half its length, and the way it runs there
        t_mid = qym_half_length_parameter(ed);
        gp_Vec along;
        ac.D1(t_mid, mid, along);
        row.middle = qym_point_of(mid);
        if (along.Magnitude() > gp::Resolution()) row.tangent = qym_vec_of(along.Normalized());
        if (ac.GetType() == GeomAbs_Circle) {
            // a round edge keeps its centre, axis and radius: the concentric anchor of holes
            const gp_Circ c = ac.Circle();
            row.circle = QymEdgeCircle{QymCurveShape::Circular, qym_point_of(c.Location()),
                                       qym_vec_of(c.Axis().Direction()), c.Radius()};
        }
        return qym_ok();
    });
    if (!qym_is_ok(drawn)) {
        points.resize(before);
        row.middle = row.start;
        return row;
    }
    row.points_count = static_cast<uint32_t>(points.size() - before);
    const int i = e2f.FindIndex(ed);
    if (i >= 1) {
        const QymStatus faced = qym_guarded("edges/faces", [&]() -> QymStatus {
            qym_edge_faces_at(s, ed, e2f.FindFromIndex(i), t_mid, mid, row);
            return qym_ok();
        });
        (void)faced;  // an edge whose faces cannot be asked keeps no reference axis and counts as sharp
    }
    // which way a sharp edge goes, for a rounding chosen by rule: the convex edges or the concave ones; two probes
    // into the faces beside it, measured on the kernel's probes of the bossed plate turned 12 times and of every class
    // of blended input: 11.1 s against 10.5 s in a release build
    if (row.junction == QymJunction::Sharp) {
        const QymStatus leaned = qym_guarded("edges/lean", [&]() -> QymStatus {
            const std::optional<QymLean> lean = qym_lean_of_edge(ed, e2f);
            if (lean) row.junction = *lean == QymLean::Convex ? QymJunction::Convex : QymJunction::Concave;
            return qym_ok();
        });
        (void)leaned;  // an edge whose lean cannot be told stays sharp, its way not told
    }
    return row;
}

}  // namespace

/// Where the middle of an edge stands on a face of it, as (u, v) of the face's surface: off the edge's own curve on
/// that face, at the parameter `t` of its curve - the two run together on an edge of a body. Sought by projecting the
/// point onto the surface only where the edge has no such curve: projected, a grid of the surface searched for each of
/// two faces of each edge, the edges of a ring between a closed spline and its offset (900 edges on 303 faces) took
/// most of the listing.
bool qym_mid_on_face(const TopoDS_Edge& ed, const TopoDS_Face& fc, double t, const gp_Pnt& mid, gp_Pnt2d& uv) {
    double pf = 0.0, pl = 0.0;
    const occ::handle<Geom2d_Curve> pc = BRep_Tool::CurveOnSurface(ed, fc, pf, pl);
    if (!pc.IsNull() && t >= std::min(pf, pl) - QYM_PARAMETER_SLACK && t <= std::max(pf, pl) + QYM_PARAMETER_SLACK) {
        uv = pc->Value(t);
        return true;
    }
    const occ::handle<Geom_Surface> su = BRep_Tool::Surface(fc);
    if (su.IsNull()) return false;
    GeomAPI_ProjectPointOnSurf pj(mid, su);
    if (!pj.IsDone() || pj.NbPoints() < 1) return false;
    double u = 0.0, v = 0.0;
    pj.LowerDistanceParameters(u, v);
    uv = gp_Pnt2d(u, v);
    return true;
}

/// The normal of a face out of the body at the middle of an edge of it, or false where it has none there.
double qym_half_length_parameter(const TopoDS_Edge& ed) {
    const BRepAdaptor_Curve ac(ed);
    const double f = ac.FirstParameter();
    const double l = ac.LastParameter();
    const GCPnts_AbscissaPoint half(ac, 0.5 * GCPnts_AbscissaPoint::Length(ac), f);
    return half.IsDone() ? half.Parameter() : 0.5 * (f + l);
}

bool qym_normal_at(const TopoDS_Edge& ed, const TopoDS_Face& fc, double t, const gp_Pnt& mid, gp_Dir& out) {
    const occ::handle<Geom_Surface> su = BRep_Tool::Surface(fc);
    gp_Pnt2d uv;
    if (su.IsNull() || !qym_mid_on_face(ed, fc, t, mid, uv)) return false;
    GeomLProp_SLProps pr(su, uv.X(), uv.Y(), 1, QYM_NORMAL_TOLERANCE);
    if (!pr.IsNormalDefined()) return false;
    out = pr.Normal();
    if (fc.Orientation() == TopAbs_REVERSED) out.Reverse();
    return true;
}

extern "C" {

QymStatus qym_mesh_tessellate(const QymContext* cx, const QymTessellateAsk* ask, QymMesh** out) noexcept {
    return qym_guarded("mesh", [&]() -> QymStatus {
        const QymStatus need = qym_need("mesh", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        *out = nullptr;
        if (!qym_alive(ask->shape)) return qym_not_held(QymInput::Asked, "mesh");
        if (!(ask->deflection > 0.0)) return qym_not_above_zero(QymSizeName::Distance, "mesh");
        if (!(ask->angle > 0.0) || !(ask->fallback > 0.0)) return qym_not_above_zero(QymSizeName::Angle, "mesh");
        const QymShape& s = *ask->shape;
        QymShapeIndex faces;
        TopExp::MapShapes(s.shape, TopAbs_FACE, faces);
        // THE TRIANGLES ARE STORED INSIDE THE HELD SHAPE, OCCT's own cache on its faces: the one write a question may
        // make into a shape handed as `const`. It is allowed because the triangles are no part of the shape's
        // geometry, labels or remembered measures, and every call on a session's shapes runs under the session's one
        // lock (`crate::session`), so no other thread reads those faces meanwhile; a parcel's shapes share no
        // sub-shape with another parcel's (`qym_ask_shares`).
        // THE TRIANGLES BEFORE ARE DROPPED: the mesher does not coarsen a mesh that is already finer, and an export may
        // tessellate the same body more coarsely than it is drawn - except a flat face bounded by straight edges, whose
        // triangles are the same at any deflection: a body made of a mesh comes with its own, and a face an operation
        // did not touch keeps them after it. A rigid copy of a body keeps the triangles it was copied with
        // (`QymTrianglesHeld::Carried`). The faces laid anew are counted.
        std::size_t laid = 0;
        std::size_t kept = 0;
        for (int i = 1; i <= faces.Extent(); ++i) {
            const TopoDS_Face& face = TopoDS::Face(faces(i));
            const bool carried = ask->held == QymTrianglesHeld::Carried && qym_laid_for(face, *ask);
            if (carried) ++kept;
            if (!carried && !qym_keeps_its_triangles(face)) BRepTools::Clean(face);
            if (!qym_has_triangles(face)) ++laid;
        }
        if (cx->tally != nullptr) cx->tally->faces_meshed.fetch_add(laid, std::memory_order_relaxed);
        // a body that carries its triangles is not given to the mesher, which would lay anew every face whose step
        // differs by a tenth; a face its original could not mesh is tried on its own
        const QymTrianglesHeld held = kept == 0 ? QymTrianglesHeld::Dropped : QymTrianglesHeld::Carried;
        qym_lay_triangles(*cx, s.shape, QymLayStep{ask->deflection, ask->angle, ask->fallback, held, QymParallel::Pool});
        auto mesh = std::make_unique<QymMesh>();
        for (int i = 1; i <= faces.Extent(); ++i) {
            const QymLabel* label = s.faces.Seek(faces(i));
            if (label == nullptr) return qym_fault("mesh", "a face of the shape carries no label");
            qym_add_face(TopoDS::Face(faces(i)), *label, *mesh);
        }
        if (faces.Extent() > 0 && mesh->triangles.empty())
            return qym_refuse(QymReason::NotTessellated, "mesh", "not one face of the shape gave a triangle");
        return qym_hand_out(std::move(mesh), out, "mesh");
    });
}

QymStatus qym_mesh_view(const QymMesh* mesh, QymMeshView* view) noexcept {
    return qym_guarded("mesh/view", [&]() -> QymStatus {
        const QymStatus need = qym_need("mesh/view", {{"null mesh", mesh}, {"null view", view}});
        if (!qym_is_ok(need)) return need;
        *view = QymMeshView{qym_slice_of(mesh->vertices), qym_slice_of(mesh->normals), qym_slice_of(mesh->triangles),
                            qym_slice_of(mesh->faces), mesh->faces_unmeshed};
        return qym_ok();
    });
}

QymStatus qym_mesh_free(QymMesh* mesh) noexcept {
    return qym_guarded("mesh/free", [&]() -> QymStatus {
        const QymStatus need = qym_need("mesh/free", {{"null mesh", mesh}});
        if (!qym_is_ok(need)) return need;
        delete mesh;
        return qym_ok();
    });
}

// THE EDGES OF A SHAPE, in the order of its unique edges: for drawing and picking, the faces' junction, the reference
// axis of a connector, and the vertices the naming names (a vertex name is the three smallest edge names meeting at
// it).
QymStatus qym_edges_list(const QymContext* cx, const QymShape* shape, QymEdges** out) noexcept {
    return qym_guarded("edges", [&]() -> QymStatus {
        const QymStatus need = qym_need("edges", {{"null context", cx}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        *out = nullptr;
        if (!qym_alive(shape)) return qym_not_held(QymInput::Asked, "edges");
        auto listed = std::make_unique<QymEdges>();
        QymShapeIndex edges;
        QymShapeIndex vertices;
        QymShapeAncestors e2f;
        TopExp::MapShapes(shape->shape, TopAbs_EDGE, edges);
        TopExp::MapShapes(shape->shape, TopAbs_VERTEX, vertices);
        TopExp::MapShapesAndAncestors(shape->shape, TopAbs_EDGE, TopAbs_FACE, e2f);
        for (int i = 1; i <= vertices.Extent(); ++i)
            listed->vertices.push_back(qym_point_of(BRep_Tool::Pnt(TopoDS::Vertex(vertices(i)))));
        for (int i = 1; i <= edges.Extent(); ++i) {
            // a degenerate edge (the pole of a sphere, the apex of a cone, a corner of a ball blend) is a point: it is
            // not listed, as `EdgeList` says, and nothing draws, picks or names it
            if (BRep_Tool::Degenerated(TopoDS::Edge(edges(i)))) continue;
            const QymLabel* label = shape->edges.Seek(edges(i));
            if (label == nullptr) return qym_fault("edges", "an edge of the shape carries no label");
            listed->rows.push_back(qym_edge_row(*shape, TopoDS::Edge(edges(i)), *label, e2f, vertices, listed->points));
        }
        return qym_hand_out(std::move(listed), out, "edges");
    });
}

QymStatus qym_edges_view(const QymEdges* edges, QymEdgesView* view) noexcept {
    return qym_guarded("edges/view", [&]() -> QymStatus {
        const QymStatus need = qym_need("edges/view", {{"null edges", edges}, {"null view", view}});
        if (!qym_is_ok(need)) return need;
        *view = QymEdgesView{qym_slice_of(edges->rows), qym_slice_of(edges->points), qym_slice_of(edges->vertices)};
        return qym_ok();
    });
}

QymStatus qym_edges_free(QymEdges* edges) noexcept {
    return qym_guarded("edges/free", [&]() -> QymStatus {
        const QymStatus need = qym_need("edges/free", {{"null edges", edges}});
        if (!qym_is_ok(need)) return need;
        delete edges;
        return qym_ok();
    });
}

}  // extern "C"
