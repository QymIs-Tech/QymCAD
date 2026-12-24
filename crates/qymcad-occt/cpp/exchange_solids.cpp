// THE SOLIDS OF A FILE READ, each turned to face out, its plane curves stored, its bytes written and its size told, all
// of them at once on the pool: the one pass from what a reader gives to what a file is remembered by. Nothing is
// meshed here, a body is meshed when it lands: a display mesh of every solid of an engine of 39159 faces, laid one
// after another and used for nothing but its size, took over 100 s.

#include "exchange_tree.hpp"

#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRepTools.hxx>
#include <BRepTopAdaptor_FClass2d.hxx>
#include <BRep_Tool.hxx>
#include <Bnd_Box.hxx>
#include <OSD_Parallel.hxx>
#include <Precision.hxx>
#include <TopExp.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Solid.hxx>

#include <exception>
#include <optional>

namespace qym_exchange {

namespace {

/// The points a curved edge is measured at.
constexpr int QYM_SIZE_EDGE_POINTS = 24;
/// The even steps a curved face is measured at along each of its two parameters: a dome of a sphere bounded by its rim
/// alone stands out of the box of its edges by its whole height.
constexpr int QYM_SIZE_FACE_STEPS = 6;

/// The points of a curved face inside its outline into `box`, which holds the points of its edges already: a point
/// inside the box adds nothing and is not tried against the outline, the dearest step of the size - on an engine of 254
/// solids it took a ninth of the work of the import.
void qym_add_face_points(const TopoDS_Face& face, Bnd_Box& box) {
    const BRepAdaptor_Surface surface(face, false);
    if (surface.GetType() == GeomAbs_Plane) return;
    double u0 = 0.0, u1 = 0.0, v0 = 0.0, v1 = 0.0;
    BRepTools::UVBounds(face, u0, u1, v0, v1);
    for (const double bound : {u0, u1, v0, v1})
        if (Precision::IsInfinite(bound)) return;
    std::optional<BRepTopAdaptor_FClass2d> outline;
    for (int i = 0; i <= QYM_SIZE_FACE_STEPS; ++i) {
        for (int j = 0; j <= QYM_SIZE_FACE_STEPS; ++j) {
            const gp_Pnt2d uv(u0 + (u1 - u0) * i / QYM_SIZE_FACE_STEPS, v0 + (v1 - v0) * j / QYM_SIZE_FACE_STEPS);
            const gp_Pnt at = surface.Value(uv.X(), uv.Y());
            if (!box.IsOut(at)) continue;
            if (!outline) outline.emplace(face, Precision::PConfusion());
            if (outline->Perform(uv) != TopAbs_OUT) box.Add(at);
        }
    }
}

/// The points of an edge into `box`: the two ends of a straight one, even points of a curved one.
void qym_add_edge_points(const TopoDS_Edge& edge, Bnd_Box& box) {
    if (BRep_Tool::Degenerated(edge)) return;
    const BRepAdaptor_Curve curve(edge);
    const double from = curve.FirstParameter();
    const double to = curve.LastParameter();
    if (Precision::IsInfinite(from) || Precision::IsInfinite(to)) return;
    const int steps = curve.GetType() == GeomAbs_Line ? 1 : QYM_SIZE_EDGE_POINTS;
    for (int k = 0; k <= steps; ++k) box.Add(curve.Value(from + (to - from) * k / steps));
}

/// THE BOX OF A SHAPE BY ITS POINTS: its vertices, points of its edges and of its curved faces. The size a person is
/// told, off by the sag between the points. The kernel's loose box stands on the poles and on whole surfaces: 10915 mm
/// for an engine of 1576; its exact one searches every surface: 26 s on the same engine. A piece that cannot be
/// evaluated is passed over, its vertices counted. The stop of the call is heard between the pieces: inside the guard
/// of one it would be taken for a piece that throws.
Bnd_Box qym_box_by_points(const QymContext& cx, const QymShapeIndex& faces, const TopoDS_Shape& shape) {
    Bnd_Box box;
    QymShapeIndex edges;
    QymShapeIndex vertices;
    TopExp::MapShapes(shape, TopAbs_EDGE, edges);
    TopExp::MapShapes(shape, TopAbs_VERTEX, vertices);
    for (int i = 1; i <= vertices.Extent(); ++i) box.Add(BRep_Tool::Pnt(TopoDS::Vertex(vertices(i))));
    const auto added = [&box](const auto& add) {
        const QymStatus told = qym_guarded("exchange/read/size", [&]() -> QymStatus {
            add(box);
            return qym_ok();
        });
        (void)told;  // a curve or a surface that throws is measured by its vertices
    };
    for (int i = 1; i <= edges.Extent(); ++i) {
        qym_hear(cx);
        added([&](Bnd_Box& into) { qym_add_edge_points(TopoDS::Edge(edges(i)), into); });
    }
    for (int i = 1; i <= faces.Extent(); ++i) {
        qym_hear(cx);
        added([&](Bnd_Box& into) { qym_add_face_points(TopoDS::Face(faces(i)), into); });
    }
    return box;
}

/// One solid as the reader gave it, made ready to be remembered.
QymReadSolid qym_read_solid(const QymContext& cx, TopoDS_Shape shape) {
    qym_hear(cx);
    // a solid whose shell a file holds facing in is turned to face out, the same solid the other way: inside out it
    // weighed -1000 mm^3 as a block of 10, and a cut of it landed the volume of the union
    if (shape.ShapeType() == TopAbs_SOLID) {
        TopoDS_Solid solid = TopoDS::Solid(shape);
        qym_face_out(solid);
        shape = solid;
    }
    // the curves of the edges on the planes they bound stored once: a STEP file keeps none, and every boolean on the
    // body made them again (the non-destructive boolean on STEP bodies +22..+43 % of time without them, -4..-17 % with
    // them stored)
    qym_store_plane_curves(cx, shape);
    const std::unique_ptr<QymShape> born = qym_born(shape);
    if (!born) throw Standard_Failure("a solid read is empty");
    QymShapeIndex faces;
    TopExp::MapShapes(shape, TopAbs_FACE, faces);
    const QymBoundsOut box = qym_bounds_of(qym_box_by_points(cx, faces, shape));
    qym_hear(cx);
    return QymReadSolid{qym_blob_of(*born), box, static_cast<uint64_t>(faces.Extent())};
}

/// The solids of a file with no sub-shape in two of them: one that shares a face, an edge or a vertex with a solid
/// before it is a copy, so each can be worked on by a thread of its own.
std::vector<TopoDS_Shape> qym_apart(const QymContext& cx, const std::vector<TopoDS_Shape>& read) {
    std::vector<TopoDS_Shape> apart;
    apart.reserve(read.size());
    QymShapeSet before;
    for (const TopoDS_Shape& solid : read) {
        qym_hear(cx);
        QymShapeIndex own;
        for (const TopAbs_ShapeEnum kind : {TopAbs_FACE, TopAbs_EDGE, TopAbs_VERTEX}) {
            TopExp::MapShapes(solid, kind, own);
        }
        bool shared = false;
        for (int i = 1; i <= own.Extent(); ++i) {
            const TopoDS_Shape bare = own(i).Located(TopLoc_Location());
            shared = !before.Add(bare) || shared;
        }
        if (!shared) {
            apart.push_back(solid);
            continue;
        }
        const std::unique_ptr<QymShape> born = qym_born(solid);
        if (!born) throw Standard_Failure("a solid read is empty");
        apart.push_back(qym_own_copy(cx, *born).shape);
    }
    return apart;
}

}  // namespace

std::vector<QymReadSolid> qym_read_solids(const QymContext& cx, const std::vector<TopoDS_Shape>& read,
                                          std::shared_ptr<void> reader) {
    const std::vector<TopoDS_Shape> apart = qym_apart(cx, read);
    std::vector<QymReadSolid> made(apart.size());
    std::vector<std::exception_ptr> failed(apart.size());
    OSD_Parallel::For(
        0, static_cast<int>(apart.size()) + 1,
        [&](int i) {
            // the first item is the reader let go of, beside the solids: what it shares with them is counted and stays
            if (i == 0) {
                reader.reset();
                return;
            }
            const auto at = static_cast<size_t>(i) - 1;
            try {
                OCC_CATCH_SIGNALS
                made[at] = qym_read_solid(cx, apart[at]);
            } catch (...) {
                failed[at] = std::current_exception();
            }
        },
        cx.parallel != QymParallel::Pool);
    for (const std::exception_ptr& fault : failed)
        if (fault) std::rethrow_exception(fault);
    return made;
}

}  // namespace qym_exchange
